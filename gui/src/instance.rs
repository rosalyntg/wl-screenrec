use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use crate::AppCommand;

pub fn default_socket_path() -> PathBuf {
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR")
        && !runtime_dir.trim().is_empty()
    {
        return PathBuf::from(runtime_dir).join("wl-screenrec-gui.sock");
    }
    let uid = unsafe { libc::geteuid() };
    PathBuf::from(format!("/tmp/wl-screenrec-gui-{uid}.sock"))
}

pub fn parse_cli_command<I, S>(args: I) -> AppCommand
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    for arg in args {
        match arg.as_ref() {
            "--toggle-record" => return AppCommand::ToggleRecord,
            "--start-replay" => return AppCommand::StartReplay,
            "--save-replay" => return AppCommand::SaveReplay,
            "--toggle-window" => return AppCommand::ToggleWindow,
            "--open-folder" => return AppCommand::OpenFolder,
            "--hide" => return AppCommand::HideWindow,
            "--quit" => return AppCommand::Quit,
            "--show" => return AppCommand::ShowWindow,
            _ => {}
        }
    }
    AppCommand::ShowWindow
}

fn encode_command(cmd: AppCommand) -> &'static str {
    match cmd {
        AppCommand::ShowWindow => "SHOW",
        AppCommand::HideWindow => "HIDE",
        AppCommand::ToggleWindow => "TOGGLE_WINDOW",
        AppCommand::ToggleRecord => "TOGGLE_RECORD",
        AppCommand::StartReplay => "START_REPLAY",
        AppCommand::SaveReplay => "SAVE_REPLAY",
        AppCommand::StartVirtualCam => "START_VCAM",
        AppCommand::StopRecording => "STOP",
        AppCommand::OpenFolder => "OPEN_FOLDER",
        AppCommand::Quit => "QUIT",
    }
}

fn decode_command(line: &str) -> Option<AppCommand> {
    match line.trim() {
        "SHOW" => Some(AppCommand::ShowWindow),
        "HIDE" => Some(AppCommand::HideWindow),
        "TOGGLE_WINDOW" => Some(AppCommand::ToggleWindow),
        "TOGGLE_RECORD" => Some(AppCommand::ToggleRecord),
        "START_REPLAY" => Some(AppCommand::StartReplay),
        "SAVE_REPLAY" => Some(AppCommand::SaveReplay),
        "START_VCAM" => Some(AppCommand::StartVirtualCam),
        "STOP" => Some(AppCommand::StopRecording),
        "OPEN_FOLDER" => Some(AppCommand::OpenFolder),
        "QUIT" => Some(AppCommand::Quit),
        _ => None,
    }
}

fn try_send_to_existing(path: &Path, cmd: AppCommand) -> bool {
    let Ok(mut stream) = UnixStream::connect(path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(350)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(350)));
    let wire = format!("{}\n", encode_command(cmd));
    if stream.write_all(wire.as_bytes()).is_err() {
        return false;
    }
    let _ = stream.flush();
    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    let _ = reader.read_line(&mut reply);
    true
}

pub struct SingleInstanceGuard {
    socket_path: PathBuf,
    shutdown: Arc<AtomicBool>,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        // Unblock the accept() thread if it is waiting.
        let _ = UnixStream::connect(&self.socket_path);
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

pub enum InstanceInit {
    ExistingActivated,
    Primary(Option<SingleInstanceGuard>),
}

pub fn acquire_or_signal(
    path: PathBuf,
    tx: mpsc::Sender<AppCommand>,
    cmd: AppCommand,
) -> InstanceInit {
    if try_send_to_existing(&path, cmd) {
        return InstanceInit::ExistingActivated;
    }

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::remove_file(&path);

    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
            if try_send_to_existing(&path, cmd) {
                return InstanceInit::ExistingActivated;
            }
            return InstanceInit::Primary(None);
        }
        Err(_) => return InstanceInit::Primary(None),
    };

    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_bg = Arc::clone(&shutdown);
    let _ = thread::Builder::new()
        .name("wlsr-ipc".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                if shutdown_bg.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(mut stream) = incoming else {
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                let mut line = String::new();
                {
                    let mut reader = BufReader::new(&stream);
                    if reader.read_line(&mut line).is_err() {
                        continue;
                    }
                }
                if let Some(parsed) = decode_command(&line) {
                    let _ = tx.send(parsed);
                    let _ = stream.write_all(b"OK\n");
                    let _ = stream.flush();
                }
            }
        });

    InstanceInit::Primary(Some(SingleInstanceGuard {
        socket_path: path,
        shutdown,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_roundtrip_all_commands() {
        for cmd in [
            AppCommand::ShowWindow,
            AppCommand::HideWindow,
            AppCommand::ToggleWindow,
            AppCommand::ToggleRecord,
            AppCommand::StartReplay,
            AppCommand::SaveReplay,
            AppCommand::StartVirtualCam,
            AppCommand::StopRecording,
            AppCommand::OpenFolder,
            AppCommand::Quit,
        ] {
            assert_eq!(decode_command(encode_command(cmd)), Some(cmd));
        }
    }

    #[test]
    fn cli_flag_parsing_defaults_to_show() {
        assert_eq!(parse_cli_command(Vec::<&str>::new()), AppCommand::ShowWindow);
        assert_eq!(
            parse_cli_command(["--toggle-record"]),
            AppCommand::ToggleRecord
        );
        assert_eq!(
            parse_cli_command(["--start-replay"]),
            AppCommand::StartReplay
        );
        assert_eq!(parse_cli_command(["--save-replay"]), AppCommand::SaveReplay);
        assert_eq!(
            parse_cli_command(["--toggle-window"]),
            AppCommand::ToggleWindow
        );
        assert_eq!(
            parse_cli_command(["--open-folder"]),
            AppCommand::OpenFolder
        );
        assert_eq!(parse_cli_command(["--quit"]), AppCommand::Quit);
    }

    #[test]
    fn second_instance_signals_primary_and_recovers_stale_socket() {
        let dir = std::env::temp_dir().join(format!(
            "wlsr-ipc-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let sock = dir.join("test.sock");

        // Create a stale socket file to verify automatic recovery.
        std::fs::write(&sock, b"stale").expect("write stale file");

        let (tx, rx) = mpsc::channel();
        let guard = match acquire_or_signal(sock.clone(), tx.clone(), AppCommand::ShowWindow) {
            InstanceInit::Primary(g) => g.expect("must bind primary socket"),
            InstanceInit::ExistingActivated => panic!("stale file should not count as active"),
        };

        // Second instance should signal the primary instead of binding.
        let (tx2, _rx2) = mpsc::channel();
        match acquire_or_signal(sock.clone(), tx2, AppCommand::ToggleRecord) {
            InstanceInit::ExistingActivated => {}
            InstanceInit::Primary(_) => panic!("second instance must activate primary"),
        }

        let received = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("primary must receive forwarded command");
        assert_eq!(received, AppCommand::ToggleRecord);

        drop(guard);
        assert!(!sock.exists(), "socket file must be removed on drop");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
