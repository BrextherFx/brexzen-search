use brex_core::security::SecretProtector;

#[cfg(windows)]
mod win_impl {
    use std::ptr::null_mut;
    use anyhow::anyhow;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB};

    const APP_ENTROPY: &[u8] = b"OfficeCommun.BrexSearch.Vault.v1";

    pub fn protect_bytes(plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let entropy = CRYPT_INTEGER_BLOB {
            cbData: APP_ENTROPY.len() as u32,
            pbData: APP_ENTROPY.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(
                &mut input,
                None,
                Some(&entropy),
                None,
                None,
                0,
                &mut output,
            )
            .map_err(|e| anyhow!("CryptProtectData failed: {e}"))?;
            let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(output.pbData as *mut _)));
            Ok(slice)
        }
    }

    pub fn unprotect_bytes(cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let entropy = CRYPT_INTEGER_BLOB {
            cbData: APP_ENTROPY.len() as u32,
            pbData: APP_ENTROPY.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(
                &mut input,
                Some(null_mut()),
                Some(&entropy),
                None,
                None,
                0,
                &mut output,
            )
            .map_err(|e| anyhow!("CryptUnprotectData failed: {e}"))?;
            let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(output.pbData as *mut _)));
            Ok(slice)
        }
    }

    pub fn unprotect_raw(cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(
                &mut input,
                Some(null_mut()),
                None,
                None,
                None,
                0,
                &mut output,
            )
            .map_err(|e| anyhow!("CryptUnprotectData raw failed: {e}"))?;
            let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(output.pbData as *mut _)));
            Ok(slice)
        }
    }
}

#[cfg(any(not(windows), test))]
pub mod unix_vault {
    use anyhow::anyhow;
    use sha2::{Digest, Sha256};

    const MAGIC: &[u8; 5] = b"BRXV1";
    const NONCE_LEN: usize = 16;
    const TAG_LEN: usize = 32;

    fn keystream_block(key: &[u8; 32], nonce: &[u8; NONCE_LEN], counter: u32) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"BRXV1-ENC");
        h.update(key);
        h.update(nonce);
        h.update(counter.to_le_bytes());
        h.finalize().into()
    }

    fn compute_mac(key: &[u8; 32], nonce: &[u8; NONCE_LEN], ciphertext: &[u8]) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"BRXV1-MAC");
        h.update(key);
        h.update(nonce);
        h.update((ciphertext.len() as u64).to_le_bytes());
        h.update(ciphertext);
        h.finalize().into()
    }

    pub fn encrypt_with_key(plain: &[u8], key: &[u8; 32], nonce: &[u8; NONCE_LEN]) -> Vec<u8> {
        let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + plain.len() + TAG_LEN);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(nonce);

        let mut cipher = Vec::with_capacity(plain.len());
        let mut offset = 0usize;
        let mut counter = 0u32;
        while offset < plain.len() {
            let block = keystream_block(key, nonce, counter);
            let take = (plain.len() - offset).min(block.len());
            for i in 0..take {
                cipher.push(plain[offset + i] ^ block[i]);
            }
            offset += take;
            counter = counter.wrapping_add(1);
        }

        let tag = compute_mac(key, nonce, &cipher);
        out.extend_from_slice(&cipher);
        out.extend_from_slice(&tag);
        out
    }

    pub fn decrypt_with_key(blob: &[u8], key: &[u8; 32]) -> anyhow::Result<Vec<u8>> {
        let min_len = MAGIC.len() + NONCE_LEN + TAG_LEN;
        if blob.len() < min_len || &blob[..MAGIC.len()] != MAGIC {
            return Err(anyhow!("Invalid Linux vault ciphertext envelope."));
        }
        let nonce_start = MAGIC.len();
        let cipher_start = nonce_start + NONCE_LEN;
        let tag_start = blob.len() - TAG_LEN;

        let mut nonce = [0u8; NONCE_LEN];
        nonce.copy_from_slice(&blob[nonce_start..cipher_start]);
        let cipher = &blob[cipher_start..tag_start];
        let provided_tag = &blob[tag_start..];
        let expected_tag = compute_mac(key, &nonce, cipher);

        let mut diff = 0u8;
        for (a, b) in provided_tag.iter().zip(expected_tag.iter()) {
            diff |= a ^ b;
        }
        if diff != 0 {
            return Err(anyhow!("Vault authentication tag mismatch."));
        }

        let mut plain = Vec::with_capacity(cipher.len());
        let mut offset = 0usize;
        let mut counter = 0u32;
        while offset < cipher.len() {
            let block = keystream_block(key, &nonce, counter);
            let take = (cipher.len() - offset).min(block.len());
            for i in 0..take {
                plain.push(cipher[offset + i] ^ block[i]);
            }
            offset += take;
            counter = counter.wrapping_add(1);
        }
        Ok(plain)
    }

    #[cfg(not(windows))]
    pub fn random_bytes<const N: usize>() -> [u8; N] {
        use std::io::Read;
        let mut buf = [0u8; N];
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            if f.read_exact(&mut buf).is_ok() {
                return buf;
            }
        }
        let seed = uuid::Uuid::new_v4();
        let mut h = Sha256::new();
        h.update(seed.as_bytes());
        h.update(std::process::id().to_le_bytes());
        let digest = h.finalize();
        for (i, b) in buf.iter_mut().enumerate() {
            *b = digest[i % digest.len()];
        }
        buf
    }

    #[cfg(not(windows))]
    pub fn load_or_create_master_key() -> anyhow::Result<[u8; 32]> {
        use std::fs::{self, OpenOptions};
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        use std::path::PathBuf;

        let base = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                PathBuf::from(home).join(".local").join("share")
            });
        let dir = base.join("BrexSearch");
        let _ = fs::create_dir_all(&dir);
        let key_path = dir.join(".vault_key");

        if let Ok(existing) = fs::read(&key_path) {
            if existing.len() == 32 {
                let mut key = [0u8; 32];
                key.copy_from_slice(&existing);
                return Ok(key);
            }
        }

        let key = random_bytes::<32>();
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&key_path)
        {
            file.write_all(&key)?;
            return Ok(key);
        }

        // Fallback deterministic machine-scoped key if filesystem is read-only.
        let mut h = Sha256::new();
        h.update(b"OfficeCommun.BrexSearch.FallbackVault.v1");
        if let Ok(mid) = fs::read_to_string("/etc/machine-id") {
            h.update(mid.trim().as_bytes());
        }
        h.update(std::env::var("USER").unwrap_or_default().as_bytes());
        Ok(h.finalize().into())
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use anyhow::anyhow;
    use super::unix_vault::{decrypt_with_key, encrypt_with_key, load_or_create_master_key, random_bytes};

    pub fn protect_bytes(plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        let key = load_or_create_master_key()?;
        let nonce = random_bytes::<16>();
        Ok(encrypt_with_key(plain, &key, &nonce))
    }

    pub fn unprotect_bytes(cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        let key = load_or_create_master_key()?;
        decrypt_with_key(cipher, &key)
    }

    pub fn unprotect_raw(_cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        Err(anyhow!("Windows raw DPAPI blobs are not readable on Linux."))
    }
}

