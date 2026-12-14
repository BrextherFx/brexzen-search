use std::fs;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::*;
use winreg::RegKey;

pub struct ProtocolRegistrationService;

impl ProtocolRegistrationService {
    const APP_NAME: &'static str = "Brexzen Search";
    const PROG_ID_HTTP: &'static str = "BrexzenSearchHTML";

    pub fn is_default_http_browser() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice") else {
            return false;
        };
        let prog_id: Result<String, _> = key.get_value("ProgId");
        matches!(prog_id, Ok(ref p) if p.eq_ignore_ascii_case(Self::PROG_ID_HTTP))
    }

    pub fn ensure_user_capabilities_registered(exe_path: &str) -> std::io::Result<()> {
        if exe_path.trim().is_empty() {
            return Ok(());
        }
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

    pub fn open_default_apps_settings(current_exe_path: Option<&str>) {
        if let Some(p) = current_exe_path {
            let _ = Self::ensure_user_capabilities_registered(p);
        }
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
                            if let Ok(raw) = fs::read_to_string(&manifest_path) {
                                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                                    if let Some(host_exe) = v.get("path").and_then(|x| x.as_str()) {
                                        let resolved = if PathBuf::from(host_exe).is_absolute() {
                                            host_exe.to_string()
                                        } else {
                                            PathBuf::from(&manifest_path)
                                                .parent()
                                                .map(|p| p.join(host_exe))
                                                .unwrap_or_else(|| PathBuf::from(host_exe))
                                                .to_string_lossy()
                                                .into_owned()
                                        };
                                        results.push(NativeMessagingHostManifest {
                                            name: sub_name,
                                            path: resolved,
                                            manifest_file: manifest_path,
                                            browser_source: browser.to_string(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        results
    }
}
