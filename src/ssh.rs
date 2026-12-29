// src/ssh.rs
use crate::db::Database;
use portable_pty::CommandBuilder;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SshAuthType {
    PasswordOrAgent,
    KeyFile(String),
    PastedKey { key_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SshKeyAlgorithm {
    Ed25519,
    Rsa4096,
    Ecdsa384,
    Ecdsa256,
}

impl SshKeyAlgorithm {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Ed25519 => "Ed25519 (Recommended, Fast & Secure)",
            Self::Rsa4096 => "RSA 4096-bit (Universal Compatibility)",
            Self::Ecdsa384 => "ECDSA 384-bit (NIST P-384)",
            Self::Ecdsa256 => "ECDSA 256-bit (NIST P-256)",
        }
    }

    pub fn prefix(&self) -> &'static str {
        match self {
            Self::Ed25519 => "id_ed25519",
            Self::Rsa4096 => "id_rsa",
            Self::Ecdsa384 => "id_ecdsa384",
            Self::Ecdsa256 => "id_ecdsa256",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: SshAuthType,
    pub requires_2fa: bool,
    pub group_tag: String,
}

impl SshProfile {
    pub fn new(name: &str, host: &str, port: u16, username: &str) -> Self {
        Self {
            id: format!("{}-{}-{}", host, port, username),
            name: name.to_string(),
            host: host.to_string(),
            port,
            username: username.to_string(),
            auth_type: SshAuthType::PasswordOrAgent,
            requires_2fa: true,
            group_tag: "Default".to_string(),
        }
    }

    pub fn to_command(&self) -> CommandBuilder {
        let socket_dir = SshStore::sockets_dir();
        let socket_path = socket_dir.join(format!("{}.sock", self.id));

        let mut cmd = CommandBuilder::new("ssh");

        // Resilient SSH keepalive & connection management
        cmd.arg("-o");
        cmd.arg("ControlMaster=auto");
        cmd.arg("-o");
        cmd.arg(format!("ControlPath={}", socket_path.to_string_lossy()));
        cmd.arg("-o");
        cmd.arg("ControlPersist=5m");
        cmd.arg("-o");
        cmd.arg("ServerAliveInterval=15");
        cmd.arg("-o");
        cmd.arg("ServerAliveCountMax=3");
        cmd.arg("-o");
        cmd.arg("ConnectTimeout=10");
        cmd.arg("-o");
        cmd.arg("TCPKeepAlive=yes");

        cmd.arg("-p");
        cmd.arg(self.port.to_string());

        match &self.auth_type {
            SshAuthType::KeyFile(path) => {
                if !path.trim().is_empty() {
                    SshStore::ensure_secure_permissions(path);
                    cmd.arg("-i");
                    cmd.arg(path.trim());
                }
            }
            SshAuthType::PastedKey { key_id } => {
                let key_path = SshStore::keys_dir().join(format!("{}.pem", key_id));
                if key_path.exists() {
                    SshStore::ensure_secure_permissions(&key_path.to_string_lossy());
                    cmd.arg("-i");
                    cmd.arg(key_path.to_string_lossy().to_string());
                }
            }
            SshAuthType::PasswordOrAgent => {}
        }

        cmd.arg(format!("{}@{}", self.username, self.host));
        cmd.env("TERM", "xterm-256color");
        cmd
    }
}

/// Where a keypair physically lives. AZTerm-managed keys are safe to
/// delete from inside the app; system keys under ~/.ssh are shared with
/// every other SSH client on the machine, so the delete flow warns
/// about that explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyLocation {
    Managed,    // ~/.config/azterm/keys/
    SystemSsh,  // ~/.ssh/
}

impl KeyLocation {
    pub fn short_label(&self) -> &'static str {
        match self {
            Self::Managed => "azterm",
            Self::SystemSsh => "~/.ssh",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SavedKeyEntry {
    pub file_name: String,
    pub priv_path: PathBuf,
    pub pub_key_content: Option<String>,
    pub location: KeyLocation,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SshStore {
    pub profiles: Vec<SshProfile>,
}

impl SshStore {
    pub fn base_dir() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".config/azterm")
    }

    fn ensure_dir_secure(dir: &Path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if dir.exists() {
                if let Ok(meta) = fs::metadata(dir) {
                    let mut perms = meta.permissions();
                    let mode = perms.mode() & 0o777;
                    if mode != 0o700 {
                        perms.set_mode(0o700);
                        let _ = fs::set_permissions(dir, perms);
                    }
                }
            }
        }
        #[cfg(not(unix))]
        {
            let _ = dir;
        }
    }

