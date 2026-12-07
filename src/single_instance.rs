//! Per-user single-instance file lock and authenticated local loopback IPC wake-up.

use std::collections::hash_map::RandomState;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::logger;
use crate::prefs::config_dir;

const MAX_CONCURRENT_IPC_CLIENTS: usize = 8;
static ACTIVE_IPC_CLIENTS: AtomicUsize = AtomicUsize::new(0);

/// Keeps the OS exclusive lock file alive and cleans up the IPC port descriptor on exit.
pub struct SingleInstanceGuard {
    _lock_file: File,
    port_path: PathBuf,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_file(&self.port_path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                logger::warn(
                    "instance",
                    &format!("failed to remove {}: {err}", self.port_path.display()),
                );
            }
        }
    }
}

/// Outcome of probing the single-instance lock at process startup.
pub enum SingleInstanceStatus {
    /// This process owns the primary lock (or lock creation failed non-fatally and startup proceeds).
    Primary(Option<SingleInstanceGuard>),
    /// Another instance is already running and has been notified (unless `--minimized` was passed).
    Secondary,
}

struct IpcClientSlot;

impl IpcClientSlot {
    fn try_acquire() -> Option<Self> {
        let mut current = ACTIVE_IPC_CLIENTS.load(Ordering::Relaxed);
        while current < MAX_CONCURRENT_IPC_CLIENTS {
            match ACTIVE_IPC_CLIENTS.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Some(Self),
                Err(observed) => current = observed,
            }
        }
        None
    }
}

