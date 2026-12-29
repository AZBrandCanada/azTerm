// src/security.rs
use crate::daemon::{b64_decode, b64_encode, constant_time_eq, hmac_sha256, random_bytes};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

pub const PBKDF2_ITERATIONS: u32 = 200_000;

pub fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut block_in = Vec::with_capacity(salt.len() + 4);
    block_in.extend_from_slice(salt);
    block_in.extend_from_slice(&1u32.to_be_bytes());

    let mut u = hmac_sha256(password, &block_in);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            t[i] ^= u[i];
        }
    }
    t
}

/// Derives two domain-separated 32-byte keys from the password + salt:
///   0: `auth_verifier` (stored in azterm.db to check password)
///   1: `daemon_key`    (kept in RAM to authenticate/encrypt daemon.sock)
fn derive_subkeys(password: &str, salt: &[u8; 16]) -> ([u8; 32], [u8; 32]) {
    let master = pbkdf2_hmac_sha256(password.as_bytes(), salt, PBKDF2_ITERATIONS);
    let auth_verifier = hmac_sha256(&master, b"azterm-app-auth-v1");
    let daemon_key = hmac_sha256(&master, b"azterm-daemon-key-v1");
    (auth_verifier, daemon_key)
}

/// Returns `(salt_b64, verifier_b64, daemon_key)`.
pub fn create_password_credentials(password: &str) -> (String, String, [u8; 32]) {
    let mut salt = [0u8; 16];
    random_bytes(&mut salt);
    let (verifier, daemon_key) = derive_subkeys(password, &salt);
    (b64_encode(&salt), b64_encode(&verifier), daemon_key)
}

/// Verifies `password` against stored base64 salt & verifier.
/// Returns `Some(daemon_key)` on success.
pub fn verify_password(password: &str, salt_b64: &str, verifier_b64: &str) -> Option<[u8; 32]> {
    let salt_vec = b64_decode(salt_b64);
    let expected = b64_decode(verifier_b64);
    if salt_vec.len() != 16 || expected.len() != 32 {
        return None;
    }
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&salt_vec);
    let (verifier, daemon_key) = derive_subkeys(password, &salt);
    if constant_time_eq(&verifier, &expected) {
        Some(daemon_key)
    } else {
        None
    }
}

/// Current OS boot identifier (changes on every reboot).
pub fn current_boot_id() -> String {
    #[cfg(target_os = "linux")]
    if let Ok(id) = fs::read_to_string("/proc/sys/kernel/random/boot_id") {
        let t = id.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }

    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("sysctl")
        .args(["-n", "kern.boottime"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }

    String::new()
}

fn runtime_token_path() -> PathBuf {
    if let Ok(rt) = std::env::var("XDG_RUNTIME_DIR") {
        if !rt.trim().is_empty() {
            return PathBuf::from(rt).join("azterm-session.tok");
        }
    }
    #[cfg(unix)]
    {
        let uid = unsafe { libc::geteuid() };
        PathBuf::from(format!("/tmp/azterm-session-{}.tok", uid))
    }
    #[cfg(not(unix))]
    {
        std::env::temp_dir().join("azterm-session.tok")
    }
}

/// Only used in `RebootOnly` mode when unlocked so reopening in the same boot
/// can reattach to an encrypted daemon without re-prompting.
/// Cleared automatically on `Lock Now`, timeout, `EveryOpen` mode, or reboot.
pub fn write_runtime_daemon_key(key: &[u8; 32]) {
    let path = runtime_token_path();
    let encoded = b64_encode(key);

    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        if let Ok(mut f) = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
        {
            let _ = f.write_all(encoded.as_bytes());
        }
        if let Ok(meta) = fs::metadata(&path) {
            let mut perms = meta.permissions();
            if (perms.mode() & 0o777) != 0o600 {
                perms.set_mode(0o600);
                let _ = fs::set_permissions(&path, perms);
            }
        }
    }

    #[cfg(not(unix))]
    {
        if let Ok(mut f) = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
        {
            let _ = f.write_all(encoded.as_bytes());
        }
    }
}

pub fn read_runtime_daemon_key() -> Option<[u8; 32]> {
    let path = runtime_token_path();
    let raw = fs::read_to_string(path).ok()?;
    let bytes = b64_decode(raw.trim());
    if bytes.len() != 32 {
        return None;
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    Some(key)
}

pub fn clear_runtime_daemon_key() {
    let _ = fs::remove_file(runtime_token_path());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::{open_frame, seal_frame, sha256};

    #[test]
    fn sha256_nist_abc() {
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hmac_rfc4231_tc1() {
        let key = [0x0bu8; 20];
        let mac = hmac_sha256(&key, b"Hi There");
        let hex: String = mac.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(
            hex,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn password_and_frame_roundtrip() {
        let (salt, verifier, dk1) = create_password_credentials("correct horse battery staple");
        let dk2 = verify_password("correct horse battery staple", &salt, &verifier).unwrap();
        assert_eq!(dk1, dk2);
        assert!(verify_password("wrong", &salt, &verifier).is_none());

        let mut sealed = seal_frame(&dk1, b"hello ssh session");
        assert_eq!(open_frame(&dk1, &sealed).unwrap(), b"hello ssh session");
        sealed[15] ^= 0xff;
        assert!(open_frame(&dk1, &sealed).is_none());
    }
}