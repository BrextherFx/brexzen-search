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
    const APP_NAME_FULL: &'static str = "Brexzen Search";
    #[cfg(windows)]
    const APP_NAME_LITE: &'static str = "Brexzen Search Lite";
    #[cfg(windows)]
    const PROG_ID_FULL: &'static str = "BrexzenSearchHTML";
    #[cfg(windows)]
    const PROG_ID_LITE: &'static str = "BrexzenSearchLiteHTML";
    #[cfg(not(windows))]
    const DESKTOP_ID: &'static str = "brexzen-search.desktop";

    #[cfg(windows)]
    fn edition_identity(exe_path: &str) -> (&'static str, &'static str, &'static str, &'static str) {
        let exe_name = std::path::Path::new(exe_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if exe_name.contains("lite") {
            (
                Self::APP_NAME_LITE,
                Self::PROG_ID_LITE,
                r"Software\Clients\StartMenuInternet\BrexzenSearchLite\Capabilities",
                "Brexzen Search Lite Web Document",
            )
        } else {
            (
                Self::APP_NAME_FULL,
                Self::PROG_ID_FULL,
                r"Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities",
                "Brexzen Search Web Document",
            )
        }
    }

    pub fn is_default_http_browser() -> bool {
        #[cfg(windows)]
        {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice") else {
                return false;
            };
            let prog_id: Result<String, _> = key.get_value("ProgId");
            let current_prog = std::env::current_exe()
                .ok()
                .map(|p| Self::edition_identity(&p.to_string_lossy()).1);
            matches!(prog_id, Ok(ref p) if match current_prog {
                Some(expected) => p.eq_ignore_ascii_case(expected),
                None => p.eq_ignore_ascii_case(Self::PROG_ID_FULL) || p.eq_ignore_ascii_case(Self::PROG_ID_LITE),
            })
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
            let (app_name, prog_id, cap_path, doc_label) = Self::edition_identity(exe_path);
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);

            let (prog_key, _) = hkcu.create_subkey(format!(r"Software\Classes\{prog_id}"))?;
            prog_key.set_value("", &doc_label)?;
            let (icon_key, _) = prog_key.create_subkey("DefaultIcon")?;
            icon_key.set_value("", &format!("\"{exe_path}\",0"))?;
            let (cmd_key, _) = prog_key.create_subkey(r"shell\open\command")?;
            cmd_key.set_value("", &format!("\"{exe_path}\" \"%1\""))?;

            let (caps, _) = hkcu.create_subkey(cap_path)?;
            caps.set_value("ApplicationDescription", &"Spatial, private browser powered by Rust, Chromium & React")?;
            caps.set_value("ApplicationIcon", &format!("\"{exe_path}\",0"))?;
            caps.set_value("ApplicationName", &app_name)?;

            let (urls, _) = caps.create_subkey("URLAssociations")?;
            urls.set_value("http", &prog_id)?;
            urls.set_value("https", &prog_id)?;

            let (files, _) = caps.create_subkey("FileAssociations")?;
            files.set_value(".htm", &prog_id)?;
            files.set_value(".html", &prog_id)?;
            files.set_value(".pdf", &prog_id)?;
            files.set_value(".svg", &prog_id)?;
            files.set_value(".webp", &prog_id)?;

            let (reg_apps, _) = hkcu.create_subkey(r"Software\RegisteredApplications")?;
            reg_apps.set_value(app_name, &cap_path)?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            if std::env::var_os("APPIMAGE").is_some()
                || exe_path.starts_with("/tmp/.mount_")
                || Path::new("/usr/share/applications/brexzen-search.desktop").exists()
            {
                return Ok(());
            }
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
StartupWMClass=BrexzenSearchLinux\n\
Actions=new-window;new-private-window;\n\n\
[Desktop Action new-window]\n\
Name=New Window\n\
Exec=\"{exe_path}\" --new-window\n\n\
[Desktop Action new-private-window]\n\
Name=New Private Window\n\
Exec=\"{exe_path}\" --private\n"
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

/// Resolves whether the OS theme prefers dark mode (Windows AppsUseLightTheme / Linux GTK/XDG).
pub fn resolve_system_dark_mode() -> bool {
    #[cfg(windows)]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") {
            if let Ok(light) = key.get_value::<u32, _>("AppsUseLightTheme") {
                return light == 0;
            }
        }
        true
    }
    #[cfg(not(windows))]
    {
        if let Ok(gtk) = std::env::var("GTK_THEME") {
            let low = gtk.to_ascii_lowercase();
            if low.contains(":light") || low.ends_with("-light") {
                return false;
            }
            if low.contains(":dark") || low.ends_with("-dark") {
                return true;
            }
        }
        true
    }
}

/// Resolves whether a configured appearance look should render dark chrome.
pub fn is_look_dark(look: brex_core::models::AppearanceLook) -> bool {
    match look {
        brex_core::models::AppearanceLook::Light => false,
        brex_core::models::AppearanceLook::Dark => true,
        brex_core::models::AppearanceLook::System => resolve_system_dark_mode(),
    }
}

