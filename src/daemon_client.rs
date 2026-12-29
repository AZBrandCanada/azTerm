// src/daemon_client.rs
//
// GUI-side client for azterm-daemon. Supports authenticated & encrypted
// control and streaming channels when an App Password is configured.

use crate::daemon::{
    b64_decode, b64_encode, derive_conn_keys, read_enc_msg, write_enc_msg, Request, Response,
    SessionInfo, SshSpec, socket_path, PROTO_VERSION,
};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

pub struct DaemonClient {
    ctrl: Mutex<UnixStream>,
    auth_key: Mutex<Option<[u8; 32]>>,
    ctrl_conn_key: Mutex<Option<[u8; 32]>>,
}

pub struct AttachedSession {
    pub out_rx: Receiver<Vec<u8>>,
    pub in_tx: SyncSender<Vec<u8>>,
    pub resize_tx: SyncSender<(u16, u16)>,
    pub id: u64,
}

fn handshake_stream(
    s: &mut UnixStream,
    auth_key: Option<&[u8; 32]>,
) -> Result<Option<[u8; 32]>, bool> {
    // Returns Err(true) if proto version mismatch (should replace daemon),
    // Err(false) for transient/auth failure.
    write_enc_msg(s, &Request::Ping, None).map_err(|_| false)?;
    match read_enc_msg::<_, Response>(s, None) {
        Ok(Response::Pong {
            proto_version,
            auth_required,
            challenge_b64,
        }) => {
            if proto_version != PROTO_VERSION {
                eprintln!(
                    "[daemon_client] daemon speaks proto v{}, this client speaks v{} — will replace",
                    proto_version, PROTO_VERSION
                );
                return Err(true);
            }
            if !auth_required {
                return Ok(None);
            }
            let key = auth_key.ok_or(false)?;
            let challenge = challenge_b64
                .as_deref()
                .map(b64_decode)
                .unwrap_or_default();
            if challenge.is_empty() {
                return Err(false);
            }
            let (proof, conn_key) = derive_conn_keys(key, &challenge);
            write_enc_msg(
                s,
                &Request::Auth {
                    proof_b64: b64_encode(&proof),
                },
                None,
            )
            .map_err(|_| false)?;
            match read_enc_msg::<_, Response>(s, None) {
                Ok(Response::Ok) => Ok(Some(conn_key)),
                _ => Err(false),
            }
        }
        Ok(other) => {
            eprintln!("[daemon_client] unexpected Ping reply: {:?}", other);
            Err(false)
        }
        Err(e) => {
            eprintln!(
                "[daemon_client] Ping failed: {} — likely a pre-version daemon",
                e
            );
            Err(true)
        }
    }
}

impl DaemonClient {
    pub fn try_connect() -> Option<Self> {
        Self::try_connect_with_key(None).ok()
    }

    /// Returns Ok(client), Err(true) on protocol mismatch, Err(false) otherwise.
    pub fn try_connect_with_key(auth_key: Option<&[u8; 32]>) -> Result<Self, bool> {
        let path = socket_path();
        if !path.exists() {
            return Err(false);
        }
        let mut s = UnixStream::connect(&path).map_err(|_| false)?;
        s.set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(|_| false)?;
        s.set_write_timeout(Some(Duration::from_secs(2)))
            .map_err(|_| false)?;

        let conn_key = handshake_stream(&mut s, auth_key)?;

        s.set_read_timeout(None).map_err(|_| false)?;
        s.set_write_timeout(None).map_err(|_| false)?;

        Ok(Self {
            ctrl: Mutex::new(s),
            auth_key: Mutex::new(auth_key.copied()),
            ctrl_conn_key: Mutex::new(conn_key),
        })
    }

    fn send(&self, req: &Request) -> Option<Response> {
        let mut s = self.ctrl.lock().ok()?;
        let ck = *self.ctrl_conn_key.lock().ok()?;
        write_enc_msg(&mut *s, req, ck.as_ref()).ok()?;
        read_enc_msg::<_, Response>(&mut *s, ck.as_ref()).ok()
    }

    pub fn set_auth_key(&self, new_key: Option<&[u8; 32]>) -> bool {
        let key_b64 = new_key.map(|k| b64_encode(k));
        match self.send(&Request::SetAuthKey { key_b64 }) {
            Some(Response::Ok) => {
                if let Ok(mut guard) = self.auth_key.lock() {
                    *guard = new_key.copied();
                }
                true
            }
            _ => false,
        }
    }

    pub fn list(&self) -> Vec<SessionInfo> {
        match self.send(&Request::List) {
            Some(Response::Sessions(v)) => v,
            _ => Vec::new(),
        }
    }

    pub fn new_local(
        &self,
        id: u64,
        title: &str,
        cwd: Option<&str>,
        shell: &str,
        cols: u16,
        rows: u16,
    ) -> Result<(), String> {
        let req = Request::NewLocal {
            id,
            title: title.to_string(),
            cwd: cwd.map(String::from),
            shell: shell.to_string(),
            cols,
            rows,
        };
        match self.send(&req) {
            Some(Response::Ok) => Ok(()),
            Some(Response::Error(e)) => Err(e),
            _ => Err("no response from daemon".into()),
        }
    }

    pub fn new_ssh(
        &self,
        id: u64,
        title: &str,
        spec: SshSpec,
        cols: u16,
        rows: u16,
    ) -> Result<(), String> {
        let req = Request::NewSsh {
            id,
            title: title.to_string(),
            spec,
            cols,
            rows,
        };
        match self.send(&req) {
            Some(Response::Ok) => Ok(()),
            Some(Response::Error(e)) => Err(e),
            _ => Err("no response from daemon".into()),
        }
    }

