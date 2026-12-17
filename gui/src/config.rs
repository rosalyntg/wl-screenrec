use std::path::PathBuf;

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::{
    camera::CameraOverlaySettings,
    probe::{DisplayInfo, default_recordings_dir},
    theme::AppearanceSettings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaptureMode {
    #[default]
    Display,
    Region,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaptureBackend {
    #[default]
    Auto,
    WlrScreencopy,
    ExtImageCopyCapture,
}

impl CaptureBackend {
    pub const ALL: &'static [Self] = &[
        Self::Auto,
        Self::WlrScreencopy,
        Self::ExtImageCopyCapture,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::WlrScreencopy => "wlr-screencopy",
            Self::ExtImageCopyCapture => "ext-image-copy",
        }
    }

    pub fn cli_value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::WlrScreencopy => "wlr-screencopy",
            Self::ExtImageCopyCapture => "ext-image-copy-capture",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VideoCodec {
    #[default]
    Auto,
    Avc,
    Hevc,
    Vp8,
    Vp9,
    Av1,
}

impl VideoCodec {
    pub const ALL: &'static [Self] = &[
        Self::Auto,
        Self::Avc,
        Self::Hevc,
        Self::Vp8,
        Self::Vp9,
        Self::Av1,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Avc => "AVC",
            Self::Hevc => "HEVC",
            Self::Vp8 => "VP8",
            Self::Vp9 => "VP9",
            Self::Av1 => "AV1",
        }
    }

    pub fn cli_value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Avc => "avc",
            Self::Hevc => "hevc",
            Self::Vp8 => "vp8",
            Self::Vp9 => "vp9",
            Self::Av1 => "av1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioCodec {
    #[default]
    Auto,
    Aac,
    Mp3,
    Flac,
    Opus,
}

impl AudioCodec {
    pub const ALL: &'static [Self] = &[
        Self::Auto,
        Self::Aac,
        Self::Mp3,
        Self::Flac,
        Self::Opus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Aac => "AAC",
            Self::Mp3 => "MP3",
            Self::Flac => "FLAC",
            Self::Opus => "Opus",
        }
    }

    pub fn cli_value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Aac => "aac",
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
            Self::Opus => "opus",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AudioCaptureMode {
    #[default]
    Muted,
    Desktop,
    Mic,
    DesktopAndMic,
}

