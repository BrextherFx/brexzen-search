//! Zero-knowledge client-side cryptography for Brexzen Search cloud sync and local vaults.
//!
//! Security model:
//! - Authentication credentials never grant AWS servers access to synced payloads.
//! - Each user mints a random 256-bit Data Encryption Key (`DEK`) on-device.
//! - `DEK` is wrapped twice cleanly on the client:
//!   1. `passphrase_wrapped_dek`: AES-256-GCM under Argon2id(`master_passphrase`, `passphrase_salt`)
//!   2. `recovery_wrapped_dek`: AES-256-GCM under HKDF-SHA256(`UserSaveCode`, `recovery_salt`)
//! - User payloads are gzip-compressed and encrypted with `DEK` via AES-256-GCM + structured AAD
//!   before leaving the device, so AWS stores only authenticated ciphertext blobs.

use std::io::{Read, Write};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, Context};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LOCAL_AEAD_MAGIC: &[u8; 4] = b"BRX2";
const PASS_WRAP_AAD: &[u8] = b"brex-dek-pass-v1";
const RECOVERY_WRAP_AAD: &[u8] = b"brex-dek-recovery-v1";
pub const VAULT_FORMAT_V1: &str = "brex-e2ee-v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KdfParams {
    pub alg: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // OWASP 2025 interactive desktop baseline: 64 MiB Argon2id
        Self {
            alg: "argon2id".to_string(),
            memory_kib: 65536,
            iterations: 3,
            parallelism: 1,
        }
    }
}

impl KdfParams {
    pub fn compact_for_test() -> Self {
        Self {
            alg: "argon2id".to_string(),
            memory_kib: 4096,
            iterations: 1,
            parallelism: 1,
        }
    }

