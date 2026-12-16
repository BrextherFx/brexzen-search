#[cfg(windows)]
mod win_impl {
    use std::collections::HashMap;
    use std::sync::{mpsc, Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use uuid::Uuid;
    use windows::core::{PCWSTR, w};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, MOD_WIN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostThreadMessageW,
        RegisterClassExW, TranslateMessage, UnregisterClassW, HWND_MESSAGE, MSG, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_APP, WM_HOTKEY, WM_QUIT, WNDCLASSEXW,
    };

    const WM_APP_EXEC: u32 = WM_APP + 1;

    type PendingCmd = Box<dyn FnOnce(HWND) + Send>;

    pub struct GlobalHotKeyService {
        thread_id: u32,
        pending_tx: mpsc::Sender<PendingCmd>,
        join_handle: Option<JoinHandle<()>>,
    }

    impl GlobalHotKeyService {
        pub fn new<F>(on_hotkey: F) -> Self
        where
            F: Fn(i32) + Send + Sync + 'static,
        {
            let (cmd_tx, cmd_rx) = mpsc::channel::<PendingCmd>();
            let (ready_tx, ready_rx) = mpsc::channel::<u32>();
            let callback = Arc::new(on_hotkey);

            let handle = thread::Builder::new()
                .name("BrexSearch.GlobalHotKey".to_string())
                .spawn(move || {
                    Self::run_message_loop(cmd_rx, ready_tx, callback);
                })
                .ok();

            let thread_id = ready_rx
                .recv_timeout(std::time::Duration::from_secs(3))
                .unwrap_or(0);

            Self {
                thread_id,
                pending_tx: cmd_tx,
                join_handle: handle,
            }
        }

        pub fn try_parse_shortcut(shortcut: &str) -> Option<(u32, u32)> {
            super::parse_shortcut_tokens(
                shortcut,
                MOD_CONTROL.0,
                MOD_SHIFT.0,
                MOD_ALT.0,
                MOD_WIN.0,
            )
        }

        pub fn register(&self, id: i32, shortcut: &str) -> bool {
            if self.thread_id == 0 {
                return false;
            }
            let Some((mods, vk)) = Self::try_parse_shortcut(shortcut) else {
                return false;
            };
            let (tx, rx) = mpsc::channel();
            let _ = self.pending_tx.send(Box::new(move |hwnd| unsafe {
                let _ = UnregisterHotKey(Some(hwnd), id);
                let ok = RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(mods | MOD_NOREPEAT.0), vk).is_ok();
                let _ = tx.send(ok);
            }));
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_APP_EXEC, WPARAM(0), LPARAM(0));
            }
            rx.recv_timeout(std::time::Duration::from_secs(2))
                .unwrap_or(false)
        }

        pub fn unregister(&self, id: i32) {
            if self.thread_id == 0 {
                return;
            }
            let _ = self.pending_tx.send(Box::new(move |hwnd| unsafe {
                let _ = UnregisterHotKey(Some(hwnd), id);
            }));
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_APP_EXEC, WPARAM(0), LPARAM(0));
            }
        }

        fn run_message_loop(
            cmd_rx: mpsc::Receiver<PendingCmd>,
            ready_tx: mpsc::Sender<u32>,
            callback: Arc<dyn Fn(i32) + Send + Sync>,
        ) {
            static CALLBACK_MAP: Mutex<Option<HashMap<isize, Arc<dyn Fn(i32) + Send + Sync>>>> =
                Mutex::new(None);

            unsafe extern "system" fn wnd_proc(
                hwnd: HWND,
                msg: u32,
                wparam: WPARAM,
                lparam: LPARAM,
            ) -> LRESULT {
                if msg == WM_HOTKEY {
                    if let Ok(guard) = CALLBACK_MAP.lock() {
                        if let Some(ref map) = *guard {
                            if let Some(cb) = map.get(&(hwnd.0 as isize)) {
                                cb(wparam.0 as i32);
                            }
                        }
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }

            unsafe {
                let tid = GetCurrentThreadId();
                let class_name_str: Vec<u16> = format!("BrexHotKey_{}\0", Uuid::new_v4().simple())
                    .encode_utf16()
                    .collect();
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: hinst.into(),
                    lpszClassName: PCWSTR(class_name_str.as_ptr()),
                    ..Default::default()
                };
                RegisterClassExW(&wc);
                let hwnd = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    PCWSTR(class_name_str.as_ptr()),
                    w!("BrexHotKeySink"),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(hinst.into()),
                    None,
                )
                .unwrap_or_default();

                if !hwnd.0.is_null() {
                    if let Ok(mut guard) = CALLBACK_MAP.lock() {
                        let map = guard.get_or_insert_with(HashMap::new);
                        map.insert(hwnd.0 as isize, callback);
                    }
                }
                let _ = ready_tx.send(tid);
                if hwnd.0.is_null() {
                    return;
                }

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_APP_EXEC {
                        while let Ok(cmd) = cmd_rx.try_recv() {
                            cmd(hwnd);
                        }
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                if let Ok(mut guard) = CALLBACK_MAP.lock() {
                    if let Some(ref mut map) = *guard {
                        map.remove(&(hwnd.0 as isize));
                    }
                }
                let _ = DestroyWindow(hwnd);
                let _ = UnregisterClassW(PCWSTR(class_name_str.as_ptr()), Some(hinst.into()));
            }
        }
    }

    impl Drop for GlobalHotKeyService {
        fn drop(&mut self) {
            if self.thread_id != 0 {
                unsafe {
                    let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
                }
            }
            if let Some(h) = self.join_handle.take() {
                let _ = h.join();
            }
        }
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Linux global hotkey manager.
    /// In-window GTK accelerators handle shortcuts when active; background Wayland/X11 grabs are optional.
    pub struct GlobalHotKeyService {
        registered: Mutex<HashMap<i32, (u32, u32)>>,
    }

    impl GlobalHotKeyService {
        pub fn new<F>(_on_hotkey: F) -> Self
        where
            F: Fn(i32) + Send + Sync + 'static,
        {
            Self {
                registered: Mutex::new(HashMap::new()),
            }
        }

        pub fn try_parse_shortcut(shortcut: &str) -> Option<(u32, u32)> {
            super::parse_shortcut_tokens(shortcut, 0x02, 0x04, 0x01, 0x08)
        }

        pub fn register(&self, id: i32, shortcut: &str) -> bool {
            let Some(parsed) = Self::try_parse_shortcut(shortcut) else {
                return false;
            };
            if let Ok(mut guard) = self.registered.lock() {
                guard.insert(id, parsed);
                return true;
            }
            false
        }

        pub fn unregister(&self, id: i32) {
            if let Ok(mut guard) = self.registered.lock() {
                guard.remove(&id);
            }
        }
    }
}