impl AudioCaptureMode {
    pub const ALL: &'static [Self] = &[
        Self::Muted,
        Self::Desktop,
        Self::Mic,
        Self::DesktopAndMic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Muted => "Off",
            Self::Desktop => "Desktop",
            Self::Mic => "Mic",
            Self::DesktopAndMic => "Desktop + Mic",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Muted => "No audio captured",
            Self::Desktop => "System, browser, and game audio",
            Self::Mic => "Microphone voice input only",
            Self::DesktopAndMic => "Mixes desktop audio and microphone live",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LowPowerMode {
    #[default]
    Auto,
    On,
    Off,
}

impl LowPowerMode {
    pub const ALL: &'static [Self] = &[Self::Auto, Self::On, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::On => "On",
            Self::Off => "Off",
        }
    }

    pub fn cli_value(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizeUnit {
    KB,
    #[default]
    MB,
    GB,
}

impl SizeUnit {
    pub const ALL: &'static [Self] = &[Self::KB, Self::MB, Self::GB];

    pub fn label(self) -> &'static str {
        match self {
            Self::KB => "kB",
            Self::MB => "MB",
            Self::GB => "GB",
        }
    }

    pub fn bytes_multiplier(self) -> f64 {
        match self {
            Self::KB => 1_000.0,
            Self::MB => 1_000_000.0,
            Self::GB => 1_000_000_000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    Powershell,
    Zsh,
}

impl CompletionShell {
    pub const ALL: &'static [Self] = &[
        Self::Bash,
        Self::Zsh,
        Self::Fish,
        Self::Elvish,
        Self::Powershell,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Elvish => "elvish",
            Self::Fish => "fish",
            Self::Powershell => "powershell",
            Self::Zsh => "zsh",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecorderConfig {
    // Capture
    pub capture_mode: CaptureMode,
    pub output: String,
    pub region_x: String,
    pub region_y: String,
    pub region_w: String,
    pub region_h: String,
    pub cap_cursor: bool,
    pub capture_backend: CaptureBackend,
    pub damage: bool,

    // Video & HW
    pub hw: bool,
    pub codec: VideoCodec,
    pub bitrate_value: String,
    pub bitrate_unit: SizeUnit,
    pub max_fps: String,
    pub encode_width: String,
    pub encode_height: String,
    pub encode_pixfmt: String,
    pub gop_size: String,
    pub low_power: LowPowerMode,
    pub dri_device: String,
    pub ffmpeg_encoder: String,
    pub ffmpeg_encoder_options: Vec<KeyValue>,
    pub experimental_vulkan: bool,

    // Audio
    pub audio: bool,
    pub audio_mode: AudioCaptureMode,
    /// When true, capture only the selected active applications instead of all desktop audio.
    pub app_audio_filter: bool,
    /// Multi-selected application names (matched against PipeWire/Pulse sink-inputs).
    pub selected_audio_apps: Vec<String>,
    pub desktop_audio_device: String,
    pub mic_audio_device: String,
    pub audio_device: String,
    pub audio_backend: String,
    pub audio_codec: AudioCodec,
    pub audio_bitrate_value: String,
    pub audio_bitrate_unit: SizeUnit,
    pub ffmpeg_audio_encoder: String,

    // Output & Muxer
    /// Save folder directory; empty dynamically resolves to the user's XDG Videos directory.
    pub output_dir: String,
    pub filename: String,
    pub auto_timestamp: bool,
    pub ffmpeg_muxer: String,
    pub ffmpeg_muxer_options: Vec<KeyValue>,

    // History / Replay
    pub history_enabled: bool,
    pub history_seconds: String,

    // Diagnostics & Binary
    pub verbose: u8,
    pub binary_path: String,
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self {
            capture_mode: CaptureMode::Display,
            output: String::new(),
            region_x: "0".into(),
            region_y: "0".into(),
            region_w: "1920".into(),
            region_h: "1080".into(),
            cap_cursor: true,
            capture_backend: CaptureBackend::Auto,
            damage: true,

            hw: true,
            codec: VideoCodec::Auto,
            bitrate_value: "5".into(),
            bitrate_unit: SizeUnit::MB,
            max_fps: String::new(),
            encode_width: String::new(),
            encode_height: String::new(),
            encode_pixfmt: String::new(),
            gop_size: String::new(),
            low_power: LowPowerMode::Auto,
            dri_device: String::new(),
            ffmpeg_encoder: String::new(),
            ffmpeg_encoder_options: Vec::new(),
            experimental_vulkan: false,

            audio: false,
            audio_mode: AudioCaptureMode::Muted,
            app_audio_filter: false,
            selected_audio_apps: Vec::new(),
            desktop_audio_device: String::new(),
            mic_audio_device: String::new(),
            audio_device: "default".into(),
            audio_backend: "pulse".into(),
            audio_codec: AudioCodec::Auto,
            audio_bitrate_value: String::new(),
            audio_bitrate_unit: SizeUnit::KB,
            ffmpeg_audio_encoder: String::new(),

            output_dir: String::new(),
            filename: "wlscreenrec.mp4".into(),
            auto_timestamp: true,
            ffmpeg_muxer: String::new(),
            ffmpeg_muxer_options: Vec::new(),

            history_enabled: false,
            history_seconds: "30".into(),

            verbose: 0,
            binary_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: IssueSeverity,
    pub field: &'static str,
    pub message: String,
}

impl RecorderConfig {
    /// Resolves the currently targeted display based on capture mode and output/region settings.
    pub fn active_display<'a>(&self, displays: &'a [DisplayInfo]) -> Option<&'a DisplayInfo> {
        if displays.is_empty() {
            return None;
        }
        match self.capture_mode {
            CaptureMode::Display => {
                let target = self.output.trim();
                if target.is_empty() {
                    displays.first()
                } else {
                    displays
                        .iter()
                        .find(|d| d.name == target)
                        .or_else(|| displays.first())
                }
            }
            CaptureMode::Region => {
                if let (Ok(x), Ok(y), Ok(w), Ok(h)) = (
                    self.region_x.trim().parse::<i32>(),
                    self.region_y.trim().parse::<i32>(),
                    self.region_w.trim().parse::<u32>(),
                    self.region_h.trim().parse::<u32>(),
                ) && w > 0
                    && h > 0
                {
                    if let Some(d) = displays.iter().find(|d| {
                        x >= d.x
                            && x + (w as i32) <= d.x + d.logical_width
                            && y >= d.y
                            && y + (h as i32) <= d.y + d.logical_height
                    }) {
                        return Some(d);
                    }
                    let cx = x + (w as i32) / 2;
                    let cy = y + (h as i32) / 2;
                    if let Some(d) = displays.iter().find(|d| {
                        cx >= d.x
                            && cx < d.x + d.logical_width
                            && cy >= d.y
                            && cy < d.y + d.logical_height
                    }) {
                        return Some(d);
                    }
                }
                displays.first()
            }
        }
    }

    /// Returns the detected refresh rate (in Hz) of the active display, if probed.
    pub fn active_display_refresh_hz(&self, displays: &[DisplayInfo]) -> Option<f64> {
        let hz = self.active_display(displays)?.refresh_hz;
        if hz.is_finite() && hz > 0.0 {
            Some(hz)
        } else {
            None
        }
    }

    /// Returns the rounded integer refresh rate ceiling (in Hz) for the active display.
    pub fn active_display_max_hz(&self, displays: &[DisplayInfo]) -> Option<u32> {
        self.active_display_refresh_hz(displays)
            .map(|hz| hz.round().max(1.0) as u32)
    }

    /// Builds customizable preset FPS stops strictly below the detected display refresh rate.
    pub fn dynamic_fps_stops(max_hz: Option<u32>) -> Vec<u32> {
        let Some(ceiling) = max_hz else {
            return vec![30, 60, 120];
        };
        if ceiling <= 30 {
            return if ceiling > 24 { vec![24] } else { Vec::new() };
        }
        let candidates: &[u32] = if ceiling <= 125 {
            &[30, 60, 90]
        } else {
            &[30, 60, 120, 144, 240]
        };
        candidates
            .iter()
            .copied()
            .filter(|&fps| fps < ceiling)
            .collect()
    }

    /// Clamps a configured `max_fps` down to the active display's refresh rate if it exceeds it.
    /// Returns `Some(max_hz)` when clamping occurred.
    pub fn clamp_max_fps_to_display(&mut self, displays: &[DisplayInfo]) -> Option<u32> {
        let max_hz = self.active_display_max_hz(displays)?;
        let raw_hz = self.active_display_refresh_hz(displays)?;
        let ceiling = raw_hz.max(max_hz as f64) + 0.5;
        let trimmed = self.max_fps.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Ok(v) = trimmed.parse::<f64>()
            && v.is_finite()
            && v > ceiling
        {
            self.max_fps = max_hz.to_string();
            return Some(max_hz);
        }
        None
    }

    pub fn format_video_bitrate_bps(&self) -> Option<String> {
        let val: f64 = self.bitrate_value.trim().parse().ok()?;
        if val <= 0.0 {
            return None;
        }
        let bits_per_sec = val * self.bitrate_unit.bytes_multiplier() * 8.0;
        if bits_per_sec >= 1_000_000.0 {
            Some(format!("{:.1} Mbps", bits_per_sec / 1_000_000.0))
        } else {
            Some(format!("{:.0} kbps", bits_per_sec / 1_000.0))
        }
    }

    /// Estimated megabytes per minute for the configured video bitrate.
    pub fn estimated_mb_per_min(&self) -> Option<String> {
        let val: f64 = self.bitrate_value.trim().parse().ok()?;
        if val <= 0.0 {
            return None;
        }
        let bytes_per_min = val * self.bitrate_unit.bytes_multiplier() * 60.0;
        let mb = bytes_per_min / 1_000_000.0;
        if mb >= 1000.0 {
            Some(format!("~{:.1} GB/min", mb / 1000.0))
        } else {
            Some(format!("~{:.0} MB/min", mb))
        }
    }

    /// Synchronizes `audio` and `audio_device` from the selected 4-mode audio routing.
    pub fn sync_audio_from_mode(&mut self, sources: &[crate::probe::AudioSourceInfo]) {
        match self.audio_mode {
            AudioCaptureMode::Muted => {
                self.audio = false;
            }
            AudioCaptureMode::Desktop => {
                self.audio = true;
                if self.app_audio_filter && !self.selected_audio_apps.is_empty() {
                    self.audio_device = "wl_screenrec_mix.monitor".into();
                } else if !self.desktop_audio_device.trim().is_empty() {
                    self.audio_device = self.desktop_audio_device.clone();
                } else if let Some(mon) = sources.iter().find(|s| s.is_monitor) {
                    self.desktop_audio_device = mon.name.clone();
                    self.audio_device = mon.name.clone();
                }
            }
            AudioCaptureMode::Mic => {
                self.audio = true;
                if !self.mic_audio_device.trim().is_empty() {
                    self.audio_device = self.mic_audio_device.clone();
                } else if let Some(mic) = sources.iter().find(|s| !s.is_monitor) {
                    self.mic_audio_device = mic.name.clone();
                    self.audio_device = mic.name.clone();
                } else {
                    self.audio_device = "default".into();
                }
            }
            AudioCaptureMode::DesktopAndMic => {
                self.audio = true;
                if self.desktop_audio_device.trim().is_empty()
                    && let Some(mon) = sources.iter().find(|s| s.is_monitor)
                {
                    self.desktop_audio_device = mon.name.clone();
                }
                if self.mic_audio_device.trim().is_empty()
                    && let Some(mic) = sources.iter().find(|s| !s.is_monitor)
                {
                    self.mic_audio_device = mic.name.clone();
                }
                self.audio_device = "wl_screenrec_mix.monitor".into();
            }
        }
    }

    pub fn format_audio_bitrate_bps(&self) -> Option<String> {
        let val: f64 = self.audio_bitrate_value.trim().parse().ok()?;
        if val <= 0.0 {
            return None;
        }
        let bits_per_sec = val * self.audio_bitrate_unit.bytes_multiplier() * 8.0;
        if bits_per_sec >= 1_000_000.0 {
            Some(format!("{:.2} Mbps", bits_per_sec / 1_000_000.0))
        } else {
            Some(format!("{:.0} kbps", bits_per_sec / 1_000.0))
        }
    }

    /// Dynamically resolves the configured save folder, defaulting to the user's XDG Videos folder.
    pub fn resolved_output_dir(&self) -> PathBuf {
        let dir = self.output_dir.trim();
        if dir.is_empty() {
            default_recordings_dir()
        } else {
            PathBuf::from(expand_tilde(dir))
        }
    }

    pub fn resolved_filename(&self) -> String {
        let raw = self.filename.trim();
        let raw_name = if raw.is_empty() {
            "wlscreenrec.mp4"
        } else {
            raw
        };
        let expanded = expand_tilde(raw_name);
        if expanded.starts_with("/dev/") {
            return expanded;
        }

        // Place relative filenames cleanly inside the resolved save folder (XDG Videos by default)
        let base_path = {
            let p = PathBuf::from(&expanded);
            if p.is_absolute() {
                p
            } else {
                self.resolved_output_dir().join(p)
            }
        };

        if !self.auto_timestamp {
            return base_path.to_string_lossy().to_string();
        }
        let base_str = base_path.to_string_lossy().to_string();
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        if base_str.contains("%Y") || base_str.contains("%H") || base_str.contains("%s") {
            return Local::now().format(&base_str).to_string();
        }
        let stem = base_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wlscreenrec");
        let ext = base_path.extension().and_then(|s| s.to_str());
        let parent = base_path.parent();
        let new_name = match ext {
            Some(ext) => format!("{stem}_{stamp}.{ext}"),
            None => format!("{stem}_{stamp}"),
        };
        match parent {
            Some(p) if !p.as_os_str().is_empty() => p.join(new_name).to_string_lossy().to_string(),
            _ => new_name,
        }
    }

    pub fn validate(&self, displays: &[DisplayInfo]) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();

        if self.filename.trim().is_empty() {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: "filename",
                message: "Output filename cannot be empty.".into(),
            });
        }

        match self.capture_mode {
            CaptureMode::Display => {
                if displays.len() > 1 && self.output.trim().is_empty() {
                    issues.push(ValidationIssue {
                        severity: IssueSeverity::Error,
                        field: "output",
                        message: "Multiple displays detected; select a display or switch to Region capture.".into(),
                    });
                }
            }
            CaptureMode::Region => {
                let x = self.region_x.trim().parse::<i32>();
                let y = self.region_y.trim().parse::<i32>();
                let w = self.region_w.trim().parse::<u32>();
                let h = self.region_h.trim().parse::<u32>();
                match (x, y, w, h) {
                    (Ok(x), Ok(y), Ok(w), Ok(h)) => {
                        if w == 0 || h == 0 {
                            issues.push(ValidationIssue {
                                severity: IssueSeverity::Error,
                                field: "geometry",
                                message: "Region width and height must be greater than 0.".into(),
                            });
                        } else if !displays.is_empty() {
                            let fits = displays.iter().any(|d| {
                                x >= d.x
                                    && x + (w as i32) <= d.x + d.logical_width
                                    && y >= d.y
                                    && y + (h as i32) <= d.y + d.logical_height
                            });
                            if !fits {
                                issues.push(ValidationIssue {
                                    severity: IssueSeverity::Error,
                                    field: "geometry",
                                    message: format!(
                                        "Region {x},{y} {w}x{h} must fit completely inside a single display."
                                    ),
                                });
                            }
                        }
                    }
                    _ => {
                        issues.push(ValidationIssue {
                            severity: IssueSeverity::Error,
                            field: "geometry",
                            message: "Region coordinates must be valid integers (x,y) and positive dimensions (WxH).".into(),
                        });
                    }
                }
            }
        }

        // Bitrate
        match self.bitrate_value.trim().parse::<f64>() {
            Ok(v) if v > 0.0 => {}
            _ => issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: "bitrate",
                message: "Video bitrate must be a positive number.".into(),
            }),
        }

        // Max FPS (capped to active display's detected refresh rate)
        if !self.max_fps.trim().is_empty() {
            match self.max_fps.trim().parse::<f64>() {
                Ok(v) if v.is_finite() && v > 0.0 => {
                    if let Some(max_hz) = self.active_display_max_hz(displays) {
                        let raw_hz = self
                            .active_display_refresh_hz(displays)
                            .unwrap_or(max_hz as f64);
                        if v > raw_hz.max(max_hz as f64) + 0.5 {
                            issues.push(ValidationIssue {
                                severity: IssueSeverity::Error,
                                field: "max_fps",
                                message: format!(
                                    "--max-fps ({}) exceeds the active display's detected refresh rate ({max_hz} Hz).",
                                    self.max_fps.trim()
                                ),
                            });
                        }
                    }
                }
                _ => issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: "max_fps",
                    message: "--max-fps must be a positive, nonzero number.".into(),
                }),
            }
        }

        // Encode resolution
        let ew = self.encode_width.trim();
        let eh = self.encode_height.trim();
        if !ew.is_empty() || !eh.is_empty() {
            match (ew.parse::<u32>(), eh.parse::<u32>()) {
                (Ok(w), Ok(h)) if w > 0 && h > 0 => {}
                _ => issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: "encode_resolution",
                    message: "Encode resolution requires both positive width and height.".into(),
                }),
            }
        }

        // Encode pixfmt
        if self.encode_pixfmt.trim().eq_ignore_ascii_case("vaapi") {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: "encode_pixfmt",
                message: "--encode-pixfmt cannot be 'vaapi'; specify the underlying pixel format (e.g. nv12, vuyx, x2rgb10).".into(),
            });
        }

        // GOP size
        if !self.gop_size.trim().is_empty() {
            match self.gop_size.trim().parse::<u32>() {
                Ok(v) if v > 0 => {}
                _ => issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: "gop_size",
                    message: "--gop-size must be a positive integer.".into(),
                }),
            }
        }

        // Audio bitrate
        if self.audio && !self.audio_bitrate_value.trim().is_empty() {
            match self.audio_bitrate_value.trim().parse::<f64>() {
                Ok(v) if v > 0.0 => {}
                _ => issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: "audio_bitrate",
                    message: "--audio-bitrate must be a positive number.".into(),
                }),
            }
        }

        // History
        if self.history_enabled {
            match self.history_seconds.trim().parse::<u64>() {
                Ok(v) if v > 0 => {}
                _ => issues.push(ValidationIssue {
                    severity: IssueSeverity::Error,
                    field: "history",
                    message: "--history duration must be a positive integer (seconds).".into(),
                }),
            }
        }

        // Warnings matching src/main.rs
        if !self.ffmpeg_encoder.trim().is_empty() && self.codec != VideoCodec::Auto {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Warning,
                field: "ffmpeg_encoder",
                message: "--ffmpeg-encoder is set; --codec and --no-hw will be ignored by wl-screenrec.".into(),
            });
        }

        if self.audio
            && !self.ffmpeg_audio_encoder.trim().is_empty()
            && self.audio_codec != AudioCodec::Auto
        {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Warning,
                field: "ffmpeg_audio_encoder",
                message: "--ffmpeg-audio-encoder is set; --audio-codec will be ignored.".into(),
            });
        }

        if !self.damage && self.capture_backend == CaptureBackend::ExtImageCopyCapture {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Warning,
                field: "damage",
                message: "--no-damage is not implemented in ext-image-copy-capture; switch backend to wlr-screencopy if needed.".into(),
            });
        }

        if self.experimental_vulkan {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Warning,
                field: "experimental_vulkan",
                message: "--experimental-vulkan requires wl-screenrec built with --features experimental-vulkan.".into(),
            });
        }

        if self.ffmpeg_muxer.trim().eq_ignore_ascii_case("v4l2")
            && !self.filename.trim().starts_with("/dev/video")
        {
            issues.push(ValidationIssue {
                severity: IssueSeverity::Error,
                field: "ffmpeg_muxer",
                message: format!(
                    "Muxer is set to 'v4l2' (virtual camera), which cannot write to '{}'. Switch muxer back to Auto in Output settings or select a /dev/video* device.",
                    self.filename.trim()
                ),
            });
        }

        issues
    }

    pub fn has_errors(&self, displays: &[DisplayInfo]) -> bool {
        self.validate(displays)
            .iter()
            .any(|i| i.severity == IssueSeverity::Error)
    }

    /// Build exact CLI arguments for `wl-screenrec`.
    pub fn build_cli_args(&self, resolve_timestamp: bool) -> Vec<String> {
        let filename = if resolve_timestamp {
            self.resolved_filename()
        } else {
            let trimmed = self.filename.trim();
            if trimmed.is_empty() {
                "wlscreenrec.mp4".into()
            } else {
                trimmed.into()
            }
        };
        self.build_cli_args_with_filename(filename)
    }

    /// Build exact CLI arguments using a pre-resolved output filename so timestamped paths stay consistent.
    pub fn build_cli_args_with_filename(&self, filename: String) -> Vec<String> {
        let mut args = Vec::new();

        if !self.hw {
            args.push("--no-hw".into());
        }
        if !self.cap_cursor {
            args.push("--no-cursor".into());
        }

        args.push("-f".into());
        args.push(filename);

        match self.capture_mode {
            CaptureMode::Display => {
                if !self.output.trim().is_empty() {
                    args.push("-o".into());
                    args.push(self.output.trim().into());
                }
            }
            CaptureMode::Region => {
                let geom = format!(
                    "{},{} {}x{}",
                    self.region_x.trim(),
                    self.region_y.trim(),
                    self.region_w.trim(),
                    self.region_h.trim()
                );
                args.push("-g".into());
                args.push(geom);
            }
        }

        if !self.max_fps.trim().is_empty() {
            args.push("-m".into());
            args.push(self.max_fps.trim().into());
        }

        if self.verbose > 0 {
            let v_flag = format!("-{}", "v".repeat(self.verbose.min(3) as usize));
            args.push(v_flag);
        }

        if !self.dri_device.trim().is_empty() {
            args.push("--dri-device".into());
            args.push(self.dri_device.trim().into());
        }

        if self.low_power != LowPowerMode::Auto {
            args.push("--low-power".into());
            args.push(self.low_power.cli_value().into());
        }

        if !self.ffmpeg_encoder.trim().is_empty() {
            args.push("--ffmpeg-encoder".into());
            args.push(self.ffmpeg_encoder.trim().into());
        } else if self.codec != VideoCodec::Auto {
            args.push("--codec".into());
            args.push(self.codec.cli_value().into());
        }

        if !self.ffmpeg_muxer.trim().is_empty() {
            args.push("--ffmpeg-muxer".into());
            args.push(self.ffmpeg_muxer.trim().into());
        }

        if let Some(opts) = serialize_kv(&self.ffmpeg_muxer_options) {
            args.push("--ffmpeg-muxer-options".into());
            args.push(opts);
        }

        if let Some(opts) = serialize_kv(&self.ffmpeg_encoder_options) {
            args.push("--ffmpeg-encoder-options".into());
            args.push(opts);
        }

        if !self.encode_pixfmt.trim().is_empty() {
            args.push("--encode-pixfmt".into());
            args.push(self.encode_pixfmt.trim().into());
        }

        if !self.encode_width.trim().is_empty() && !self.encode_height.trim().is_empty() {
            args.push("--encode-resolution".into());
            args.push(format!(
                "{}x{}",
                self.encode_width.trim(),
                self.encode_height.trim()
            ));
        }

        let bitrate_str = format!("{} {}", self.bitrate_value.trim(), self.bitrate_unit.label());
        if bitrate_str != "5 MB" && !self.bitrate_value.trim().is_empty() {
            args.push("-b".into());
            args.push(bitrate_str);
        }

        if self.history_enabled && !self.history_seconds.trim().is_empty() {
            args.push("--history".into());
            args.push(self.history_seconds.trim().into());
        }

        if self.audio {
            args.push("--audio".into());
            let dev = self.audio_device.trim();
            if !dev.is_empty() && dev != "default" {
                args.push("--audio-device".into());
                args.push(dev.into());
            }
            let backend = self.audio_backend.trim();
            if !backend.is_empty() && backend != "pulse" {
                args.push("--audio-backend".into());
                args.push(backend.into());
            }
            if !self.ffmpeg_audio_encoder.trim().is_empty() {
                args.push("--ffmpeg-audio-encoder".into());
                args.push(self.ffmpeg_audio_encoder.trim().into());
            } else if self.audio_codec != AudioCodec::Auto {
                args.push("--audio-codec".into());
                args.push(self.audio_codec.cli_value().into());
            }
            if !self.audio_bitrate_value.trim().is_empty() {
                args.push("--audio-bitrate".into());
                args.push(format!(
                    "{} {}",
                    self.audio_bitrate_value.trim(),
                    self.audio_bitrate_unit.label()
                ));
            }
        }

        if !self.damage {
            args.push("--no-damage".into());
        }

        if !self.gop_size.trim().is_empty() {
            args.push("--gop-size".into());
            args.push(self.gop_size.trim().into());
        }

        if self.capture_backend != CaptureBackend::Auto {
            args.push("--capture-backend".into());
            args.push(self.capture_backend.cli_value().into());
        }

        if self.experimental_vulkan {
            args.push("--experimental-vulkan".into());
        }

        args
    }

    pub fn preview_command(&self) -> String {
        let bin = if self.binary_path.trim().is_empty() {
            "wl-screenrec"
        } else {
            self.binary_path.trim()
        };
        let mut parts = vec![shell_escape(bin)];
        for arg in self.build_cli_args(false) {
            parts.push(shell_escape(&arg));
        }
        parts.join(" ")
    }
}

