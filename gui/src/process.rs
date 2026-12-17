use std::{
    collections::VecDeque,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Instant,
};

use anyhow::{Context, Result, bail};
use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};

use crate::{
    camera::{CameraCaptureHandle, CameraOverlaySettings, composite_camera_overlay},
    config::{AudioCaptureMode, CompletionShell, RecorderConfig},
    probe::{
        ActiveAudioApp, probe_active_audio_apps, resolve_live_desktop_monitor,
        resolve_live_mic_source, resolve_wl_screenrec_binary,
    },
};

const MAX_LOG_LINES: usize = 500;
static MIX_SINK_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingState {
    Idle,
    BufferingHistory,
    Recording,
    Stopping,
    Compositing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    System,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub level: LogLevel,
    pub text: String,
}

#[derive(Debug)]
struct SharedTelemetry {
    fps: Option<u32>,
    logs: VecDeque<LogEntry>,
    flushed_history: bool,
    exited: Option<i32>,
    last_stderr_error: Option<String>,
}

impl Default for SharedTelemetry {
    fn default() -> Self {
        Self {
            fps: None,
            logs: VecDeque::with_capacity(MAX_LOG_LINES),
            flushed_history: false,
            exited: None,
            last_stderr_error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PollEvent {
    None,
    StateChanged,
    ExitedOk { file: String, size_bytes: Option<u64> },
    ExitedErr { code: i32, summary: String },
}

enum CompositeResult {
    Ok { file: String, size_bytes: Option<u64> },
    Fallback { file: String, size_bytes: Option<u64>, reason: String },
}

struct ActiveCameraComposite {
    cam_handle: CameraCaptureHandle,
    settings: CameraOverlaySettings,
    screen_tmp: PathBuf,
    final_path: PathBuf,
}

struct ActiveAudioMix {
    module_ids: Vec<String>,
    /// Fallback PulseAudio sink-input moves `(sink_input_id, original_sink)` to restore on stop.
    moved_inputs: Vec<(String, String)>,
}

impl ActiveAudioMix {
    fn setup(
        desktop_src: &str,
        mic_src: &str,
        include_mic: bool,
        selected_apps: Option<&[ActiveAudioApp]>,
    ) -> Result<(Self, String, String)> {
        let seq = MIX_SINK_SEQ.fetch_add(1, Ordering::Relaxed);
        let sink_name = format!("wl_screenrec_mix_{}_{seq}", std::process::id());
        let sink_id = pactl_load_module(&[
            "module-null-sink",
            &format!("sink_name={sink_name}"),
            "sink_properties=device.description=wl-screenrec-mix",
        ])?;
        let mut ids = vec![sink_id];
        let mut moved_inputs = Vec::new();
        let mut summary = String::new();

        if let Some(apps) = selected_apps {
            if apps.is_empty() {
                summary = "Per-app filter active (no selected apps currently playing)".into();
            } else {
                // Wait briefly for PipeWire to expose the new null-sink playback ports before pw-link.
                wait_for_pipewire_sink_ports(&sink_name);
                // Prefer PipeWire pw-link so speakers stay untouched; fall back to moving PulseAudio streams.
                let linked = link_pipewire_apps_to_sink(apps, &sink_name);
                if linked > 0 {
                    summary = format!(
                        "Routed {linked} PipeWire app port(s) from {} selected app(s)",
                        apps.len()
                    );
                } else {
                    if let Ok(lb_out) = pactl_load_module(&[
                        "module-loopback",
                        &format!("source={sink_name}.monitor"),
                        "latency_msec=20",
                    ]) {
                        ids.push(lb_out);
                    }
                    for app in apps {
                        for id in &app.sink_input_ids {
                            if Command::new("pactl")
                                .args(["move-sink-input", id, &sink_name])
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .status()
                                .is_ok_and(|s| s.success())
                                && !app.original_sink.is_empty()
                            {
                                moved_inputs.push((id.clone(), app.original_sink.clone()));
                            }
                        }
                    }
                    summary = format!(
                        "Routed {} PulseAudio stream(s) from {} selected app(s)",
                        moved_inputs.len(),
                        apps.len()
                    );
                }
            }
        } else if !desktop_src.trim().is_empty()
            && let Ok(id) = pactl_load_module(&[
                "module-loopback",
                &format!("source={}", desktop_src.trim()),
                &format!("sink={sink_name}"),
                "latency_msec=20",
            ])
        {
            ids.push(id);
            summary = "Mixing all desktop audio".into();
        }

        if include_mic {
            let mic_arg = if mic_src.trim().is_empty() || mic_src.trim() == "default" {
                None
            } else {
                Some(format!("source={}", mic_src.trim()))
            };
            let mut lb_args: Vec<&str> = vec!["module-loopback"];
            if let Some(ref s) = mic_arg {
                lb_args.push(s.as_str());
            }
            let sink_arg = format!("sink={sink_name}");
            lb_args.push(&sink_arg);
            lb_args.push("latency_msec=20");
            if let Ok(id) = pactl_load_module(&lb_args) {
                ids.push(id);
                if summary.is_empty() {
                    summary = "Mixing microphone".into();
                } else {
                    summary.push_str(" + microphone");
                }
            }
        }

        // PipeWire/Pulse needs a moment to expose wl_screenrec_mix.monitor before wl-screenrec opens it.
        thread::sleep(std::time::Duration::from_millis(120));

        Ok((
            Self {
                module_ids: ids,
                moved_inputs,
            },
            format!("{sink_name}.monitor"),
            summary,
        ))
    }

    fn teardown(&mut self) {
        for (input_id, orig_sink) in self.moved_inputs.drain(..) {
            let _ = Command::new("pactl")
                .args(["move-sink-input", &input_id, &orig_sink])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        for id in self.module_ids.drain(..).rev() {
            let _ = Command::new("pactl")
                .args(["unload-module", &id])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

fn wait_for_pipewire_sink_ports(sink_name: &str) {
    let needle = format!("{sink_name}:playback_FL");
    for _ in 0..10 {
        if let Ok(out) = Command::new("pw-link").arg("-i").output()
            && out.status.success()
            && String::from_utf8_lossy(&out.stdout).contains(&needle)
        {
            return;
        }
        thread::sleep(std::time::Duration::from_millis(25));
    }
}

fn link_pipewire_apps_to_sink(apps: &[ActiveAudioApp], sink_name: &str) -> usize {
    let Ok(out) = Command::new("pw-link").arg("-o").output() else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    let ports_text = String::from_utf8_lossy(&out.stdout);
    let mut linked = 0usize;

    for raw_port in ports_text.lines() {
        let port = raw_port.trim();
        let Some((node, port_name)) = port.split_once(':') else {
            continue;
        };
        if !port_name.starts_with("output_") {
            continue;
        }
        let node_lower = node.to_ascii_lowercase();
        let matched = apps.iter().any(|app| {
            let matches_node = !app.node_name.is_empty()
                && node_lower == app.node_name.to_ascii_lowercase();
            let matches_app = node_lower == app.app_name.to_ascii_lowercase()
                || node_lower.contains(&app.app_name.to_ascii_lowercase());
            let matches_bin = !app.binary.is_empty()
                && (node_lower == app.binary.to_ascii_lowercase()
                    || node_lower.contains(&app.binary.to_ascii_lowercase()));
            matches_node || matches_app || matches_bin
        });
        if !matched {
            continue;
        }

        let targets: Vec<String> = if port_name.ends_with("MONO") {
            vec![
                format!("{sink_name}:playback_FL"),
                format!("{sink_name}:playback_FR"),
            ]
        } else if port_name.ends_with("FR") || port_name.ends_with("_1") {
            vec![format!("{sink_name}:playback_FR")]
        } else {
            vec![format!("{sink_name}:playback_FL")]
        };

        for target_port in targets {
            if Command::new("pw-link")
                .args([port, &target_port])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
            {
                linked += 1;
            }
        }
    }
    linked
}

impl Drop for ActiveAudioMix {
    fn drop(&mut self) {
        self.teardown();
    }
}

fn pactl_load_module(args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("pactl");
    cmd.arg("load-module").args(args);
    let out = cmd.output().context("Failed to execute pactl load-module")?;
    if !out.status.success() {
        bail!(
            "pactl load-module failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if id.is_empty() {
        bail!("pactl load-module returned empty module ID");
    }
    Ok(id)
}

fn send_notification_dbus(title: &str, body: &str, icon: &str) -> bool {
    let Ok(conn) = zbus::blocking::Connection::session() else {
        return false;
    };
    let actions: Vec<&str> = Vec::new();
    let mut hints: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> =
        std::collections::HashMap::new();
    let _ = hints.insert("desktop-entry", zbus::zvariant::Value::from("wl-screenrec-gui"));
    let _ = hints.insert("category", zbus::zvariant::Value::from("transfer.complete"));

    conn.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(
            "WL ScreenRec",
            0u32,
            icon,
            title,
            body,
            actions,
            hints,
            -1i32,
        ),
    )
    .is_ok()
}

pub fn send_desktop_notification(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    let icon_arg = crate::installed_logo_path()
        .filter(|p| p.exists())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "wl-screenrec-gui".into());

    // Run on a helper thread so a slow/absent notification daemon never stalls the UI.
    thread::spawn(move || {
        if send_notification_dbus(&title, &body, &icon_arg) {
            return;
        }
        let _ = Command::new("notify-send")
            .args([
                "-a",
                "WL ScreenRec",
                "-i",
                &icon_arg,
                "-h",
                "string:desktop-entry:wl-screenrec-gui",
                &title,
                &body,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

pub fn open_with_xdg(path: &str) {
    let target = path.to_string();
    // Run on a helper thread so child processes are reaped and quick launcher failures fall back.
    thread::spawn(move || {
        let candidates: &[(&str, &[&str])] = &[
            ("xdg-open", &[target.as_str()]),
            ("gio", &["open", target.as_str()]),
            ("kioclient", &["exec", target.as_str()]),
            ("kioclient5", &["exec", target.as_str()]),
            ("kde-open", &[target.as_str()]),
            ("kde-open5", &[target.as_str()]),
            ("gnome-open", &[target.as_str()]),
        ];
        for (bin, args) in candidates {
            let started = Instant::now();
            match Command::new(bin)
                .args(*args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
            {
                Ok(status) if status.success() || started.elapsed().as_millis() >= 1500 => return,
                _ => continue,
            }
        }
    });
}

pub struct ProcessController {
    state: RecordingState,
    child: Option<Child>,
    started_at: Option<Instant>,
    active_output_file: Option<PathBuf>,
    final_output_file: Option<PathBuf>,
    active_is_vcam: bool,
    active_cam: Option<ActiveCameraComposite>,
    active_audio_mix: Option<ActiveAudioMix>,
    composite_done: Arc<Mutex<Option<CompositeResult>>>,
    telemetry: Arc<Mutex<SharedTelemetry>>,
}

impl Default for ProcessController {
    fn default() -> Self {
        Self {
            state: RecordingState::Idle,
            child: None,
            started_at: None,
            active_output_file: None,
            final_output_file: None,
            active_is_vcam: false,
            active_cam: None,
            active_audio_mix: None,
            composite_done: Arc::new(Mutex::new(None)),
            telemetry: Arc::new(Mutex::new(SharedTelemetry::default())),
        }
    }
}

impl ProcessController {
    pub fn state(&self) -> RecordingState {
        self.state
    }

    pub fn is_running(&self) -> bool {
        !matches!(self.state, RecordingState::Idle)
    }

    pub fn is_vcam_running(&self) -> bool {
        self.is_running() && self.active_is_vcam
    }

    pub fn current_fps(&self) -> Option<u32> {
        self.telemetry.lock().ok().and_then(|t| t.fps)
    }

    pub fn elapsed_secs(&self) -> u64 {
        self.started_at
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0)
    }

    pub fn active_file_size_bytes(&self) -> Option<u64> {
        let path = self.active_output_file.as_ref()?;
        std::fs::metadata(path).ok().map(|m| m.len())
    }

    pub fn active_output_file(&self) -> Option<&PathBuf> {
        self.final_output_file
            .as_ref()
            .or(self.active_output_file.as_ref())
    }

    pub fn logs_snapshot(&self) -> Vec<LogEntry> {
        self.telemetry
            .lock()
            .map(|t| t.logs.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear_logs(&mut self) {
        if let Ok(mut t) = self.telemetry.lock() {
            t.logs.clear();
        }
    }

    pub fn push_system_log(&self, level: LogLevel, text: impl Into<String>) {
        if let Ok(mut t) = self.telemetry.lock() {
            push_log(&mut t.logs, level, text.into());
        }
    }

    pub fn start(&mut self, cfg: &RecorderConfig) -> Result<()> {
        self.start_with_options(cfg, None, &[])
    }

    pub fn start_with_options(
        &mut self,
        cfg: &RecorderConfig,
        camera: Option<(CameraCaptureHandle, CameraOverlaySettings)>,
        active_apps: &[ActiveAudioApp],
    ) -> Result<()> {
        if self.is_running() {
            bail!("Recording is already in progress");
        }

        let bin = resolve_wl_screenrec_binary(&cfg.binary_path)
            .context("Could not find wl-screenrec binary. Build it or set the binary path in Console.")?;

        let target_file = cfg.resolved_filename();
        let mut cmd = Command::new(&bin);
        // Fall back to Videos or HOME when launched from a non-writable working directory.
        let target_path = PathBuf::from(&target_file);
        let resolved_output_path = if target_path.is_relative() {
            let cwd_writable = std::env::current_dir()
                .ok()
                .and_then(|d| {
                    let probe = d.join(".wl-screenrec-write-test");
                    if std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&probe)
                        .is_ok()
                    {
                        let _ = std::fs::remove_file(&probe);
                        Some(d)
                    } else {
                        None
                    }
                });
            if let Some(dir) = cwd_writable {
                dir.join(&target_path)
            } else if let Some(fallback) = dirs::video_dir().or_else(dirs::home_dir) {
                let _ = std::fs::create_dir_all(&fallback);
                cmd.current_dir(&fallback);
                fallback.join(&target_path)
            } else {
                target_path
            }
        } else {
            target_path
        };

        if !resolved_output_path.starts_with("/dev/")
            && let Some(parent) = resolved_output_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }

        let is_vcam = cfg.ffmpeg_muxer.trim().eq_ignore_ascii_case("v4l2");
        let mut active_cam: Option<ActiveCameraComposite> = None;
        let cli_filename = if let Some((cam_handle, cam_settings)) = camera
            && cam_settings.enabled
            && cam_handle.is_streaming()
            && !is_vcam
            && !resolved_output_path.starts_with("/dev/")
        {
            let ext = resolved_output_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("mp4");
            let parent = resolved_output_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S_%3f");
            let screen_tmp = parent.join(format!(".wl_screenrec_raw_{stamp}.{ext}"));
            let cam_tmp = parent.join(format!(".wl_screenrec_cam_{stamp}.mkv"));
            if cam_handle.start_recording_tee(cam_tmp).is_ok() {
                let s_str = screen_tmp.to_string_lossy().to_string();
                active_cam = Some(ActiveCameraComposite {
                    cam_handle,
                    settings: cam_settings,
                    screen_tmp,
                    final_path: resolved_output_path.clone(),
                });
                s_str
            } else {
                resolved_output_path.to_string_lossy().to_string()
            }
        } else {
            resolved_output_path.to_string_lossy().to_string()
        };

        let mut effective_cfg = cfg.clone();
        let mut active_audio_mix: Option<ActiveAudioMix> = None;
        let is_pulse_backend = effective_cfg.audio_backend.trim().is_empty()
            || effective_cfg
                .audio_backend
                .trim()
                .eq_ignore_ascii_case("pulse");
        let use_app_filter = effective_cfg.audio
            && is_pulse_backend
            && effective_cfg.app_audio_filter
            && !effective_cfg.selected_audio_apps.is_empty()
            && matches!(
                effective_cfg.audio_mode,
                AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
            );
        let needs_mix = effective_cfg.audio
            && is_pulse_backend
            && !is_vcam
            && (effective_cfg.audio_mode == AudioCaptureMode::DesktopAndMic || use_app_filter);

        // Always resolve live PulseAudio/PipeWire sources right before recording so switching
        // headphones/mics never records silence or crashes on a disconnected device.
        if effective_cfg.audio
            && is_pulse_backend
            && !is_vcam
            && !use_app_filter
            && matches!(
                effective_cfg.audio_mode,
                AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
            )
        {
            let pinned = effective_cfg.desktop_audio_device.clone();
            let (resolved, fell_back) = resolve_live_desktop_monitor(&pinned);
            if let Some(mon) = resolved {
                if fell_back {
                    self.push_system_log(
                        LogLevel::Warn,
                        format!(
                            "Pinned desktop audio '{pinned}' not connected; using active output '{mon}'"
                        ),
                    );
                } else {
                    self.push_system_log(
                        LogLevel::System,
                        format!("Desktop audio source: {mon}"),
                    );
                }
                effective_cfg.desktop_audio_device = mon.clone();
                if !needs_mix {
                    effective_cfg.audio_device = mon;
                }
            }
        }

        if effective_cfg.audio
            && is_pulse_backend
            && !is_vcam
            && matches!(
                effective_cfg.audio_mode,
                AudioCaptureMode::Mic | AudioCaptureMode::DesktopAndMic
            )
        {
            let pinned_mic = effective_cfg.mic_audio_device.clone();
            let (resolved_mic, fell_back) = resolve_live_mic_source(&pinned_mic);
            if fell_back {
                self.push_system_log(
                    LogLevel::Warn,
                    format!(
                        "Pinned microphone '{pinned_mic}' not connected; using active mic '{resolved_mic}'"
                    ),
                );
            } else if !needs_mix {
                self.push_system_log(
                    LogLevel::System,
                    format!("Microphone source: {resolved_mic}"),
                );
            }
            effective_cfg.mic_audio_device = resolved_mic.clone();
            if !needs_mix {
                effective_cfg.audio_device = resolved_mic;
            }
        }

        if needs_mix {
            // Re-probe at start so newly launched or restarted apps have live stream IDs.
            let fresh_apps = if use_app_filter {
                let probed = probe_active_audio_apps();
                if probed.is_empty() {
                    active_apps.to_vec()
                } else {
                    probed
                }
            } else {
                Vec::new()
            };
            let matched_apps: Vec<ActiveAudioApp> = if use_app_filter {
                fresh_apps
                    .into_iter()
                    .filter(|a| {
                        effective_cfg
                            .selected_audio_apps
                            .iter()
                            .any(|sel| sel.eq_ignore_ascii_case(&a.app_name))
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let include_mic = effective_cfg.audio_mode == AudioCaptureMode::DesktopAndMic;
            let apps_opt = if use_app_filter {
                Some(matched_apps.as_slice())
            } else {
                None
            };
            match ActiveAudioMix::setup(
                &effective_cfg.desktop_audio_device,
                &effective_cfg.mic_audio_device,
                include_mic,
                apps_opt,
            ) {
                Ok((mix, monitor_dev, summary)) => {
                    effective_cfg.audio_device = monitor_dev;
                    active_audio_mix = Some(mix);
                    let lvl = if use_app_filter && matched_apps.is_empty() {
                        LogLevel::Warn
                    } else {
                        LogLevel::System
                    };
                    self.push_system_log(lvl, format!("Audio mix ready: {summary}"));
                }
                Err(err) => {
                    self.push_system_log(
                        LogLevel::Warn,
                        format!("Audio mix unavailable ({err:#}); falling back to default audio"),
                    );
                    if !effective_cfg.desktop_audio_device.trim().is_empty() {
                        effective_cfg.audio_device = effective_cfg.desktop_audio_device.clone();
                    } else {
                        effective_cfg.audio_device = "default".into();
                    }
                }
            }
        }

        let args = effective_cfg.build_cli_args_with_filename(cli_filename);

        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                if let Some(cam_comp) = active_cam.take()
                    && let Some(cam_tmp) = cam_comp.cam_handle.stop_recording_tee()
                {
                    let _ = std::fs::remove_file(cam_tmp);
                }
                if let Some(mut mix) = active_audio_mix.take() {
                    mix.teardown();
                }
                return Err(err).with_context(|| format!("Failed to spawn {}", bin.display()));
            }
        };

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut t = self.telemetry.lock().unwrap();
            t.fps = None;
            t.flushed_history = false;
            t.exited = None;
            t.last_stderr_error = None;
            push_log(
                &mut t.logs,
                LogLevel::System,
                format!("$ {} {}", bin.display(), args.join(" ")),
            );
        }

        if let Some(stdout) = stdout {
            let tel = self.telemetry.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if let Some(fps_str) = trimmed.strip_suffix(" fps")
                        && let Ok(fps) = fps_str.trim().parse::<u32>()
                    {
                        if let Ok(mut t) = tel.lock() {
                            t.fps = Some(fps);
                        }
                        continue;
                    }
                    if !trimmed.is_empty()
                        && let Ok(mut t) = tel.lock()
                    {
                        push_log(&mut t.logs, LogLevel::Info, trimmed.to_string());
                    }
                }
            });
        }

        if let Some(stderr) = stderr {
            let tel = self.telemetry.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let level = classify_log_line(trimmed);
                    if let Ok(mut t) = tel.lock() {
                        if trimmed.contains("SIGUSR1 received, flushing history") {
                            t.flushed_history = true;
                        }
                        if level == LogLevel::Error
                            || (t.last_stderr_error.is_none() && level == LogLevel::Warn)
                        {
                            t.last_stderr_error = Some(trimmed.to_string());
                        }
                        push_log(&mut t.logs, level, trimmed.to_string());
                    }
                }
            });
        }

        self.state = if cfg.history_enabled {
            RecordingState::BufferingHistory
        } else {
            RecordingState::Recording
        };
        self.child = Some(child);
        self.started_at = Some(Instant::now());
        self.active_output_file = Some(
            active_cam
                .as_ref()
                .map(|c| c.screen_tmp.clone())
                .unwrap_or_else(|| resolved_output_path.clone()),
        );
        self.final_output_file = Some(resolved_output_path);
        self.active_is_vcam = is_vcam;
        self.active_cam = active_cam;
        self.active_audio_mix = active_audio_mix;
        if let Ok(mut done) = self.composite_done.lock() {
            *done = None;
        }

        Ok(())
    }

    pub fn flush_history(&mut self) -> Result<()> {
        if self.state != RecordingState::BufferingHistory {
            return Ok(());
        }
        let Some(child) = &self.child else {
            bail!("No running wl-screenrec process");
        };
        let pid = Pid::from_raw(child.id() as i32);
        kill(pid, Signal::SIGUSR1).context("Failed to send SIGUSR1 to wl-screenrec")?;
        self.state = RecordingState::Recording;
        self.push_system_log(LogLevel::System, "Sent SIGUSR1: flushing history buffer to disk");
        Ok(())
    }

    pub fn stop(&mut self) -> Result<()> {
        let Some(child) = &self.child else {
            self.state = RecordingState::Idle;
            return Ok(());
        };
        let pid = Pid::from_raw(child.id() as i32);
        if self.state == RecordingState::Stopping {
            let _ = kill(pid, Signal::SIGTERM);
            self.push_system_log(LogLevel::Warn, "Sent SIGTERM: forcing wl-screenrec shutdown");
        } else {
            let _ = kill(pid, Signal::SIGINT);
            self.state = RecordingState::Stopping;
            self.push_system_log(LogLevel::System, "Sent SIGINT: finalizing container trailer...");
        }
        Ok(())
    }

    pub fn poll(&mut self) -> PollEvent {
        let mut state_changed = false;

        if self.state == RecordingState::Compositing
            && let Ok(mut done) = self.composite_done.lock()
            && let Some(result) = done.take()
        {
            self.state = RecordingState::Idle;
            self.started_at = None;
            self.active_is_vcam = false;
            return match result {
                CompositeResult::Ok { file, size_bytes } => {
                    self.push_system_log(
                        LogLevel::System,
                        format!("Camera overlay composited into {file}"),
                    );
                    PollEvent::ExitedOk { file, size_bytes }
                }
                CompositeResult::Fallback {
                    file,
                    size_bytes,
                    reason,
                } => {
                    self.push_system_log(
                        LogLevel::Warn,
                        format!("Camera composite skipped ({reason}); saved screen recording to {file}"),
                    );
                    PollEvent::ExitedOk { file, size_bytes }
                }
            };
        }

        if self.state == RecordingState::BufferingHistory
            && let Ok(t) = self.telemetry.lock()
            && t.flushed_history
        {
            self.state = RecordingState::Recording;
            state_changed = true;
        }

        if let Some(child) = &mut self.child
            && let Ok(Some(status)) = child.try_wait()
        {
            let code = status.code().unwrap_or(-1);
            let mut summary = format!("wl-screenrec exited with status {code}");
            if let Ok(mut t) = self.telemetry.lock() {
                t.exited = Some(code);
                t.fps = None;
                if let Some(err_line) = &t.last_stderr_error {
                    summary = err_line.clone();
                }
                let msg = if status.success() {
                    "wl-screenrec exited cleanly (code 0)".to_string()
                } else {
                    format!("wl-screenrec exited with status {code}")
                };
                let level = if status.success() {
                    LogLevel::System
                } else {
                    LogLevel::Error
                };
                push_log(&mut t.logs, level, msg);
            }
            let mut file_path = self.active_output_file.clone();
            self.child = None;
            if let Some(mut mix) = self.active_audio_mix.take() {
                mix.teardown();
            }

            if let Some(cam_comp) = self.active_cam.take() {
                let cam_tmp = cam_comp.cam_handle.stop_recording_tee();
                if status.success() && cam_comp.screen_tmp.exists() {
                    if let Some(cam_path) = cam_tmp {
                        self.state = RecordingState::Compositing;
                        self.active_output_file = Some(cam_comp.final_path.clone());
                        self.push_system_log(
                            LogLevel::System,
                            "Compositing camera overlay into final recording...",
                        );
                        let done_arc = self.composite_done.clone();
                        thread::Builder::new()
                            .name("wl-cam-composite".into())
                            .spawn(move || {
                                let res = match composite_camera_overlay(
                                    &cam_comp.screen_tmp,
                                    &cam_path,
                                    &cam_comp.final_path,
                                    &cam_comp.settings,
                                ) {
                                    Ok(()) => {
                                        let _ = std::fs::remove_file(&cam_comp.screen_tmp);
                                        let _ = std::fs::remove_file(&cam_path);
                                        let size_bytes = std::fs::metadata(&cam_comp.final_path)
                                            .ok()
                                            .map(|m| m.len());
                                        CompositeResult::Ok {
                                            file: cam_comp.final_path.display().to_string(),
                                            size_bytes,
                                        }
                                    }
                                    Err(err) => {
                                        let _ = std::fs::remove_file(&cam_path);
                                        let _ = std::fs::rename(
                                            &cam_comp.screen_tmp,
                                            &cam_comp.final_path,
                                        );
                                        let size_bytes = std::fs::metadata(&cam_comp.final_path)
                                            .ok()
                                            .map(|m| m.len());
                                        CompositeResult::Fallback {
                                            file: cam_comp.final_path.display().to_string(),
                                            size_bytes,
                                            reason: format!("{err:#}"),
                                        }
                                    }
                                };
                                if let Ok(mut slot) = done_arc.lock() {
                                    *slot = Some(res);
                                }
                            })
                            .ok();
                        return PollEvent::StateChanged;
                    } else {
                        let _ = std::fs::rename(&cam_comp.screen_tmp, &cam_comp.final_path);
                        file_path = Some(cam_comp.final_path);
                    }
                } else {
                    if let Some(cam_path) = cam_tmp {
                        let _ = std::fs::remove_file(cam_path);
                    }
                    let _ = std::fs::remove_file(&cam_comp.screen_tmp);
                }
            }

            let size_bytes = file_path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len()));
            let file_str = file_path
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "output".into());

            self.state = RecordingState::Idle;
            self.started_at = None;
            self.active_is_vcam = false;

            return if status.success() {
                PollEvent::ExitedOk {
                    file: file_str,
                    size_bytes,
                }
            } else {
                PollEvent::ExitedErr { code, summary }
            };
        }

        if state_changed {
            PollEvent::StateChanged
        } else {
            PollEvent::None
        }
    }

    pub fn generate_completions(
        binary_path: &str,
        shell: CompletionShell,
    ) -> Result<String> {
        let bin = resolve_wl_screenrec_binary(binary_path)
            .context("Could not find wl-screenrec binary")?;
        let out = Command::new(&bin)
            .args(["--generate-completions", shell.label()])
            .output()
            .with_context(|| format!("Failed to run {}", bin.display()))?;
        if !out.status.success() {
            bail!(
                "Completion generation failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }
}

impl Drop for ProcessController {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let pid = Pid::from_raw(child.id() as i32);
            let _ = kill(pid, Signal::SIGINT);
            let _ = child.wait();
        }
        if let Some(mut mix) = self.active_audio_mix.take() {
            mix.teardown();
        }
    }
}

fn push_log(logs: &mut VecDeque<LogEntry>, level: LogLevel, text: String) {
    if logs.len() >= MAX_LOG_LINES {
        logs.pop_front();
    }
    logs.push_back(LogEntry { level, text });
}

fn classify_log_line(line: &str) -> LogLevel {
    let lower = line.to_ascii_lowercase();
    // Recoverable encoder fallback warnings must not be classified as fatal errors.
    if lower.contains("trying non low_power mode") || lower.contains("falling back") {
        return LogLevel::Warn;
    }
    if lower.contains("panicked at")
        || lower.contains("[error]")
        || lower.contains("error:")
        || lower.contains("bailing")
        || lower.contains("permission denied")
        || lower.contains("no such file")
        || lower.contains("invalid argument")
        || lower.contains("could not")
        || lower.contains("unable to")
        || lower.contains("failed")
    {
        LogLevel::Error
    } else if lower.contains("[warn]") || lower.contains("warning") {
        LogLevel::Warn
    } else {
        LogLevel::Info
    }
}

pub fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_treats_low_power_fallback_as_warn_not_error() {
        let low_power_msg = "failed to open encoder in low_power mode (Invalid argument), trying non low_power mode. If you have an intel iGPU, set enable_guc=2";
        assert_eq!(classify_log_line(low_power_msg), LogLevel::Warn);
        assert_eq!(
            classify_log_line("thread 'main' panicked at src/main.rs:42:5: called Result::unwrap()"),
            LogLevel::Error
        );
    }
}