    fn validated(&self) -> anyhow::Result<Self> {
        if !self.alg.eq_ignore_ascii_case("argon2id") {
            return Err(anyhow!("Unsupported KDF algorithm: {}", self.alg));
        }
        // Reject DoS KDF parameters pushed from an untrusted remote endpoint.
        if !(4096..=262_144).contains(&self.memory_kib)
            || !(1..=16).contains(&self.iterations)
            || !(1..=8).contains(&self.parallelism)
        {
            return Err(anyhow!("KDF parameters outside safe verification bounds"));
        }
        Ok(self.clone())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudKeyEnvelope {
    pub version: u32,
    pub key_id: String,
    pub kdf: KdfParams,
    pub passphrase_salt_b64: String,
    pub passphrase_wrapped_dek_b64: String,
    pub recovery_salt_b64: String,
    pub recovery_wrapped_dek_b64: String,
    pub created_utc: DateTime<Utc>,
    pub rotated_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudVaultCipherBlob {
    pub format: String,
    pub revision: u64,
    pub key_id: String,
    pub compressed: bool,
    pub aad: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub payload_sha256_b64: String,
    pub device_id: String,
    pub device_name: String,
    pub updated_utc: DateTime<Utc>,
}

/// Generates CSPRNG bytes from the OS entropy source.
pub fn csprng_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    OsRng.fill_bytes(&mut out);
    out
}

/// Formats and validates `BREX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX` User Save Codes
/// carrying 140 bits of OS CSPRNG entropy plus a 20-bit SHA-256 checksum.
pub struct UserSaveCode;

impl UserSaveCode {
    pub fn generate() -> Zeroizing<String> {
        // 35 nibbles * 4? 28 Base32 chars = 140 bits + 4 Base32 checksum chars = 32 chars (8 groups of 4).
        let entropy = csprng_bytes::<18>(); // use top 140 bits cleanly via bit-unpacking (28 * 5 = 140)
        let mut raw_chars = [b'0'; 32];
        // Pack 28 5-bit indices from 18 random bytes (144 bits available).
        let mut acc: u32 = 0;
        let mut bits: u32 = 0;
        let mut byte_idx = 0usize;
        for ch in &mut raw_chars[..28] {
            while bits < 5 {
                acc = (acc << 8) | (entropy[byte_idx] as u32);
                bits += 8;
                byte_idx += 1;
            }
            bits -= 5;
            let idx = ((acc >> bits) & 0x1F) as usize;
            *ch = CROCKFORD_ALPHABET[idx];
        }
        let csum = Self::compute_checksum_chars(&raw_chars[..28]);
        raw_chars[28..32].copy_from_slice(&csum);
        let mut formatted = String::with_capacity(44);
        formatted.push_str("BREX");
        for chunk in raw_chars.chunks(4) {
            formatted.push('-');
            formatted.push_str(std::str::from_utf8(chunk).unwrap_or("0000"));
        }
        Zeroizing::new(formatted)
    }

    pub fn normalize_and_validate(input: &str) -> anyhow::Result<Zeroizing<String>> {
        let stripped = input
            .trim()
            .strip_prefix("BREX")
            .or_else(|| input.trim().strip_prefix("brex"))
            .unwrap_or(input.trim());
        let mut clean = String::with_capacity(32);
        for ch in stripped.chars() {
            if ch == '-' || ch == ' ' || ch == '_' {
                continue;
            }
            let mapped = match ch.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            };
            if !CROCKFORD_ALPHABET.contains(&(mapped as u8)) {
                return Err(anyhow!("Invalid character '{ch}' in User Save Code"));
            }
            clean.push(mapped);
        }
        if clean.len() != 32 {
            return Err(anyhow!(
                "User Save Code must contain 32 code characters after BREX- (got {})",
                clean.len()
            ));
        }
        let bytes = clean.as_bytes();
        let expected = Self::compute_checksum_chars(&bytes[..28]);
        if bytes[28..32] != expected {
            return Err(anyhow!("User Save Code checksum mismatch — check for a typo"));
        }
        Ok(Zeroizing::new(clean))
    }

    fn compute_checksum_chars(body28: &[u8]) -> [u8; 4] {
        let mut hasher = Sha256::new();
        hasher.update(b"brex-save-code-csum-v1:");
        hasher.update(body28);
        let digest = hasher.finalize();
        let val = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
        [
            CROCKFORD_ALPHABET[((val >> 15) & 0x1F) as usize],
            CROCKFORD_ALPHABET[((val >> 10) & 0x1F) as usize],
            CROCKFORD_ALPHABET[((val >> 5) & 0x1F) as usize],
            CROCKFORD_ALPHABET[(val & 0x1F) as usize],
        ]
    }
}

/// Derives a 256-bit key-encryption key from the user's Master Passphrase using Argon2id.
pub fn derive_kek_from_passphrase(
    passphrase: &str,
    salt: &[u8],
    params: &KdfParams,
) -> anyhow::Result<Zeroizing<[u8; 32]>> {
    if passphrase.len() < 8 {
        return Err(anyhow!("Master passphrase must be at least 8 characters."));
    }
    if salt.len() < 16 {
        return Err(anyhow!("Salt must be at least 16 bytes."));
    }
    let valid = params.validated()?;
    let argon_params = Params::new(valid.memory_kib, valid.iterations, valid.parallelism, Some(32))
        .map_err(|e| anyhow!("Invalid Argon2id configuration: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|e| anyhow!("Argon2id derivation failed: {e}"))?;
    Ok(key)
}

/// Derives a 256-bit key-encryption key from a validated `UserSaveCode` via HKDF-SHA256.
pub fn derive_kek_from_save_code(
    save_code: &str,
    salt: &[u8],
) -> anyhow::Result<Zeroizing<[u8; 32]>> {
    if salt.len() < 16 {
        return Err(anyhow!("Recovery salt must be at least 16 bytes."));
    }
    let normalized = UserSaveCode::normalize_and_validate(save_code)?;
    // HKDF-Extract(salt, ikm) -> PRK
    let mut extract = <HmacSha256 as Mac>::new_from_slice(salt)
        .map_err(|_| anyhow!("HMAC key init failed"))?;
    extract.update(normalized.as_bytes());
    let prk = extract.finalize().into_bytes();

    // HKDF-Expand(PRK, info || 0x01)
    let mut expand = <HmacSha256 as Mac>::new_from_slice(&prk)
        .map_err(|_| anyhow!("HMAC expand init failed"))?;
    expand.update(b"brexzen-e2ee-recovery-kek-v1");
    expand.update(&[0x01]);
    let okm = expand.finalize().into_bytes();
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&okm);
    Ok(key)
}

fn aes_gcm_seal_raw(key: &[u8; 32], plain: &[u8], aad: &[u8]) -> anyhow::Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| anyhow!("AES key init failed"))?;
    let nonce_bytes = csprng_bytes::<12>();
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(nonce, Payload { msg: plain, aad })
        .map_err(|_| anyhow!("AES-256-GCM encryption failed"))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

fn aes_gcm_open_raw(key: &[u8; 32], nonce_and_ct: &[u8], aad: &[u8]) -> anyhow::Result<Vec<u8>> {
    if nonce_and_ct.len() < 12 + 16 {
        return Err(anyhow!("Ciphertext envelope truncated"));
    }
    let (nonce_bytes, ct) = nonce_and_ct.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| anyhow!("AES key init failed"))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, Payload { msg: ct, aad })
        .map_err(|_| anyhow!("Decryption failed: invalid passphrase, save code, or tampered data"))
}

