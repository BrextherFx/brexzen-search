import { useEffect, useRef, useState } from 'react';
import { AlertTriangle, ArrowUp, CheckCircle2, Globe, KeyRound, Sparkles, Trash2, X } from 'lucide-react';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

const PROVIDERS = [
  { id: 'local', short: 'Local', label: 'Offline Analyzer (Local)', defaultModel: 'qwen3-1.7b', models: ['qwen3-1.7b'] },
  { id: 'gemini', short: 'Gemini', label: 'Google Gemini', defaultModel: 'gemini-2.5-flash', models: ['gemini-2.5-flash', 'gemini-2.5-pro', 'gemini-2.0-flash'] },
  { id: 'openAi', short: 'OpenAI', label: 'OpenAI', defaultModel: 'gpt-4o-mini', models: ['gpt-4o-mini', 'gpt-4.1-mini', 'gpt-4o'] },
  { id: 'anthropic', short: 'Claude', label: 'Anthropic Claude', defaultModel: 'claude-haiku-4-5', models: ['claude-haiku-4-5', 'claude-sonnet-4-20250514', 'claude-3-5-haiku-latest'] },
  { id: 'openRouter', short: 'OpenRouter', label: 'OpenRouter', defaultModel: 'google/gemini-2.5-flash', models: ['google/gemini-2.5-flash', 'openai/gpt-4o-mini', 'anthropic/claude-sonnet-4'] },
  { id: 'ollama', short: 'Ollama', label: 'Ollama (Local)', defaultModel: 'qwen3:1.7b', models: ['qwen3:1.7b', 'llama3.2', 'gemma3'] },
  { id: 'lmStudio', short: 'LM Studio', label: 'LM Studio (Local)', defaultModel: 'local-model', models: ['local-model'] },
];

