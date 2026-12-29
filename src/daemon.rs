// src/daemon.rs
//
// Shared protocol types for the azterm-daemon backend.
//
// Framing: every message is [u32 BE length][serde_json bytes]. The
// control channel carries Request/Response frames; after an Attach
// handshake, the same channel streams Response::Output frames one-way
// and accepts Request::Input / Request::Resize the other way.
//
// This file is compiled into BOTH the GUI binary (as `mod daemon`) and
// the daemon binary (via #[path] include). It must therefore not
// reference any other module in the crate — only serde + std.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_COLS: u16 = 120;
pub const DEFAULT_ROWS: u16 = 40;

/// Wire-protocol version. Bump this whenever the shape of `Request`
/// or `Response` changes in a way an older peer could misinterpret
/// (added field, reordered variant, new request the old daemon can't
/// handle, etc.).
///
/// The GUI checks this on connect. A daemon that reports a different
/// value is replaced: the GUI kills it and spawns a fresh one built
/// from the same binary. That costs any live sessions on the old
/// daemon, but it's a one-time hit per update — and it's far less
/// painful than the alternative, where the new GUI sends a request
/// the old daemon silently rejects and the user has no idea why.
///
/// History:
///   1  initial versioned protocol (SshSpec.profile_id, Shutdown)
///   2  unused — placeholder bump during daemon development
///   3  daemon no longer drops input or output bytes under
///      backpressure (try_send -> blocking send). Clients refuse
///      to attach to a v2 daemon: the fix is invisible on the
///      wire, so the only way to guarantee users get it is to
///      force a fresh daemon on next launch.
pub const PROTO_VERSION: u32 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: u64,
    pub title: String,
    /// "local" | "ssh"
    pub kind: String,
    /// cwd for local, profile-id for ssh
    pub target: String,
    pub cols: u16,
    pub rows: u16,
    pub alive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshSpec {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub identity_file: Option<String>,
    pub control_path: Option<String>,
    /// SSH profile id this session was launched from. Stored on the
    /// daemon so the GUI can re-associate live sessions with their
    /// profile after reattach (SFTP path sync, tab tooltips, etc.).
    #[serde(default)]
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Request {
    Ping,
    List,
    NewLocal {
        id: u64,
        title: String,
        cwd: Option<String>,
        shell: String,
        cols: u16,
        rows: u16,
    },
    NewSsh {
        id: u64,
        title: String,
        spec: SshSpec,
        cols: u16,
        rows: u16,
    },
    Kill {
        id: u64,
    },
    Attach {
        id: u64,
        cols: u16,
        rows: u16,
    },
    Input {
        /// base64-encoded raw PTY bytes
        bytes_b64: String,
    },
    Resize {
        cols: u16,
        rows: u16,
    },
    /// Authenticate connection using HMAC-SHA256(daemon_key, "azterm-auth" || challenge).
    Auth {
        proof_b64: String,
    },
    /// Update or clear the daemon's in-memory session key (over an already-authorized control socket).
    SetAuthKey {
        key_b64: Option<String>,
    },
    /// Kill every session and exit the daemon process. Sent by the GUI
    /// when the user turns off "Keep Sessions Running in Background".
    /// The daemon SIGHUPs every child, unlinks its socket, and calls
    /// std::process::exit(0) — the kernel releases the singleton flock
    /// automatically, so a later launch can start a fresh daemon.
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Response {
    /// Pong carries the daemon's wire-protocol version and auth challenge.
    Pong {
        proto_version: u32,
        #[serde(default)]
        auth_required: bool,
        #[serde(default)]
        challenge_b64: Option<String>,
    },
    Sessions(Vec<SessionInfo>),
    Attached { id: u64 },
    /// base64-encoded raw PTY bytes
    Output { bytes_b64: String },
    /// Session PTY closed.
    Closed,
    Ok,
    Error(String),
}

pub fn socket_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let dir = PathBuf::from(home).join(".config/azterm");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("daemon.sock")
}

// ---- minimal base64 (RFC 4648) --------------------------------------------
// We use base64 inside the JSON envelope because serde would otherwise
// serialize Vec<u8> as a JSON array of numbers — ~5x bloat on the wire.
// Terminal throughput is high enough that this matters.

pub fn b64_encode(data: &[u8]) -> String {
    const CHARS: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(CHARS[((n >> 18) & 63) as usize] as char);
        out.push(CHARS[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            CHARS[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            CHARS[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn b64_decode(s: &str) -> Vec<u8> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let mut buf = [0u32; 4];
    let mut len = 0;
    for &c in bytes {
        if c == b'=' {
            break;
        }
        if let Some(v) = val(c) {
            buf[len] = v;
            len += 1;
            if len == 4 {
                let n = (buf[0] << 18) | (buf[1] << 12) | (buf[2] << 6) | buf[3];
                out.push((n >> 16) as u8);
                out.push((n >> 8) as u8);
                out.push(n as u8);
                len = 0;
            }
        }
    }
    if len == 2 {
        let n = (buf[0] << 18) | (buf[1] << 12);
        out.push((n >> 16) as u8);
    } else if len == 3 {
        let n = (buf[0] << 18) | (buf[1] << 12) | (buf[2] << 6);
        out.push((n >> 16) as u8);
        out.push((n >> 8) as u8);
    }
    out
}

pub fn write_msg<W: std::io::Write, T: Serialize>(w: &mut W, msg: &T) -> std::io::Result<()> {
    let data = serde_json::to_vec(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    let len = data.len() as u32;
    w.write_all(&len.to_be_bytes())?;
    w.write_all(&data)?;
    w.flush()?;
    Ok(())
}

pub fn read_msg<R: std::io::Read, T: for<'a> Deserialize<'a>>(
    r: &mut R,
) -> std::io::Result<T> {
    let mut len_buf = [0u8; 4];
    r.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > 64 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    serde_json::from_slice(&buf)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}
// ---- Pure-Rust SHA-256, HMAC-SHA256, ChaCha20 & Encrypted Framing ----

pub fn random_bytes(out: &mut [u8]) {
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            if f.read_exact(out).is_ok() {
                return;
            }
        }
    }

    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let pid = std::process::id() as u64;
    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut seed = Vec::with_capacity(24);
    seed.extend_from_slice(&nanos.to_le_bytes());
    seed.extend_from_slice(&pid.to_le_bytes());
    seed.extend_from_slice(&seq.to_le_bytes());

    let mut pos = 0usize;
    let mut state = sha256(&seed);
    while pos < out.len() {
        let take = (out.len() - pos).min(32);
        out[pos..pos + take].copy_from_slice(&state[..take]);
        pos += take;
        state = sha256(&state);
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let digest = sha256(key);
        k_block[..32].copy_from_slice(&digest);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(64 + msg.len());
    for &b in &k_block {
        inner.push(b ^ 0x36);
    }
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    for i in 0..64 {
        outer[i] = k_block[i] ^ 0x5c;
    }
    outer[64..96].copy_from_slice(&inner_hash);
    sha256(&outer)
}

pub fn derive_conn_keys(daemon_key: &[u8; 32], challenge: &[u8]) -> ([u8; 32], [u8; 32]) {
    let mut proof_in = Vec::with_capacity(11 + challenge.len());
    proof_in.extend_from_slice(b"azterm-auth");
    proof_in.extend_from_slice(challenge);
    let proof = hmac_sha256(daemon_key, &proof_in);

    let mut conn_in = Vec::with_capacity(11 + challenge.len());
    conn_in.extend_from_slice(b"azterm-conn");
    conn_in.extend_from_slice(challenge);
    let conn_key = hmac_sha256(daemon_key, &conn_in);
    (proof, conn_key)
}

fn chacha20_xor(key: &[u8; 32], nonce: &[u8; 12], data: &mut [u8]) {
    #[inline]
    fn qr(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        s[a] = s[a].wrapping_add(s[b]); s[d] = (s[d] ^ s[a]).rotate_left(16);
        s[c] = s[c].wrapping_add(s[d]); s[b] = (s[b] ^ s[c]).rotate_left(12);
        s[a] = s[a].wrapping_add(s[b]); s[d] = (s[d] ^ s[a]).rotate_left(8);
        s[c] = s[c].wrapping_add(s[d]); s[b] = (s[b] ^ s[c]).rotate_left(7);
    }

    let mut kw = [0u32; 8];
    for i in 0..8 {
        kw[i] = u32::from_le_bytes([key[i * 4], key[i * 4 + 1], key[i * 4 + 2], key[i * 4 + 3]]);
    }
    let nw = [
        u32::from_le_bytes([nonce[0], nonce[1], nonce[2], nonce[3]]),
        u32::from_le_bytes([nonce[4], nonce[5], nonce[6], nonce[7]]),
        u32::from_le_bytes([nonce[8], nonce[9], nonce[10], nonce[11]]),
    ];

    let mut counter = 1u32;
    for chunk in data.chunks_mut(64) {
        let init = [
            0x61707865, 0x3320646e, 0x79622d32, 0x6b206574,
            kw[0], kw[1], kw[2], kw[3],
            kw[4], kw[5], kw[6], kw[7],
            counter, nw[0], nw[1], nw[2],
        ];
        let mut s = init;
        for _ in 0..10 {
            qr(&mut s, 0, 4, 8, 12);
            qr(&mut s, 1, 5, 9, 13);
            qr(&mut s, 2, 6, 10, 14);
            qr(&mut s, 3, 7, 11, 15);
            qr(&mut s, 0, 5, 10, 15);
            qr(&mut s, 1, 6, 11, 12);
            qr(&mut s, 2, 7, 8, 13);
            qr(&mut s, 3, 4, 9, 14);
        }
        let mut ks = [0u8; 64];
        for i in 0..16 {
            let w = s[i].wrapping_add(init[i]).to_le_bytes();
            ks[i * 4..i * 4 + 4].copy_from_slice(&w);
        }
        for (b, k) in chunk.iter_mut().zip(ks.iter()) {
            *b ^= *k;
        }
        counter = counter.wrapping_add(1);
    }
}

pub fn seal_frame(conn_key: &[u8; 32], plaintext: &[u8]) -> Vec<u8> {
    let enc_key = hmac_sha256(conn_key, b"enc");
    let mac_key = hmac_sha256(conn_key, b"mac");
    let mut nonce = [0u8; 12];
    random_bytes(&mut nonce);

    let mut out = Vec::with_capacity(12 + plaintext.len() + 32);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(plaintext);
    chacha20_xor(&enc_key, &nonce, &mut out[12..]);
    let tag = hmac_sha256(&mac_key, &out);
    out.extend_from_slice(&tag);
    out
}

pub fn open_frame(conn_key: &[u8; 32], frame: &[u8]) -> Option<Vec<u8>> {
    if frame.len() < 44 {
        return None;
    }
    let mac_key = hmac_sha256(conn_key, b"mac");
    let split = frame.len() - 32;
    let expected_tag = hmac_sha256(&mac_key, &frame[..split]);
    if !constant_time_eq(&frame[split..], &expected_tag) {
        return None;
    }
    let enc_key = hmac_sha256(conn_key, b"enc");
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&frame[..12]);
    let mut plain = frame[12..split].to_vec();
    chacha20_xor(&enc_key, &nonce, &mut plain);
    Some(plain)
}

pub fn write_enc_msg<W: std::io::Write, T: Serialize>(
    w: &mut W,
    msg: &T,
    conn_key: Option<&[u8; 32]>,
) -> std::io::Result<()> {
    let plain = serde_json::to_vec(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    let payload = match conn_key {
        Some(k) => seal_frame(k, &plain),
        None => plain,
    };
    let len = payload.len() as u32;
    w.write_all(&len.to_be_bytes())?;
    w.write_all(&payload)?;
    w.flush()?;
    Ok(())
}

pub fn read_enc_msg<R: std::io::Read, T: for<'a> Deserialize<'a>>(
    r: &mut R,
    conn_key: Option<&[u8; 32]>,
) -> std::io::Result<T> {
    let mut len_buf = [0u8; 4];
    r.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > 64 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    let plain = match conn_key {
        Some(k) => open_frame(k, &buf).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "frame auth/decrypt failed")
        })?,
        None => buf,
    };
    serde_json::from_slice(&plain)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}