/// Initializes a zero-knowledge Cloud Key Envelope, returning `(envelope, dek, user_save_code)`.
pub fn initialize_cloud_envelope(
    master_passphrase: &str,
    kdf: KdfParams,
) -> anyhow::Result<(CloudKeyEnvelope, Zeroizing<[u8; 32]>, Zeroizing<String>)> {
    let save_code = UserSaveCode::generate();
    let dek = Zeroizing::new(csprng_bytes::<32>());
    let pass_salt = csprng_bytes::<16>();
    let rec_salt = csprng_bytes::<16>();

    let kek_pass = derive_kek_from_passphrase(master_passphrase, &pass_salt, &kdf)?;
    let kek_rec = derive_kek_from_save_code(&save_code, &rec_salt)?;

    let wrapped_pass = aes_gcm_seal_raw(&kek_pass, &*dek, PASS_WRAP_AAD)?;
    let wrapped_rec = aes_gcm_seal_raw(&kek_rec, &*dek, RECOVERY_WRAP_AAD)?;
    let now = Utc::now();

    let envelope = CloudKeyEnvelope {
        version: 1,
        key_id: Uuid::new_v4().to_string(),
        kdf,
        passphrase_salt_b64: B64.encode(pass_salt),
        passphrase_wrapped_dek_b64: B64.encode(wrapped_pass),
        recovery_salt_b64: B64.encode(rec_salt),
        recovery_wrapped_dek_b64: B64.encode(wrapped_rec),
        created_utc: now,
        rotated_utc: now,
    };
    Ok((envelope, dek, save_code))
}

/// Unwraps the DEK from a `CloudKeyEnvelope` using the Master Passphrase.
pub fn unlock_envelope_with_passphrase(
    envelope: &CloudKeyEnvelope,
    master_passphrase: &str,
) -> anyhow::Result<Zeroizing<[u8; 32]>> {
    let salt = B64
        .decode(&envelope.passphrase_salt_b64)
        .context("Invalid passphrase salt encoding")?;
    let wrapped = B64
        .decode(&envelope.passphrase_wrapped_dek_b64)
        .context("Invalid wrapped DEK encoding")?;
    let kek = derive_kek_from_passphrase(master_passphrase, &salt, &envelope.kdf)?;
    let raw = aes_gcm_open_raw(&kek, &wrapped, PASS_WRAP_AAD)?;
    if raw.len() != 32 {
        return Err(anyhow!("Unexpected wrapped DEK length"));
    }
    let mut dek = Zeroizing::new([0u8; 32]);
    dek.copy_from_slice(&raw);
    Ok(dek)
}

