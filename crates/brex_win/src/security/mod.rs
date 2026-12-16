use std::path::Path;
use serde::{Deserialize, Serialize};

#[cfg(windows)]
use windows::core::{GUID, PCWSTR, PWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
#[cfg(windows)]
use windows::Win32::Security::WinTrust::{
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_DATA_PROVIDER_FLAGS, WINTRUST_DATA_UICHOICE, WINTRUST_DATA_UICONTEXT,
    WINTRUST_DATA_UNION_CHOICE, WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_NONE,
    WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
#[cfg(windows)]
use windows::Win32::System::Pipes::GetNamedPipeClientProcessId;
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentClientIdentity {
    pub process_id: u32,
    pub executable_path: String,
    pub client_name: String,
    pub is_signed: bool,
    pub signer_name: Option<String>,
    pub thumbprint: Option<String>,
    pub verification_status: String,
}

pub struct AuthenticodeVerifier;

impl AuthenticodeVerifier {
    #[cfg(windows)]
    pub fn inspect_pipe_handle(pipe_raw_handle: HANDLE) -> AgentClientIdentity {
        let mut pid: u32 = 0;
        let ok = unsafe { GetNamedPipeClientProcessId(pipe_raw_handle, &mut pid) }.is_ok();
        Self::inspect_peer_pid(if ok { pid } else { 0 })
    }

    pub fn inspect_peer_pid(pid: u32) -> AgentClientIdentity {
        if pid == 0 {
            return AgentClientIdentity {
                process_id: 0,
                executable_path: String::new(),
                client_name: "Unknown Agent".to_string(),
                is_signed: false,
                signer_name: None,
                thumbprint: None,
                verification_status: "Unable to query client PID".to_string(),
            };
        }

        let exe_path = Self::try_get_process_executable_path(pid).unwrap_or_default();
        let client_name = if exe_path.trim().is_empty() {
            format!("Process #{pid}")
        } else {
            Path::new(&exe_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Agent")
                .to_string()
        };

        if exe_path.trim().is_empty() || !Path::new(&exe_path).exists() {
            return AgentClientIdentity {
                process_id: pid,
                executable_path: exe_path,
                client_name,
                is_signed: false,
                signer_name: None,
                thumbprint: None,
                verification_status: "Executable path unavailable".to_string(),
            };
        }

        Self::verify_file(pid, &exe_path, Some(&client_name))
    }

    pub fn try_get_process_executable_path(pid: u32) -> Option<String> {
        #[cfg(windows)]
        {
            unsafe {
                let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
                let mut buf = vec![0u16; 1024];
                let mut size = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(
                    hproc,
                    PROCESS_NAME_WIN32,
                    PWSTR(buf.as_mut_ptr()),
                    &mut size,
                )
                .is_ok();
                let _ = CloseHandle(hproc);
                if ok {
                    Some(String::from_utf16_lossy(&buf[..size as usize]))
                } else {
                    None
                }
            }
        }
        #[cfg(not(windows))]
        {
            let link = Path::new("/proc").join(pid.to_string()).join("exe");
            std::fs::read_link(link)
                .ok()
                .map(|p| p.to_string_lossy().into_owned())
        }
    }

    pub fn verify_file(pid: u32, exe_path: &str, display_name: Option<&str>) -> AgentClientIdentity {
        let name = display_name
            .map(str::to_string)
            .unwrap_or_else(|| {
                Path::new(exe_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Agent")
                    .to_string()
            });

        #[cfg(windows)]
        {
            let code = Self::verify_authenticode_signature(exe_path);
            let is_signed = code == 0;
            let status = if is_signed {
                "Verified Authenticode signature (Trusted Publisher)".to_string()
            } else {
                format!("Unsigned or unverified executable (WinVerifyTrust 0x{code:08X})")
            };

            AgentClientIdentity {
                process_id: pid,
                executable_path: exe_path.to_string(),
                client_name: name,
                is_signed,
                signer_name: if is_signed { Some("Trusted Publisher".to_string()) } else { None },
                thumbprint: None,
                verification_status: status,
            }
        }

        #[cfg(not(windows))]
        {
            Self::verify_unix_executable(pid, exe_path, name)
        }
    }

    #[cfg(not(windows))]
    fn verify_unix_executable(pid: u32, exe_path: &str, name: String) -> AgentClientIdentity {
        use std::io::Read;
        use std::os::unix::fs::MetadataExt;
        use sha2::{Digest, Sha256};

        let meta = std::fs::metadata(exe_path).ok();
        let current_uid = unsafe { libc::getuid() };
        let owner_uid = meta.as_ref().map(|m| m.uid());
        let trusted_owner = matches!(owner_uid, Some(u) if u == 0 || u == current_uid);

        let mut thumbprint = None;
        let mut is_elf_or_script = false;
        if let Ok(mut file) = std::fs::File::open(exe_path) {
            let mut header = [0u8; 4];
            if file.read_exact(&mut header).is_ok() {
                is_elf_or_script = header == *b"\x7fELF" || header.starts_with(b"#!");
            }
            if let Ok(bytes) = std::fs::read(exe_path) {
                let mut h = Sha256::new();
                h.update(&bytes);
                let digest = h.finalize();
                thumbprint = Some(
                    digest
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>(),
                );
            }
        }

        let verified = trusted_owner && is_elf_or_script && thumbprint.is_some();
        let status = if verified {
            format!(
                "Verified Linux peer process (UID {})",
                owner_uid.unwrap_or(current_uid)
            )
        } else {
            "Unverified Linux executable ownership or format".to_string()
        };

        AgentClientIdentity {
            process_id: pid,
            executable_path: exe_path.to_string(),
            client_name: name,
            is_signed: verified,
            signer_name: if verified {
                Some("Local Linux UID Trust".to_string())
            } else {
                None
            },
            thumbprint,
            verification_status: status,
        }
    }

    #[cfg(windows)]
    fn verify_authenticode_signature(file_path: &str) -> i32 {
        let wide_path: Vec<u16> = file_path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut file_info = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(wide_path.as_ptr()),
            hFile: HANDLE::default(),
            pgKnownSubject: std::ptr::null_mut(),
        };

        let mut action: GUID = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let mut trust_data = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            pPolicyCallbackData: std::ptr::null_mut(),
            pSIPClientData: std::ptr::null_mut(),
            dwUIChoice: WINTRUST_DATA_UICHOICE(WTD_UI_NONE.0),
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WINTRUST_DATA_UNION_CHOICE(WTD_CHOICE_FILE.0),
            Anonymous: WINTRUST_DATA_0 {
                pFile: &mut file_info,
            },
            dwStateAction: WTD_STATEACTION_VERIFY,
            hWVTStateData: HANDLE::default(),
            pwszURLReference: PWSTR::null(),
            dwProvFlags: WINTRUST_DATA_PROVIDER_FLAGS(0),
            dwUIContext: WINTRUST_DATA_UICONTEXT(0),
            pSignatureSettings: std::ptr::null_mut(),
        };

        unsafe {
            let res = WinVerifyTrust(
                HWND::default(),
                &mut action,
                &mut trust_data as *mut _ as *mut std::ffi::c_void,
            );
            trust_data.dwStateAction = WTD_STATEACTION_CLOSE;
            let _ = WinVerifyTrust(
                HWND::default(),
                &mut action,
                &mut trust_data as *mut _ as *mut std::ffi::c_void,
            );
            res
        }
    }
}
