#[derive(Debug, Clone)]
pub struct HelloVerificationResult {
    pub verified: bool,
    pub hardware_available: bool,
    pub status_message: String,
}

#[cfg(windows)]
mod win_impl {
    use windows::core::HSTRING;
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use super::HelloVerificationResult;

    pub fn is_available() -> bool {
        UserConsentVerifier::CheckAvailabilityAsync()
            .and_then(|op| op.join())
            .map(|a| a == UserConsentVerifierAvailability::Available)
            .unwrap_or(false)
    }

    pub fn request_verification(reason: &str) -> HelloVerificationResult {
        let avail = match UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.join()) {
            Ok(a) => a,
            Err(e) => {
                return HelloVerificationResult {
                    verified: false,
                    hardware_available: false,
                    status_message: format!("Windows Hello check failed: {e}"),
                };
            }
        };

        if avail != UserConsentVerifierAvailability::Available {
            let msg = match avail {
                UserConsentVerifierAvailability::DeviceNotPresent => {
                    "Windows Hello hardware is not present on this device."
                }
                UserConsentVerifierAvailability::NotConfiguredForUser => {
                    "Windows Hello is not configured for the current Windows account."
                }
                UserConsentVerifierAvailability::DisabledByPolicy => {
                    "Windows Hello is disabled by system policy."
                }
                UserConsentVerifierAvailability::DeviceBusy => {
                    "Windows Hello device is currently busy."
                }
                _ => "Windows Hello is unavailable.",
            };
            return HelloVerificationResult {
                verified: false,
                hardware_available: false,
                status_message: msg.to_string(),
            };
        }

        let h_reason = HSTRING::from(reason);
        match UserConsentVerifier::RequestVerificationAsync(&h_reason).and_then(|op| op.join()) {
            Ok(UserConsentVerificationResult::Verified) => HelloVerificationResult {
                verified: true,
                hardware_available: true,
                status_message: "Verified".to_string(),
            },
            Ok(UserConsentVerificationResult::Canceled) => HelloVerificationResult {
                verified: false,
                hardware_available: true,
                status_message: "Verification canceled by user.".to_string(),
            },
            Ok(UserConsentVerificationResult::RetriesExhausted) => HelloVerificationResult {
                verified: false,
                hardware_available: true,
                status_message: "Too many failed attempts.".to_string(),
            },
            Ok(other) => HelloVerificationResult {
                verified: false,
                hardware_available: true,
                status_message: format!("Verification failed: {other:?}"),
            },
            Err(e) => HelloVerificationResult {
                verified: false,
                hardware_available: true,
                status_message: format!("Windows Hello check failed: {e}"),
            },
        }
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use std::path::Path;
    use std::process::Command;
    use super::HelloVerificationResult;

    fn fprintd_available() -> bool {
        Path::new("/usr/bin/fprintd-verify").exists()
            || Path::new("/bin/fprintd-verify").exists()
    }

    pub fn is_available() -> bool {
        if !fprintd_available() {
            return false;
        }
        Command::new("fprintd-list")
            .arg(std::env::var("USER").unwrap_or_default())
            .output()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout).contains("Finger")
            })
            .unwrap_or(false)
    }

    pub fn request_verification(_reason: &str) -> HelloVerificationResult {
        if !is_available() {
            return HelloVerificationResult {
                verified: false,
                hardware_available: false,
                status_message: "Biometric verification (fprintd) is not configured on this device."
                    .to_string(),
            };
        }
        match Command::new("fprintd-verify").output() {
            Ok(out) if out.status.success() => HelloVerificationResult {
                verified: true,
                hardware_available: true,
                status_message: "Verified".to_string(),
            },
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                HelloVerificationResult {
                    verified: false,
                    hardware_available: true,
                    status_message: if text.is_empty() {
                        "Fingerprint verification failed or was canceled.".to_string()
                    } else {
                        text
                    },
                }
            }
            Err(e) => HelloVerificationResult {
                verified: false,
                hardware_available: false,
                status_message: format!("Biometric verification failed: {e}"),
            },
        }
    }
}

pub struct WindowsHelloService;

impl WindowsHelloService {
    pub fn is_available() -> bool {
        #[cfg(windows)]
        {
            win_impl::is_available()
        }
        #[cfg(not(windows))]
        {
            unix_impl::is_available()
        }
    }

    pub fn request_verification(reason: &str) -> HelloVerificationResult {
        #[cfg(windows)]
        {
            win_impl::request_verification(reason)
        }
        #[cfg(not(windows))]
        {
            unix_impl::request_verification(reason)
        }
    }
}