impl Drop for IpcClientSlot {
    fn drop(&mut self) {
        ACTIVE_IPC_CLIENTS.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Acquires the per-user single-instance lock in the Stroka config directory.
/// If another instance is already running and `notify_existing` is true, sends a `SHOW`
/// wake-up over authenticated local loopback IPC before returning [`SingleInstanceStatus::Secondary`].
#[must_use]
pub fn acquire_single_instance<F>(notify_existing: bool, on_wake: F) -> SingleInstanceStatus
where
    F: Fn() + Send + Sync + 'static,
{
    let dir = config_dir().unwrap_or_else(|| std::env::temp_dir().join("stroka"));
    acquire_single_instance_at(&dir, notify_existing, Arc::new(on_wake))
}

/// Acquires the single-instance lock inside a specific directory `dir`.
/// Exposed for integration testing against isolated temporary directories.
#[must_use]
pub fn acquire_single_instance_at(
    dir: &Path,
    notify_existing: bool,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) -> SingleInstanceStatus {
    if let Err(err) = fs::create_dir_all(dir) {
        logger::warn(
            "instance",
            &format!(
                "failed to create instance lock dir {}: {err}",
                dir.display()
            ),
        );
        return SingleInstanceStatus::Primary(None);
    }

    let lock_path = dir.join("instance.lock");
    let port_path = dir.join("instance.port");

    let lock_file = match OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
    {
        Ok(file) => file,
        Err(err) => {
            logger::warn(
                "instance",
                &format!("failed to open {}: {err}", lock_path.display()),
            );
            return SingleInstanceStatus::Primary(None);
        }
    };

    match lock_file.try_lock() {
        Ok(()) => {
            let guard = start_instance_ipc(lock_file, port_path, on_wake);
            SingleInstanceStatus::Primary(Some(guard))
        }
        Err(TryLockError::WouldBlock) => {
            if notify_existing {
                notify_running_instance(&port_path);
            }
            SingleInstanceStatus::Secondary
        }
        Err(TryLockError::Error(err)) => {
            logger::warn("instance", &format!("try_lock failed: {err}"));
            SingleInstanceStatus::Primary(None)
        }
    }
}

fn start_instance_ipc(
    lock_file: File,
    port_path: PathBuf,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) -> SingleInstanceGuard {
    let listener = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(listener) => listener,
        Err(err) => {
            logger::warn("instance", &format!("failed to bind IPC listener: {err}"));
            return SingleInstanceGuard {
                _lock_file: lock_file,
                port_path,
            };
        }
    };

    let addr = match listener.local_addr() {
        Ok(addr) => addr,
        Err(err) => {
            logger::warn(
                "instance",
                &format!("failed to query IPC listener address: {err}"),
            );
            return SingleInstanceGuard {
                _lock_file: lock_file,
                port_path,
            };
        }
    };

    let token = RandomState::new().build_hasher().finish();
    let payload = format!("{}:{token}", addr.port());
    if let Err(err) = write_port_file(&port_path, &payload) {
        logger::warn(
            "instance",
            &format!("failed to write {}: {err}", port_path.display()),
        );
    }

    let expected_cmd: Arc<str> = Arc::from(format!("SHOW {token}"));
    if let Err(err) = thread::Builder::new()
        .name("stroka-ipc".to_owned())
        .spawn(move || {
            for stream_res in listener.incoming() {
                let stream = match stream_res {
                    Ok(stream) => stream,
                    Err(err) => {
                        logger::warn("instance", &format!("IPC accept error: {err}"));
                        continue;
                    }
                };
                let Some(slot) = IpcClientSlot::try_acquire() else {
                    logger::warn(
                        "instance",
                        "dropping IPC connection: too many concurrent clients",
                    );
                    continue;
                };
                let cmd = Arc::clone(&expected_cmd);
                let wake = Arc::clone(&on_wake);
                if let Err(err) = thread::Builder::new()
                    .name("stroka-ipc-client".to_owned())
                    .spawn(move || {
                        let _slot = slot;
                        handle_ipc_client(stream, &cmd, wake.as_ref());
                    })
                {
                    logger::warn(
                        "instance",
                        &format!("failed to spawn IPC client worker: {err}"),
                    );
                }
            }
        })
    {
        logger::warn(
            "instance",
            &format!("failed to spawn IPC accept thread: {err}"),
        );
    }

    SingleInstanceGuard {
        _lock_file: lock_file,
        port_path,
    }
}

fn handle_ipc_client(
    mut stream: TcpStream,
    expected_cmd: &str,
    on_wake: &(dyn Fn() + Send + Sync),
) {
    if let Err(err) = stream.set_read_timeout(Some(Duration::from_millis(250))) {
        logger::warn(
            "instance",
            &format!("failed to set IPC read timeout: {err}"),
        );
    }
    if let Err(err) = stream.set_write_timeout(Some(Duration::from_millis(250))) {
        logger::warn(
            "instance",
            &format!("failed to set IPC write timeout: {err}"),
        );
    }
    let mut buf = [0u8; 128];
    let n = match stream.read(&mut buf) {
        Ok(n) => n,
        Err(err) => {
            logger::warn("instance", &format!("IPC read error: {err}"));
            return;
        }
    };
    let Ok(text) = std::str::from_utf8(&buf[..n]) else {
        logger::warn("instance", "ignoring non-UTF-8 IPC command");
        return;
    };
    let trimmed = text.trim();
    if trimmed == expected_cmd {
        logger::debug(
            "instance",
            "received SHOW wake command from secondary instance",
        );
        on_wake();
        if let Err(err) = stream.write_all(b"OK\n") {
            logger::warn("instance", &format!("failed to write IPC ACK: {err}"));
        }
    } else if !trimmed.is_empty() {
        logger::warn("instance", "rejected IPC command with mismatched token");
    }
}

fn write_port_file(port_path: &Path, payload: &str) -> std::io::Result<()> {
    let tmp_path = port_path.with_extension("port.tmp");
    let mut opts = OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&tmp_path)?;
    file.write_all(payload.as_bytes())?;
    drop(file);
    if let Err(first_err) = fs::rename(&tmp_path, port_path) {
        if let Err(rm_err) = fs::remove_file(port_path) {
            if rm_err.kind() != std::io::ErrorKind::NotFound {
                logger::warn(
                    "instance",
                    &format!(
                        "failed to replace {} after rename error ({first_err}): {rm_err}",
                        port_path.display()
                    ),
                );
            }
        }
        fs::rename(&tmp_path, port_path)?;
    }
    Ok(())
}