#[cfg(windows)]
pub use win_impl::GlobalHotKeyService;
#[cfg(not(windows))]
pub use unix_impl::GlobalHotKeyService;

pub(crate) fn parse_shortcut_tokens(
    shortcut: &str,
    ctrl_flag: u32,
    shift_flag: u32,
    alt_flag: u32,
    meta_flag: u32,
) -> Option<(u32, u32)> {
    if shortcut.trim().is_empty() {
        return None;
    }
    let parts: Vec<&str> = shortcut
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() < 2 {
        return None;
    }

    let mut mods = 0u32;
    for part in &parts[..parts.len() - 1] {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= ctrl_flag,
            "shift" => mods |= shift_flag,
            "alt" | "option" => mods |= alt_flag,
            "win" | "windows" | "meta" | "super" => mods |= meta_flag,
            _ => return None,
        }
    }

    let token = parts.last().unwrap().to_ascii_lowercase();
    let vk: u32 = match token.as_str() {
        "space" => 0x20,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "home" => 0x24,
        "end" => 0x23,
        "plus" | "+" | "=" => 0xBB,
        "minus" | "-" => 0xBD,
        "." => 0xBE,
        "," => 0xBC,
        "/" => 0xBF,
        _ if token.starts_with('f') => {
            if let Ok(n) = token[1..].parse::<u32>() {
                if (1..=24).contains(&n) {
                    0x70 + n - 1
                } else {
                    0
                }
            } else {
                0
            }
        }
        _ if token.chars().count() == 1 => {
            let c = token.chars().next().unwrap().to_ascii_uppercase();
            if c.is_ascii_alphanumeric() { c as u32 } else { 0 }
        }
        _ => 0,
    };

    if vk != 0 && mods != 0 {
        Some((mods, vk))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::parse_shortcut_tokens;

    #[test]
    fn parses_cross_platform_shortcuts() {
        assert_eq!(
            parse_shortcut_tokens("Ctrl+Shift+Space", 1, 2, 4, 8),
            Some((3, 0x20))
        );
        assert_eq!(
            parse_shortcut_tokens("Super+Alt+K", 1, 2, 4, 8),
            Some((12, 'K' as u32))
        );
        assert_eq!(parse_shortcut_tokens("K", 1, 2, 4, 8), None);
    }
}
