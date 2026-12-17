use std::{
    collections::VecDeque,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Instant,
};

use anyhow::{Context, Result, bail};
use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};

use crate::{
    config::{CompletionShell, RecorderConfig},
    probe::resolve_wl_screenrec_binary,
};

const MAX_LOG_LINES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingState {
    Idle,
    BufferingHistory,
    Recording,
    Stopping,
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

pub struct ProcessController {
    state: RecordingState,
    child: Option<Child>,
    started_at: Option<Instant>,
    active_output_file: Option<PathBuf>,
    active_is_vcam: bool,
    telemetry: Arc<Mutex<SharedTelemetry>>,
}

impl Default for ProcessController {
    fn default() -> Self {
        Self {
            state: RecordingState::Idle,
            child: None,
            started_at: None,
            active_output_file: None,
            active_is_vcam: false,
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
        self.active_output_file.as_ref()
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
        if self.is_running() {
            bail!("Recording is already in progress");
        }

        let bin = resolve_wl_screenrec_binary(&cfg.binary_path)
            .context("Could not find wl-screenrec binary. Build it or set the binary path in Logs & Tools.")?;

        let args = cfg.build_cli_args(true);
        let target_file = cfg.resolved_filename();

        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .with_context(|| format!("Failed to spawn {}", bin.display()))?;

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
                        if level == LogLevel::Error || t.last_stderr_error.is_none() {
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
        self.active_output_file = Some(PathBuf::from(target_file));
        self.active_is_vcam = cfg.ffmpeg_muxer.trim().eq_ignore_ascii_case("v4l2");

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
        let _ = kill(pid, Signal::SIGINT);
        self.state = RecordingState::Stopping;
        self.push_system_log(LogLevel::System, "Sent SIGINT: finalizing container trailer...");
        Ok(())
    }

    /// Poll child exit status and telemetry transitions.
    pub fn poll(&mut self) -> PollEvent {
        let mut state_changed = false;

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
            let file_path = self.active_output_file.clone();
            let size_bytes = file_path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len()));
            let file_str = file_path
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "output".into());

            self.child = None;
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
    if lower.contains("[error]") || lower.contains("error:") || lower.contains("bailing") || lower.contains("failed") {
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
