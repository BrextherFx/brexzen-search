import { useState } from 'react';
import { Bookmark, Download, FolderPlus, Trash2 } from 'lucide-react';
import { Favicon } from '../../components/Favicon';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import type { BookmarkNode } from '../../types/browser';

function BookmarkTree({
  nodes,
  filter,
  depth = 0,
}: {
  nodes: BookmarkNode[];
  filter: string;
  depth?: number;
}) {
  const low = filter.trim().toLowerCase();
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4, paddingLeft: depth * 16 }}>
      {nodes.map((node) => {
        const isFolder = !node.url;
        const matches =
          !low ||
          node.title.toLowerCase().includes(low) ||
          (node.url || '').toLowerCase().includes(low);
        if (!matches && (!node.children || node.children.length === 0)) return null;

        return (
          <div key={node.id}>
            <div className="setting-row" style={{ padding: '7px 10px' }}>
              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 8,
                  minWidth: 0,
                  flex: 1,
                  cursor: node.url ? 'pointer' : 'default',
                }}
                onClick={() => {
                  if (node.url) postToHost({ type: 'navigate', input: node.url });
                }}
              >
                {isFolder ? (
                  <Bookmark size={14} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                ) : (
                  <Favicon url={node.url} fallbackTitle={node.title} size={15} />
                )}
                <span style={{ fontWeight: isFolder ? 600 : 500 }}>{node.title}</span>
                {node.url && (
                  <span
                    style={{
                      fontSize: 11.5,
                      color: 'var(--text-muted)',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                      whiteSpace: 'nowrap',
                    }}
                  >
                    {node.url}
                  </span>
                )}
              </div>
              <button
                className="icon-btn"
                title="Delete Bookmark"
                onClick={() => postToHost({ type: 'bookmark_delete', id: node.id })}
              >
                <Trash2 size={13} />
              </button>
            </div>
            {node.children?.length > 0 && (
              <BookmarkTree nodes={node.children} filter={filter} depth={depth + 1} />
            )}
          </div>
        );
      })}
    </div>
  );
}

export function BookmarksPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const [filter, setFilter] = useState('');
  const [folderName, setFolderName] = useState('');

  if (!snapshot) return null;

  return (
    <div className="internal-page">
      <div style={{ maxWidth: 880, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
          <h2 style={{ fontSize: 20, fontWeight: 600, letterSpacing: '-0.02em' }}>Bookmarks</h2>
          <div style={{ display: 'flex', gap: 8 }}>
            <input
              className="field-input"
              style={{ width: 220 }}
              placeholder="Search bookmarks…"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            />
            <button
              className="btn"
              onClick={() => postToHost({ type: 'export_bookmarks' })}
            >
              <Download size={13} /> Export HTML
            </button>
          </div>
        </div>

        <form
          className="card-section"
          style={{ flexDirection: 'row', alignItems: 'center' }}
          onSubmit={(e) => {
            e.preventDefault();
            if (folderName.trim()) {
              postToHost({ type: 'bookmark_add_folder', title: folderName.trim() });
              setFolderName('');
            }
          }}
        >
          <input
            className="field-input"
            placeholder="New bookmark folder name…"
            value={folderName}
            onChange={(e) => setFolderName(e.target.value)}
          />
          <button type="submit" className="btn btn-primary">
            <FolderPlus size={14} /> Add Folder
          </button>
        </form>

        <div className="card-section">
          {(snapshot.bookmarks?.children || []).length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No bookmarks saved yet.</p>
          ) : (
            <BookmarkTree nodes={snapshot.bookmarks.children} filter={filter} />
          )}
        </div>
      </div>
    </div>
  );
}