/// Unwraps the DEK from a `CloudKeyEnvelope` using the `UserSaveCode`.
pub fn unlock_envelope_with_save_code(
    envelope: &CloudKeyEnvelope,
    save_code: &str,
) -> anyhow::Result<Zeroizing<[u8; 32]>> {
    let salt = B64
        .decode(&envelope.recovery_salt_b64)
        .context("Invalid recovery salt encoding")?;
    let wrapped = B64
        .decode(&envelope.recovery_wrapped_dek_b64)
        .context("Invalid recovery wrapped DEK encoding")?;
    let kek = derive_kek_from_save_code(save_code, &salt)?;
    let raw = aes_gcm_open_raw(&kek, &wrapped, RECOVERY_WRAP_AAD)?;
    if raw.len() != 32 {
        return Err(anyhow!("Unexpected wrapped DEK length"));
    }
    let mut dek = Zeroizing::new([0u8; 32]);
    dek.copy_from_slice(&raw);
    Ok(dek)
}

/// Re-wraps an existing DEK under a new Master Passphrase after unlocking via `UserSaveCode`.
pub fn rotate_envelope_passphrase(
    envelope: &CloudKeyEnvelope,
    dek: &[u8; 32],
    new_master_passphrase: &str,
    kdf: KdfParams,
) -> anyhow::Result<CloudKeyEnvelope> {
    let new_salt = csprng_bytes::<16>();
    let new_kek = derive_kek_from_passphrase(new_master_passphrase, &new_salt, &kdf)?;
    let new_wrapped = aes_gcm_seal_raw(&new_kek, dek, PASS_WRAP_AAD)?;
    let mut updated = envelope.clone();
    updated.kdf = kdf;
    updated.passphrase_salt_b64 = B64.encode(new_salt);
    updated.passphrase_wrapped_dek_b64 = B64.encode(new_wrapped);
    updated.rotated_utc = Utc::now();
    Ok(updated)
}

/// Compresses JSON payload and seals it with AES-256-GCM under the client DEK + structured AAD.
pub fn seal_cloud_payload<T: Serialize>(
    dek: &[u8; 32],
    account_sub: &str,
    revision: u64,
    key_id: &str,
    device_id: &str,
    device_name: &str,
    payload: &T,
) -> anyhow::Result<CloudVaultCipherBlob> {
    let json_bytes = serde_json::to_vec(payload)?;
    let mut encoder = GzEncoder::new(Vec::with_capacity(json_bytes.len() / 2), Compression::default());
    encoder.write_all(&json_bytes)?;
    let compressed = encoder.finish()?;

    let aad = format!("{account_sub}:v{revision}:{VAULT_FORMAT_V1}");
    let nonce_bytes = csprng_bytes::<12>();
    let cipher = Aes256Gcm::new_from_slice(dek).map_err(|_| anyhow!("AES DEK init failed"))?;
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &compressed,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("AES-256-GCM payload seal failed"))?;

    let mut hash = Sha256::new();
    hash.update(&ct);
    let sha_b64 = B64.encode(hash.finalize());

    Ok(CloudVaultCipherBlob {
        format: VAULT_FORMAT_V1.to_string(),
        revision,
        key_id: key_id.to_string(),
        compressed: true,
        aad,
        nonce_b64: B64.encode(nonce_bytes),
        ciphertext_b64: B64.encode(&ct),
        payload_sha256_b64: sha_b64,
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        updated_utc: Utc::now(),
    })
}