export function AiSidePanel() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const [prompt, setPrompt] = useState('');
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [modelInput, setModelInput] = useState('');
  const [showConfig, setShowConfig] = useState(false);
  const resizing = useRef(false);

  const curProv = snapshot?.settings?.aiProvider || 'local';
  const curMeta = PROVIDERS.find((p) => p.id === curProv) || PROVIDERS[0];
  const savedModel =
    snapshot?.settings?.aiSelectedModels?.[curProv] ||
    snapshot?.settings?.aiSelectedModels?.[curProv.charAt(0).toUpperCase() + curProv.slice(1)] ||
    '';

  useEffect(() => {
    setModelInput(savedModel);
  }, [curProv, savedModel]);

  if (!snapshot?.settings?.aiEnabled || !snapshot?.settings?.showSidePanel) return null;

  const needsKey = curProv !== 'local' && curProv !== 'ollama' && curProv !== 'lmStudio';
  const isLocalHttp = curProv === 'ollama' || curProv === 'lmStudio' || curProv === 'local';
  const hasKey = Boolean(snapshot.aiKeysConfigured?.[curProv]);
  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);

  const saveKey = () => {
    const k = apiKeyInput.trim();
    if (!k) return;
    postToHost({
      type: 'save_ai_key',
      provider: curProv,
      apiKey: k,
    });
    setApiKeyInput('');
  };

  const beginPanelResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    resizing.current = true;
    document.documentElement.classList.add('is-resizing');
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Best-effort capture
    }
  };

  const movePanelResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!resizing.current) return;
    const w = Math.round(Math.max(260, Math.min(540, window.innerWidth - e.clientX - 8)));
    document.documentElement.style.setProperty('--sidepanel-w', `${w}px`);
    window.dispatchEvent(new Event('brex:layout-dirty'));
  };

  const endPanelResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!resizing.current) return;
    resizing.current = false;
    document.documentElement.classList.remove('is-resizing');
    try {
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // Ignore if detached
    }
    const w = Math.round(Math.max(260, Math.min(540, window.innerWidth - e.clientX - 8)));
    document.documentElement.style.setProperty('--sidepanel-w', `${w}px`);
    window.dispatchEvent(new Event('brex:layout-dirty'));
    postToHost({ type: 'update_settings', patch: { sidePanelWidth: w } });
  };

  const sendPrompt = (e?: React.FormEvent) => {
    e?.preventDefault();
    const v = prompt.trim();
    if (!v) return;
    setPrompt('');
    postToHost({ type: 'ai_send', prompt: v });
  };

  return (
    <aside className="side-panel">
      <div
        className="side-panel-resizer"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize AI Side Panel"
        onPointerDown={beginPanelResize}
        onPointerMove={movePanelResize}
        onPointerUp={endPanelResize}
        onPointerCancel={endPanelResize}
      />

      <div className="side-panel-header">
        <div style={{ display: 'flex', alignItems: 'center', gap: 7, minWidth: 0 }}>
          <Sparkles size={14} style={{ color: 'var(--accent)', flexShrink: 0 }} />
          <span style={{ fontWeight: 600 }}>AI Assistant</span>
          <button
            type="button"
            className="ai-model-chip"
            title="Switch AI Provider or API Key"
            onClick={() => setShowConfig((v) => !v)}
          >
            {curMeta.short}
          </button>
        </div>

        <div style={{ display: 'flex', gap: 2 }}>
          <button
            className="icon-btn"
            style={{ width: 24, height: 24 }}
            title="Clear Conversation"
            onClick={() => postToHost({ type: 'ai_clear' })}
          >
            <Trash2 size={13} />
          </button>
          <button
            className="icon-btn"
            style={{ width: 24, height: 24 }}
            title="Close AI Assistant"
            onClick={() => postToHost({ type: 'close_side_panel' })}
          >
            <X size={14} />
          </button>
        </div>
      </div>

      <div className="side-panel-body">
        {/* Collapsible Provider / Key / Model Config Bar */}
        {(showConfig || (needsKey && !hasKey)) && (
          <div className="ai-provider-bar">
            <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
              <select
                className="field-select"
                value={curProv}
                onChange={(e) =>
                  postToHost({ type: 'update_settings', patch: { aiProvider: e.target.value } })
                }
              >
                {PROVIDERS.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </select>
              {needsKey && (
                <span
                  style={{
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 4,
                    fontSize: 11,
                    fontWeight: 600,
                    whiteSpace: 'nowrap',
                    color: hasKey ? 'var(--success)' : 'var(--warn)',
                  }}
                >
                  {hasKey ? <CheckCircle2 size={12} /> : <KeyRound size={12} />}
                  {hasKey ? 'Key Saved' : 'Needs Key'}
                </span>
              )}
            </div>

            <div style={{ display: 'flex', gap: 6 }}>
              <input
                className="field-input"
                list={`ai-models-${curProv}`}
                placeholder={`Model (${curMeta.defaultModel})`}
                value={modelInput}
                onChange={(e) => setModelInput(e.target.value)}
                onBlur={() => {
                  if (modelInput.trim() !== savedModel) {
                    postToHost({ type: 'set_ai_model', provider: curProv, model: modelInput.trim() });
                  }
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    postToHost({ type: 'set_ai_model', provider: curProv, model: modelInput.trim() });
                  }
                }}
              />
              <datalist id={`ai-models-${curProv}`}>
                {curMeta.models.map((m) => (
                  <option key={m} value={m} />
                ))}
              </datalist>
              <button
                type="button"
                className="btn btn-sm"
                title="Test connection"
                onClick={() => postToHost({ type: 'test_ai_connection', provider: curProv })}
              >
                Test
              </button>
            </div>

            {needsKey && (
              <div style={{ display: 'flex', gap: 6 }}>
                <input
                  type="password"
                  className="field-input"
                  placeholder={hasKey ? '•••••••• (Replace saved DPAPI key)' : `Paste ${curMeta.short} API key…`}
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      saveKey();
                    }
                  }}
                />
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  disabled={!apiKeyInput.trim()}
                  onClick={saveKey}
                >
                  Save
                </button>
                {hasKey && (
                  <button
                    type="button"
                    className="btn btn-sm btn-danger"
                    onClick={() => postToHost({ type: 'remove_ai_key', provider: curProv })}
                  >
                    Clear
                  </button>
                )}
              </div>
            )}

            {isLocalHttp && (
              <div style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                Local / Ollama / LM Studio models auto-detect when model is blank.
              </div>
            )}
          </div>
        )}

        {/* Active Page Context Bar */}
        <div className="ai-context-chip">
          <Globe size={12} style={{ color: 'var(--text-muted)', flexShrink: 0 }} />
          <span className="ai-context-title">
            {snapshot.aiPageContext?.title || activeTab?.title || snapshot.aiPageContext?.url || 'New Tab'}
          </span>
          {snapshot.aiPageContext?.injectionWarning && (
            <span title="Potential prompt injection stripped" style={{ color: 'var(--warn)' }}>
              <AlertTriangle size={12} />
            </span>
          )}
        </div>

        {/* Message Stream */}
        <div className="ai-messages-scroll">
          {snapshot.aiMessages.length === 0 && !snapshot.aiStreaming && (
            <div className="ai-bubble assistant" style={{ color: 'var(--text-secondary)' }}>
              Ask anything about <strong>this tab</strong> or pick a quick action below.
            </div>
          )}
          {snapshot.aiMessages.map((m, idx) => (
            <div key={idx} className={`ai-bubble ${m.role === 'user' ? 'user' : 'assistant'}`}>
              {m.content}
            </div>
          ))}
          {snapshot.aiStreaming && (
            <div className="ai-bubble assistant">{snapshot.aiStreamBuffer || 'Thinking…'}</div>
          )}
        </div>

        {/* Quick Chips & Rounded Composer */}
        <div className="ai-quick-chips">
          <button
            type="button"
            className="ai-quick-chip"
            onClick={() => postToHost({ type: 'ai_summarize' })}
          >
            Summarize Page
          </button>
          <button
            type="button"
            className="ai-quick-chip"
            onClick={() =>
              postToHost({
                type: 'ai_send',
                prompt: 'Extract 5 concise key takeaways from this page.',
              })
            }
          >
            Key Takeaways
          </button>
          <button
            type="button"
            className="ai-quick-chip"
            onClick={() =>
              postToHost({
                type: 'generate_deck',
                topic: activeTab?.title || 'Page Overview Deck',
              })
            }
          >
            Create Deck
          </button>
        </div>

        <form className="ai-composer-card" onSubmit={sendPrompt}>
          <textarea
            className="ai-composer-input"
            rows={1}
            placeholder="Ask about this page…"
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                sendPrompt();
              }
            }}
          />
          <button type="submit" className="ai-composer-send" title="Send">
            <ArrowUp size={14} />
          </button>
        </form>
      </div>
    </aside>
  );
}