    pub fn kill(&self, id: u64) {
        let _ = self.send(&Request::Kill { id });
    }

    pub fn shutdown(&self) {
        if let (Ok(mut s), Ok(ck)) = (self.ctrl.lock(), self.ctrl_conn_key.lock()) {
            let _ = write_enc_msg(&mut *s, &Request::Shutdown, ck.as_ref());
        }
    }

    pub fn attach(&self, id: u64, cols: u16, rows: u16) -> Result<AttachedSession, String> {
        let path = socket_path();
        let mut stream = UnixStream::connect(&path).map_err(|e| e.to_string())?;
        let auth_key = self
            .auth_key
            .lock()
            .map_err(|_| "lock poisoned".to_string())?
            .to_owned();
        let conn_key = handshake_stream(&mut stream, auth_key.as_ref())
            .map_err(|_| "daemon authentication failed".to_string())?;

        let mut write_stream = stream.try_clone().map_err(|e| e.to_string())?;
        let mut read_stream = stream;

        write_enc_msg(
            &mut write_stream,
            &Request::Attach { id, cols, rows },
            conn_key.as_ref(),
        )
        .map_err(|e| e.to_string())?;

        match read_enc_msg::<_, Response>(&mut read_stream, conn_key.as_ref()) {
            Ok(Response::Attached { .. }) => {}
            Ok(Response::Error(e)) => return Err(e),
            _ => return Err("attach handshake failed".into()),
        }

        let (out_tx, out_rx): (SyncSender<Vec<u8>>, Receiver<Vec<u8>>) = sync_channel(1024);
        let (in_tx, in_rx): (SyncSender<Vec<u8>>, Receiver<Vec<u8>>) = sync_channel(4096);
        let (rsz_tx, rsz_rx): (SyncSender<(u16, u16)>, Receiver<(u16, u16)>) = sync_channel(64);

        thread::spawn(move || loop {
            match read_enc_msg::<_, Response>(&mut read_stream, conn_key.as_ref()) {
                Ok(Response::Output { bytes_b64 }) => {
                    let bytes = b64_decode(&bytes_b64);
                    if out_tx.send(bytes).is_err() {
                        break;
                    }
                }
                Ok(Response::Closed) | Err(_) => {
                    let _ = out_tx.send(Vec::new());
                    break;
                }
                _ => {}
            }
        });

        thread::spawn(move || loop {
            match in_rx.recv_timeout(Duration::from_millis(20)) {
                Ok(bytes) => {
                    let b64 = b64_encode(&bytes);
                    if write_enc_msg(
                        &mut write_stream,
                        &Request::Input { bytes_b64: b64 },
                        conn_key.as_ref(),
                    )
                    .is_err()
                    {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            while let Ok((cols, rows)) = rsz_rx.try_recv() {
                if write_enc_msg(
                    &mut write_stream,
                    &Request::Resize { cols, rows },
                    conn_key.as_ref(),
                )
                .is_err()
                {
                    break;
                }
            }
        });

        Ok(AttachedSession {
            out_rx,
            in_tx,
            resize_tx: rsz_tx,
            id,
        })
    }
}

fn kill_stale_daemon() {
    let sock = socket_path();
    if !sock.exists() {
        return;
    }

    match UnixStream::connect(&sock) {
        Err(_) => {
            let _ = std::fs::remove_file(&sock);
            return;
        }
        Ok(probe) => {
            drop(probe);
        }
    }

    eprintln!("[daemon_client] replacing stale daemon (version mismatch or wedged)");

    let _ = std::process::Command::new("pkill")
        .args(["-TERM", "-f", "azterm.*--daemon"])
        .output();

    let deadline = std::time::Instant::now() + Duration::from_millis(800);
    while sock.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }

    if sock.exists() {
        eprintln!("[daemon_client] SIGTERM ignored, escalating to SIGKILL");
        let _ = std::process::Command::new("pkill")
            .args(["-KILL", "-f", "azterm.*--daemon"])
            .output();
        std::thread::sleep(Duration::from_millis(200));
        let _ = std::fs::remove_file(&sock);
    }
}

pub fn ensure_daemon_running() -> Option<DaemonClient> {
    ensure_daemon_running_with_key(None)
}

pub fn ensure_daemon_running_with_key(auth_key: Option<&[u8; 32]>) -> Option<DaemonClient> {
    for attempt in 0..3 {
        match DaemonClient::try_connect_with_key(auth_key) {
            Ok(c) => {
                if let Some(k) = auth_key {
                    let _ = c.set_auth_key(Some(k));
                }
                return Some(c);
            }
            Err(true) => break, // Protocol mismatch: replace immediately.
            Err(false) => {
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }

    kill_stale_daemon();

    let exe = std::env::current_exe().ok()?;

    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut cmd = Command::new(&exe);
    let _ = std::fs::remove_file("/tmp/azterm-daemon.log");
    let stderr_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("/tmp/azterm-daemon.log")
        .ok();
    cmd.arg("--daemon");
    if auth_key.is_some() {
        cmd.arg("--auth-stdin").stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.stdout(Stdio::null());
    if let Some(f) = stderr_file {
        cmd.stderr(f);
    } else {
        cmd.stderr(Stdio::null());
    }
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }

    let mut child = cmd.spawn().ok()?;
    if let Some(k) = auth_key {
        if let Some(mut stdin) = child.stdin.take() {
            let line = format!("{}\n", b64_encode(k));
            let _ = stdin.write_all(line.as_bytes());
            let _ = stdin.flush();
        }
    }

    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        if let Ok(c) = DaemonClient::try_connect_with_key(auth_key) {
            return Some(c);
        }
    }
    eprintln!("[daemon_client] timed out waiting for daemon to start");
    None
}