/// Copies UTF-8 text to the native OS clipboard (Win32 CF_UNICODETEXT on Windows, wl-copy/xclip on Linux).
pub fn copy_text_to_clipboard(text: &str) -> bool {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows::Win32::Foundation::{GlobalFree, HANDLE};
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows::Win32::System::Memory::{
            GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
        };

        const CF_UNICODETEXT_FMT: u32 = 13;
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes_len = wide.len() * std::mem::size_of::<u16>();

        unsafe {
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes_len) else {
                return false;
            };
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(hmem));
                return false;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hmem);

            if OpenClipboard(None).is_err() {
                let _ = GlobalFree(Some(hmem));
                return false;
            }
            let ok = EmptyClipboard().is_ok()
                && SetClipboardData(CF_UNICODETEXT_FMT, Some(HANDLE(hmem.0 as *mut c_void as _))).is_ok();
            let _ = CloseClipboard();
            if !ok {
                let _ = GlobalFree(Some(hmem));
            }
            ok
        }
    }
    #[cfg(not(windows))]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        for (cmd, args) in [
            ("wl-copy", &[][..]),
            ("xclip", &["-selection", "clipboard"][..]),
            ("xsel", &["--clipboard", "--input"][..]),
        ] {
            if let Ok(mut child) = Command::new(cmd)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return true;
                }
            }
        }
        false
    }
}

/// Reads UTF-8 plain text from the native OS clipboard (used by Paste & Go and shell menus).
pub fn read_text_from_clipboard() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HGLOBAL;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

        const CF_UNICODETEXT_FMT: u32 = 13;
        unsafe {
            if OpenClipboard(None).is_err() {
                return None;
            }
            let mut result = None;
            if let Ok(handle) = GetClipboardData(CF_UNICODETEXT_FMT) {
                let hglob = HGLOBAL(handle.0);
                let ptr = GlobalLock(hglob) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 && len < 65536 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    if let Ok(s) = String::from_utf16(slice) {
                        result = Some(s);
                    }
                    let _ = GlobalUnlock(hglob);
                }
            }
            let _ = CloseClipboard();
            result
        }
    }
    #[cfg(not(windows))]
    {
        use std::process::Command;
        for (cmd, args) in [
            ("wl-paste", &["--no-newline"][..]),
            ("xclip", &["-selection", "clipboard", "-o"][..]),
            ("xsel", &["--clipboard", "--output"][..]),
        ] {
            if let Ok(out) = Command::new(cmd).args(args).output() {
                if out.status.success() {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
}

/// Decodes PNG bytes to RGBA8 pixels (expanding Palette/Grayscale cleanly).
pub fn decode_png_rgba(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let w = info.width;
    let h = info.height;
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };
    Some((w, h, rgba))
}

/// Crops a PNG byte buffer to the given pixel bounds (`x, y, width, height`), clamping to image dimensions.
pub fn crop_png_bytes(
    png_bytes: &[u8],
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> anyhow::Result<Vec<u8>> {
    let (img_w, img_h, rgba) = decode_png_rgba(png_bytes)
        .ok_or_else(|| anyhow::anyhow!("Invalid PNG image buffer"))?;
    if img_w == 0 || img_h == 0 {
        anyhow::bail!("Empty PNG dimensions");
    }
    let sx = x.min(img_w.saturating_sub(1));
    let sy = y.min(img_h.saturating_sub(1));
    let cw = width.max(1).min(img_w - sx);
    let ch = height.max(1).min(img_h - sy);
    let mut cropped = Vec::with_capacity((cw * ch * 4) as usize);
    let stride = (img_w * 4) as usize;
    for row in sy..(sy + ch) {
        let start = (row as usize) * stride + (sx as usize) * 4;
        let end = start + (cw as usize) * 4;
        cropped.extend_from_slice(&rgba[start..end]);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, cw, ch);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&cropped)?;
    }
    Ok(out)
}

/// Copies a PNG screenshot to the OS clipboard (Windows sets both `CF_DIB` and `"PNG"`).
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> bool {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows::Win32::Foundation::{GlobalFree, HANDLE};
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
        };
        use windows::Win32::System::Memory::{
            GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
        };

        const CF_DIB_FMT: u32 = 8;
        let Some((w, h, rgba)) = decode_png_rgba(png_bytes) else {
            return false;
        };
        if w == 0 || h == 0 {
            return false;
        }
        // Build 40-byte BITMAPINFOHEADER + bottom-up BGRA pixels
        let dib_len = 40 + (w as usize) * (h as usize) * 4;
        let mut dib = vec![0u8; dib_len];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes()); // biSize
        dib[4..8].copy_from_slice(&(w as i32).to_le_bytes()); // biWidth
        dib[8..12].copy_from_slice(&(h as i32).to_le_bytes()); // biHeight (positive = bottom-up)
        dib[12..14].copy_from_slice(&1u16.to_le_bytes()); // biPlanes
        dib[14..16].copy_from_slice(&32u16.to_le_bytes()); // biBitCount
        // biCompression = BI_RGB (0)
        dib[20..24].copy_from_slice(&(((w as usize) * (h as usize) * 4) as u32).to_le_bytes());
        let row_bytes = (w as usize) * 4;
        for row in 0..(h as usize) {
            let src_row = (h as usize) - 1 - row;
            let s_off = src_row * row_bytes;
            let d_off = 40 + row * row_bytes;
            for col in 0..(w as usize) {
                let p = s_off + col * 4;
                let q = d_off + col * 4;
                dib[q] = rgba[p + 2];     // B
                dib[q + 1] = rgba[p + 1]; // G
                dib[q + 2] = rgba[p];     // R
                dib[q + 3] = rgba[p + 3]; // A
            }
        }

        unsafe {
            let Ok(hdib) = GlobalAlloc(GMEM_MOVEABLE, dib.len()) else {
                return false;
            };
            let pdib = GlobalLock(hdib) as *mut u8;
            if pdib.is_null() {
                let _ = GlobalFree(Some(hdib));
                return false;
            }
            std::ptr::copy_nonoverlapping(dib.as_ptr(), pdib, dib.len());
            let _ = GlobalUnlock(hdib);

            let png_fmt = RegisterClipboardFormatW(w!("PNG"));
            let hpng = GlobalAlloc(GMEM_MOVEABLE, png_bytes.len()).ok().and_then(|h| {
                let p = GlobalLock(h) as *mut u8;
                if p.is_null() {
                    let _ = GlobalFree(Some(h));
                    None
                } else {
                    std::ptr::copy_nonoverlapping(png_bytes.as_ptr(), p, png_bytes.len());
                    let _ = GlobalUnlock(h);
                    Some(h)
                }
            });

            if OpenClipboard(None).is_err() {
                let _ = GlobalFree(Some(hdib));
                if let Some(h) = hpng {
                    let _ = GlobalFree(Some(h));
                }
                return false;
            }
            let ok_dib = EmptyClipboard().is_ok()
                && SetClipboardData(CF_DIB_FMT, Some(HANDLE(hdib.0 as *mut c_void as _))).is_ok();
            let mut ok_png = true;
            if ok_dib && png_fmt != 0 {
                if let Some(h) = hpng {
                    ok_png = SetClipboardData(png_fmt, Some(HANDLE(h.0 as *mut c_void as _))).is_ok();
                    if !ok_png {
                        let _ = GlobalFree(Some(h));
                    }
                }
            } else if let Some(h) = hpng {
                let _ = GlobalFree(Some(h));
            }
            let _ = CloseClipboard();
            if !ok_dib {
                let _ = GlobalFree(Some(hdib));
            }
            ok_dib && ok_png
        }
    }
    #[cfg(not(windows))]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        for (cmd, args) in [
            ("wl-copy", &["--type", "image/png"][..]),
            ("xclip", &["-selection", "clipboard", "-t", "image/png"][..]),
        ] {
            if let Ok(mut child) = Command::new(cmd)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(png_bytes);
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return true;
                }
            }
        }
        false
    }
}

