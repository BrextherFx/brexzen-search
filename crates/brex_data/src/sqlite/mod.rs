use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

pub mod browser_db;
pub use browser_db::{BrowserDatabase, CURRENT_SCHEMA_VERSION};

struct FaviconCacheState {
    conn: Option<Connection>,
    mem: HashMap<(String, bool), Vec<u8>>,
    lru: VecDeque<(String, bool)>,
}

pub struct FaviconDbStore {
    db_path: PathBuf,
    state: Mutex<FaviconCacheState>,
}

impl FaviconDbStore {
    const MAX_MEM_ICONS: usize = 256;

    pub fn new(db_path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let p = db_path.as_ref().to_path_buf();
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        let store = Self {
            db_path: p,
            state: Mutex::new(FaviconCacheState {
                conn: None,
                mem: HashMap::new(),
                lru: VecDeque::new(),
            }),
        };
        store.ensure_schema()?;
        Ok(store)
    }

    fn open_conn(&self) -> anyhow::Result<Connection> {
        let conn = Connection::open(&self.db_path)?;
        conn.execute_batch(
            "PRAGMA busy_timeout = 3000;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        Ok(conn)
    }

    fn ensure_schema(&self) -> anyhow::Result<()> {
        let mut st = self.state.lock().unwrap();
        let conn = self.open_conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS favicons (
                host TEXT NOT NULL,
                theme TEXT NOT NULL,
                image_data BLOB NOT NULL,
                updated_utc INTEGER NOT NULL,
                PRIMARY KEY (host, theme)
            );",
        )?;
        st.conn = Some(conn);
        Ok(())
    }

    fn remember_mem(st: &mut FaviconCacheState, key: (String, bool), bytes: Vec<u8>) {
        if st.mem.contains_key(&key) {
            st.lru.retain(|k| k != &key);
        } else if st.mem.len() >= Self::MAX_MEM_ICONS {
            if let Some(old) = st.lru.pop_front() {
                st.mem.remove(&old);
            }
        }
        st.lru.push_back(key.clone());
        st.mem.insert(key, bytes);
    }

    pub fn save_icon(&self, host: &str, dark_variant: bool, image_bytes: &[u8]) {
        if host.trim().is_empty() || image_bytes.is_empty() {
            return;
        }
        let h_low = host.to_ascii_lowercase();
        let theme = if dark_variant { "dark" } else { "light" };
        let mut st = self.state.lock().unwrap();
        if st.conn.is_none() {
            st.conn = self.open_conn().ok();
        }
        if let Some(ref conn) = st.conn {
            let _ = conn.execute(
                "INSERT INTO favicons (host, theme, image_data, updated_utc)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(host, theme) DO UPDATE SET
                     image_data = excluded.image_data,
                     updated_utc = excluded.updated_utc;",
                params![h_low, theme, image_bytes, Utc::now().timestamp()],
            );
        }
        Self::remember_mem(&mut st, (h_low, dark_variant), image_bytes.to_vec());
    }

    pub fn get_icon(&self, host: &str, dark_variant: bool) -> Option<Vec<u8>> {
        if host.trim().is_empty() {
            return None;
        }
        let h_low = host.to_ascii_lowercase();
        let key = (h_low.clone(), dark_variant);
        let mut st = self.state.lock().unwrap();
        if let Some(cached) = st.mem.get(&key) {
            return Some(cached.clone());
        }
        if st.conn.is_none() {
            st.conn = self.open_conn().ok();
        }
        let pref = if dark_variant { "dark" } else { "light" };
        let found: Option<Vec<u8>> = st.conn.as_ref().and_then(|conn| {
            conn.query_row(
                "SELECT image_data FROM favicons
                 WHERE host = ?1 AND theme IN (?2, 'light')
                 ORDER BY CASE WHEN theme = ?2 THEN 0 ELSE 1 END
                 LIMIT 1;",
                params![h_low, pref],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
        });
        if let Some(ref bytes) = found {
            Self::remember_mem(&mut st, key, bytes.clone());
        }
        found
    }

    pub fn clear(&self) {
        let mut st = self.state.lock().unwrap();
        st.mem.clear();
        st.lru.clear();
        if st.conn.is_none() {
            st.conn = self.open_conn().ok();
        }
        if let Some(ref conn) = st.conn {
            let _ = conn.execute("DELETE FROM favicons;", []);
        }
    }
}