/// Verifies integrity & AAD, decrypts with DEK, and decompresses the cloud payload.
pub fn open_cloud_payload<T: DeserializeOwned>(
    dek: &[u8; 32],
    blob: &CloudVaultCipherBlob,
) -> anyhow::Result<T> {
    if blob.format != VAULT_FORMAT_V1 {
        return Err(anyhow!("Unsupported cloud vault format: {}", blob.format));
    }
    let nonce_bytes = B64
        .decode(&blob.nonce_b64)
        .context("Invalid vault nonce encoding")?;
    if nonce_bytes.len() != 12 {
        return Err(anyhow!("Invalid AES-GCM nonce length"));
    }
    let ct = B64
        .decode(&blob.ciphertext_b64)
        .context("Invalid vault ciphertext encoding")?;
    if !blob.payload_sha256_b64.is_empty() {
        let mut h = Sha256::new();
        h.update(&ct);
        let actual = B64.encode(h.finalize());
        if actual != blob.payload_sha256_b64 {
            return Err(anyhow!("Cloud vault SHA-256 digest mismatch"));
        }
    }

    let cipher = Aes256Gcm::new_from_slice(dek).map_err(|_| anyhow!("AES DEK init failed"))?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ct,
                aad: blob.aad.as_bytes(),
            },
        )
        .map_err(|_| anyhow!("Cloud vault decryption failed: invalid key or tampered payload"))?;

    let json_bytes = if blob.compressed {
        let mut dec = GzDecoder::new(plain.as_slice());
        let mut out = Vec::new();
        dec.read_to_end(&mut out)?;
        out
    } else {
        plain
    };
    Ok(serde_json::from_slice(&json_bytes)?)
}

/// Standard AES-256-GCM envelope for non-Windows local OS keystores (`BRX2` header).
pub fn seal_local_aead(key: &[u8; 32], plain: &[u8]) -> anyhow::Result<Vec<u8>> {
    let sealed = aes_gcm_seal_raw(key, plain, b"BRX2-LOCAL-VAULT")?;
    let mut out = Vec::with_capacity(LOCAL_AEAD_MAGIC.len() + sealed.len());
    out.extend_from_slice(LOCAL_AEAD_MAGIC);
    out.extend_from_slice(&sealed);
    Ok(out)
}

pub fn open_local_aead(key: &[u8; 32], blob: &[u8]) -> anyhow::Result<Vec<u8>> {
    if blob.len() < LOCAL_AEAD_MAGIC.len() + 12 + 16 || &blob[..4] != LOCAL_AEAD_MAGIC {
        return Err(anyhow!("Invalid BRX2 local vault header"));
    }
    aes_gcm_open_raw(key, &blob[4..], b"BRX2-LOCAL-VAULT")
}

/// Optional build-time cloud sync API endpoint baked cleanly into release artifacts.
pub const DEFAULT_CLOUD_SYNC_URL: Option<&str> = option_env!("BREX_CLOUD_SYNC_URL");

/// Resolves the consumer cloud endpoint when no custom Developer override is supplied.
pub fn resolved_default_cloud_endpoint() -> &'static str {
    DEFAULT_CLOUD_SYNC_URL
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("https://sync.brexzen.site")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityQuestionsBundle {
    pub version: u32,
    pub key_id: String,
    pub questions: Vec<String>,
    pub kdf: KdfParams,
    pub qa_salt_b64: String,
    pub qa_verify_hash_b64: String,
    pub qa_wrapped_dek_b64: String,
}

/// Normalizes 2-3 security answers consistently across Windows, Linux, and Android.
pub fn normalize_security_answers(answers: &[String]) -> Zeroizing<String> {
    let normalized: Vec<String> = answers
        .iter()
        .map(|a| {
            a.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        })
        .collect();
    Zeroizing::new(normalized.join("\n"))
}