/// Clears the native OS clipboard ONLY if its current UTF-8 text matches `expected`.
/// Prevents overwriting unrelated content the user copied after copying a password.
pub fn clear_clipboard_if_matches(expected: &str) -> bool {
    if expected.is_empty() {
        return false;
    }
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HGLOBAL;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
        };
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

        const CF_UNICODETEXT_FMT: u32 = 13;
        unsafe {
            if OpenClipboard(None).is_err() {
                return false;
            }
            let mut cleared = false;
            if let Ok(handle) = GetClipboardData(CF_UNICODETEXT_FMT) {
                let hglob = HGLOBAL(handle.0);
                let ptr = GlobalLock(hglob) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 && len < 65536 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    if let Ok(cur) = String::from_utf16(slice) {
                        if cur == expected {
                            cleared = EmptyClipboard().is_ok();
                        }
                    }
                    let _ = GlobalUnlock(hglob);
                }
            }
            let _ = CloseClipboard();
            cleared
        }
    }
    #[cfg(not(windows))]
    {
        use std::process::{Command, Stdio};
        for (read_cmd, read_args) in [
            ("wl-paste", &["--no-newline"][..]),
            ("xclip", &["-selection", "clipboard", "-o"][..]),
            ("xsel", &["--clipboard", "--output"][..]),
        ] {
            if let Ok(out) = Command::new(read_cmd).args(read_args).output() {
                if out.status.success() && String::from_utf8_lossy(&out.stdout) == expected {
                    return copy_text_to_clipboard("");
                }
            }
        }
        false
    }
}
