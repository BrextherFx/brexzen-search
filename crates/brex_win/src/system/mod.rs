use std::fs;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

#[cfg(windows)]
use windows::core::{w, HSTRING, PCWSTR};
#[cfg(windows)]
use windows::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
#[cfg(windows)]
use winreg::enums::*;
#[cfg(windows)]
use winreg::RegKey;

pub struct ProtocolRegistrationService;

impl ProtocolRegistrationService {
    #[cfg(windows)]
    const APP_NAME: &'static str = "Brexzen Search";
    #[cfg(windows)]
    const PROG_ID_HTTP: &'static str = "BrexzenSearchHTML";
    #[cfg(not(windows))]
    const DESKTOP_ID: &'static str = "brexzen-search.desktop";

    pub fn is_default_http_browser() -> bool {
        #[cfg(windows)]
        {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice") else {
                return false;
            };
            let prog_id: Result<String, _> = key.get_value("ProgId");
            matches!(prog_id, Ok(ref p) if p.eq_ignore_ascii_case(Self::PROG_ID_HTTP))
        }
        #[cfg(not(windows))]
        {
            std::process::Command::new("xdg-settings")
                .args(["get", "default-web-browser"])
                .output()
                .ok()
                .and_then(|o| {
                    if o.status.success() {
                        Some(String::from_utf8_lossy(&o.stdout).to_ascii_lowercase())
                    } else {
                        None
                    }
                })
                .map(|s| s.contains("brexzen-search"))
                .unwrap_or(false)
        }
    }

    pub fn ensure_user_capabilities_registered(exe_path: &str) -> std::io::Result<()> {
        if exe_path.trim().is_empty() {
            return Ok(());
        }
        #[cfg(windows)]
        {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);

            let (prog_key, _) = hkcu.create_subkey(format!(r"Software\Classes\{}", Self::PROG_ID_HTTP))?;
            prog_key.set_value("", &"Brexzen Search Web Document")?;
            let (icon_key, _) = prog_key.create_subkey("DefaultIcon")?;
            icon_key.set_value("", &format!("\"{exe_path}\",0"))?;
            let (cmd_key, _) = prog_key.create_subkey(r"shell\open\command")?;
            cmd_key.set_value("", &format!("\"{exe_path}\" \"%1\""))?;

            let cap_path = r"Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities";
            let (caps, _) = hkcu.create_subkey(cap_path)?;
            caps.set_value("ApplicationDescription", &"Spatial, private browser powered by Rust, Chromium & React")?;
            caps.set_value("ApplicationIcon", &format!("\"{exe_path}\",0"))?;
            caps.set_value("ApplicationName", &Self::APP_NAME)?;

            let (urls, _) = caps.create_subkey("URLAssociations")?;
            urls.set_value("http", &Self::PROG_ID_HTTP)?;
            urls.set_value("https", &Self::PROG_ID_HTTP)?;
            urls.set_value("mailto", &Self::PROG_ID_HTTP)?;

            let (files, _) = caps.create_subkey("FileAssociations")?;
            files.set_value(".htm", &Self::PROG_ID_HTTP)?;
            files.set_value(".html", &Self::PROG_ID_HTTP)?;
            files.set_value(".pdf", &Self::PROG_ID_HTTP)?;
            files.set_value(".svg", &Self::PROG_ID_HTTP)?;
            files.set_value(".webp", &Self::PROG_ID_HTTP)?;

            let (reg_apps, _) = hkcu.create_subkey(r"Software\RegisteredApplications")?;
            reg_apps.set_value(Self::APP_NAME, &cap_path)?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let data_home = std::env::var("XDG_DATA_HOME")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                    PathBuf::from(home).join(".local").join("share")
                });
            let apps_dir = data_home.join("applications");
            fs::create_dir_all(&apps_dir)?;
            let desktop_file = apps_dir.join(Self::DESKTOP_ID);
            let desktop_content = format!(
                "[Desktop Entry]\n\
Version=1.0\n\
Type=Application\n\
Name=Brexzen Search\n\
GenericName=Web Browser\n\
Comment=Spatial, private browser powered by Rust, WebKitGTK & React\n\
Exec=\"{exe_path}\" %U\n\
Icon=brexzen-search\n\
Terminal=false\n\
Categories=Network;WebBrowser;\n\
MimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;application/pdf;image/webp;\n\
StartupNotify=true\n\
StartupWMClass=BrexzenSearchLinux\n"
            );
            fs::write(&desktop_file, desktop_content)?;
            let _ = std::process::Command::new("update-desktop-database")
                .arg(&apps_dir)
                .spawn();
            Ok(())
        }
    }

    pub fn open_default_apps_settings(current_exe_path: Option<&str>) {
        if let Some(p) = current_exe_path {
            let _ = Self::ensure_user_capabilities_registered(p);
        }
        #[cfg(windows)]
        {
            let target = HSTRING::from("ms-settings:defaultapps");
            unsafe {
                let _ = ShellExecuteW(
                    None,
                    w!("open"),
                    PCWSTR(target.as_ptr()),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
            }
        }
        #[cfg(not(windows))]
        {
            let _ = std::process::Command::new("xdg-settings")
                .args(["set", "default-web-browser", Self::DESKTOP_ID])
                .status();
            let _ = std::process::Command::new("xdg-mime")
                .args([
                    "default",
                    Self::DESKTOP_ID,
                    "x-scheme-handler/http",
                    "x-scheme-handler/https",
                ])
                .status();
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMessagingHostManifest {
    pub name: String,
    pub path: String,
    pub manifest_file: String,
    pub browser_source: String,
}

pub struct NativeMessagingHostLocator;

impl NativeMessagingHostLocator {
    pub fn discover_hosts() -> Vec<NativeMessagingHostManifest> {
        let mut results = Vec::new();

        #[cfg(windows)]
        {
            let subkeys = [
                ("Google Chrome", r"Software\Google\Chrome\NativeMessagingHosts"),
                ("Microsoft Edge", r"Software\Microsoft\Edge\NativeMessagingHosts"),
                ("Brave Browser", r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts"),
            ];

            for root_hkey in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
                let root = RegKey::predef(root_hkey);
                for (browser, path) in subkeys {
                    let Ok(base) = root.open_subkey(path) else {
                        continue;
                    };
                    for sub_name in base.enum_keys().flatten() {
                        if let Ok(sub) = base.open_subkey(&sub_name) {
                            if let Ok(manifest_path) = sub.get_value::<String, _>("") {
                                if let Some(entry) = Self::parse_manifest_file(
                                    &manifest_path,
                                    &sub_name,
                                    browser,
                                ) {
                                    results.push(entry);
                                }
                            }
                        }
                    }
                }
            }
        }

        #[cfg(not(windows))]
        {
            let home = std::env::var("HOME").unwrap_or_default();
            let config = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| format!("{home}/.config"));
            let dirs = [
                ("Google Chrome", format!("{config}/google-chrome/NativeMessagingHosts")),
                ("Google Chrome (System)", "/etc/opt/chrome/native-messaging-hosts".to_string()),
                ("Chromium", format!("{config}/chromium/NativeMessagingHosts")),
                ("Chromium (System)", "/etc/chromium/native-messaging-hosts".to_string()),
                ("Brave Browser", format!("{config}/BraveSoftware/Brave-Browser/NativeMessagingHosts")),
                ("Microsoft Edge", format!("{config}/microsoft-edge/NativeMessagingHosts")),
                ("Firefox", format!("{home}/.mozilla/native-messaging-hosts")),
                ("Firefox (System)", "/usr/lib/mozilla/native-messaging-hosts".to_string()),
            ];
            for (browser, dir) in dirs {
                let Ok(entries) = fs::read_dir(&dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("json") {
                        let name = p
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                        if !name.is_empty() {
                            if let Some(parsed) = Self::parse_manifest_file(
                                &p.to_string_lossy(),
                                &name,
                                browser,
                            ) {
                                results.push(parsed);
                            }
                        }
                    }
                }
            }
        }

        results
    }

    fn parse_manifest_file(
        manifest_path: &str,
        sub_name: &str,
        browser: &str,
    ) -> Option<NativeMessagingHostManifest> {
        let raw = fs::read_to_string(manifest_path).ok()?;
        let v = serde_json::from_str::<serde_json::Value>(&raw).ok()?;
        let host_exe = v.get("path").and_then(|x| x.as_str())?;
        let resolved = if PathBuf::from(host_exe).is_absolute() {
            host_exe.to_string()
        } else {
            PathBuf::from(manifest_path)
                .parent()
                .map(|p| p.join(host_exe))
                .unwrap_or_else(|| PathBuf::from(host_exe))
                .to_string_lossy()
                .into_owned()
        };
        Some(NativeMessagingHostManifest {
            name: sub_name.to_string(),
            path: resolved,
            manifest_file: manifest_path.to_string(),
            browser_source: browser.to_string(),
        })
    }
}
