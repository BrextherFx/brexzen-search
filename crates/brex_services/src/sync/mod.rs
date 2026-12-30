use std::fs;
use std::path::Path;
use brex_core::models::{
    AppSettings, BookmarkNode, FolderSyncBundle, ProfileDataSnapshot, SharedSyncSettings,
};
use brex_data::stores::AtomicJsonStore;
use chrono::{DateTime, Utc};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

pub mod cloud;
pub use cloud::*;

pub struct FolderSyncService {
    device_id: String,
    device_name: String,
    watcher: Option<RecommendedWatcher>,
    pub last_synced_utc: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub other_devices: Vec<String>,
}

impl FolderSyncService {
    pub fn new(custom_device_id: Option<&str>) -> Self {
        let comp = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "windows".to_string());
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".to_string());
        let id = custom_device_id
            .map(str::to_string)
            .unwrap_or_else(|| format!("{comp}_{user}").to_ascii_lowercase());
        Self {
            device_id: id,
            device_name: comp,
            watcher: None,
            last_synced_utc: None,
            last_error: None,
            other_devices: Vec::new(),
        }
    }

    pub fn configure_watcher<F>(&mut self, sync_folder: Option<&str>, enabled: bool, on_change: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.watcher = None;
        if !enabled {
            return;
        }
        let Some(folder) = sync_folder.filter(|s| !s.trim().is_empty()) else {
            return;
        };
        let path = Path::new(folder);
        if !path.is_dir() {
            return;
        }
        let own_file = format!("search-sync-{}.json", self.device_id);
        let res = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(ev) = event {
                let remote = ev.paths.iter().any(|p| {
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.starts_with("search-sync-")
                        && name.ends_with(".json")
                        && !name.eq_ignore_ascii_case(&own_file)
                });
                if remote {
                    on_change();
                }
            }
        });
        match res {
            Ok(mut w) => {
                if let Err(err) = w.watch(path, RecursiveMode::NonRecursive) {
                    self.last_error = Some(err.to_string());
                } else {
                    self.watcher = Some(w);
                }
            }
            Err(err) => {
                self.last_error = Some(err.to_string());
            }
        }
    }

    pub fn publish_local_snapshot(
        &mut self,
        sync_folder: &Path,
        snapshot: &ProfileDataSnapshot,
        settings: &AppSettings,
    ) -> bool {
        if let Err(e) = fs::create_dir_all(sync_folder) {
            self.last_error = Some(format!("Brexzen Search can't write in that folder: {e}"));
            return false;
        }
        let target = sync_folder.join(format!("search-sync-{}.json", self.device_id));
        let now = Utc::now();
        let bundle = FolderSyncBundle {
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            written_utc: now,
            spaces: snapshot.spaces.clone(),
            pin_folders: snapshot.pin_folders.clone(),
            pins: snapshot
                .tabs
                .iter()
                .filter(|t| t.is_pinned && !t.is_private)
                .cloned()
                .collect(),
            bookmarks: Some(snapshot.bookmarks.clone()),
            settings: Some(SharedSyncSettings {
                engine: settings.search_engine,
                custom_engine: settings.custom_search_template.clone(),
                engine_suggests: settings.engine_suggests,
                look: settings.look,
            }),
        };
        match AtomicJsonStore::save(&target, &bundle) {
            Ok(()) => {
                self.last_synced_utc = Some(now);
                self.last_error = None;
                true
            }
            Err(e) => {
                self.last_error = Some(format!("Brexzen Search can't write in that folder: {e}"));
                false
            }
        }
    }

    pub fn merge_remote_snapshots(
        &mut self,
        sync_folder: &Path,
        local_snapshot: &mut ProfileDataSnapshot,
        settings: &mut AppSettings,
    ) -> bool {
        if !sync_folder.is_dir() {
            self.last_error = Some("The folder isn't there.".to_string());
            return false;
        }
        let own_file = format!("search-sync-{}.json", self.device_id);
        let mut changed = false;
        self.other_devices.clear();

        let Ok(entries) = fs::read_dir(sync_folder) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = entry.file_name().to_string_lossy().into_owned();
            if !fname.starts_with("search-sync-")
                || !fname.ends_with(".json")
                || fname.eq_ignore_ascii_case(&own_file)
            {
                continue;
            }
            let remote: Option<FolderSyncBundle> =
                AtomicJsonStore::load_or_default(&path, || None);
            let Some(remote) = remote else {
                continue;
            };
            if !remote.device_name.trim().is_empty()
                && !self.other_devices.contains(&remote.device_name)
            {
                self.other_devices.push(remote.device_name.clone());
            }

            for sp in remote.spaces {
                if local_snapshot.spaces.iter().all(|s| s.id != sp.id) {
                    local_snapshot.spaces.push(sp);
                    changed = true;
                }
            }
            for pf in remote.pin_folders {
                if local_snapshot.pin_folders.iter().all(|f| f.id != pf.id) {
                    local_snapshot.pin_folders.push(pf);
                    changed = true;
                }
            }
            for pin in remote.pins {
                let exists = local_snapshot.tabs.iter().any(|t| {
                    t.id == pin.id
                        || (pin
                            .pin_home_url
                            .as_deref()
                            .filter(|u| !u.is_empty())
                            .is_some()
                            && t.pin_home_url
                                .as_deref()
                                .unwrap_or("")
                                .eq_ignore_ascii_case(pin.pin_home_url.as_deref().unwrap_or("")))
                });
                if !exists {
                    local_snapshot.tabs.push(pin);
                    changed = true;
                }
            }
            if let Some(ref rem_bm) = remote.bookmarks {
                if Self::merge_bookmark_children(&mut local_snapshot.bookmarks, rem_bm) {
                    changed = true;
                }
            }
            if let Some(ref rem_set) = remote.settings {
                if settings.search_engine != rem_set.engine {
                    settings.search_engine = rem_set.engine;
                    changed = true;
                }
                if settings.custom_search_template != rem_set.custom_engine {
                    settings.custom_search_template = rem_set.custom_engine.clone();
                    changed = true;
                }
                if settings.engine_suggests != rem_set.engine_suggests {
                    settings.engine_suggests = rem_set.engine_suggests;
                    changed = true;
                }
                if settings.look != rem_set.look {
                    settings.look = rem_set.look;
                    changed = true;
                }
            }
        }

        self.last_synced_utc = Some(Utc::now());
        self.last_error = None;
        changed
    }

    pub(crate) fn merge_bookmark_children(target: &mut BookmarkNode, incoming: &BookmarkNode) -> bool {
        let mut changed = false;
        for child in &incoming.children {
            if child.is_folder() {
                if let Some(existing) = target
                    .children
                    .iter_mut()
                    .find(|c| c.is_folder() && c.title == child.title)
                {
                    if Self::merge_bookmark_children(existing, child) {
                        changed = true;
                    }
                } else {
                    target.children.push(child.clone());
                    changed = true;
                }
            } else if let Some(ref url) = child.url {
                if !url.is_empty()
                    && target
                        .children
                        .iter()
                        .all(|c| !c.url.as_deref().unwrap_or("").eq_ignore_ascii_case(url))
                {
                    target.children.push(child.clone());
                    changed = true;
                }
            }
        }
        changed
    }
}
