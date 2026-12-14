import { useEffect, useState } from 'react';
import {
  ArrowLeft,
  ArrowRight,
  Copy,
  Maximize2,
  Pencil,
  Plus,
  Trash2,
  X,
} from 'lucide-react';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

const DECK_ACCENTS = ['#3eb489', '#3b82f6', '#6366f1', '#e3ac38', '#d37b8b', '#c1575c', '#d87249'];

export function DecksStudioModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const [topic, setTopic] = useState('');
  const [activeDeckId, setActiveDeckId] = useState<string>('');
  const [slideIdx, setSlideIdx] = useState(0);
  const [editing, setEditing] = useState(false);
  const [presenting, setPresenting] = useState(false);
  const [copiedMd, setCopiedMd] = useState(false);

  const decks = snapshot?.decks || [];
  const activeDeck = decks.find((d) => d.id === activeDeckId) || decks[0];
  const safeSlideIdx = activeDeck?.slides?.length
    ? Math.max(0, Math.min(slideIdx, activeDeck.slides.length - 1))
    : 0;
  const activeSlide = activeDeck?.slides?.[safeSlideIdx];

  const [titleDraft, setTitleDraft] = useState(activeSlide?.title || '');
  const [bulletsDraft, setBulletsDraft] = useState((activeSlide?.bullets || []).join('\n'));
  const [noteDraft, setNoteDraft] = useState(activeSlide?.note || '');

  useEffect(() => {
    setTitleDraft(activeSlide?.title || '');
    setBulletsDraft((activeSlide?.bullets || []).join('\n'));
    setNoteDraft(activeSlide?.note || '');
  }, [activeDeck?.id, safeSlideIdx, activeSlide?.title, activeSlide?.note]);

  if (!snapshot) return null;

  const activeSpace = snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) || snapshot.spaces[0];
  const activeTabCount = snapshot.tabs.filter(
    (t) => t.spaceId === snapshot.activeSpaceId && t.url && !t.url.startsWith('search://'),
  ).length;

  const handleCopyMd = () => {
    if (!activeDeck) return;
    const md = activeDeck.slides
      .map(
        (sl, idx) =>
          `## ${String(idx + 1).padStart(2, '0')} · ${sl.title}\n` +
          sl.bullets.map((b) => `- ${b}`).join('\n') +
          (sl.note ? `\n\n> ${sl.note}` : ''),
      )
      .join('\n\n---\n\n');
    navigator.clipboard?.writeText(`# ${activeDeck.title}\n\n${md}`).catch(() => {});
    setCopiedMd(true);
    setTimeout(() => setCopiedMd(false), 1800);
  };

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div
        className={`modal-card deck-modal-card ${presenting ? 'is-presenting' : ''}`}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: 12 }}>
          <div>
            <div style={{ fontSize: 16, fontWeight: 700 }}>Decks Studio</div>
            <div style={{ fontSize: 11.5, color: 'var(--text-muted)', marginTop: 2 }}>
              Turn {activeTabCount} active tabs in this Space into editable slides
            </div>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {presenting && (
              <button className="btn btn-sm" onClick={() => setPresenting(false)}>
                Exit Present
              </button>
            )}
            <button className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>

        {/* Create Deck Form & Deck Pills (hidden when presenting) */}
        {!presenting && (
          <>
            <form
              style={{ display: 'flex', gap: 8 }}
              onSubmit={(e) => {
                e.preventDefault();
                postToHost({ type: 'generate_deck', topic: topic.trim() });
                setTopic('');
                setSlideIdx(0);
              }}
            >
              <input
                className="field-input"
                placeholder="Topic (e.g. Q2 Product Launch Plan)..."
                value={topic}
                onChange={(e) => setTopic(e.target.value)}
              />
              <button type="submit" className="btn btn-primary" style={{ whiteSpace: 'nowrap' }}>
                Create Deck
              </button>
            </form>

            {decks.length > 0 && (
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                {decks.map((d) => (
                  <button
                    key={d.id}
                    className={`sp-tab-chip ${activeDeck?.id === d.id ? 'active' : ''}`}
                    onClick={() => {
                      setActiveDeckId(d.id);
                      setSlideIdx(0);
                      setEditing(false);
                    }}
                  >
                    {d.title}
                  </button>
                ))}
              </div>
            )}
          </>
        )}

        {!activeDeck ? (
          <div style={{ textAlign: 'center', padding: '54px 20px', color: 'var(--text-muted)' }}>
            Enter a topic above or click <strong>Create Deck</strong> to synthesize slides from your active Space.
          </div>
        ) : (
          <div
            className="deck-studio-grid"
            style={{ '--deck-accent': activeDeck.accentHex } as React.CSSProperties}
          >
            {/* Left Vertical Slide Rail */}
            {!presenting && (
              <div className="deck-slide-rail">
                {activeDeck.slides.map((sl, i) => (
                  <button
                    key={i}
                    className={`deck-thumb-btn ${i === safeSlideIdx ? 'active' : ''}`}
                    onClick={() => setSlideIdx(i)}
                  >
                    <span className="deck-thumb-num">{String(i + 1).padStart(2, '0')}</span>
                    <span className="deck-thumb-title">{sl.title || `Slide ${i + 1}`}</span>
                  </button>
                ))}
                <button
                  className="deck-thumb-btn"
                  style={{ alignItems: 'center', flexDirection: 'row', gap: 5, justifyContent: 'center' }}
                  onClick={() => {
                    postToHost({ type: 'update_deck', deckId: activeDeck.id, addSlide: true });
                    setSlideIdx(activeDeck.slides.length);
                  }}
                >
                  <Plus size={12} /> Add Slide
                </button>
              </div>
            )}

            {/* Right Deep-Navy Slide Canvas & Bottom Controls */}
            <div className="deck-stage-wrap">
              <div className="deck-slide-canvas">
                <div>
                  <div className="deck-slide-kicker">
                    {(activeSpace?.name || 'PERSONAL').toUpperCase()} · BREXZEN DECK · SLIDE{' '}
                    {String(safeSlideIdx + 1).padStart(2, '0')} /{' '}
                    {String(activeDeck.slides.length).padStart(2, '0')}
                  </div>
                  <h3>{titleDraft || 'Untitled Slide'}</h3>
                  <ul>
                    {bulletsDraft
                      .split('\n')
                      .map((b) => b.trim())
                      .filter(Boolean)
                      .map((b, i) => (
                        <li key={i}>{b}</li>
                      ))}
                  </ul>
                </div>

                {noteDraft && <div className="deck-note-bar">{noteDraft}</div>}
              </div>

              {editing && !presenting && (
                <div className="card-section" style={{ padding: 12, gap: 8 }}>
                  <input
                    className="field-input"
                    value={titleDraft}
                    placeholder="Slide heading…"
                    onChange={(e) => setTitleDraft(e.target.value)}
                  />
                  <textarea
                    className="field-textarea"
                    rows={3}
                    value={bulletsDraft}
                    placeholder="One bullet per line…"
                    onChange={(e) => setBulletsDraft(e.target.value)}
                  />
                  <div style={{ display: 'flex', gap: 8 }}>
                    <input
                      className="field-input"
                      value={noteDraft}
                      placeholder="Speaker notes…"
                      onChange={(e) => setNoteDraft(e.target.value)}
                    />
                    <button
                      className="btn btn-sm btn-primary"
                      onClick={() => {
                        postToHost({
                          type: 'update_deck',
                          deckId: activeDeck.id,
                          slideIndex: safeSlideIdx,
                          title: titleDraft,
                          bullets: bulletsDraft
                            .split('\n')
                            .map((x) => x.trim())
                            .filter(Boolean),
                          note: noteDraft,
                        });
                        setEditing(false);
                      }}
                    >
                      Save
                    </button>
                  </div>
                </div>
              )}

              {/* Bottom Bar */}
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: 8,
                  flexWrap: 'wrap',
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                  <button
                    className="btn btn-sm"
                    disabled={safeSlideIdx <= 0}
                    onClick={() => setSlideIdx(Math.max(0, safeSlideIdx - 1))}
                  >
                    <ArrowLeft size={12} /> Prev
                  </button>
                  <button
                    className="btn btn-sm"
                    disabled={safeSlideIdx >= activeDeck.slides.length - 1}
                    onClick={() =>
                      setSlideIdx(Math.min(activeDeck.slides.length - 1, safeSlideIdx + 1))
                    }
                  >
                    Next <ArrowRight size={12} />
                  </button>
                  <button
                    className="btn btn-sm"
                    onClick={() => setPresenting((p) => !p)}
                  >
                    <Maximize2 size={11} /> {presenting ? 'Exit' : 'Present'}
                  </button>
                </div>

                {!presenting && (
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <div className="deck-accent-dots">
                      {DECK_ACCENTS.map((hex) => (
                        <button
                          key={hex}
                          className={`deck-accent-dot ${activeDeck.accentHex === hex ? 'active' : ''}`}
                          style={{ background: hex }}
                          onClick={() =>
                            postToHost({ type: 'update_deck', deckId: activeDeck.id, accentHex: hex })
                          }
                        />
                      ))}
                    </div>
                    <button
                      className={`btn btn-sm ${editing ? 'btn-primary' : ''}`}
                      onClick={() => setEditing((v) => !v)}
                    >
                      <Pencil size={11} /> Edit Slide
                    </button>
                    <button className="btn btn-sm" onClick={handleCopyMd}>
                      <Copy size={11} /> {copiedMd ? 'Copied!' : 'Copy MD'}
                    </button>
                    <button
                      className="btn btn-sm btn-danger"
                      onClick={() => postToHost({ type: 'delete_deck', deckId: activeDeck.id })}
                    >
                      <Trash2 size={11} /> Delete
                    </button>
                  </div>
                )}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