fn expand_tilde(path: &str) -> String {
    if path == "~"
        && let Some(home) = dirs::home_dir()
    {
        return home.to_string_lossy().to_string();
    }
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest).to_string_lossy().to_string();
    }
    path.to_string()
}

fn serialize_kv(items: &[KeyValue]) -> Option<String> {
    let pairs: Vec<String> = items
        .iter()
        .filter(|kv| !kv.key.trim().is_empty())
        .map(|kv| format!("{}={}", kv.key.trim(), kv.value.trim()))
        .collect();
    if pairs.is_empty() {
        None
    } else {
        Some(pairs.join(","))
    }
}

fn shell_escape(s: &str) -> String {
    if s.is_empty() {
        return "''".into();
    }
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '=' | ','))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedClip {
    pub full_path: String,
    pub display_name: String,
    pub size_label: String,
    pub saved_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedProfile {
    pub name: String,
    pub builtin: bool,
    pub config: RecorderConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppStore {
    pub active_profile: String,
    pub current: RecorderConfig,
    pub custom_profiles: Vec<NamedProfile>,
    pub camera: CameraOverlaySettings,
    pub appearance: AppearanceSettings,
    pub recent_clips: Vec<SavedClip>,
}

impl Default for AppStore {
    fn default() -> Self {
        Self {
            active_profile: "Default".into(),
            current: RecorderConfig::default(),
            custom_profiles: Vec::new(),
            camera: CameraOverlaySettings::default(),
            appearance: AppearanceSettings::default(),
            recent_clips: Vec::new(),
        }
    }
}

impl AppStore {
    pub fn builtin_profiles() -> Vec<NamedProfile> {
        let default_cfg = RecorderConfig::default();

        let hevc_444 = RecorderConfig {
            codec: VideoCodec::Hevc,
            encode_pixfmt: "vuyx".into(),
            bitrate_value: "12".into(),
            bitrate_unit: SizeUnit::MB,
            filename: "wlscreenrec_444.mp4".into(),
            ..RecorderConfig::default()
        };

        let replay_clip = RecorderConfig {
            history_enabled: true,
            history_seconds: "30".into(),
            gop_size: "60".into(),
            audio: true,
            audio_mode: AudioCaptureMode::Desktop,
            auto_timestamp: true,
            filename: "replay.mp4".into(),
            ..RecorderConfig::default()
        };

        let v4l2_webcam = RecorderConfig {
            ffmpeg_muxer: "v4l2".into(),
            filename: "/dev/video6".into(),
            audio: false,
            ..RecorderConfig::default()
        };

        let low_power = RecorderConfig {
            low_power: LowPowerMode::On,
            codec: VideoCodec::Avc,
            bitrate_value: "3".into(),
            bitrate_unit: SizeUnit::MB,
            max_fps: "30".into(),
            ..RecorderConfig::default()
        };

        vec![
            NamedProfile {
                name: "Default".into(),
                builtin: true,
                config: default_cfg,
            },
            NamedProfile {
                name: "4:4:4 HEVC".into(),
                builtin: true,
                config: hevc_444,
            },
            NamedProfile {
                name: "Replay 30s".into(),
                builtin: true,
                config: replay_clip,
            },
            NamedProfile {
                name: "v4l2 Webcam".into(),
                builtin: true,
                config: v4l2_webcam,
            },
            NamedProfile {
                name: "Low-Power 30fps".into(),
                builtin: true,
                config: low_power,
            },
        ]
    }

    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("wl-screenrec-gui").join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match std::fs::read_to_string(path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let raw = toml::to_string_pretty(self)?;
        std::fs::write(path, raw)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cli_args_minimal() {
        let cfg = RecorderConfig::default();
        let args = cfg.build_cli_args(false);
        assert_eq!(args, vec!["-f", "wlscreenrec.mp4"]);
    }

    #[test]
    fn default_resolved_filename_uses_wlscreenrec_timestamp_prefix() {
        let cfg = RecorderConfig::default();
        let resolved = cfg.resolved_filename();
        let fname = PathBuf::from(&resolved)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(
            fname.starts_with("wlscreenrec_") && fname.ends_with(".mp4"),
            "Expected wlscreenrec_<timestamp>.mp4, got {fname}"
        );
    }

    #[test]
    fn resolved_filename_uses_dynamic_default_videos_dir() {
        let mut cfg = RecorderConfig::default();
        cfg.auto_timestamp = false;
        cfg.output_dir.clear();
        cfg.filename = "clip.mp4".into();
        let expected = default_recordings_dir()
            .join("clip.mp4")
            .to_string_lossy()
            .to_string();
        assert_eq!(cfg.resolved_filename(), expected);

        cfg.output_dir = "/tmp/my_recordings".into();
        assert_eq!(cfg.resolved_filename(), "/tmp/my_recordings/clip.mp4");
    }

    #[test]
    fn all_flags_serialize_correctly() {
        let cfg = RecorderConfig {
            capture_mode: CaptureMode::Region,
            region_x: "-10".into(),
            region_y: "20".into(),
            region_w: "1280".into(),
            region_h: "720".into(),
            cap_cursor: false,
            capture_backend: CaptureBackend::WlrScreencopy,
            damage: false,
            hw: false,
            codec: VideoCodec::Hevc,
            bitrate_value: "10".into(),
            bitrate_unit: SizeUnit::MB,
            max_fps: "60".into(),
            encode_width: "1280".into(),
            encode_height: "720".into(),
            encode_pixfmt: "vuyx".into(),
            gop_size: "30".into(),
            low_power: LowPowerMode::Off,
            dri_device: "/dev/dri/renderD129".into(),
            ffmpeg_encoder: String::new(),
            ffmpeg_encoder_options: vec![
                KeyValue {
                    key: "crf".into(),
                    value: "18".into(),
                },
                KeyValue {
                    key: "preset".into(),
                    value: "fast".into(),
                },
            ],
            experimental_vulkan: true,
            audio: true,
            audio_device: "alsa_output.monitor".into(),
            audio_backend: "alsa".into(),
            audio_codec: AudioCodec::Opus,
            audio_bitrate_value: "16".into(),
            audio_bitrate_unit: SizeUnit::KB,
            ffmpeg_audio_encoder: String::new(),
            filename: "out.mkv".into(),
            auto_timestamp: false,
            ffmpeg_muxer: "matroska".into(),
            ffmpeg_muxer_options: vec![KeyValue {
                key: "live".into(),
                value: "1".into(),
            }],
            history_enabled: true,
            history_seconds: "15".into(),
            verbose: 2,
            binary_path: String::new(),
            ..RecorderConfig::default()
        };

        let args = cfg.build_cli_args(false);
        assert!(args.contains(&"--no-hw".into()));
        assert!(args.contains(&"--no-cursor".into()));
        assert!(args.contains(&"-g".into()));
        assert!(args.contains(&"-10,20 1280x720".into()));
        assert!(args.contains(&"-m".into()));
        assert!(args.contains(&"60".into()));
        assert!(args.contains(&"-vv".into()));
        assert!(args.contains(&"--dri-device".into()));
        assert!(args.contains(&"/dev/dri/renderD129".into()));
        assert!(args.contains(&"--low-power".into()));
        assert!(args.contains(&"off".into()));
        assert!(args.contains(&"--codec".into()));
        assert!(args.contains(&"hevc".into()));
        assert!(args.contains(&"--ffmpeg-muxer".into()));
        assert!(args.contains(&"matroska".into()));
        assert!(args.contains(&"--ffmpeg-muxer-options".into()));
        assert!(args.contains(&"live=1".into()));
        assert!(args.contains(&"--ffmpeg-encoder-options".into()));
        assert!(args.contains(&"crf=18,preset=fast".into()));
        assert!(args.contains(&"--encode-pixfmt".into()));
        assert!(args.contains(&"vuyx".into()));
        assert!(args.contains(&"--encode-resolution".into()));
        assert!(args.contains(&"1280x720".into()));
        assert!(args.contains(&"-b".into()));
        assert!(args.contains(&"10 MB".into()));
        assert!(args.contains(&"--history".into()));
        assert!(args.contains(&"15".into()));
        assert!(args.contains(&"--audio".into()));
        assert!(args.contains(&"--audio-device".into()));
        assert!(args.contains(&"alsa_output.monitor".into()));
        assert!(args.contains(&"--audio-backend".into()));
        assert!(args.contains(&"alsa".into()));
        assert!(args.contains(&"--audio-codec".into()));
        assert!(args.contains(&"opus".into()));
        assert!(args.contains(&"--audio-bitrate".into()));
        assert!(args.contains(&"16 kB".into()));
        assert!(args.contains(&"--no-damage".into()));
        assert!(args.contains(&"--gop-size".into()));
        assert!(args.contains(&"30".into()));
        assert!(args.contains(&"--capture-backend".into()));
        assert!(args.contains(&"wlr-screencopy".into()));
        assert!(args.contains(&"--experimental-vulkan".into()));
    }

    #[test]
    fn validation_catches_vaapi_pixfmt_and_bad_fps() {
        let cfg = RecorderConfig {
            encode_pixfmt: "vaapi".into(),
            max_fps: "0".into(),
            ..RecorderConfig::default()
        };
        let issues = cfg.validate(&[]);
        assert!(issues.iter().any(|i| i.field == "encode_pixfmt" && i.severity == IssueSeverity::Error));
        assert!(issues.iter().any(|i| i.field == "max_fps" && i.severity == IssueSeverity::Error));
    }

    #[test]
    fn validation_catches_v4l2_muxer_on_regular_file() {
        let bad = RecorderConfig {
            ffmpeg_muxer: "v4l2".into(),
            filename: "screenrecord.mp4".into(),
            ..RecorderConfig::default()
        };
        assert!(bad.validate(&[]).iter().any(|i| i.field == "ffmpeg_muxer" && i.severity == IssueSeverity::Error));

        let good = RecorderConfig {
            ffmpeg_muxer: "v4l2".into(),
            filename: "/dev/video6".into(),
            ..RecorderConfig::default()
        };
        assert!(!good.validate(&[]).iter().any(|i| i.field == "ffmpeg_muxer"));
    }

    #[test]
    fn max_fps_detects_display_hz_and_enforces_refresh_ceiling() {
        let displays = vec![
            DisplayInfo {
                name: "eDP-1".into(),
                x: 0,
                y: 0,
                logical_width: 1920,
                logical_height: 1080,
                pixel_width: 1920,
                pixel_height: 1080,
                refresh_hz: 59.977,
                transform_name: "Normal".into(),
                is_transformed: false,
            },
            DisplayInfo {
                name: "DP-1".into(),
                x: 1920,
                y: 0,
                logical_width: 2560,
                logical_height: 1440,
                pixel_width: 2560,
                pixel_height: 1440,
                refresh_hz: 164.96,
                transform_name: "Normal".into(),
                is_transformed: false,
            },
        ];

        // Default (empty max_fps) omits -m so wl-screenrec captures full native refresh rate
        let mut cfg = RecorderConfig {
            output: "DP-1".into(),
            ..RecorderConfig::default()
        };
        assert_eq!(cfg.active_display_max_hz(&displays), Some(165));
        assert_eq!(
            RecorderConfig::dynamic_fps_stops(Some(165)),
            vec![30, 60, 120, 144]
        );
        assert_eq!(RecorderConfig::dynamic_fps_stops(Some(60)), vec![30]);
        assert_eq!(
            RecorderConfig::dynamic_fps_stops(Some(240)),
            vec![30, 60, 120, 144]
        );
        assert_eq!(
            RecorderConfig::dynamic_fps_stops(Some(360)),
            vec![30, 60, 120, 144, 240]
        );
        assert!(!cfg.validate(&displays).iter().any(|i| i.field == "max_fps"));

        // Custom 165 fps on 164.96Hz monitor is valid
        cfg.max_fps = "165".into();
        assert!(!cfg.validate(&displays).iter().any(|i| i.field == "max_fps"));

        // Custom 240 fps on 165Hz monitor is rejected by validation
        cfg.max_fps = "240".into();
        assert!(
            cfg.validate(&displays)
                .iter()
                .any(|i| i.field == "max_fps" && i.severity == IssueSeverity::Error)
        );

        // Clamping drops 240 -> 165
        assert_eq!(cfg.clamp_max_fps_to_display(&displays), Some(165));
        assert_eq!(cfg.max_fps, "165");

        // Switching to 60Hz monitor clamps 165 -> 60
        cfg.output = "eDP-1".into();
        assert_eq!(cfg.active_display_max_hz(&displays), Some(60));
        assert_eq!(cfg.clamp_max_fps_to_display(&displays), Some(60));
        assert_eq!(cfg.max_fps, "60");
        assert!(!cfg.validate(&displays).iter().any(|i| i.field == "max_fps"));
    }

    #[test]
    fn toml_roundtrip() {
        let store = AppStore::default();
        let serialized = toml::to_string_pretty(&store).unwrap();
        let parsed: AppStore = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed.active_profile, store.active_profile);
        assert_eq!(parsed.current, store.current);
    }
}