pub struct DpapiSecretProtector;

impl DpapiSecretProtector {
    pub fn protect_bytes(plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        #[cfg(windows)]
        {
            win_impl::protect_bytes(plain)
        }
        #[cfg(not(windows))]
        {
            unix_impl::protect_bytes(plain)
        }
    }

    pub fn unprotect_bytes(cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        #[cfg(windows)]
        {
            win_impl::unprotect_bytes(cipher)
        }
        #[cfg(not(windows))]
        {
            unix_impl::unprotect_bytes(cipher)
        }
    }

    /// Used by Chromium importer (no additional app entropy — raw user DPAPI master key on Windows).
    pub fn unprotect_raw(cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        #[cfg(windows)]
        {
            win_impl::unprotect_raw(cipher)
        }
        #[cfg(not(windows))]
        {
            unix_impl::unprotect_raw(cipher)
        }
    }
}

impl SecretProtector for DpapiSecretProtector {
    fn protect(&self, plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        Self::protect_bytes(plain)
    }
    fn unprotect(&self, cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        Self::unprotect_bytes(cipher)
    }
}

pub struct ChromiumDpapiUnprotector;

impl SecretProtector for ChromiumDpapiUnprotector {
    fn protect(&self, plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        DpapiSecretProtector::protect_bytes(plain)
    }
    fn unprotect(&self, cipher: &[u8]) -> anyhow::Result<Vec<u8>> {
        DpapiSecretProtector::unprotect_raw(cipher)
    }
}

#[cfg(test)]
mod tests {
    use super::unix_vault::{decrypt_with_key, encrypt_with_key};

    #[test]
    fn unix_vault_roundtrip_and_tamper_detection() {
        let key = [0x42u8; 32];
        let nonce = [0x17u8; 16];
        let secret = b"sk-live-brexzen-linux-vault-secret";
        let mut encrypted = encrypt_with_key(secret, &key, &nonce);
        let decrypted = decrypt_with_key(&encrypted, &key).expect("roundtrip decrypt");
        assert_eq!(decrypted, secret);

        // Flip a ciphertext bit and confirm MAC rejects it.
        let mid = encrypted.len() / 2;
        encrypted[mid] ^= 0x01;
        assert!(decrypt_with_key(&encrypted, &key).is_err());
    }
}