    pub fn keys_dir() -> PathBuf {
        let dir = Self::base_dir().join("keys");
        let _ = fs::create_dir_all(&dir);
        Self::ensure_dir_secure(&dir);
        dir
    }

    pub fn sockets_dir() -> PathBuf {
        let dir = Self::base_dir().join("sockets");
        let _ = fs::create_dir_all(&dir);
        Self::ensure_dir_secure(&dir);
        dir
    }

    pub fn cleanup_stale_socket(profile_id: &str) {
        let t0 = std::time::Instant::now();
        crate::dbg_log!("ssh_cleanup_stale begin profile={}", profile_id);
        let socket_path = Self::sockets_dir().join(format!("{}.sock", profile_id));
        if socket_path.exists() {
            let output = Command::new("ssh")
                .args([
                    "-O", "check",
                    "-o", &format!("ControlPath={}", socket_path.to_string_lossy()),
                    "dummy_check_target",
                ])
                .output();

            match output {
                Ok(out) if out.status.success() => {
                    // Socket is healthy and actively serving
                }
                _ => {
                    // Master process terminated or socket is dead; remove file
                    let _ = fs::remove_file(&socket_path);
                }
            }
        }
        crate::dbg_log!(
            "ssh_cleanup_stale end profile={} elapsed_ms={}",
            profile_id,
            t0.elapsed().as_millis()
        );
    }
pub fn cleanup_all_control_sockets() {
        let dir = Self::sockets_dir();
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("sock") {
                    let _ = Command::new("ssh")
                        .args([
                            "-O",
                            "exit",
                            "-o",
                            &format!("ControlPath={}", path.to_string_lossy()),
                            "dummy_exit_target",
                        ])
                        .output();
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
    pub fn ensure_secure_permissions(path_str: &str) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = Path::new(path_str);
            if p.exists() {
                if let Ok(meta) = fs::metadata(p) {
                    let mut perms = meta.permissions();
                    let mode = perms.mode() & 0o777;
                    if mode != 0o600 && mode != 0o400 {
                        perms.set_mode(0o600);
                        let _ = fs::set_permissions(p, perms);
                    }
                }
            }
        }
    }

    pub fn load() -> Self {
        if let Some(profiles) = Database::load_profiles() {
            Self { profiles }
        } else {
            let mut default_store = Self::default();
            default_store.profiles.push(SshProfile::new(
                "Localhost Test",
                "127.0.0.1",
                22,
                "root",
            ));
            default_store.save();
            default_store
        }
    }

    pub fn save(&self) {
        Database::save_profiles(&self.profiles);
    }