fn notify_running_instance(port_path: &Path) {
    let mut last_reason = String::from("no response");
    for _ in 0..10 {
        match fs::read_to_string(port_path) {
            Ok(raw) => {
                if let Some((port_str, token_str)) = raw.trim().split_once(':') {
                    match port_str.parse::<u16>() {
                        Ok(port) => {
                            let addr = SocketAddr::from(([127, 0, 0, 1], port));
                            match TcpStream::connect_timeout(&addr, Duration::from_millis(250)) {
                                Ok(mut stream) => {
                                    if let Err(err) =
                                        stream.set_read_timeout(Some(Duration::from_millis(250)))
                                    {
                                        logger::warn(
                                            "instance",
                                            &format!("IPC client read timeout setup failed: {err}"),
                                        );
                                    }
                                    if let Err(err) =
                                        stream.set_write_timeout(Some(Duration::from_millis(250)))
                                    {
                                        logger::warn(
                                            "instance",
                                            &format!(
                                                "IPC client write timeout setup failed: {err}"
                                            ),
                                        );
                                    }
                                    match stream.write_all(format!("SHOW {token_str}\n").as_bytes())
                                    {
                                        Ok(()) => {
                                            let mut ack = [0u8; 16];
                                            match stream.read(&mut ack) {
                                                Ok(n) if ack[..n].starts_with(b"OK") => {
                                                    logger::debug(
                                                        "instance",
                                                        "Woke running Stroka instance over IPC",
                                                    );
                                                    return;
                                                }
                                                Ok(_) => {
                                                    "missing IPC OK ACK"
                                                        .clone_into(&mut last_reason);
                                                }
                                                Err(err) => {
                                                    last_reason = format!("IPC read failed: {err}");
                                                }
                                            }
                                        }
                                        Err(err) => {
                                            last_reason = format!("IPC write failed: {err}");
                                        }
                                    }
                                }
                                Err(err) => {
                                    last_reason = format!("IPC connect to {addr} failed: {err}");
                                }
                            }
                        }
                        Err(err) => {
                            last_reason = format!("invalid IPC port: {err}");
                        }
                    }
                } else {
                    "malformed instance.port contents".clone_into(&mut last_reason);
                }
            }
            Err(err) => {
                last_reason = format!("failed to read {}: {err}", port_path.display());
            }
        }
        thread::sleep(Duration::from_millis(30));
    }
    logger::error(
        "instance",
        &format!(
            "Failed to wake running instance via {}: {last_reason}",
            port_path.display()
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_lock_blocks_second_process_until_dropped() -> Result<(), &'static str> {
        let dir = std::env::temp_dir().join(format!(
            "stroka_single_instance_test_{}_{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));

        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let first = acquire_single_instance_at(&dir, false, Arc::clone(&wake));
        let SingleInstanceStatus::Primary(Some(guard)) = first else {
            let _ = fs::remove_dir_all(&dir);
            return Err("expected primary lock acquisition");
        };

        assert!(matches!(
            acquire_single_instance_at(&dir, true, Arc::clone(&wake)),
            SingleInstanceStatus::Secondary
        ));

        drop(guard);
        assert!(matches!(
            acquire_single_instance_at(&dir, false, wake),
            SingleInstanceStatus::Primary(Some(_))
        ));

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn ipc_validates_token_and_invokes_wake_callback() -> Result<(), &'static str> {
        let dir = std::env::temp_dir().join(format!(
            "stroka_ipc_token_test_{}_{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));

        let wake_count = Arc::new(AtomicUsize::new(0));
        let wake_counter = Arc::clone(&wake_count);
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            wake_counter.fetch_add(1, Ordering::AcqRel);
        });

        let SingleInstanceStatus::Primary(Some(guard)) =
            acquire_single_instance_at(&dir, false, Arc::clone(&wake))
        else {
            let _ = fs::remove_dir_all(&dir);
            return Err("expected primary lock acquisition");
        };

        let port_file = dir.join("instance.port");
        let raw = fs::read_to_string(&port_file).map_err(|_| "read instance.port")?;
        let (port_str, _token) = raw.trim().split_once(':').ok_or("parse port:token")?;
        let port: u16 = port_str.parse().map_err(|_| "parse port")?;

        // Invalid token is rejected without ACK or callback invocation.
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let mut bad_stream =
            TcpStream::connect_timeout(&addr, Duration::from_millis(250)).map_err(|_| "connect")?;
        let _ = bad_stream.set_read_timeout(Some(Duration::from_millis(250)));
        bad_stream
            .write_all(b"SHOW wrong_token\n")
            .map_err(|_| "write bad token")?;
        let mut ack = [0u8; 16];
        let n = bad_stream.read(&mut ack).unwrap_or(0);
        assert_eq!(n, 0);
        assert_eq!(wake_count.load(Ordering::Acquire), 0);

        // Secondary wake-up with valid token succeeds and invokes wake callback.
        assert!(matches!(
            acquire_single_instance_at(&dir, true, wake),
            SingleInstanceStatus::Secondary
        ));
        assert_eq!(wake_count.load(Ordering::Acquire), 1);

        drop(guard);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