/// Derives `KEK_qa` with Argon2id and a domain-separated HMAC verify hash (`qa_verify_hash_b64`).
pub fn derive_qa_keys(
    answers: &[String],
    salt: &[u8],
    kdf: &KdfParams,
) -> anyhow::Result<(Zeroizing<[u8; 32]>, String)> {
    use hmac::{Hmac, Mac};
    if answers.len() < 2 || answers.len() > 3 {
        return Err(anyhow!("Please answer 2 or 3 security questions"));
    }
    let trimmed: Vec<String> = answers
        .iter()
        .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    if trimmed.iter().any(|a| a.len() < 2) {
        return Err(anyhow!("Each security answer must be at least 2 characters"));
    }
    if salt.len() < 8 {
        return Err(anyhow!("Invalid security question salt length"));
    }
    let joined = normalize_security_answers(answers);
    let qa_kek = derive_kek_from_passphrase(joined.as_str(), salt, kdf)?;
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&*qa_kek)
        .map_err(|_| anyhow!("HMAC initialization failed"))?;
    mac.update(b"brex-secqa-verify-v1");
    let verify_hash_b64 = B64.encode(mac.finalize().into_bytes());
    Ok((qa_kek, verify_hash_b64))
}

/// Wraps an existing vault DEK under Argon2id keys derived from Security Questions.
pub fn build_security_questions_bundle(
    dek: &[u8; 32],
    key_id: &str,
    questions: &[String],
    answers: &[String],
    kdf: KdfParams,
) -> anyhow::Result<SecurityQuestionsBundle> {
    if questions.len() < 2 || questions.len() > 3 || questions.len() != answers.len() {
        return Err(anyhow!("Must provide matching 2-3 security questions and answers"));
    }
    let clean_questions: Vec<String> = questions.iter().map(|q| q.trim().to_string()).collect();
    for q in &clean_questions {
        if q.len() < 5 || q.len() > 200 {
            return Err(anyhow!("Each security question must be 5-200 characters"));
        }
    }
    let salt = csprng_bytes::<16>();
    let (qa_kek, qa_verify_hash_b64) = derive_qa_keys(answers, &salt, &kdf)?;
    let wrapped = aes_gcm_seal_raw(&qa_kek, dek, b"brex-secqa-dek-v1")?;
    Ok(SecurityQuestionsBundle {
        version: 1,
        key_id: key_id.to_string(),
        questions: clean_questions,
        kdf,
        qa_salt_b64: B64.encode(salt),
        qa_verify_hash_b64,
        qa_wrapped_dek_b64: B64.encode(&wrapped),
    })
}

/// Computes `qaVerifyHashB64` for `/v1/sync/secqa/verify` along with the unwrap key.
pub fn compute_secqa_verify_hash(
    answers: &[String],
    qa_salt_b64: &str,
    kdf: &KdfParams,
) -> anyhow::Result<(Zeroizing<[u8; 32]>, String)> {
    let salt = B64
        .decode(qa_salt_b64.trim())
        .context("Invalid security question salt")?;
    derive_qa_keys(answers, &salt, kdf)
}

/// Unwraps a vault DEK using `qaWrappedDekB64` and verified Security Question answers.
pub fn unwrap_dek_with_secqa(
    qa_wrapped_dek_b64: &str,
    qa_salt_b64: &str,
    kdf: &KdfParams,
    answers: &[String],
) -> anyhow::Result<Zeroizing<[u8; 32]>> {
    let (qa_kek, _) = compute_secqa_verify_hash(answers, qa_salt_b64, kdf)?;
    let wrapped = B64
        .decode(qa_wrapped_dek_b64.trim())
        .context("Invalid wrapped security-question key")?;
    let raw = aes_gcm_open_raw(&qa_kek, &wrapped, b"brex-secqa-dek-v1")
        .map_err(|_| anyhow!("Incorrect security question answers"))?;
    let arr: [u8; 32] = raw
        .try_into()
        .map_err(|_| anyhow!("Invalid unwrapped DEK length"))?;
    Ok(Zeroizing::new(arr))
}
