use std::path::PathBuf;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

#[cfg(windows)]
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

pub struct PowerSessionMonitor;

impl PowerSessionMonitor {
    pub fn is_on_battery() -> bool {
        #[cfg(windows)]
        {
            let mut status = SYSTEM_POWER_STATUS::default();
            if unsafe { GetSystemPowerStatus(&mut status) }.is_ok() {
                status.ACLineStatus == 0
            } else {
                false
            }
        }
        #[cfg(not(windows))]
        {
            let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
                return false;
            };
            let mut discharging = false;
            for entry in entries.flatten() {
                let path = entry.path();
                if let Ok(kind) = std::fs::read_to_string(path.join("type")) {
                    let kind = kind.trim();
                    if kind.eq_ignore_ascii_case("Mains") {
                        if let Ok(online) = std::fs::read_to_string(path.join("online")) {
                            if online.trim() == "1" {
                                return false;
                            }
                        }
                    } else if kind.eq_ignore_ascii_case("Battery") {
                        if let Ok(status) = std::fs::read_to_string(path.join("status")) {
                            if status.trim().eq_ignore_ascii_case("Discharging") {
                                discharging = true;
                            }
                        }
                    }
                }
            }
            discharging
        }
    }
}

pub struct ScreenshotFolderWatcher {
    watcher: Option<RecommendedWatcher>,
}

impl Default for ScreenshotFolderWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl ScreenshotFolderWatcher {
    pub fn new() -> Self {
        Self { watcher: None }
    }

    pub fn default_screenshots_folder() -> PathBuf {
        #[cfg(windows)]
        {
            let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(profile).join("Pictures").join("Screenshots")
        }
        #[cfg(not(windows))]
        {
            let pics = std::env::var("XDG_PICTURES_DIR")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                    PathBuf::from(home).join("Pictures")
                });
            let nested = pics.join("Screenshots");
            if nested.is_dir() {
                nested
            } else {
                pics
            }
        }
    }

    pub fn configure<F>(&mut self, enabled: bool, on_screenshot: F)
    where
        F: Fn(PathBuf) + Send + Sync + 'static,
    {
        self.watcher = None;
        if !enabled {
            return;
        }
        let folder = Self::default_screenshots_folder();
        if !folder.is_dir() {
            return;
        }
        let Ok(mut w) = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                if matches!(ev.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_)) {
                    for p in ev.paths {
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if ext == "png" || ext == "jpg" || ext == "jpeg" {
                            on_screenshot(p);
                        }
                    }
                }
            }
        }) else {
            return;
        };
        if w.watch(&folder, RecursiveMode::NonRecursive).is_ok() {
            self.watcher = Some(w);
        }
    }
}
