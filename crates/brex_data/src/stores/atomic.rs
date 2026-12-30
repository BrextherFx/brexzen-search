use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use serde::de::DeserializeOwned;
use serde::Serialize;
use uuid::Uuid;

static FILE_LOCK: Mutex<()> = Mutex::new(());

pub struct AtomicJsonStore;

impl AtomicJsonStore {
    fn try_load<T: DeserializeOwned>(path: &Path) -> Option<T> {
        let json = fs::read_to_string(path).ok()?;
        let clean = json.trim_start_matches('\u{FEFF}').trim();
        if clean.is_empty() {
            return None;
        }
        serde_json::from_str(clean).ok()
    }

    pub fn load_or_default<T, F>(path: &Path, fallback: F) -> T
    where
        T: DeserializeOwned,
        F: FnOnce() -> T,
    {
        if let Some(v) = Self::try_load::<T>(path) {
            return v;
        }
        let bak_path = path.with_extension("bak");
        Self::try_load::<T>(&bak_path).unwrap_or_else(fallback)
    }

    pub fn save<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec(value)?;
        let _guard = FILE_LOCK.lock().unwrap();
        // Fast skip when on-disk file already holds identical serialized bytes.
        if let Ok(existing) = fs::read(path) {
            if existing == json {
                return Ok(());
            }
        }
        let tmp_name = format!(
            "{}.tmp.{}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("data"),
            Uuid::new_v4().simple()
        );
        let tmp_path = path.with_file_name(tmp_name);
        let bak_path = path.with_extension("bak");

        if path.is_file() {
            let _ = fs::copy(path, &bak_path);
        }
        {
            let mut file = fs::File::create(&tmp_path)?;
            file.write_all(&json)?;
        }
        if fs::rename(&tmp_path, path).is_err() {
            // Fallback on Windows if destination exists cleanly
            let _ = fs::remove_file(path);
            fs::rename(&tmp_path, path)?;
        }
        Ok(())
    }
}
