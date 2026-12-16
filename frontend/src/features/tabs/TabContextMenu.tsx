import { useEffect, useState } from 'react';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { tabDisplayTitle } from '../../utils/browser';

export function TabContextMenu() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const contextMenu = useBrowserStore((s) => s.contextMenu);
  const setContextMenu = useBrowserStore((s) => s.setContextMenu);
  const [renaming, setRenaming] = useState(false);
  const [nameInput, setNameInput] = useState('');

  useEffect(() => {
    setRenaming(false);
    if (!contextMenu) return;
    const close = () => setContextMenu(null);
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, [contextMenu, setContextMenu]);

  if (!contextMenu || !snapshot) return null;
  const tab = snapshot.tabs.find((t) => t.id === contextMenu.tabId);
  if (!tab) return null;

  const left = Math.max(8, Math.min(window.innerWidth - 236, contextMenu.x));
  const top = Math.max(8, Math.min(window.innerHeight - 380, contextMenu.y));

  const act = (payload: Record<string, unknown>) => {
    postToHost(payload);
    setContextMenu(null);
  };

  return (
    <div
      className="context-menu"
      data-win-cutout="true"
      style={{ left, top }}
      onClick={(e) => e.stopPropagation()}
    >
      {renaming ? (
        <div style={{ padding: 6, display: 'flex', gap: 6 }}>
          <input
            className="field-input"
            autoFocus
            value={nameInput}
            onChange={(e) => setNameInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && nameInput.trim()) {
                act({ type: 'rename_tab', tabId: tab.id, name: nameInput.trim() });
              }
            }}
          />
          <button
            className="btn btn-sm btn-primary"
            onClick={() => {
              if (nameInput.trim()) {
                act({ type: 'rename_tab', tabId: tab.id, name: nameInput.trim() });
              }
            }}
          >
            Save
          </button>
        </div>
      ) : (
        <>
          {tab.isPinned && (
            <button
              className="context-menu-item"
              onClick={() => act({ type: 'unload_pinned_tab', tabId: tab.id })}
            >
              {tab.isPinRow ? 'Close Active Tab (Keep Pin)' : 'Close Tab (Keep Favorite)'}
            </button>
          )}
          <button className="context-menu-item" onClick={() => act({ type: 'pin_tab', tabId: tab.id })}>
            {tab.isPinned ? 'Unpin to Open Tabs' : 'Pin Tab'}
          </button>
          <button
            className="context-menu-item"
            onClick={() => act({ type: 'toggle_pin_row', tabId: tab.id })}
          >
            {tab.isPinRow ? 'Move to Pinned Grid' : 'Move to Pin Rows'}
          </button>
          <button
            className="context-menu-item"
            onClick={() =>
              act({
                type: 'save_to_read_later',
                url: tab.url,
                title: tabDisplayTitle(tab),
              })
            }
          >
            Save to Read Later
          </button>
          <button
            className="context-menu-item"
            onClick={() => {
              postToHost({ type: 'select_tab', tabId: tab.id });
              act({ type: 'create_split' });
            }}
          >
            Open in Split View
          </button>
          <button className="context-menu-item" onClick={() => act({ type: 'mute_tab', tabId: tab.id })}>
            {tab.isMuted ? 'Unmute Audio' : 'Mute Audio'}
          </button>
          <button
            className="context-menu-item"
            onClick={() => act({ type: tab.isSleeping ? 'wake_tab' : 'sleep_tab', tabId: tab.id })}
          >
            {tab.isSleeping ? 'Wake Tab' : 'Sleep Tab'}
          </button>
          <button
            className="context-menu-item"
            onClick={() => {
              setNameInput(tabDisplayTitle(tab));
              setRenaming(true);
            }}
          >
            Rename Tab
          </button>
          <button
            className="context-menu-item"
            onClick={() => act({ type: 'duplicate_tab', tabId: tab.id })}
          >
            Duplicate Tab
          </button>
          <button
            className="context-menu-item"
            onClick={() => {
              postToHost({ type: 'select_tab', tabId: tab.id });
              act({ type: 'trigger_command', commandId: 'tabs.copyAddress' });
            }}
          >
            Copy Clean URL
          </button>
          <button
            className="context-menu-item"
            onClick={() =>
              act({
                type: 'create_group',
                name: '',
                colourHex: '#6366F1',
                tabIds: [tab.id],
              })
            }
          >
            Add to New Group
          </button>
          {tab.groupId && (
            <button
              className="context-menu-item"
              onClick={() =>
                act({
                  type: 'move_tab_to_group',
                  tabId: tab.id,
                  groupId: null,
                })
              }
            >
              Remove from Group
            </button>
          )}

          {snapshot.spaces.length > 1 && (
            <div style={{ borderTop: '1px solid var(--grey-hairline)', marginTop: 4, paddingTop: 4 }}>
              <div style={{ fontSize: 10.5, color: 'var(--text-muted)', padding: '2px 8px' }}>
                Move to Space
              </div>
              {snapshot.spaces
                .filter((sp) => sp.id !== tab.spaceId)
                .map((sp) => (
                  <button
                    key={sp.id}
                    className="context-menu-item"
                    onClick={() => act({ type: 'move_tab_to_space', tabId: tab.id, spaceId: sp.id })}
                  >
                    <span>● {sp.name}</span>
                  </button>
                ))}
            </div>
          )}

          <div style={{ borderTop: '1px solid var(--grey-hairline)', marginTop: 4, paddingTop: 4 }}>
            <button
              className="context-menu-item danger"
              onClick={() => act({ type: 'close_tab', tabId: tab.id })}
            >
              {tab.isPinned ? (tab.isPinRow ? 'Remove Pinned Tab' : 'Remove Favorite') : 'Close Tab'}
            </button>
          </div>
        </>
      )}
    </div>
  );
}