    /// The user's conventional SSH directory. Read-only from AZTerm's
    /// point of view — we list keys here, we never write to it, and
    /// deleting a key from here requires an explicit typed confirmation.
    pub fn system_ssh_dir() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".ssh")
    }

    /// Enumerate every loadable private key from both AZTerm-managed
    /// storage and the user's ~/.ssh. Managed keys sort first, then
    /// system keys, each group alphabetised.
    pub fn list_saved_keys() -> Vec<SavedKeyEntry> {
        let mut list = Self::scan_keys_in(&Self::keys_dir(), KeyLocation::Managed);
        list.extend(Self::scan_keys_in(&Self::system_ssh_dir(), KeyLocation::SystemSsh));
        list.sort_by(|a, b| {
            let order = |l: KeyLocation| match l {
                KeyLocation::Managed => 0,
                KeyLocation::SystemSsh => 1,
            };
            order(a.location)
                .cmp(&order(b.location))
                .then_with(|| a.file_name.cmp(&b.file_name))
        });
        list
    }

    fn scan_keys_in(dir: &Path, location: KeyLocation) -> Vec<SavedKeyEntry> {
        let mut list = Vec::new();
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return list,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            // Skip obvious non-keys without opening the file. Covers
            // ~/.ssh/{config, known_hosts, authorized_keys, *.pub, *.sock}
            // and anything hidden (.DS_Store, editor backups, ...).
            if file_name.starts_with('.') {
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("pub") || ext.eq_ignore_ascii_case("sock") {
                continue;
            }
            if matches!(
                file_name.as_str(),
                "config" | "known_hosts" | "known_hosts.old" | "authorized_keys"
            ) {
                continue;
            }

            // Content sniff: only list files whose first non-blank line
            // is a PEM private-key armor header. This is what stops us
            // from listing a random text file someone dropped into
            // ~/.ssh, and it matches the validation we now apply to
            // pasted keys.
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            if !Self::looks_like_private_key(&content) {
                continue;
            }

            let pub_path = dir.join(format!("{}.pub", file_name));
            let pub_content = fs::read_to_string(&pub_path).ok();

            list.push(SavedKeyEntry {
                file_name,
                priv_path: path,
                pub_key_content: pub_content,
                location,
            });
        }
        list
    }

    fn is_single_normal_filename(name: &str) -> bool {
        if name.is_empty() || name == "." || name == ".." {
            return false;
        }
        let mut comps = Path::new(name).components();
        matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
    }

    /// Real-time safe sanitization for key identifier names.
    /// Converts spaces to `_` and strips path separators / special chars
    /// while preserving trailing `_` while the user is actively typing.
    pub fn sanitize_key_name(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        for c in raw.chars() {
            if c == ' ' {
                out.push('_');
            } else if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                out.push(c);
            }
        }
        while out.starts_with('-') {
            out.remove(0);
        }
        out
    }

    /// Sanitize a pasted key's `key_id` without breaking existing host_port
    /// characters (`.`, `:`, `-`, `_`) used by backwards-compatible profiles.
    pub fn sanitize_key_id(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        for c in raw.chars() {
            if c == '/' || c == '\\' || c == '\0' || c.is_control() {
                out.push('_');
            } else {
                out.push(c);
            }
        }
        while out.contains("..") {
            out = out.replace("..", "_");
        }
        let trimmed = out.trim_matches(|c: char| c == '.' || c == '-' || c.is_whitespace());
        if trimmed.is_empty() {
            "pasted_key".to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn random_hex_6() -> String {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        #[cfg(unix)]
        {
            use std::io::Read;
            if let Ok(mut f) = fs::File::open("/dev/urandom") {
                let mut buf = [0u8; 3];
                if f.read_exact(&mut buf).is_ok() {
                    return format!("{:02x}{:02x}{:02x}", buf[0], buf[1], buf[2]);
                }
            }
        }

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let pid = std::process::id() as u64;
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let mixed = nanos ^ pid.rotate_left(17) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        format!("{:06x}", mixed & 0x00FF_FFFF)
    }

    pub fn generate_random_key_name() -> String {
        let dir = Self::keys_dir();
        for _ in 0..8 {
            let candidate = format!("key_{}", Self::random_hex_6());
            let exists_any = [
                SshKeyAlgorithm::Ed25519,
                SshKeyAlgorithm::Rsa4096,
                SshKeyAlgorithm::Ecdsa384,
                SshKeyAlgorithm::Ecdsa256,
            ]
            .iter()
            .any(|algo| dir.join(format!("{}_{}", algo.prefix(), candidate)).exists());
            if !exists_any {
                return candidate;
            }
        }
        format!("key_{}", Self::random_hex_6())
    }

    pub fn preview_key_filename(name: &str, algo: SshKeyAlgorithm) -> Option<String> {
        let clean = Self::sanitize_key_name(name)
            .trim_matches(|c| c == '_' || c == '-')
            .to_string();
        if clean.is_empty() {
            None
        } else {
            Some(format!("{}_{}", algo.prefix(), clean))
        }
    }

    pub fn key_exists(name: &str, algo: SshKeyAlgorithm) -> Option<(String, PathBuf)> {
        let file_name = Self::preview_key_filename(name, algo)?;
        let dir = Self::keys_dir();
        let priv_path = dir.join(&file_name);
        let pub_path = dir.join(format!("{}.pub", file_name));
        if priv_path.exists() || pub_path.exists() {
            Some((file_name, priv_path))
        } else {
            None
        }
    }

    /// Delete a managed keypair from ~/.config/azterm/keys/.
    /// Deliberately does NOT touch ~/.ssh — the caller must use
    /// delete_system_key() for that, and only after typed confirmation.
    pub fn delete_key_files(file_name: &str) {
        if !Self::is_single_normal_filename(file_name) {
            return;
        }
        let dir = Self::keys_dir();
        let priv_path = dir.join(file_name);
        let pub_path = dir.join(format!("{}.pub", file_name));
        let _ = fs::remove_file(&priv_path);
        let _ = fs::remove_file(&pub_path);
    }

    /// Delete a keypair from the user's ~/.ssh. This is a destructive
    /// action against the system SSH install — every other client on
    /// the machine loses the key too. Callers must gate this behind
    /// an explicit typed confirmation.
    pub fn delete_system_key(file_name: &str) {
        if !Self::is_single_normal_filename(file_name) {
            return;
        }
        let dir = Self::system_ssh_dir();
        let priv_path = dir.join(file_name);
        let pub_path = dir.join(format!("{}.pub", file_name));
        let _ = fs::remove_file(&priv_path);
        let _ = fs::remove_file(&pub_path);
    }

    /// Location-aware delete. Routes to the right directory.
    pub fn delete_key_at(location: KeyLocation, file_name: &str) {
        match location {
            KeyLocation::Managed => Self::delete_key_files(file_name),
            KeyLocation::SystemSsh => Self::delete_system_key(file_name),
        }
    }

    /// Does `s` plausibly look like an armored PEM private key?
    /// Used to reject obvious paste mistakes (a public key, a shell
    /// transcript, a PuTTY .ppk, markdown junk) before we write a
    /// file that ssh will later reject with "invalid format".
    pub fn looks_like_private_key(s: &str) -> bool {
        let t = s.trim_start_matches('\u{FEFF}').trim_start();
        // Accept both modern OpenSSH armor and legacy RSA/EC/DSA armor.
        t.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----")
            || t.starts_with("-----BEGIN RSA PRIVATE KEY-----")
            || t.starts_with("-----BEGIN EC PRIVATE KEY-----")
            || t.starts_with("-----BEGIN DSA PRIVATE KEY-----")
            || t.starts_with("-----BEGIN PRIVATE KEY-----")
            || t.starts_with("-----BEGIN ENCRYPTED PRIVATE KEY-----")
    }

    /// Normalize a pasted key so OpenSSH's PEM parser accepts it.
    ///
    /// Handles the damage that a plain clipboard paste actually
    /// introduces in the wild:
    ///   * Windows / browser CRLF inside the body (ssh 8.x rejects
    ///     stray CRs in the base64 payload);
    ///   * a leading UTF-8 BOM from certain web pages (Rust's
    ///     str::trim does NOT strip U+FEFF);
    ///   * markdown ``` or ~~~ fences when copying from docs;
    ///   * a missing trailing newline (ssh-keygen always emits one).
    pub fn normalize_pasted_key(raw: &str) -> String {
        // 1. Strip BOM, then optional markdown fence.
        let mut s = raw.trim_start_matches('\u{FEFF}').trim();

        for fence in ["```", "~~~"] {
            if s.starts_with(fence) {
                if let Some(rest) = s.strip_prefix(fence) {
                    // Drop the remainder of the opening line (may be
                    // a language tag, e.g. ```openssh).
                    let body = rest.split_once('\n').map(|(_, b)| b).unwrap_or(rest);
                    if let Some(idx) = body.rfind(fence) {
                        s = body[..idx].trim();
                    } else {
                        s = body.trim();
                    }
                }
                break;
            }
        }

        // 2. Line endings: CRLF -> LF, lone CR -> LF.
        let mut out = String::with_capacity(s.len() + 1);
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\r' {
                out.push('\n');
                if it.peek() == Some(&'\n') {
                    it.next();
                }
            } else {
                out.push(c);
            }
        }

        // 3. Trailing newline. ssh tolerates its absence, but every
        //    ssh-keygen output ends with one, and some tooling (and
        //    any user who later `cat`s the file) expects it.
        if !out.ends_with('\n') {
            out.push('\n');
        }

        out
    }

    pub fn save_pasted_key(key_id: &str, content: &str) -> std::io::Result<PathBuf> {
        let dir = Self::keys_dir();
        let safe_id = Self::sanitize_key_id(key_id);
        let pem_name = format!("{}.pem", safe_id);
        if !Self::is_single_normal_filename(&pem_name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Invalid key identifier",
            ));
        }
        let key_file = dir.join(pem_name);

        let normalized = Self::normalize_pasted_key(content);

        if !Self::looks_like_private_key(&normalized) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Pasted text does not look like a PEM private key \
                 (expected a -----BEGIN ... PRIVATE KEY----- header)",
            ));
        }

        crate::dbg_log!(
            "save_pasted_key key_id={} raw_len={} normalized_len={} lines={}",
            safe_id,
            content.len(),
            normalized.len(),
            normalized.lines().count()
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut f = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&key_file)?;
            f.write_all(normalized.as_bytes())?;
            f.sync_all()?;

            let meta = fs::metadata(&key_file)?;
            let mut perms = meta.permissions();
            if (perms.mode() & 0o777) != 0o600 {
                perms.set_mode(0o600);
                fs::set_permissions(&key_file, perms)?;
            }
        }

        #[cfg(not(unix))]
        {
            let mut f = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&key_file)?;
            f.write_all(normalized.as_bytes())?;
            f.sync_all()?;
        }

        Ok(key_file)
    }

    /// Backwards-compatible wrapper (passphrase-less, default comment, no silent overwrite).
    pub fn generate_keypair(name: &str, algo: SshKeyAlgorithm) -> Result<(String, String), String> {
        Self::generate_keypair_with_options(name, algo, "", None, false)
    }

    pub fn generate_keypair_with_options(
        name: &str,
        algo: SshKeyAlgorithm,
        passphrase: &str,
        comment: Option<&str>,
        overwrite: bool,
    ) -> Result<(String, String), String> {
        let clean_name = Self::sanitize_key_name(name)
            .trim_matches(|c| c == '_' || c == '-')
            .to_string();
        if clean_name.is_empty() {
            return Err("Key identifier name cannot be empty".to_string());
        }

        if passphrase.contains('\0') || passphrase.contains('\n') || passphrase.contains('\r') {
            return Err("Passphrase cannot contain newlines or null characters".to_string());
        }

        let dir = Self::keys_dir();
        let key_file_name = format!("{}_{}", algo.prefix(), clean_name);
        if !Self::is_single_normal_filename(&key_file_name) {
            return Err("Invalid key identifier name".to_string());
        }

        let key_path = dir.join(&key_file_name);
        let pub_path = dir.join(format!("{}.pub", key_file_name));

        if key_path.exists() || pub_path.exists() {
            if !overwrite {
                return Err(format!(
                    "Key '{}' already exists. Confirm replacement to overwrite it.",
                    key_file_name
                ));
            }
            if key_path.exists() {
                fs::remove_file(&key_path)
                    .map_err(|e| format!("Failed to remove existing private key: {}", e))?;
            }
            if pub_path.exists() {
                fs::remove_file(&pub_path)
                    .map_err(|e| format!("Failed to remove existing public key: {}", e))?;
            }
        }

        let clean_comment = comment
            .map(|c| {
                c.chars()
                    .filter(|ch| *ch != '\0' && *ch != '\n' && *ch != '\r')
                    .collect::<String>()
                    .trim()
                    .to_string()
            })
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| format!("azterm-{}", clean_name));

        let mut cmd = Command::new("ssh-keygen");
        match algo {
            SshKeyAlgorithm::Ed25519 => {
                cmd.arg("-t").arg("ed25519");
            }
            SshKeyAlgorithm::Rsa4096 => {
                cmd.arg("-t").arg("rsa").arg("-b").arg("4096");
            }
            SshKeyAlgorithm::Ecdsa384 => {
                cmd.arg("-t").arg("ecdsa").arg("-b").arg("384");
            }
            SshKeyAlgorithm::Ecdsa256 => {
                cmd.arg("-t").arg("ecdsa").arg("-b").arg("256");
            }
        }

        if !passphrase.is_empty() {
            cmd.arg("-a").arg("32");
        }

        cmd.arg("-f")
            .arg(&key_path)
            .arg("-N")
            .arg(passphrase)
            .arg("-C")
            .arg(&clean_comment);

        let output = cmd
            .output()
            .map_err(|e| format!("Failed to execute ssh-keygen: {}", e))?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        Self::ensure_secure_permissions(&key_path.to_string_lossy());

        let pub_key = fs::read_to_string(&pub_path).map_err(|e| e.to_string())?;
        let priv_key_path = key_path.to_string_lossy().to_string();

        Ok((priv_key_path, pub_key))
    }
}
