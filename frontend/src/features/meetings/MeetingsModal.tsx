import { useState } from 'react';
import { Calendar, Columns2, Plus, Trash2, X } from 'lucide-react';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

export function MeetingsModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);

  const [title, setTitle] = useState('');
  const [callUrl, setCallUrl] = useState('');
  const [notesUrl, setNotesUrl] = useState('');
  const [presetName, setPresetName] = useState('');

  if (!snapshot) return null;

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontWeight: 600 }}>
            <Calendar size={16} strokeWidth={1.6} style={{ color: 'var(--accent)' }} /> Meetings &amp; Split Presets
          </span>
          <button className="icon-btn" onClick={closeAllModals}>
            <X size={15} />
          </button>
        </div>

        <div className="modal-body">
          <form
            className="card-section"
            onSubmit={(e) => {
              e.preventDefault();
              if (title.trim() && callUrl.trim()) {
                postToHost({
                  type: 'add_meeting',
                  title: title.trim(),
                  callUrl: callUrl.trim(),
                  notesUrl: notesUrl.trim(),
                  agenda: '',
                });
                setTitle('');
                setCallUrl('');
                setNotesUrl('');
              }
            }}
          >
            <div style={{ fontWeight: 600 }}>Pair a Call + Notes Split View</div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr auto', gap: 8 }}>
              <input
                className="field-input"
                placeholder="Meeting title (e.g. Design Sync)"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
              <input
                className="field-input"
                placeholder="Call URL (Meet / Zoom)"
                value={callUrl}
                onChange={(e) => setCallUrl(e.target.value)}
              />
              <input
                className="field-input"
                placeholder="Notes Doc URL"
                value={notesUrl}
                onChange={(e) => setNotesUrl(e.target.value)}
              />
              <button type="submit" className="btn btn-primary">
                <Plus size={14} /> Add
              </button>
            </div>
          </form>

          <div className="card-section">
            <div style={{ fontWeight: 600 }}>Scheduled Meetings</div>
            {snapshot.meetings.length === 0 ? (
              <p style={{ color: 'var(--text-muted)' }}>No meetings paired yet.</p>
            ) : (
              snapshot.meetings.map((m) => (
                <div key={m.id} className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600 }}>{m.title}</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      {m.callUrl} + {m.notesUrl || 'Blank Notes'}
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button
                      className="btn btn-sm btn-primary"
                      onClick={() => {
                        postToHost({ type: 'open_meeting_split', meetingId: m.id });
                        closeAllModals();
                      }}
                    >
                      <Columns2 size={12} /> Open Split
                    </button>
                    <button
                      className="btn btn-sm btn-danger"
                      onClick={() => postToHost({ type: 'remove_meeting', meetingId: m.id })}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          <div className="card-section">
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
              <span style={{ fontWeight: 600 }}>Saved Split View Presets</span>
              <div style={{ display: 'flex', gap: 6 }}>
                <input
                  className="field-input"
                  style={{ width: 190 }}
                  placeholder="Save current split as…"
                  value={presetName}
                  onChange={(e) => setPresetName(e.target.value)}
                />
                <button
                  className="btn btn-sm btn-primary"
                  onClick={() => {
                    postToHost({
                      type: 'save_split_preset',
                      name: presetName.trim() || 'Focus Split',
                    });
                    setPresetName('');
                  }}
                >
                  Save Preset
                </button>
              </div>
            </div>
            {snapshot.splitPresets.map((pr) => (
              <div key={pr.id} className="setting-row">
                <span>
                  <b>{pr.name}</b> ({pr.urls.length} panes)
                </span>
                <div style={{ display: 'flex', gap: 6 }}>
                  <button
                    className="btn btn-sm btn-primary"
                    onClick={() => {
                      postToHost({ type: 'open_split_preset', presetId: pr.id });
                      closeAllModals();
                    }}
                  >
                    Launch
                  </button>
                  <button
                    className="btn btn-sm btn-danger"
                    onClick={() => postToHost({ type: 'remove_split_preset', presetId: pr.id })}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
