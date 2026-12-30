use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use brex_core::models::{
    AppSettings, BookmarkNode, ExtensionInfo, KeywordShortcut, Profile, ProfileDataSnapshot,
    SearchSite, UserContactCard,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

pub const CURRENT_SCHEMA_VERSION: i32 = 1;

/// Relational SQLite persistence backend for BrexSearch browser state (`brexsearch.db`).
/// Uses a pooled WAL connection, foreign keys, versioned migrations (`PRAGMA user_version` + `schema_migrations`),
/// and normalized indexed tables for core entities alongside full snapshot atomicity.
pub struct BrowserDatabase {
    db_path: PathBuf,
    conn_pool: Mutex<Option<Connection>>,
}

impl BrowserDatabase {
    pub fn open_or_migrate(db_path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let p = db_path.as_ref().to_path_buf();
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        let db = Self {
            db_path: p,
            conn_pool: Mutex::new(None),
        };
        db.run_migrations()?;
        Ok(db)
    }

    pub fn path(&self) -> &Path {
        &self.db_path
    }

    fn open_configured_connection(&self) -> anyhow::Result<Connection> {
        let conn = Connection::open(&self.db_path)?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA temp_store = MEMORY;",
        )?;
        Ok(conn)
    }

    fn lock_conn(&self) -> anyhow::Result<MutexGuard<'_, Option<Connection>>> {
        let mut guard = self.conn_pool.lock().unwrap();
        if guard.is_none() {
            *guard = Some(self.open_configured_connection()?);
        }
        Ok(guard)
    }

    fn with_conn<R>(&self, f: impl FnOnce(&mut Connection) -> anyhow::Result<R>) -> anyhow::Result<R> {
        let mut guard = self.lock_conn()?;
        let conn = guard
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("Database connection unavailable"))?;
        f(conn)
    }

    pub fn schema_version(&self) -> anyhow::Result<i32> {
        self.with_conn(|conn| {
            let v: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;
            Ok(v)
        })
    }

    fn run_migrations(&self) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            let current: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;
            if current < 1 {
                let tx = conn.transaction()?;
                tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version INTEGER PRIMARY KEY,
                    applied_utc TEXT NOT NULL,
                    description TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS profiles (
                    id TEXT PRIMARY KEY,
                    sort_order INTEGER NOT NULL,
                    name TEXT NOT NULL,
                    home_bookmark_folder TEXT
                );

                CREATE TABLE IF NOT EXISTS spaces (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    sort_order INTEGER NOT NULL,
                    name TEXT NOT NULL,
                    colour_hex TEXT NOT NULL,
                    icon TEXT NOT NULL,
                    shares_sign_ins INTEGER NOT NULL,
                    contrast_level INTEGER NOT NULL,
                    home_theme TEXT,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS tab_groups (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    space_id TEXT,
                    parent_id TEXT,
                    name TEXT NOT NULL,
                    collapsed INTEGER NOT NULL,
                    colour_hex TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS tab_splits (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    axis TEXT NOT NULL,
                    focused_tab_id TEXT,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS pin_folders (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    space_id TEXT NOT NULL,
                    parent_id TEXT,
                    name TEXT NOT NULL,
                    collapsed INTEGER NOT NULL,
                    feed_url TEXT,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS tabs (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    space_id TEXT NOT NULL,
                    sort_order INTEGER NOT NULL,
                    url TEXT NOT NULL,
                    title TEXT NOT NULL,
                    custom_name TEXT,
                    is_pinned INTEGER NOT NULL,
                    is_pin_row INTEGER NOT NULL,
                    group_id TEXT,
                    split_id TEXT,
                    is_sleeping INTEGER NOT NULL,
                    read_progress REAL NOT NULL,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS bookmarks (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    parent_id TEXT,
                    sort_order INTEGER NOT NULL,
                    title TEXT NOT NULL,
                    url TEXT
                );

                CREATE TABLE IF NOT EXISTS history (
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    url TEXT NOT NULL,
                    key_text TEXT NOT NULL,
                    title TEXT NOT NULL,
                    visit_count INTEGER NOT NULL,
                    last_visited_utc TEXT NOT NULL,
                    page_text TEXT,
                    PRIMARY KEY (profile_id, url)
                );
                CREATE INDEX IF NOT EXISTS idx_history_visited ON history(profile_id, last_visited_utc DESC);

                CREATE TABLE IF NOT EXISTS downloads (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    file_name TEXT NOT NULL,
                    source_url TEXT NOT NULL,
                    destination_path TEXT NOT NULL,
                    completed_bytes INTEGER NOT NULL,
                    total_bytes INTEGER NOT NULL,
                    state TEXT NOT NULL,
                    started_utc TEXT NOT NULL,
                    is_screenshot INTEGER NOT NULL,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS archived_tabs (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    space_id TEXT NOT NULL,
                    url TEXT NOT NULL,
                    title TEXT NOT NULL,
                    closed_utc TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS veil_rules (
                    id TEXT PRIMARY KEY,
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    host TEXT NOT NULL,
                    selector TEXT NOT NULL,
                    label TEXT NOT NULL,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS site_styles (
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    host TEXT NOT NULL,
                    css TEXT NOT NULL,
                    enabled INTEGER NOT NULL,
                    PRIMARY KEY (profile_id, host)
                );

                CREATE TABLE IF NOT EXISTS site_permissions (
                    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                    origin TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    PRIMARY KEY (profile_id, origin)
                );

                CREATE TABLE IF NOT EXISTS search_sites (
                    host TEXT PRIMARY KEY,
                    sort_order INTEGER NOT NULL,
                    name TEXT NOT NULL,
                    template TEXT NOT NULL,
                    aliases_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS keywords (
                    id TEXT PRIMARY KEY,
                    keyword TEXT NOT NULL,
                    template TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS settings_kv (
                    key TEXT PRIMARY KEY,
                    value_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS extensions_meta (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    version TEXT NOT NULL,
                    enabled INTEGER NOT NULL,
                    payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS profile_extras (
                    profile_id TEXT PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
                    windows_json TEXT NOT NULL,
                    meetings_json TEXT NOT NULL,
                    split_presets_json TEXT NOT NULL,
                    decks_json TEXT NOT NULL,
                    bookmarks_tree_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS sync_metadata (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );",
            )?;
                tx.execute(
                    "INSERT OR REPLACE INTO schema_migrations(version, applied_utc, description) VALUES (?1, ?2, ?3)",
                    params![1, Utc::now().to_rfc3339(), "Initial normalized browser SQLite schema"],
                )?;
                tx.execute_batch("PRAGMA user_version = 1;")?;
                tx.commit()?;
            }
            Ok(())
        })
    }

    pub fn set_kv_json<T: serde::Serialize>(&self, key: &str, val: &T) -> anyhow::Result<()> {
        let json = serde_json::to_string(val)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO settings_kv(key, value_json) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![key, json],
            )?;
            Ok(())
        })
    }

    pub fn get_kv_json<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        let raw: Option<String> = self
            .with_conn(|conn| {
                Ok(conn
                    .query_row(
                        "SELECT value_json FROM settings_kv WHERE key = ?1",
                        params![key],
                        |r| r.get(0),
                    )
                    .optional()?)
            })
            .ok()?;
        raw.and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn save_profiles(&self, profiles: &[Profile]) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let keep_ids: Vec<String> = profiles.iter().map(|p| p.id.hyphenated().to_string()).collect();
            for (idx, p) in profiles.iter().enumerate() {
                let id_str = p.id.hyphenated().to_string();
                tx.execute(
                    "INSERT INTO profiles(id, sort_order, name, home_bookmark_folder) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(id) DO UPDATE SET sort_order = excluded.sort_order, name = excluded.name, home_bookmark_folder = excluded.home_bookmark_folder",
                    params![id_str, idx as i64, p.name, p.home_bookmark_folder],
                )?;
            }
            if !keep_ids.is_empty() {
                let mut existing = Vec::new();
                {
                    let mut stmt = tx.prepare("SELECT id FROM profiles")?;
                    let mut rows = stmt.query([])?;
                    while let Some(r) = rows.next()? {
                        existing.push(r.get::<_, String>(0)?);
                    }
                }
                for old_id in existing {
                    if !keep_ids.contains(&old_id) {
                        tx.execute("DELETE FROM profiles WHERE id = ?1", params![old_id])?;
                    }
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn load_profiles(&self) -> anyhow::Result<Vec<Profile>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, home_bookmark_folder FROM profiles ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                let id_s: String = row.get(0)?;
                let name: String = row.get(1)?;
                let home_bookmark_folder: Option<String> = row.get(2)?;
                Ok((id_s, name, home_bookmark_folder))
            })?;
            let mut out = Vec::new();
            for item in rows {
                if let Ok((id_s, name, hbf)) = item {
                    if let Ok(id) = Uuid::parse_str(&id_s) {
                        out.push(Profile {
                            id,
                            name,
                            home_bookmark_folder: hbf,
                        });
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn save_search_sites(&self, sites: &[SearchSite]) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM search_sites", [])?;
            for (i, s) in sites.iter().enumerate() {
                tx.execute(
                    "INSERT INTO search_sites(host, sort_order, name, template, aliases_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        s.host,
                        i as i64,
                        s.name,
                        s.template,
                        serde_json::to_string(&s.aliases)?
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn load_search_sites(&self) -> Option<Vec<SearchSite>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT host, name, template, aliases_json FROM search_sites ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                let host: String = r.get(0)?;
                let name: String = r.get(1)?;
                let template: String = r.get(2)?;
                let aliases_json: String = r.get(3)?;
                let aliases = serde_json::from_str(&aliases_json).unwrap_or_default();
                Ok(SearchSite {
                    name,
                    host,
                    template,
                    aliases,
                })
            })?;
            let collected: Vec<SearchSite> = rows.flatten().collect();
            Ok(if collected.is_empty() {
                None
            } else {
                Some(collected)
            })
        })
        .ok()
        .flatten()
    }

    pub fn save_keywords(&self, keywords: &[KeywordShortcut]) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM keywords", [])?;
            for k in keywords {
                tx.execute(
                    "INSERT INTO keywords(id, keyword, template) VALUES (?1, ?2, ?3)",
                    params![k.id.hyphenated().to_string(), k.keyword, k.template],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn load_keywords(&self) -> Option<Vec<KeywordShortcut>> {
        self.with_conn(|conn| {
            let has: i64 = conn.query_row("SELECT COUNT(*) FROM keywords", [], |r| r.get(0))?;
            if has == 0 {
                return Ok(None);
            }
            let mut stmt = conn.prepare("SELECT id, keyword, template FROM keywords")?;
            let rows = stmt.query_map([], |r| {
                let id_s: String = r.get(0)?;
                let keyword: String = r.get(1)?;
                let template: String = r.get(2)?;
                Ok(Uuid::parse_str(&id_s).ok().map(|id| KeywordShortcut {
                    id,
                    keyword,
                    template,
                }))
            })?;
            Ok(Some(rows.flatten().flatten().collect()))
        })
        .ok()
        .flatten()
    }

    pub fn save_extensions(&self, exts: &[ExtensionInfo]) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM extensions_meta", [])?;
            for e in exts {
                tx.execute(
                    "INSERT INTO extensions_meta(id, name, version, enabled, payload_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        e.id,
                        e.name,
                        e.version,
                        if e.enabled { 1 } else { 0 },
                        serde_json::to_string(e)?
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn load_extensions(&self) -> Option<Vec<ExtensionInfo>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT payload_json FROM extensions_meta")?;
            let rows = stmt.query_map([], |r| {
                let raw: String = r.get(0)?;
                Ok(serde_json::from_str::<ExtensionInfo>(&raw).ok())
            })?;
            let list: Vec<ExtensionInfo> = rows.flatten().flatten().collect();
            Ok(if list.is_empty() { None } else { Some(list) })
        })
        .ok()
        .flatten()
    }

    pub fn save_profile_snapshot(&self, profile_id: Uuid, snap: &ProfileDataSnapshot) -> anyhow::Result<()> {
        let pid = profile_id.hyphenated().to_string();
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO profiles(id, sort_order, name, home_bookmark_folder) VALUES (?1, 999, 'Profile', NULL)",
            params![pid],
        )?;

        for tbl in [
            "spaces",
            "tab_groups",
            "tab_splits",
            "pin_folders",
            "tabs",
            "bookmarks",
            "history",
            "downloads",
            "archived_tabs",
            "veil_rules",
            "site_styles",
            "site_permissions",
        ] {
            tx.execute(
                &format!("DELETE FROM {tbl} WHERE profile_id = ?1"),
                params![pid],
            )?;
        }

        for (i, sp) in snap.spaces.iter().enumerate() {
            tx.execute(
                "INSERT INTO spaces(id, profile_id, sort_order, name, colour_hex, icon, shares_sign_ins, contrast_level, home_theme, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    sp.id.hyphenated().to_string(),
                    pid,
                    i as i64,
                    sp.name,
                    sp.colour_hex,
                    sp.icon,
                    if sp.shares_sign_ins { 1 } else { 0 },
                    sp.contrast_level as i64,
                    sp.home_theme.as_ref().and_then(|t| serde_json::to_string(t).ok()),
                    serde_json::to_string(sp)?
                ],
            )?;
        }

        for grp in &snap.tab_groups {
            tx.execute(
                "INSERT INTO tab_groups(id, profile_id, space_id, parent_id, name, collapsed, colour_hex)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    grp.id.hyphenated().to_string(),
                    pid,
                    grp.space_id.map(|u| u.hyphenated().to_string()),
                    grp.parent_id.map(|u| u.hyphenated().to_string()),
                    grp.name,
                    if grp.collapsed { 1 } else { 0 },
                    grp.colour_hex
                ],
            )?;
        }

        for sp in &snap.splits {
            tx.execute(
                "INSERT INTO tab_splits(id, profile_id, axis, focused_tab_id, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    sp.id.hyphenated().to_string(),
                    pid,
                    format!("{:?}", sp.axis),
                    sp.focused_tab_id.map(|u| u.hyphenated().to_string()),
                    serde_json::to_string(sp)?
                ],
            )?;
        }

        for pf in &snap.pin_folders {
            tx.execute(
                "INSERT INTO pin_folders(id, profile_id, space_id, parent_id, name, collapsed, feed_url, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    pf.id.hyphenated().to_string(),
                    pid,
                    pf.space_id.hyphenated().to_string(),
                    pf.parent_id.map(|u| u.hyphenated().to_string()),
                    pf.name,
                    if pf.collapsed { 1 } else { 0 },
                    pf.feed_url,
                    serde_json::to_string(pf)?
                ],
            )?;
        }

        for (idx, t) in snap.tabs.iter().filter(|t| !t.is_private).enumerate() {
            tx.execute(
                "INSERT INTO tabs(id, profile_id, space_id, sort_order, url, title, custom_name, is_pinned, is_pin_row, group_id, split_id, is_sleeping, read_progress, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    t.id.hyphenated().to_string(),
                    pid,
                    t.space_id.hyphenated().to_string(),
                    idx as i64,
                    t.url,
                    t.title,
                    t.custom_name,
                    if t.is_pinned { 1 } else { 0 },
                    if t.is_pin_row { 1 } else { 0 },
                    t.group_id.map(|u| u.hyphenated().to_string()),
                    t.split_id.map(|u| u.hyphenated().to_string()),
                    if t.is_sleeping { 1 } else { 0 },
                    t.read_progress,
                    serde_json::to_string(t)?
                ],
            )?;
        }

        fn insert_bm(
            tx: &rusqlite::Transaction<'_>,
            pid: &str,
            parent: Option<&str>,
            sort_idx: &mut i64,
            node: &BookmarkNode,
        ) -> anyhow::Result<()> {
            *sort_idx += 1;
            let id = node.id.hyphenated().to_string();
            tx.execute(
                "INSERT OR IGNORE INTO bookmarks(id, profile_id, parent_id, sort_order, title, url)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, pid, parent, *sort_idx, node.title, node.url],
            )?;
            for ch in &node.children {
                insert_bm(tx, pid, Some(&id), sort_idx, ch)?;
            }
            Ok(())
        }
        let mut bm_ord = 0i64;
        insert_bm(&tx, &pid, None, &mut bm_ord, &snap.bookmarks)?;

        for h in &snap.history {
            tx.execute(
                "INSERT OR REPLACE INTO history(profile_id, url, key_text, title, visit_count, last_visited_utc, page_text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    pid,
                    h.url,
                    h.key,
                    h.title,
                    h.count as i64,
                    h.last_visited_utc.to_rfc3339(),
                    h.page_text
                ],
            )?;
        }

        for d in &snap.downloads {
            tx.execute(
                "INSERT INTO downloads(id, profile_id, file_name, source_url, destination_path, completed_bytes, total_bytes, state, started_utc, is_screenshot, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    d.id.hyphenated().to_string(),
                    pid,
                    d.file_name,
                    d.source_url,
                    d.destination_path,
                    d.completed_bytes as i64,
                    d.total_bytes as i64,
                    format!("{:?}", d.state),
                    d.started_utc.to_rfc3339(),
                    if d.is_screenshot { 1 } else { 0 },
                    serde_json::to_string(d)?
                ],
            )?;
        }

        for a in &snap.archive {
            tx.execute(
                "INSERT INTO archived_tabs(id, profile_id, space_id, url, title, closed_utc)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    a.id.hyphenated().to_string(),
                    pid,
                    a.space_id.hyphenated().to_string(),
                    a.url,
                    a.title,
                    a.closed_utc.to_rfc3339()
                ],
            )?;
        }

        for vr in &snap.veil_rules {
            tx.execute(
                "INSERT INTO veil_rules(id, profile_id, host, selector, label, payload_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    vr.id.hyphenated().to_string(),
                    pid,
                    vr.host,
                    vr.selector,
                    vr.label,
                    serde_json::to_string(vr)?
                ],
            )?;
        }

        for st in &snap.site_styles {
            tx.execute(
                "INSERT OR REPLACE INTO site_styles(profile_id, host, css, enabled)
                 VALUES (?1, ?2, ?3, ?4)",
                params![pid, st.host, st.css, if st.enabled { 1 } else { 0 }],
            )?;
        }

        for sp in &snap.site_permissions {
            tx.execute(
                "INSERT OR REPLACE INTO site_permissions(profile_id, origin, payload_json)
                 VALUES (?1, ?2, ?3)",
                params![pid, sp.origin, serde_json::to_string(sp)?],
            )?;
        }

        tx.execute(
            "INSERT INTO profile_extras(profile_id, windows_json, meetings_json, split_presets_json, decks_json, bookmarks_tree_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(profile_id) DO UPDATE SET
               windows_json = excluded.windows_json,
               meetings_json = excluded.meetings_json,
               split_presets_json = excluded.split_presets_json,
               decks_json = excluded.decks_json,
               bookmarks_tree_json = excluded.bookmarks_tree_json",
            params![
                pid,
                serde_json::to_string(&snap.windows)?,
                serde_json::to_string(&snap.meetings)?,
                serde_json::to_string(&snap.split_presets)?,
                serde_json::to_string(&snap.decks)?,
                serde_json::to_string(&snap.bookmarks)?
            ],
        )?;

        tx.execute(
            "INSERT INTO sync_metadata(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![format!("profile_{pid}_updated"), Utc::now().to_rfc3339()],
        )?;

        tx.commit()?;
        Ok(())
        })
    }

    pub fn load_profile_snapshot(&self, profile_id: Uuid) -> anyhow::Result<Option<ProfileDataSnapshot>> {
        let pid = profile_id.hyphenated().to_string();
        self.with_conn(|conn| {
        let extras: Option<(String, String, String, String, String)> = conn
            .query_row(
                "SELECT windows_json, meetings_json, split_presets_json, decks_json, bookmarks_tree_json
                 FROM profile_extras WHERE profile_id = ?1",
                params![pid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((w_j, m_j, sp_j, d_j, bm_j)) = extras else {
            return Ok(None);
        };

        let mut snap = ProfileDataSnapshot::default();
        snap.windows = serde_json::from_str(&w_j).unwrap_or_default();
        snap.meetings = serde_json::from_str(&m_j).unwrap_or_default();
        snap.split_presets = serde_json::from_str(&sp_j).unwrap_or_default();
        snap.decks = serde_json::from_str(&d_j).unwrap_or_default();
        snap.bookmarks = serde_json::from_str(&bm_j)
            .unwrap_or_else(|_| BookmarkNode::folder("Bookmarks"));

        {
            let mut stmt = conn.prepare(
                "SELECT payload_json FROM spaces WHERE profile_id = ?1 ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.spaces = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }
        {
            let mut stmt = conn.prepare(
                "SELECT payload_json FROM tabs WHERE profile_id = ?1 ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.tabs = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }
        {
            let mut stmt = conn.prepare(
                "SELECT id, space_id, parent_id, name, collapsed, colour_hex FROM tab_groups WHERE profile_id = ?1",
            )?;
            let rows = stmt.query_map(params![pid], |r| {
                let id_s: String = r.get(0)?;
                let sp_s: Option<String> = r.get(1)?;
                let pr_s: Option<String> = r.get(2)?;
                let name: String = r.get(3)?;
                let col: i64 = r.get(4)?;
                let hex: String = r.get(5)?;
                Ok(Uuid::parse_str(&id_s).ok().map(|id| brex_core::models::TabGroup {
                    id,
                    name,
                    collapsed: col != 0,
                    colour_hex: hex,
                    parent_id: pr_s.and_then(|s| Uuid::parse_str(&s).ok()),
                    space_id: sp_s.and_then(|s| Uuid::parse_str(&s).ok()),
                }))
            })?;
            snap.tab_groups = rows.flatten().flatten().collect();
        }
        {
            let mut stmt =
                conn.prepare("SELECT payload_json FROM tab_splits WHERE profile_id = ?1")?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.splits = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }
        {
            let mut stmt =
                conn.prepare("SELECT payload_json FROM pin_folders WHERE profile_id = ?1")?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.pin_folders = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }
        {
            let mut stmt = conn.prepare(
                "SELECT url, key_text, title, visit_count, last_visited_utc, page_text
                 FROM history WHERE profile_id = ?1 ORDER BY last_visited_utc DESC",
            )?;
            let rows = stmt.query_map(params![pid], |r| {
                let url: String = r.get(0)?;
                let key: String = r.get(1)?;
                let title: String = r.get(2)?;
                let count: i64 = r.get(3)?;
                let ts: String = r.get(4)?;
                let page_text: Option<String> = r.get(5)?;
                let dt = chrono::DateTime::parse_from_rfc3339(&ts)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                Ok(brex_core::models::HistoryVisit {
                    url,
                    key,
                    title,
                    count: count.max(0) as u32,
                    last_visited_utc: dt,
                    page_text,
                })
            })?;
            snap.history = rows.flatten().collect();
        }
        {
            let mut stmt =
                conn.prepare("SELECT payload_json FROM downloads WHERE profile_id = ?1")?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.downloads = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }
        {
            let mut stmt = conn.prepare(
                "SELECT id, space_id, url, title, closed_utc FROM archived_tabs WHERE profile_id = ?1",
            )?;
            let rows = stmt.query_map(params![pid], |r| {
                let id_s: String = r.get(0)?;
                let sp_s: String = r.get(1)?;
                let url: String = r.get(2)?;
                let title: String = r.get(3)?;
                let ts: String = r.get(4)?;
                let dt = chrono::DateTime::parse_from_rfc3339(&ts)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                Ok(match (Uuid::parse_str(&id_s), Uuid::parse_str(&sp_s)) {
                    (Ok(id), Ok(space_id)) => Some(brex_core::models::ArchivedTab {
                        id,
                        url,
                        title,
                        closed_utc: dt,
                        space_id,
                    }),
                    _ => None,
                })
            })?;
            snap.archive = rows.flatten().flatten().collect();
        }
        {
            let mut stmt =
                conn.prepare("SELECT payload_json FROM veil_rules WHERE profile_id = ?1")?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.veil_rules = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }
        {
            let mut stmt =
                conn.prepare("SELECT host, css, enabled FROM site_styles WHERE profile_id = ?1")?;
            let rows = stmt.query_map(params![pid], |r| {
                Ok(brex_core::models::SiteStyle {
                    host: r.get(0)?,
                    css: r.get(1)?,
                    enabled: r.get::<_, i64>(2)? != 0,
                })
            })?;
            snap.site_styles = rows.flatten().collect();
        }
        {
            let mut stmt = conn
                .prepare("SELECT payload_json FROM site_permissions WHERE profile_id = ?1")?;
            let rows = stmt.query_map(params![pid], |r| r.get::<_, String>(0))?;
            snap.site_permissions = rows
                .flatten()
                .filter_map(|s| serde_json::from_str(&s).ok())
                .collect();
        }

        Ok(Some(snap))
        })
    }

    pub fn delete_profile(&self, profile_id: Uuid) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM profiles WHERE id = ?1",
                params![profile_id.hyphenated().to_string()],
            )?;
            Ok(())
        })
    }

    pub fn save_settings(&self, settings: &AppSettings) -> anyhow::Result<()> {
        self.set_kv_json("app_settings", settings)
    }

    pub fn load_settings(&self) -> Option<AppSettings> {
        self.get_kv_json("app_settings")
    }

    pub fn save_shortcut_overrides(&self, map: &HashMap<String, String>) -> anyhow::Result<()> {
        self.set_kv_json("shortcut_overrides", map)
    }

    pub fn load_shortcut_overrides(&self) -> Option<HashMap<String, String>> {
        self.get_kv_json("shortcut_overrides")
    }

    pub fn save_contact_card(&self, card: &UserContactCard) -> anyhow::Result<()> {
        self.set_kv_json("contact_card", card)
    }

    pub fn load_contact_card(&self) -> Option<UserContactCard> {
        self.get_kv_json("contact_card")
    }

    pub fn backup_to(&self, dest_path: impl AsRef<Path>) -> anyhow::Result<()> {
        self.with_conn(|conn| {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            Ok(())
        })?;
        if let Some(p) = dest_path.as_ref().parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(&self.db_path, dest_path)?;
        Ok(())
    }

    pub fn restore_from(&self, backup_path: impl AsRef<Path>) -> anyhow::Result<()> {
        if !backup_path.as_ref().is_file() {
            anyhow::bail!("Backup file does not exist");
        }
        *self.conn_pool.lock().unwrap() = None;
        let base_str = self.db_path.to_string_lossy();
        let _ = fs::remove_file(format!("{base_str}-wal"));
        let _ = fs::remove_file(format!("{base_str}-shm"));
        fs::copy(backup_path, &self.db_path)?;
        self.run_migrations()?;
        Ok(())
    }
}
