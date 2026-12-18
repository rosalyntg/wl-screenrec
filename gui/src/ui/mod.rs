pub mod home;
pub mod nav_rail;
pub mod presets;
pub mod tabs;
pub mod transport;
pub mod widgets;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use gpui::{
    Animation, AnimationExt as _, Bounds, ClipboardItem, Context, Decorations, FocusHandle,
    Focusable, InteractiveElement, IntoElement, Keystroke, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, PathPromptOptions, Pixels, Point, Render, RenderImage, ResizeEdge,
    StatefulInteractiveElement, Styled, Subscription, Task, Tiling, Window, WindowButton,
    WindowButtonLayout, WindowControls, div, ease_out_quint, px,
};

use crate::{
    AppCommand,
    camera::{CameraCaptureHandle, CameraCorner, CameraShape},
    config::{
        AppStore, AudioCaptureMode, CaptureMode, CompletionShell, IssueSeverity, NamedProfile,
        RecorderConfig, SavedClip,
    },
    icons::Icon,
    live_preview::{LivePreviewHandle, PreviewTarget},
    probe::{
        SystemProbe, abbreviate_home, free_disk_bytes, probe_active_audio_apps,
        resolve_wl_screenrec_binary, run_slurp,
    },
    process::{
        LogLevel, PollEvent, ProcessController, RecordingState, format_bytes, open_with_xdg,
        send_desktop_notification,
    },
    theme::{
        FONT_MONO, OledM3, build_hue_spectrum_image, format_hex_rgb, hsl_to_rgb, parse_hex_rgb,
    },
    tray::{TrayHandle, TraySnapshot},
    ui::widgets::WhenExt,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Record,
    Presets,
    Advanced,
    Console,
}

impl NavSection {
    pub const ALL: &'static [Self] = &[
        Self::Record,
        Self::Presets,
        Self::Advanced,
        Self::Console,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Record => "Record",
            Self::Presets => "Presets",
            Self::Advanced => "Settings",
            Self::Console => "Console",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Record => "WL ScreenRec",
            Self::Presets => "Presets & Profiles",
            Self::Advanced => "Settings",
            Self::Console => "Console & Diagnostics",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancedTab {
    Appearance,
    Capture,
    Video,
    Audio,
    Output,
    Replay,
}

impl AdvancedTab {
    pub const ALL: &'static [Self] = &[
        Self::Appearance,
        Self::Capture,
        Self::Video,
        Self::Audio,
        Self::Output,
        Self::Replay,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Capture => "Capture",
            Self::Video => "Video & GPU",
            Self::Audio => "Audio",
            Self::Output => "Output & Muxer",
            Self::Replay => "Replay Buffer",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::Palette,
            Self::Capture => Icon::Display,
            Self::Video => Icon::Videocam,
            Self::Audio => Icon::VolumeUp,
            Self::Output => Icon::Folder,
            Self::Replay => Icon::Replay,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldId {
    OutputName,
    RegionX,
    RegionY,
    RegionW,
    RegionH,
    VideoBitrate,
    MaxFps,
    EncodeWidth,
    EncodeHeight,
    EncodePixfmt,
    GopSize,
    DriDevice,
    FfmpegEncoder,
    EncoderOptKey(usize),
    EncoderOptVal(usize),
    AudioDevice,
    AudioBackend,
    AudioBitrate,
    FfmpegAudioEncoder,
    OutputDir,
    Filename,
    FfmpegMuxer,
    MuxerOptKey(usize),
    MuxerOptVal(usize),
    HistorySeconds,
    BinaryPath,
    NewProfileName,
    AccentHex,
    AutoStopMinutes,
}

#[derive(Debug, Clone, Copy)]
pub enum CameraDrag {
    Move {
        start_mouse: Point<Pixels>,
        start_pos_x: f32,
        start_pos_y: f32,
        stage_w: f32,
        stage_h: f32,
    },
    Resize {
        start_mouse: Point<Pixels>,
        start_width_frac: f32,
        stage_w: f32,
        stage_h: f32,
    },
}

pub struct StudioView {
    pub focus_handle: FocusHandle,
    pub nav: NavSection,
    pub adv_tab: AdvancedTab,
    pub active_field: Option<FieldId>,
    pub field_select_all: bool,
    pub is_probing: bool,
    pub store: AppStore,
    pub probe: SystemProbe,
    pub process: ProcessController,
    pub new_profile_name: String,
    pub status_notice: Option<String>,
    pub snackbar_seen: Option<String>,
    pub snackbar_deadline: Option<Instant>,
    pub snackbar_gen: u64,
    pub runtime_error: Option<String>,

    pub viewport_w: f32,
    pub viewport_h: f32,

    pub preview_enabled: bool,
    pub preview_crop_to_area: bool,
    pub preview_handle: LivePreviewHandle,
    pub preview_image: Option<Arc<RenderImage>>,
    pub preview_gen: u64,
    pub preview_dims: (u32, u32),
    pub preview_source_label: String,

    pub camera_capture: CameraCaptureHandle,
    pub camera_image: Option<Arc<RenderImage>>,
    pub camera_gen: u64,
    pub camera_drag: Option<CameraDrag>,

    pub countdown_remaining: Option<u8>,
    pub countdown_deadline: Option<Instant>,
    pub auto_stop_input: String,
    pub last_saved_clip: Option<SavedClip>,
    pub confirm_delete_clip: Option<String>,
    pub show_shortcuts: bool,
    pub hue_spectrum_img: Arc<RenderImage>,
    pub hue_bar_bounds: Arc<Mutex<Option<Bounds<Pixels>>>>,
    pub is_dragging_hue: bool,
    pub window_visible: bool,
    pub tray_handle: Arc<TrayHandle>,
    pub cmd_tx: mpsc::Sender<AppCommand>,
    pub tray_notified_once: bool,

    _ticker: Task<()>,
    _key_sub: Subscription,
    _activation_sub: Option<Subscription>,
}

impl StudioView {
    pub fn new(
        cx: &mut Context<Self>,
        tray_handle: Arc<TrayHandle>,
        cmd_tx: mpsc::Sender<AppCommand>,
    ) -> Self {
        let mut store = AppStore::load();
        // Never enable the webcam automatically on cold launch.
        store.camera.enabled = false;
        // Migrate legacy default filename and audio bool from older config files.
        if store.current.filename.trim() == "screenrecord.mp4" {
            store.current.filename = "wlscreenrec.mp4".into();
            store.current.auto_timestamp = true;
        }
        store
            .recent_clips
            .retain(|c| PathBuf::from(&c.full_path).exists());
        store.recent_clips.truncate(10);
        let probe = SystemProbe::run(&store.current.binary_path);

        if store.current.audio && store.current.audio_mode == AudioCaptureMode::Muted {
            let is_mon = store.current.audio_device.ends_with(".monitor");
            store.current.audio_mode = if is_mon {
                AudioCaptureMode::Desktop
            } else {
                store.current.mic_audio_device = store.current.audio_device.clone();
                AudioCaptureMode::Mic
            };
        }
        // Migrate unpinned auto-filled desktop devices to Auto (Active System Output).
        if !store.current.desktop_audio_pinned {
            store.current.desktop_audio_device.clear();
        }
        store.current.sync_audio_from_mode(&probe.audio_sources);

        if store.current.output.is_empty() && probe.displays.len() > 1 {
            store.current.output = probe.displays[0].name.clone();
        }
        store.current.clamp_max_fps_to_display(&probe.displays);
        if (store.camera.device.is_empty()
            || !probe.camera_devices.iter().any(|c| c.path == store.camera.device))
            && let Some(first_cam) = probe.camera_devices.first()
        {
            store.camera.device = first_cam.path.clone();
        }

        let initial_target = compute_preview_target(
            &store.current,
            true,
            true,
            NavSection::Record,
            store.appearance.preview_fps.interval_ms(),
            &store.appearance.accent_hex,
        );
        let preview_handle = LivePreviewHandle::start(initial_target);
        let camera_capture = CameraCaptureHandle::new();

        let ticker = cx.spawn(async move |this, cx| {
            let mut ticks: u32 = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(42))
                    .await;
                ticks = ticks.wrapping_add(1);
                let keep_going = this.update(cx, |view, cx| {
                    let mut dirty = false;

                    if view.window_visible
                        && view.preview_enabled
                        && view.nav == NavSection::Record
                        && let Some(snap) = view.preview_handle.take_if_newer(view.preview_gen)
                    {
                        if let Some(old) = view.preview_image.replace(snap.image) {
                            cx.drop_image(old, None);
                        }
                        view.preview_gen = snap.generation;
                        view.preview_dims = (snap.width, snap.height);
                        view.preview_source_label = snap.source_label;
                        dirty = true;
                    }

                    if view.window_visible
                        && view.store.camera.enabled
                        && view.nav == NavSection::Record
                    {
                        let square = view.store.camera.shape == CameraShape::Circle;
                        if let Some(snap) = view.camera_capture.take_frame(
                            view.camera_gen,
                            view.store.camera.mirror,
                            square,
                            false,
                        ) {
                            if let Some(old) = view.camera_image.replace(snap.image) {
                                cx.drop_image(old, None);
                            }
                            view.camera_gen = snap.generation;
                            dirty = true;
                        }
                    }

                    if let Some(deadline) = view.countdown_deadline {
                        let now = Instant::now();
                        if now >= deadline {
                            view.countdown_deadline = None;
                            view.countdown_remaining = None;
                            view.start_recording();
                            dirty = true;
                        } else {
                            let rem = (deadline.duration_since(now).as_secs_f32().ceil() as u8)
                                .max(1);
                            if view.countdown_remaining != Some(rem) {
                                view.countdown_remaining = Some(rem);
                                dirty = true;
                            }
                        }
                    }

                    let auto_mins = view.store.appearance.auto_stop_minutes;
                    if auto_mins > 0
                        && view.process.state() == RecordingState::Recording
                        && !view.process.is_vcam_running()
                        && view.process.elapsed_secs() >= (auto_mins as u64) * 60
                    {
                        view.stop_recording();
                        view.status_notice =
                            Some(format!("Auto-stop reached ({auto_mins}m); finalizing..."));
                        if view.store.appearance.desktop_notifications {
                            send_desktop_notification(
                                "Auto-Stop Reached",
                                &format!("Stopped recording after {auto_mins} min"),
                            );
                        }
                        dirty = true;
                    }

                    if ticks.is_multiple_of(5) {
                        match view.process.poll() {
                            PollEvent::ExitedOk { file, size_bytes } => {
                                if file.starts_with("/dev/") {
                                    view.status_notice = Some("Virtual Camera stopped".into());
                                } else {
                                    let size_label = size_bytes
                                        .map(format_bytes)
                                        .unwrap_or_else(|| "saved".into());
                                    let display_name = PathBuf::from(&file)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or(&file)
                                        .to_string();
                                    let clip = SavedClip {
                                        full_path: file.clone(),
                                        display_name: display_name.clone(),
                                        size_label: size_label.clone(),
                                        saved_at: chrono::Local::now().format("%H:%M").to_string(),
                                    };
                                    view.last_saved_clip = Some(clip.clone());
                                    view.store
                                        .recent_clips
                                        .retain(|c| c.full_path != clip.full_path);
                                    view.store.recent_clips.insert(0, clip);
                                    view.store.recent_clips.truncate(10);
                                    view.persist();
                                    if view.store.appearance.desktop_notifications {
                                        send_desktop_notification(
                                            "Recording Saved",
                                            &format!("{display_name} ({size_label})"),
                                        );
                                    }
                                }
                                dirty = true;
                            }
                            PollEvent::ExitedErr { code, summary } => {
                                view.status_notice = Some(format!("Recording failed (exit {code})"));
                                view.runtime_error = Some(summary);
                                dirty = true;
                            }
                            PollEvent::StateChanged => {
                                if view.process.state() == RecordingState::Compositing {
                                    view.status_notice =
                                        Some("Compositing camera overlay into video...".into());
                                }
                                dirty = true;
                            }
                            PollEvent::None => {
                                if view.process.is_running() {
                                    dirty = true;
                                }
                            }
                        }
                        view.sync_tray();
                    }

                    if view.status_notice != view.snackbar_seen {
                        view.snackbar_seen = view.status_notice.clone();
                        view.snackbar_deadline = view
                            .status_notice
                            .as_ref()
                            .map(|_| Instant::now() + Duration::from_secs(4));
                        view.snackbar_gen = view.snackbar_gen.wrapping_add(1);
                        dirty = true;
                    } else if let Some(deadline) = view.snackbar_deadline
                        && Instant::now() >= deadline
                    {
                        view.status_notice = None;
                        view.snackbar_seen = None;
                        view.snackbar_deadline = None;
                        dirty = true;
                    }

                    if dirty {
                        cx.notify();
                    }
                });
                if keep_going.is_err() {
                    break;
                }
            }
        });

        let initial_auto_stop = if store.appearance.auto_stop_minutes > 0 {
            store.appearance.auto_stop_minutes.to_string()
        } else {
            String::new()
        };

        // Global observer keeps shortcuts active even when focus shifts.
        let key_sub = cx.observe_keystrokes(|this, event, window, cx| {
            this.handle_keystroke(&event.keystroke, window, cx);
        });

        let view = Self {
            focus_handle: cx.focus_handle(),
            nav: NavSection::Record,
            adv_tab: AdvancedTab::Appearance,
            active_field: None,
            field_select_all: false,
            is_probing: false,
            store,
            probe,
            process: ProcessController::default(),
            new_profile_name: String::new(),
            status_notice: None,
            snackbar_seen: None,
            snackbar_deadline: None,
            snackbar_gen: 0,
            runtime_error: None,
            viewport_w: 1100.0,
            viewport_h: 820.0,
            preview_enabled: true,
            preview_crop_to_area: true,
            preview_handle,
            preview_image: None,
            preview_gen: 0,
            preview_dims: (0, 0),
            preview_source_label: String::new(),
            camera_capture,
            camera_image: None,
            camera_gen: 0,
            camera_drag: None,
            countdown_remaining: None,
            countdown_deadline: None,
            auto_stop_input: initial_auto_stop,
            last_saved_clip: None,
            confirm_delete_clip: None,
            show_shortcuts: false,
            hue_spectrum_img: build_hue_spectrum_image(720, 52),
            hue_bar_bounds: Arc::new(Mutex::new(None)),
            is_dragging_hue: false,
            window_visible: false,
            tray_handle,
            cmd_tx,
            tray_notified_once: false,
            _ticker: ticker,
            _key_sub: key_sub,
            _activation_sub: None,
        };
        view.sync_tray();
        view
    }

    pub fn attach_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window_visible = true;
        self.preview_gen = 0;
        self.camera_gen = 0;
        self._activation_sub = Some(cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                window.focus(&this.focus_handle, cx);
            }
        }));
        window.set_rem_size(px(16.0 * self.store.appearance.scale.factor()));
        window.focus(&self.focus_handle, cx);
        self.sync_preview_target();
        self.sync_tray();
        cx.notify();
    }

    pub fn detach_window(&mut self, cx: &mut Context<Self>) {
        self.window_visible = false;
        self._activation_sub = None;
        if let Some(old) = self.preview_image.take() {
            cx.drop_image(old, None);
        }
        if let Some(old) = self.camera_image.take() {
            cx.drop_image(old, None);
        }
        self.preview_gen = 0;
        self.camera_gen = 0;
        self.camera_drag = None;
        self.is_dragging_hue = false;
        self.field_select_all = false;
        self.confirm_delete_clip = None;
        self.sync_preview_target();
        self.sync_tray();
        if self.store.appearance.close_to_tray
            && !self.tray_notified_once
            && self.store.appearance.desktop_notifications
            && (self.process.is_running() || self.countdown_remaining.is_some())
        {
            self.tray_notified_once = true;
            let body = if self.tray_handle.is_registered() {
                "Capture continues in the background. Use the system tray icon to reopen or stop."
            } else {
                "Capture continues in the background. Relaunch WL ScreenRec anytime to reopen or stop."
            };
            send_desktop_notification("WL ScreenRec Running in Background", body);
        }
    }

    pub fn tray_snapshot(&self) -> TraySnapshot {
        TraySnapshot {
            window_visible: self.window_visible,
            state: self.process.state(),
            is_vcam: self.process.is_vcam_running(),
            has_vcam_device: !self.probe.video_devices.is_empty(),
            countdown_remaining: self.countdown_remaining,
            elapsed_secs: if self.process.is_running() {
                self.process.elapsed_secs()
            } else {
                0
            },
            replay_mode_enabled: self.store.current.history_enabled,
        }
    }

    pub fn sync_tray(&self) {
        self.tray_handle.update(self.tray_snapshot());
    }

    pub fn start_or_stop_standard_recording(&mut self) {
        if self.countdown_remaining.is_some() {
            self.cancel_countdown();
            self.sync_tray();
            return;
        }
        if self.process.is_running() {
            self.stop_recording();
            self.sync_tray();
            return;
        }
        self.launch_capture(false);
        self.sync_tray();
    }

    pub fn start_replay_buffer(&mut self) {
        if self.process.is_running() || self.countdown_remaining.is_some() {
            return;
        }
        if self.store.current.history_seconds.trim().is_empty() {
            self.store.current.history_seconds = "30".into();
            self.persist();
        }
        self.launch_capture(true);
        self.sync_tray();
    }

    fn launch_capture(&mut self, replay_buffer: bool) {
        if self.probe.resolved_binary.is_none() {
            self.probe.resolved_binary =
                resolve_wl_screenrec_binary(&self.store.current.binary_path);
        }
        if self.probe.resolved_binary.is_none() {
            let msg = "wl-screenrec binary not found in PATH. Install wl-screenrec or set its path in Console.".to_string();
            self.runtime_error = Some(msg);
            return;
        }
        let mut launch_cfg = self.store.current.clone();
        launch_cfg.history_enabled = replay_buffer;
        let issues = launch_cfg.validate(&self.probe.displays);
        if let Some(first_err) = issues.into_iter().find(|i| i.severity == IssueSeverity::Error) {
            self.runtime_error = Some(first_err.message);
            return;
        }
        let delay = self.store.appearance.countdown_secs;
        if delay > 0 && !replay_buffer {
            self.countdown_remaining = Some(delay);
            self.countdown_deadline = Some(Instant::now() + Duration::from_secs(delay as u64));
        } else {
            self.start_recording_with_cfg(&launch_cfg);
        }
    }

    pub fn open_recordings_folder(&mut self) {
        let dir = self.store.current.resolved_output_dir();
        let _ = std::fs::create_dir_all(&dir);
        open_with_xdg(&dir.to_string_lossy());
    }

    pub fn graceful_shutdown(&mut self) {
        self.countdown_remaining = None;
        self.countdown_deadline = None;
        if self.process.is_running() {
            let _ = self.process.stop();
            let deadline = Instant::now() + Duration::from_secs(6);
            while self.process.is_running() && Instant::now() < deadline {
                if let PollEvent::ExitedOk { file, size_bytes } = self.process.poll()
                    && !file.starts_with("/dev/")
                {
                    let size_label = size_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "saved".into());
                    let display_name = PathBuf::from(&file)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&file)
                        .to_string();
                    let clip = SavedClip {
                        full_path: file,
                        display_name: display_name.clone(),
                        size_label: size_label.clone(),
                        saved_at: chrono::Local::now().format("%H:%M").to_string(),
                    };
                    self.store
                        .recent_clips
                        .retain(|c| c.full_path != clip.full_path);
                    self.store.recent_clips.insert(0, clip);
                    self.store.recent_clips.truncate(10);
                    if self.store.appearance.desktop_notifications {
                        send_desktop_notification(
                            "Recording Saved",
                            &format!("{display_name} ({size_label})"),
                        );
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        self.camera_capture.stop();
        self.persist();
    }

    pub fn theme(&self) -> OledM3 {
        OledM3::from_appearance(&self.store.appearance)
    }

    pub fn persist(&self) {
        let _ = self.store.save();
    }

    pub fn sync_preview_target(&self) {
        let target = compute_preview_target(
            &self.store.current,
            self.preview_enabled && self.window_visible,
            self.preview_crop_to_area,
            self.nav,
            self.store.appearance.preview_fps.interval_ms(),
            &self.store.appearance.accent_hex,
        );
        self.preview_handle.update_target(target);
    }

    pub fn refresh_probe_async(&mut self, cx: &mut Context<Self>) {
        if self.is_probing {
            return;
        }
        self.is_probing = true;
        self.status_notice = Some("Scanning displays, cameras, and audio devices...".into());
        let custom_bin = self.store.current.binary_path.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { SystemProbe::run(&custom_bin) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.probe = result;
                view.is_probing = false;
                if (view.store.camera.device.is_empty()
                    || !view
                        .probe
                        .camera_devices
                        .iter()
                        .any(|c| c.path == view.store.camera.device))
                    && let Some(first_cam) = view.probe.camera_devices.first()
                {
                    view.store.camera.device = first_cam.path.clone();
                }
                if let Some(max_hz) = view
                    .store
                    .current
                    .clamp_max_fps_to_display(&view.probe.displays)
                {
                    view.persist();
                    view.status_notice =
                        Some(format!("Adjusted Max FPS to display limit ({max_hz} Hz)"));
                } else {
                    view.status_notice = Some(format!(
                        "Found {} display(s), {} camera(s), {} audio source(s)",
                        view.probe.displays.len(),
                        view.probe.camera_devices.len(),
                        view.probe.audio_sources.len(),
                    ));
                }
                view.store
                    .current
                    .sync_audio_from_mode(&view.probe.audio_sources);
                let target = compute_preview_target(
                    &view.store.current,
                    view.preview_enabled,
                    view.preview_crop_to_area,
                    view.nav,
                    view.store.appearance.preview_fps.interval_ms(),
                    &view.store.appearance.accent_hex,
                );
                view.preview_handle = LivePreviewHandle::start(target);
                if let Some(old) = view.preview_image.take() {
                    cx.drop_image(old, None);
                    view.preview_gen = 0;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn focus_field(&mut self, field: FieldId, window: &mut Window, cx: &mut Context<Self>) {
        self.active_field = Some(field);
        self.field_select_all = false;
        self.confirm_delete_clip = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn apply_profile(&mut self, name: String, mut config: RecorderConfig) {
        // Preserve user's folder, binary path, and display when a preset leaves them empty.
        if config.output_dir.trim().is_empty() && !self.store.current.output_dir.trim().is_empty() {
            config.output_dir = self.store.current.output_dir.clone();
        }
        if config.binary_path.trim().is_empty() && !self.store.current.binary_path.trim().is_empty()
        {
            config.binary_path = self.store.current.binary_path.clone();
        }
        if config.capture_mode == CaptureMode::Display
            && config.output.trim().is_empty()
            && self.probe.displays.len() > 1
        {
            if !self.store.current.output.trim().is_empty() {
                config.output = self.store.current.output.clone();
            } else {
                config.output = self.probe.displays[0].name.clone();
            }
        }
        config.sync_audio_from_mode(&self.probe.audio_sources);
        config.clamp_max_fps_to_display(&self.probe.displays);
        self.store.active_profile = name.clone();
        self.store.current = config;
        self.active_field = None;
        self.runtime_error = None;
        self.persist();
        self.sync_preview_target();
        self.status_notice = Some(format!("Switched to profile '{name}'"));
    }

    pub fn save_current_as_profile(&mut self) {
        let name = self.new_profile_name.trim().to_string();
        if name.is_empty() {
            self.status_notice = Some("Enter a profile name first".into());
            return;
        }
        if let Some(existing) = self
            .store
            .custom_profiles
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&name))
        {
            existing.config = self.store.current.clone();
        } else {
            self.store.custom_profiles.push(NamedProfile {
                name: name.clone(),
                builtin: false,
                config: self.store.current.clone(),
            });
        }
        self.store.active_profile = name.clone();
        self.new_profile_name.clear();
        self.active_field = None;
        self.persist();
        self.status_notice = Some(format!("Saved profile '{name}'"));
    }

    pub fn delete_custom_profile(&mut self, name: &str) {
        self.store.custom_profiles.retain(|p| p.name != name);
        if self.store.active_profile == name {
            self.store.active_profile = "Default".into();
        }
        self.persist();
        self.status_notice = Some(format!("Deleted profile '{name}'"));
    }

    pub fn toggle_camera_overlay(&mut self, cx: &mut Context<Self>) {
        if self.store.camera.enabled {
            self.store.camera.enabled = false;
            self.camera_drag = None;
            self.camera_capture.stop();
            if let Some(old) = self.camera_image.take() {
                cx.drop_image(old, None);
                self.camera_gen = 0;
            }
            self.persist();
            self.status_notice = Some("Camera Overlay disabled".into());
            cx.notify();
            return;
        }

        if !self.probe.has_ffmpeg {
            self.runtime_error =
                Some("Camera Overlay requires ffmpeg in PATH to capture V4L2 webcams.".into());
            self.status_notice = Some("ffmpeg not found".into());
            cx.notify();
            return;
        }

        let device = if !self.store.camera.device.is_empty()
            && self
                .probe
                .camera_devices
                .iter()
                .any(|c| c.path == self.store.camera.device)
        {
            self.store.camera.device.clone()
        } else if let Some(first) = self.probe.camera_devices.first() {
            self.store.camera.device = first.path.clone();
            first.path.clone()
        } else {
            self.runtime_error = Some(
                "No webcam capture device found under /dev/video*. Connect a webcam and click Refresh."
                    .into(),
            );
            self.status_notice = Some("No webcam detected".into());
            cx.notify();
            return;
        };

        self.runtime_error = None;
        self.store.camera.enabled = true;
        self.camera_capture.start_device(&device);
        self.persist();
        self.status_notice = Some("Camera Overlay active (drag to move, corner to resize)".into());
        cx.notify();
    }

    pub fn snap_camera_corner(&mut self, corner: CameraCorner, cx: &mut Context<Self>) {
        let (sw, sh) = home::compute_video_stage_dims(self);
        self.store.camera.snap_to_corner(corner, sw, sh);
        self.persist();
        cx.notify();
    }

    pub fn set_camera_shape(&mut self, shape: CameraShape, cx: &mut Context<Self>) {
        self.store.camera.shape = shape;
        let (sw, sh) = home::compute_video_stage_dims(self);
        self.store.camera.clamp_to_stage(sw, sh);
        self.camera_gen = 0;
        self.persist();
        cx.notify();
    }

    pub fn toggle_camera_mirror(&mut self, cx: &mut Context<Self>) {
        self.store.camera.mirror = !self.store.camera.mirror;
        self.camera_gen = 0;
        self.persist();
        cx.notify();
    }

    pub fn select_camera_device(&mut self, path: String, cx: &mut Context<Self>) {
        self.store.camera.device = path.clone();
        self.persist();
        if self.store.camera.enabled {
            self.camera_gen = 0;
            self.camera_capture.start_device(&path);
            self.status_notice = Some(format!("Camera switched to {path}"));
        }
        cx.notify();
    }

    pub fn set_audio_mode(&mut self, mode: AudioCaptureMode, cx: &mut Context<Self>) {
        self.store.current.audio_mode = mode;
        self.store
            .current
            .sync_audio_from_mode(&self.probe.audio_sources);
        self.persist();
        self.status_notice = Some(format!("Audio: {}", mode.label()));
        cx.notify();
    }

    pub fn select_desktop_audio(&mut self, device: String, cx: &mut Context<Self>) {
        self.store.current.desktop_audio_pinned = !device.trim().is_empty();
        self.store.current.desktop_audio_device = device;
        if !matches!(
            self.store.current.audio_mode,
            AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
        ) {
            self.store.current.audio_mode = AudioCaptureMode::Desktop;
        }
        self.store
            .current
            .sync_audio_from_mode(&self.probe.audio_sources);
        self.persist();
        cx.notify();
    }

    pub fn select_mic_audio(&mut self, device: String, cx: &mut Context<Self>) {
        self.store.current.mic_audio_device = device;
        if !matches!(
            self.store.current.audio_mode,
            AudioCaptureMode::Mic | AudioCaptureMode::DesktopAndMic
        ) {
            self.store.current.audio_mode = AudioCaptureMode::Mic;
        }
        self.store
            .current
            .sync_audio_from_mode(&self.probe.audio_sources);
        self.persist();
        cx.notify();
    }

    pub fn toggle_audio_app(&mut self, app_name: String, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .store
            .current
            .selected_audio_apps
            .iter()
            .position(|a| a.eq_ignore_ascii_case(&app_name))
        {
            self.store.current.selected_audio_apps.remove(pos);
        } else {
            self.store.current.selected_audio_apps.push(app_name);
        }
        self.store.current.app_audio_filter = true;
        if !matches!(
            self.store.current.audio_mode,
            AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
        ) {
            self.store.current.audio_mode = AudioCaptureMode::Desktop;
        }
        self.store
            .current
            .sync_audio_from_mode(&self.probe.audio_sources);
        self.persist();
        cx.notify();
    }

    pub fn refresh_audio_apps_async(&mut self, cx: &mut Context<Self>) {
        self.status_notice = Some("Scanning active audio apps...".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let apps = cx
                .background_executor()
                .spawn(async { probe_active_audio_apps() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let count = apps.len();
                view.probe.active_audio_apps = apps;
                view.status_notice = Some(format!("Found {count} active audio app(s)"));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pick_output_folder(&mut self, cx: &mut Context<Self>) {
        let start_dir = self.store.current.resolved_output_dir();
        let prefer_kde = self.probe.desktop_env.eq_ignore_ascii_case("KDE");
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose Folder to Save Recordings".into()),
        });
        cx.spawn(async move |this, cx| {
            let chosen = match rx.await {
                Ok(Ok(Some(paths))) => Ok(paths.into_iter().next()),
                Ok(Ok(None)) => Ok(None),
                Ok(Err(_)) | Err(_) => {
                    // Portal unavailable (e.g. minimal Sway/Hyprland/Niri/LXQt without portal);
                    // fall back to native DE directory pickers (kdialog / zenity / yad).
                    cx.background_executor()
                        .spawn(async move { pick_folder_native_fallback(&start_dir, prefer_kde) })
                        .await
                }
            };
            match chosen {
                Ok(Some(dir)) => {
                    let _ = this.update(cx, |view, cx| {
                        let friendly = abbreviate_home(&dir);
                        view.store.current.output_dir = dir.to_string_lossy().to_string();
                        view.persist();
                        view.status_notice = Some(format!("Save folder set to {friendly}"));
                        cx.notify();
                    });
                }
                Ok(None) => {}
                Err(msg) => {
                    let _ = this.update(cx, |view, cx| {
                        view.status_notice = Some(msg);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn set_notice(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        self.status_notice = Some(text.clone());
        self.snackbar_seen = Some(text);
        self.snackbar_deadline = Some(Instant::now() + Duration::from_secs(4));
        self.snackbar_gen = self.snackbar_gen.wrapping_add(1);
    }

    pub fn play_saved_clip(&mut self, full_path: &str, cx: &mut Context<Self>) {
        if std::path::Path::new(full_path).exists() {
            open_with_xdg(full_path);
            return;
        }
        self.store
            .recent_clips
            .retain(|c| c.full_path != full_path);
        if self
            .last_saved_clip
            .as_ref()
            .is_some_and(|c| c.full_path == full_path)
        {
            self.last_saved_clip = None;
        }
        self.confirm_delete_clip = None;
        self.persist();
        self.set_notice("Recording file no longer exists on disk (removed from list)");
        cx.notify();
    }

    pub fn delete_saved_clip(&mut self, full_path: &str, cx: &mut Context<Self>) {
        if self.confirm_delete_clip.as_deref() != Some(full_path) {
            self.confirm_delete_clip = Some(full_path.to_string());
            cx.notify();
            return;
        }
        self.confirm_delete_clip = None;
        let removed_msg = match std::fs::remove_file(full_path) {
            Ok(()) => "Deleted recording file",
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                "Removed missing clip from list"
            }
            Err(err) => {
                self.set_notice(format!("Could not delete file: {err}"));
                cx.notify();
                return;
            }
        };
        self.store
            .recent_clips
            .retain(|c| c.full_path != full_path);
        if self
            .last_saved_clip
            .as_ref()
            .is_some_and(|c| c.full_path == full_path)
        {
            self.last_saved_clip = None;
        }
        self.persist();
        self.set_notice(removed_msg);
        cx.notify();
    }

    pub fn clear_recent_clips(&mut self, cx: &mut Context<Self>) {
        self.store.recent_clips.clear();
        self.confirm_delete_clip = None;
        self.persist();
        self.set_notice("Cleared recent recordings list");
        cx.notify();
    }

    pub fn set_auto_stop_minutes(&mut self, mins: u32) {
        let clamped = mins.min(1440);
        self.store.appearance.auto_stop_minutes = clamped;
        self.auto_stop_input = if clamped > 0 {
            clamped.to_string()
        } else {
            String::new()
        };
        self.persist();
    }

    pub fn cancel_countdown(&mut self) {
        self.countdown_remaining = None;
        self.countdown_deadline = None;
    }

    pub fn start_recording(&mut self) {
        let mut launch_cfg = self.store.current.clone();
        launch_cfg.history_enabled = false;
        self.start_recording_with_cfg(&launch_cfg);
    }

    fn start_recording_with_cfg(&mut self, cfg: &RecorderConfig) {
        self.runtime_error = None;
        self.countdown_remaining = None;
        self.countdown_deadline = None;
        let cam_arg = if self.store.camera.enabled && self.camera_capture.is_streaming() {
            Some((self.camera_capture.clone(), self.store.camera.clone()))
        } else {
            None
        };

        match self
            .process
            .start_with_options(cfg, cam_arg, &self.probe.active_audio_apps)
        {
            Ok(()) => {
                let target = self
                    .process
                    .active_output_file()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| cfg.resolved_filename());
                if self.store.appearance.desktop_notifications {
                    let mode_txt = if cfg.history_enabled {
                        "Replay Buffer Active"
                    } else {
                        "Recording Started"
                    };
                    send_desktop_notification(mode_txt, &target);
                }
            }
            Err(e) => {
                let msg = format!("{e:#}");
                self.process.push_system_log(LogLevel::Error, msg.clone());
                self.runtime_error = Some(msg);
            }
        }
    }

    pub fn start_virtual_camera(&mut self) {
        self.runtime_error = None;
        let Some(dev) = self.probe.video_devices.last().cloned() else {
            let msg = "No v4l2loopback virtual camera output found (physical webcams are used in Camera Overlay). Load v4l2loopback with: sudo modprobe v4l2loopback".to_string();
            self.process.push_system_log(LogLevel::Error, msg.clone());
            self.status_notice = Some("Virtual Cam requires v4l2loopback".into());
            self.runtime_error = Some(msg);
            return;
        };

        let mut vcam_cfg = self.store.current.clone();
        vcam_cfg.ffmpeg_muxer = "v4l2".into();
        if !vcam_cfg.filename.starts_with("/dev/video") {
            vcam_cfg.filename = dev;
        }
        vcam_cfg.audio = false;
        vcam_cfg.auto_timestamp = false;
        vcam_cfg.history_enabled = false;

        match self.process.start(&vcam_cfg) {
            Ok(()) => {
                self.status_notice =
                    Some(format!("Virtual Camera streaming to {}", vcam_cfg.filename));
            }
            Err(e) => {
                let msg = format!("{e:#}");
                self.process.push_system_log(LogLevel::Error, msg.clone());
                self.status_notice = Some("Virtual Camera failed".into());
                self.runtime_error = Some(msg);
            }
        }
    }

    pub fn stop_recording(&mut self) {
        if let Err(e) = self.process.stop() {
            self.process.push_system_log(LogLevel::Error, format!("{e:#}"));
            self.status_notice = Some(format!("Stop failed: {e}"));
        }
    }

    pub fn flush_history(&mut self) {
        match self.process.flush_history() {
            Ok(()) => {
                self.status_notice = Some("Saved replay buffer (SIGUSR1)".into());
                if self.store.appearance.desktop_notifications {
                    send_desktop_notification(
                        "Replay Saved",
                        "Flushed rolling replay buffer to disk",
                    );
                }
            }
            Err(e) => {
                self.process.push_system_log(LogLevel::Error, format!("{e:#}"));
                self.status_notice = Some(format!("Save replay failed: {e}"));
            }
        }
    }

    pub fn pick_region_slurp(&mut self, cx: &mut Context<Self>) {
        if !self.probe.has_slurp {
            self.status_notice = Some("slurp is not installed in PATH".into());
            cx.notify();
            return;
        }
        self.status_notice = Some("Draw a region on screen with slurp...".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async { run_slurp() }).await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok((x, y, w, h)) => {
                        view.store.current.region_x = x.to_string();
                        view.store.current.region_y = y.to_string();
                        view.store.current.region_w = w.to_string();
                        view.store.current.region_h = h.to_string();
                        let clamped = view
                            .store
                            .current
                            .clamp_max_fps_to_display(&view.probe.displays);
                        view.persist();
                        view.sync_preview_target();
                        view.status_notice = Some(match clamped {
                            Some(max_hz) => format!(
                                "Selected region {x},{y} ({w}x{h}); Max FPS capped at {max_hz} Hz"
                            ),
                            None => format!("Selected region {x},{y} ({w}x{h})"),
                        });
                    }
                    Err(e) => {
                        view.status_notice = Some(format!("slurp: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn generate_and_copy_completions(
        &mut self,
        shell: CompletionShell,
        cx: &mut Context<Self>,
    ) {
        match ProcessController::generate_completions(&self.store.current.binary_path, shell) {
            Ok(script) => {
                cx.write_to_clipboard(ClipboardItem::new_string(script));
                self.status_notice = Some(format!(
                    "Copied {} shell completions to clipboard",
                    shell.label()
                ));
            }
            Err(e) => {
                self.status_notice = Some(format!("Completions failed: {e}"));
            }
        }
        cx.notify();
    }

    pub fn update_hue_from_mouse_x(&mut self, mouse_x: Pixels) -> bool {
        let bounds_opt = self.hue_bar_bounds.lock().ok().and_then(|g| *g);
        let Some(bounds) = bounds_opt else {
            return false;
        };
        let width = f32::from(bounds.size.width);
        if width <= 1.0 {
            return false;
        }
        let rel = ((f32::from(mouse_x) - f32::from(bounds.origin.x)) / width).clamp(0.0, 0.999);
        let hue = rel * 360.0;
        let (r, g, b) = hsl_to_rgb(hue, 0.86, 0.54);
        let hex = format_hex_rgb(r, g, b);
        if self.store.appearance.accent_hex != hex {
            self.store.appearance.accent_hex = hex;
            return true;
        }
        false
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.is_dragging_hue {
            if self.update_hue_from_mouse_x(event.position.x) {
                cx.notify();
            }
            return;
        }
        let Some(drag) = self.camera_drag else {
            return;
        };
        match drag {
            CameraDrag::Move {
                start_mouse,
                start_pos_x,
                start_pos_y,
                stage_w,
                stage_h,
            } => {
                let dx = (f32::from(event.position.x) - f32::from(start_mouse.x)) / stage_w.max(1.0);
                let dy = (f32::from(event.position.y) - f32::from(start_mouse.y)) / stage_h.max(1.0);
                self.store.camera.pos_x = start_pos_x + dx;
                self.store.camera.pos_y = start_pos_y + dy;
                self.store.camera.clamp_to_stage(stage_w, stage_h);
                cx.notify();
            }
            CameraDrag::Resize {
                start_mouse,
                start_width_frac,
                stage_w,
                stage_h,
            } => {
                let dx = (f32::from(event.position.x) - f32::from(start_mouse.x)) / stage_w.max(1.0);
                self.store.camera.width_frac = (start_width_frac + dx).clamp(0.12, 0.55);
                self.store.camera.clamp_to_stage(stage_w, stage_h);
                cx.notify();
            }
        }
    }

    fn on_mouse_up(&mut self, _event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;
        if self.is_dragging_hue {
            self.is_dragging_hue = false;
            self.sync_preview_target();
            changed = true;
        }
        if self.camera_drag.take().is_some() {
            changed = true;
        }
        if changed {
            self.persist();
            cx.notify();
        }
    }

    fn visible_fields(&self) -> Vec<FieldId> {
        match self.nav {
            NavSection::Record => vec![FieldId::Filename, FieldId::AutoStopMinutes],
            NavSection::Presets => vec![FieldId::NewProfileName],
            NavSection::Console => vec![FieldId::BinaryPath],
            NavSection::Advanced => match self.adv_tab {
                AdvancedTab::Appearance => vec![FieldId::AccentHex, FieldId::AutoStopMinutes],
                AdvancedTab::Capture => match self.store.current.capture_mode {
                    CaptureMode::Display => vec![FieldId::OutputName],
                    CaptureMode::Region => vec![
                        FieldId::RegionX,
                        FieldId::RegionY,
                        FieldId::RegionW,
                        FieldId::RegionH,
                    ],
                },
                AdvancedTab::Video => {
                    let mut f = vec![
                        FieldId::VideoBitrate,
                        FieldId::MaxFps,
                        FieldId::EncodeWidth,
                        FieldId::EncodeHeight,
                        FieldId::EncodePixfmt,
                        FieldId::GopSize,
                        FieldId::DriDevice,
                        FieldId::FfmpegEncoder,
                    ];
                    for i in 0..self.store.current.ffmpeg_encoder_options.len() {
                        f.push(FieldId::EncoderOptKey(i));
                        f.push(FieldId::EncoderOptVal(i));
                    }
                    f
                }
                AdvancedTab::Audio => vec![
                    FieldId::AudioBackend,
                    FieldId::AudioBitrate,
                    FieldId::FfmpegAudioEncoder,
                    FieldId::AudioDevice,
                ],
                AdvancedTab::Output => {
                    let mut f = vec![FieldId::OutputDir, FieldId::Filename, FieldId::FfmpegMuxer];
                    for i in 0..self.store.current.ffmpeg_muxer_options.len() {
                        f.push(FieldId::MuxerOptKey(i));
                        f.push(FieldId::MuxerOptVal(i));
                    }
                    f
                }
                AdvancedTab::Replay => vec![FieldId::HistorySeconds],
            },
        }
    }

    fn cycle_field(&mut self, reverse: bool) {
        let fields = self.visible_fields();
        if fields.is_empty() {
            return;
        }
        self.active_field = match self.active_field {
            None => Some(fields[0]),
            Some(cur) => {
                let pos = fields.iter().position(|f| *f == cur).unwrap_or(0);
                let next = if reverse {
                    (pos + fields.len() - 1) % fields.len()
                } else {
                    (pos + 1) % fields.len()
                };
                Some(fields[next])
            }
        };
    }

    fn field_mut(&mut self, field: FieldId) -> Option<&mut String> {
        let c = &mut self.store.current;
        match field {
            FieldId::OutputName => Some(&mut c.output),
            FieldId::RegionX => Some(&mut c.region_x),
            FieldId::RegionY => Some(&mut c.region_y),
            FieldId::RegionW => Some(&mut c.region_w),
            FieldId::RegionH => Some(&mut c.region_h),
            FieldId::VideoBitrate => Some(&mut c.bitrate_value),
            FieldId::MaxFps => Some(&mut c.max_fps),
            FieldId::EncodeWidth => Some(&mut c.encode_width),
            FieldId::EncodeHeight => Some(&mut c.encode_height),
            FieldId::EncodePixfmt => Some(&mut c.encode_pixfmt),
            FieldId::GopSize => Some(&mut c.gop_size),
            FieldId::DriDevice => Some(&mut c.dri_device),
            FieldId::FfmpegEncoder => Some(&mut c.ffmpeg_encoder),
            FieldId::EncoderOptKey(i) => c.ffmpeg_encoder_options.get_mut(i).map(|kv| &mut kv.key),
            FieldId::EncoderOptVal(i) => {
                c.ffmpeg_encoder_options.get_mut(i).map(|kv| &mut kv.value)
            }
            FieldId::AudioDevice => Some(&mut c.audio_device),
            FieldId::AudioBackend => Some(&mut c.audio_backend),
            FieldId::AudioBitrate => Some(&mut c.audio_bitrate_value),
            FieldId::FfmpegAudioEncoder => Some(&mut c.ffmpeg_audio_encoder),
            FieldId::OutputDir => Some(&mut c.output_dir),
            FieldId::Filename => Some(&mut c.filename),
            FieldId::FfmpegMuxer => Some(&mut c.ffmpeg_muxer),
            FieldId::MuxerOptKey(i) => c.ffmpeg_muxer_options.get_mut(i).map(|kv| &mut kv.key),
            FieldId::MuxerOptVal(i) => c.ffmpeg_muxer_options.get_mut(i).map(|kv| &mut kv.value),
            FieldId::HistorySeconds => Some(&mut c.history_seconds),
            FieldId::BinaryPath => Some(&mut c.binary_path),
            FieldId::NewProfileName => Some(&mut self.new_profile_name),
            FieldId::AccentHex => Some(&mut self.store.appearance.accent_hex),
            FieldId::AutoStopMinutes => Some(&mut self.auto_stop_input),
        }
    }

    fn on_field_edited(&mut self, field: FieldId) {
        match field {
            FieldId::MaxFps => {
                sanitize_decimal(&mut self.store.current.max_fps, 6);
                if let Some(max_hz) = self
                    .store
                    .current
                    .clamp_max_fps_to_display(&self.probe.displays)
                {
                    self.status_notice =
                        Some(format!("Max FPS capped at display refresh rate ({max_hz} Hz)"));
                }
                self.persist();
                return;
            }
            FieldId::AutoStopMinutes => {
                let digits: String = self
                    .auto_stop_input
                    .chars()
                    .filter(|c| c.is_ascii_digit())
                    .take(4)
                    .collect();
                let parsed = digits.parse::<u32>().unwrap_or(0).min(1440);
                self.auto_stop_input = if parsed > 0 {
                    parsed.to_string()
                } else {
                    String::new()
                };
                self.store.appearance.auto_stop_minutes = parsed;
                self.persist();
                return;
            }
            FieldId::AccentHex => {
                let hex_digits: String = self
                    .store
                    .appearance
                    .accent_hex
                    .chars()
                    .filter(|c| c.is_ascii_hexdigit())
                    .take(6)
                    .map(|c| c.to_ascii_uppercase())
                    .collect();
                self.store.appearance.accent_hex = if hex_digits.is_empty() {
                    String::new()
                } else {
                    format!("#{hex_digits}")
                };
                self.persist();
                self.sync_preview_target();
                return;
            }
            FieldId::VideoBitrate => sanitize_decimal(&mut self.store.current.bitrate_value, 8),
            FieldId::AudioBitrate => {
                sanitize_decimal(&mut self.store.current.audio_bitrate_value, 8);
            }
            FieldId::RegionX => sanitize_signed_int(&mut self.store.current.region_x, 6),
            FieldId::RegionY => sanitize_signed_int(&mut self.store.current.region_y, 6),
            FieldId::RegionW => sanitize_uint(&mut self.store.current.region_w, 5),
            FieldId::RegionH => sanitize_uint(&mut self.store.current.region_h, 5),
            FieldId::EncodeWidth => sanitize_uint(&mut self.store.current.encode_width, 5),
            FieldId::EncodeHeight => sanitize_uint(&mut self.store.current.encode_height, 5),
            FieldId::GopSize => sanitize_uint(&mut self.store.current.gop_size, 5),
            FieldId::HistorySeconds => sanitize_uint(&mut self.store.current.history_seconds, 5),
            FieldId::AudioDevice => {
                let dev = self.store.current.audio_device.trim().to_string();
                match self.store.current.audio_mode {
                    AudioCaptureMode::Muted if !dev.is_empty() => {
                        self.store.current.audio = true;
                        if dev.ends_with(".monitor") {
                            self.store.current.audio_mode = AudioCaptureMode::Desktop;
                            self.store.current.desktop_audio_device = dev;
                            self.store.current.desktop_audio_pinned = true;
                        } else {
                            self.store.current.audio_mode = AudioCaptureMode::Mic;
                            self.store.current.mic_audio_device = dev;
                        }
                    }
                    AudioCaptureMode::Desktop => {
                        self.store.current.desktop_audio_pinned = !dev.is_empty();
                        self.store.current.desktop_audio_device = dev;
                    }
                    AudioCaptureMode::Mic => {
                        self.store.current.mic_audio_device = dev;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if field != FieldId::NewProfileName {
            self.persist();
        }
        if matches!(
            field,
            FieldId::OutputName
                | FieldId::RegionX
                | FieldId::RegionY
                | FieldId::RegionW
                | FieldId::RegionH
        ) {
            self.sync_preview_target();
        }
    }

    fn handle_keystroke(
        &mut self,
        ks: &Keystroke,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key_lower = ks.key.to_ascii_lowercase();
        let ctrl = ks.modifiers.control || ks.modifiers.platform;

        if key_lower == "escape" {
            self.active_field = None;
            self.field_select_all = false;
            self.camera_drag = None;
            self.is_dragging_hue = false;
            self.show_shortcuts = false;
            self.confirm_delete_clip = None;
            if self.countdown_remaining.is_some() {
                self.cancel_countdown();
            }
            cx.notify();
            return;
        }

        if key_lower == "tab" {
            self.field_select_all = false;
            self.cycle_field(ks.modifiers.shift);
            cx.notify();
            return;
        }

        if ctrl && key_lower == "q" {
            let _ = self.cmd_tx.send(AppCommand::Quit);
            return;
        }

        if key_lower == "f9" || (ctrl && key_lower == "r") {
            self.start_or_stop_standard_recording();
            cx.notify();
            return;
        }

        if key_lower == "f10" || (ctrl && key_lower == "s") {
            if self.process.state() == RecordingState::BufferingHistory {
                self.flush_history();
                self.sync_tray();
                cx.notify();
            } else if !self.process.is_running() && self.countdown_remaining.is_none() {
                self.start_replay_buffer();
                cx.notify();
            } else if self.process.is_running() {
                self.set_notice("Replay buffer is not active (press F9 to stop recording)");
                cx.notify();
            }
            return;
        }

        if ctrl && key_lower == "k" {
            self.toggle_camera_overlay(cx);
            return;
        }
        if ctrl && key_lower == "m" {
            let next = match self.store.current.audio_mode {
                AudioCaptureMode::Muted => AudioCaptureMode::Desktop,
                AudioCaptureMode::Desktop => AudioCaptureMode::Mic,
                AudioCaptureMode::Mic => AudioCaptureMode::DesktopAndMic,
                AudioCaptureMode::DesktopAndMic => AudioCaptureMode::Muted,
            };
            self.set_audio_mode(next, cx);
            return;
        }
        if ctrl && key_lower == "t" {
            let next = self.store.appearance.theme.next();
            self.store.appearance.theme = next;
            self.persist();
            self.status_notice = Some(format!("Theme: {}", next.label()));
            cx.notify();
            return;
        }

        if self.active_field.is_none() && !ctrl && !ks.modifiers.alt {
            if key_lower == "?" || ks.key_char.as_deref() == Some("?") {
                self.show_shortcuts = !self.show_shortcuts;
                cx.notify();
                return;
            }
            match key_lower.as_str() {
                "1" => {
                    self.nav = NavSection::Record;
                    self.sync_preview_target();
                    cx.notify();
                    return;
                }
                "2" => {
                    self.nav = NavSection::Presets;
                    self.sync_preview_target();
                    cx.notify();
                    return;
                }
                "3" => {
                    self.nav = NavSection::Advanced;
                    self.sync_preview_target();
                    cx.notify();
                    return;
                }
                "4" => {
                    self.nav = NavSection::Console;
                    self.sync_preview_target();
                    cx.notify();
                    return;
                }
                "space" if self.nav == NavSection::Record => {
                    self.preview_enabled = !self.preview_enabled;
                    if !self.preview_enabled
                        && let Some(old) = self.preview_image.take()
                    {
                        cx.drop_image(old, None);
                        self.preview_gen = 0;
                    }
                    self.sync_preview_target();
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        let Some(field) = self.active_field else {
            return;
        };

        if key_lower == "enter" {
            self.field_select_all = false;
            if field == FieldId::NewProfileName {
                self.save_current_as_profile();
            } else {
                self.active_field = None;
            }
            cx.notify();
            return;
        }

        if ctrl && key_lower == "a" {
            self.field_select_all = true;
            cx.notify();
            return;
        }

        if ctrl && key_lower == "x" {
            self.field_select_all = false;
            if let Some(buf) = self.field_mut(field) {
                let text = buf.clone();
                buf.clear();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            self.on_field_edited(field);
            cx.notify();
            return;
        }

        if ctrl && key_lower == "v" {
            if let Some(item) = cx.read_from_clipboard()
                && let Some(text) = item.text()
            {
                let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                let replace_all = self.field_select_all;
                self.field_select_all = false;
                if let Some(buf) = self.field_mut(field) {
                    if replace_all {
                        buf.clear();
                    }
                    buf.push_str(&clean);
                }
                self.on_field_edited(field);
                cx.notify();
            }
            return;
        }

        if ctrl && key_lower == "c" {
            if let Some(buf) = self.field_mut(field) {
                let text = buf.clone();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            return;
        }

        if ctrl && (key_lower == "u" || key_lower == "backspace") {
            self.field_select_all = false;
            if let Some(buf) = self.field_mut(field) {
                buf.clear();
            }
            self.on_field_edited(field);
            cx.notify();
            return;
        }

        if key_lower == "backspace" || key_lower == "delete" {
            let clear_all = self.field_select_all;
            self.field_select_all = false;
            if let Some(buf) = self.field_mut(field) {
                if clear_all {
                    buf.clear();
                } else {
                    buf.pop();
                }
            }
            self.on_field_edited(field);
            cx.notify();
            return;
        }

        if !ctrl && !ks.modifiers.alt {
            if let Some(ch) = &ks.key_char {
                let clean: String = ch.chars().filter(|c| !c.is_control()).collect();
                if !clean.is_empty() {
                    let replace_all = self.field_select_all;
                    self.field_select_all = false;
                    if let Some(buf) = self.field_mut(field) {
                        if replace_all {
                            buf.clear();
                        }
                        buf.push_str(&clean);
                    }
                    self.on_field_edited(field);
                    cx.notify();
                }
            } else if key_lower == "space" {
                let replace_all = self.field_select_all;
                self.field_select_all = false;
                if let Some(buf) = self.field_mut(field) {
                    if replace_all {
                        buf.clear();
                    }
                    buf.push(' ');
                }
                self.on_field_edited(field);
                cx.notify();
            }
        }
    }
}

fn sanitize_uint(buf: &mut String, max_len: usize) {
    *buf = buf
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(max_len)
        .collect();
}

fn sanitize_signed_int(buf: &mut String, max_len: usize) {
    let mut out = String::new();
    for (idx, c) in buf.chars().enumerate() {
        if (idx == 0 && c == '-') || c.is_ascii_digit() {
            out.push(c);
            if out.len() >= max_len {
                break;
            }
        }
    }
    *buf = out;
}

fn sanitize_decimal(buf: &mut String, max_len: usize) {
    let mut seen_dot = false;
    *buf = buf
        .chars()
        .filter(|c| {
            if c.is_ascii_digit() {
                true
            } else if *c == '.' && !seen_dot {
                seen_dot = true;
                true
            } else {
                false
            }
        })
        .take(max_len)
        .collect();
}

fn compute_preview_target(
    cfg: &RecorderConfig,
    preview_enabled: bool,
    crop_to_area: bool,
    nav: NavSection,
    interval_ms: u64,
    accent_hex: &str,
) -> PreviewTarget {
    let crop_region = if cfg.capture_mode == CaptureMode::Region {
        match (
            cfg.region_x.trim().parse::<i32>(),
            cfg.region_y.trim().parse::<i32>(),
            cfg.region_w.trim().parse::<u32>(),
            cfg.region_h.trim().parse::<u32>(),
        ) {
            (Ok(x), Ok(y), Ok(w), Ok(h)) if w > 0 && h > 0 => Some((x, y, w, h)),
            _ => None,
        }
    } else {
        None
    };

    PreviewTarget {
        enabled: preview_enabled && nav == NavSection::Record,
        output_name: cfg.output.trim().to_string(),
        cap_cursor: cfg.cap_cursor,
        crop_region,
        crop_to_area,
        interval_ms,
        accent_rgb: parse_hex_rgb(accent_hex).unwrap_or((0xa8, 0xc7, 0xfa)),
    }
}

impl Focusable for StudioView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for StudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        self.viewport_w = f32::from(vp.width).max(640.0);
        self.viewport_h = f32::from(vp.height).max(500.0);

        let t = self.theme();
        let issues = self.store.current.validate(&self.probe.displays);

        let profile_label = format!("Profile: {}", self.store.active_profile);

        let resolved_dir = self.store.current.resolved_output_dir();
        let free_bytes = free_disk_bytes(&resolved_dir);
        let low_disk = free_bytes.is_some_and(|b| b < 2_000_000_000);
        let free_pill_text = free_bytes.map(|b| format!("{} free", format_bytes(b)));

        let live_state_badge = match self.process.state() {
            RecordingState::Recording => {
                Some((t.record_container, t.on_record_container, t.record, "LIVE REC"))
            }
            RecordingState::BufferingHistory => Some((
                t.primary_container,
                t.on_primary_container,
                t.primary,
                "REPLAY BUFFER",
            )),
            RecordingState::Stopping => Some((
                t.secondary_container,
                t.on_secondary_container,
                t.primary,
                "SAVING",
            )),
            RecordingState::Compositing => Some((
                t.secondary_container,
                t.on_secondary_container,
                t.primary,
                "COMPOSITING",
            )),
            RecordingState::Idle => None,
        };

        let decorations = window.window_decorations();
        let is_csd = matches!(decorations, Decorations::Client { .. });
        let csd_tiling = match decorations {
            Decorations::Client { tiling } => tiling,
            Decorations::Server => Tiling::default(),
        };
        let window_controls = window.window_controls();
        let is_maximized = window.is_maximized();
        let button_layout = cx
            .button_layout()
            .unwrap_or_else(WindowButtonLayout::linux_default);

        let close_hides_to_tray = self.store.appearance.close_to_tray
            && (self.tray_handle.is_registered()
                || self.process.is_running()
                || self.countdown_remaining.is_some());

        let shortcuts_open = self.show_shortcuts;
        let mut left_header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0));
        if is_csd
            && let Some(left_btns) = render_csd_controls(
                t,
                "csd-left",
                &button_layout.left,
                window_controls,
                is_maximized,
                close_hides_to_tray,
                cx,
            )
        {
            left_header = left_header.child(left_btns);
        }
        left_header = left_header
            .child(
                div()
                    .flex_shrink_0()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(t.on_surface)
                    .child(self.nav.title()),
            )
            .children(live_state_badge.map(|(bg, fg, dot, label)| {
                div()
                    .px(px(9.0))
                    .py(px(3.0))
                    .rounded_full()
                    .bg(bg)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(widgets::status_dot(dot))
                    .child(
                        div()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(fg)
                            .child(label),
                    )
            }))
            .children(free_pill_text.map(|txt| {
                div()
                    .id("top-free-disk")
                    .px(px(if low_disk { 10.0 } else { 4.0 }))
                    .py(px(3.0))
                    .rounded_full()
                    .when(low_disk, |d| d.bg(t.amber_container))
                    .tooltip(widgets::tip(
                        t,
                        "Available free disk space on your selected recordings folder",
                    ))
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(if low_disk {
                        t.on_amber_container
                    } else {
                        t.on_surface_muted
                    })
                    .child(txt)
            }));

        let mut right_header = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("top-profile-btn")
                    .flex_shrink_0()
                    .h(px(32.0))
                    .px(px(14.0))
                    .rounded_full()
                    .bg(t.surface_card)
                    .hover(move |s| s.bg(t.surface_hover))
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .tooltip(widgets::tip(
                        t,
                        "Active profile (click to open Presets & Profiles)",
                    ))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.nav = NavSection::Presets;
                        this.active_field = None;
                        this.sync_preview_target();
                        cx.notify();
                    }))
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_variant)
                    .child(profile_label),
            )
            .child(
                div()
                    .id("top-shortcuts-btn")
                    .flex_shrink_0()
                    .h(px(32.0))
                    .px(px(14.0))
                    .rounded_full()
                    .bg(if self.show_shortcuts {
                        t.primary_container
                    } else {
                        t.secondary_container
                    })
                    .hover(move |s| {
                        s.bg(if shortcuts_open {
                            t.primary_container_hover
                        } else {
                            t.secondary_container_hover
                        })
                    })
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(if self.show_shortcuts {
                        t.on_primary_container
                    } else {
                        t.on_secondary_container
                    })
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_shortcuts = !this.show_shortcuts;
                        cx.notify();
                    }))
                    .tooltip(widgets::tip(t, "Show or hide keyboard shortcuts (?)"))
                    .child("? Keys"),
            );

        if is_csd
            && let Some(right_btns) = render_csd_controls(
                t,
                "csd-right",
                &button_layout.right,
                window_controls,
                is_maximized,
                close_hides_to_tray,
                cx,
            )
        {
            right_header = right_header.child(right_btns);
        }

        let mut top_bar = div()
            .id("app-top-bar")
            .w_full()
            .min_w_0()
            .px(t.pad(22.0))
            .pt(t.pad(14.0))
            .pb(t.pad(8.0))
            .bg(t.bg_oled)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(t.gap(10.0))
            .child(left_header)
            .child(right_header);

        if is_csd {
            let can_maximize = window_controls.maximize;
            top_bar = top_bar.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if event.click_count == 2 && can_maximize {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
                cx.stop_propagation();
            });
            if window_controls.window_menu {
                top_bar = top_bar.on_mouse_down(MouseButton::Right, |event, window, cx| {
                    window.show_window_menu(event.position);
                    cx.stop_propagation();
                });
            }
        }

        let mut content = div()
            .id("oled-main-scroll")
            .flex_1()
            .w_full()
            .min_w_0()
            .overflow_y_scroll()
            .px(t.pad(22.0))
            .pb(t.pad(14.0))
            .flex()
            .flex_col()
            .gap(t.gap(14.0));

        if self.show_shortcuts {
            let pairs = [
                ("F9 / Ctrl+R", "Start or Stop Recording"),
                ("F10 / Ctrl+S", "Start Replay Buffer / Save Replay"),
                ("Space", "Pause / Resume Live Preview"),
                ("Ctrl+K", "Toggle Camera Overlay"),
                ("Ctrl+M", "Cycle Audio Mode"),
                ("Ctrl+T", "Cycle Theme"),
                ("Ctrl+Q", "Quit WL ScreenRec"),
                ("1 - 4", "Switch Views"),
                ("Tab / Esc", "Next Field / Cancel"),
            ];
            let mut pills = div().flex().flex_wrap().gap(px(8.0));
            for (k, desc) in pairs {
                pills = pills.child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(12.0))
                        .bg(t.surface_low)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(t.primary_container)
                                .text_xs()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.on_primary_container)
                                .child(k),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.on_surface_variant)
                                .child(desc),
                        ),
                );
            }
            content = content.child(
                div()
                    .w_full()
                    .min_w_0()
                    .p(t.pad(16.0))
                    .rounded(px(22.0))
                    .bg(t.surface_card)
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(t.gap(10.0))
                                    .child(
                                        div()
                                            .w(t.s(28.0))
                                            .h(t.s(28.0))
                                            .rounded(px(9.0))
                                            .bg(t.primary_container)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                Icon::Terminal
                                                    .render(t.icon(15.0), t.on_primary_container),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(t.on_surface)
                                            .child("Keyboard Shortcuts"),
                                    ),
                            )
                            .child(
                                widgets::m3_icon_button(t, "close-shortcuts", Icon::Close, false)
                                    .tooltip(widgets::tip(t, "Close shortcuts sheet (?)"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_shortcuts = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(pills),
            );
        }

        if let Some(clip) = &self.last_saved_clip {
            let play_path = clip.full_path.clone();
            let folder_path = PathBuf::from(&clip.full_path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| ".".into());
            let copy_path = clip.full_path.clone();

            content = content.child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .px(t.pad(14.0))
                    .py(t.pad(10.0))
                    .bg(t.green_container)
                    .rounded(px(14.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(Icon::Check.render(t.icon(18.0), t.on_green_container))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .text_color(t.on_green_container)
                                    .child(format!(
                                        "Saved {} ({})",
                                        clip.display_name, clip.size_label
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                widgets::m3_button(t, "saved-play", "Play Video", Some(Icon::Play), true)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.play_saved_clip(&play_path, cx);
                                    })),
                            )
                            .child(
                                widgets::m3_button(t, "saved-folder", "Open Folder", Some(Icon::Folder), false)
                                    .on_click(cx.listener(move |_, _, _, _| {
                                        open_with_xdg(&folder_path);
                                    })),
                            )
                            .child(
                                widgets::m3_button(t, "saved-copy", "Copy Path", Some(Icon::Copy), false)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(copy_path.clone()));
                                        this.set_notice("Copied recording path");
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("saved-dismiss")
                                    .flex_shrink_0()
                                    .w(px(30.0))
                                    .h(px(30.0))
                                    .rounded_full()
                                    .hover(move |s| s.bg(t.surface_hover))
                                    .active(|s| s.opacity(0.85))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.last_saved_clip = None;
                                        cx.notify();
                                    }))
                                    .child(Icon::Close.render(16.0, t.on_green_container)),
                            ),
                    ),
            );
        }

        if let Some(err_msg) = &self.runtime_error {
            content = content.child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap(px(12.0))
                    .px(t.pad(14.0))
                    .py(t.pad(10.0))
                    .bg(t.record_container)
                    .rounded(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.0))
                            .flex()
                            .items_start()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .pt(px(1.0))
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_record_container)
                                    .child("ERROR"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .text_color(t.on_record_container)
                                    .child(err_msg.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                widgets::m3_button(
                                    t,
                                    "err-open-console",
                                    "View Console",
                                    None,
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.nav = NavSection::Console;
                                    this.sync_preview_target();
                                    cx.notify();
                                })),
                            )
                            .child(
                                div()
                                    .id("err-dismiss")
                                    .flex_shrink_0()
                                    .w(px(30.0))
                                    .h(px(30.0))
                                    .rounded_full()
                                    .hover(move |s| s.bg(t.surface_hover))
                                    .active(|s| s.opacity(0.85))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.runtime_error = None;
                                        cx.notify();
                                    }))
                                    .child(Icon::Close.render(16.0, t.on_record_container)),
                            ),
                    ),
            );
        }

        for issue in &issues {
            if issue.field == "ffmpeg_muxer" {
                content = content.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .justify_between()
                        .gap(px(12.0))
                        .px(t.pad(14.0))
                        .py(t.pad(10.0))
                        .bg(t.record_container)
                        .rounded(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.0))
                                .flex()
                                .items_start()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .pt(px(1.0))
                                        .text_xs()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.on_record_container)
                                        .child("ERROR"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(t.on_record_container)
                                        .child(issue.message.clone()),
                                ),
                        )
                        .child(
                            widgets::m3_button(
                                t,
                                "fix-clear-v4l2",
                                "Reset Muxer to Auto",
                                None,
                                true,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.current.ffmpeg_muxer.clear();
                                this.store.active_profile = "Default".into();
                                this.persist();
                                this.status_notice = Some("Reset muxer to Auto".into());
                                cx.notify();
                            })),
                        ),
                );
            } else if issue.field == "max_fps" {
                let max_hz_opt = self.store.current.active_display_max_hz(&self.probe.displays);
                let btn_label = match max_hz_opt {
                    Some(hz) => format!("Use Display Max ({hz} Hz)"),
                    None => "Reset to Max Hz".into(),
                };
                content = content.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .justify_between()
                        .gap(px(12.0))
                        .px(t.pad(14.0))
                        .py(t.pad(10.0))
                        .bg(t.record_container)
                        .rounded(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.0))
                                .flex()
                                .items_start()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .pt(px(1.0))
                                        .text_xs()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.on_record_container)
                                        .child("ERROR"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(t.on_record_container)
                                        .child(issue.message.clone()),
                                ),
                        )
                        .child(
                            widgets::m3_button(t, "fix-max-fps", btn_label, None, true).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.store.current.max_fps.clear();
                                    this.persist();
                                    this.status_notice = Some(match max_hz_opt {
                                        Some(hz) => format!("Capture set to native display max ({hz} Hz)"),
                                        None => "Capture set to native display max Hz".into(),
                                    });
                                    cx.notify();
                                }),
                            ),
                        ),
                );
            } else {
                content = content.child(widgets::callout_strip(
                    t,
                    issue.severity == IssueSeverity::Error,
                    issue.message.clone(),
                ));
            }
        }

        let view_anim_key = match self.nav {
            NavSection::Advanced => (self.nav as usize) * 10 + (self.adv_tab as usize),
            other => other as usize,
        };

        let mut view_body = div().w_full().min_w_0().flex().flex_col().gap(t.gap(14.0));
        match self.nav {
            NavSection::Record => {
                view_body = view_body.child(home::render_home_view(self, cx));
            }
            NavSection::Presets => {
                view_body = view_body.child(presets::render_presets_view(self, cx));
            }
            NavSection::Advanced => {
                let mut tab_bar = div()
                    .w_full()
                    .min_w_0()
                    .p(px(4.0))
                    .rounded_full()
                    .bg(t.surface_low)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(3.0));
                for &tab in AdvancedTab::ALL {
                    let selected = self.adv_tab == tab;
                    let hover_bg = if selected {
                        t.primary_container_hover
                    } else {
                        t.surface_hover
                    };
                    tab_bar = tab_bar.child(
                        div()
                            .id(("adv-subtab", tab as usize))
                            .flex_shrink_0()
                            .h(t.s(34.0))
                            .px(t.s(14.0))
                            .rounded_full()
                            .bg(if selected {
                                t.primary_container
                            } else {
                                gpui::rgba(0x00000000)
                            })
                            .hover(move |s| s.bg(hover_bg))
                            .active(|s| s.opacity(0.85))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.adv_tab = tab;
                                this.active_field = None;
                                cx.notify();
                            }))
                            .child(tab.icon().render(
                                t.icon(15.0),
                                if selected {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_variant
                                },
                            ))
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(if selected {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(if selected {
                                        t.on_primary_container
                                    } else {
                                        t.on_surface_variant
                                    })
                                    .child(tab.label()),
                            ),
                    );
                }

                content = content.child(tab_bar);
                match self.adv_tab {
                    AdvancedTab::Appearance => {
                        view_body =
                            view_body.child(tabs::appearance::render_appearance_tab(self, cx));
                    }
                    AdvancedTab::Capture => {
                        view_body = view_body.child(tabs::capture::render_capture_tab(self, cx));
                    }
                    AdvancedTab::Video => {
                        view_body = view_body.child(tabs::video::render_video_tab(self, cx));
                    }
                    AdvancedTab::Audio => {
                        view_body = view_body.child(tabs::audio::render_audio_tab(self, cx));
                    }
                    AdvancedTab::Output => {
                        view_body = view_body.child(tabs::output::render_output_tab(self, cx));
                    }
                    AdvancedTab::Replay => {
                        view_body = view_body.child(tabs::replay::render_replay_tab(self, cx));
                    }
                }
            }
            NavSection::Console => {
                view_body = view_body.child(tabs::logs::render_logs_tab(self, cx));
            }
        }

        let animated_view = view_body.with_animation(
            ("view-enter", view_anim_key),
            Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
            |el, delta| el.opacity(0.2 + 0.8 * delta).mt(px(8.0 * (1.0 - delta))),
        );

        content = content.child(animated_view);

        let mut main_col = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(t.bg_oled)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(top_bar)
            .child(content)
            .child(transport::render_transport_bar(self, cx));

        if let Some(notice) = &self.status_notice {
            let snackbar = div()
                .id("m3-floating-snackbar")
                .absolute()
                .right(t.pad(24.0))
                .bottom(t.s(86.0))
                .max_w(t.s(420.0))
                .px(t.pad(14.0))
                .py(t.pad(9.0))
                .rounded_full()
                .bg(t.secondary_container)
                .shadow_lg()
                .flex()
                .items_center()
                .gap(px(10.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(Icon::Check.render(t.icon(15.0), t.on_secondary_container))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_secondary_container)
                        .child(notice.clone()),
                )
                .child(
                    div()
                        .id("m3-snackbar-dismiss")
                        .flex_shrink_0()
                        .w(px(24.0))
                        .h(px(24.0))
                        .rounded_full()
                        .hover(move |s| s.bg(t.secondary_container_hover))
                        .active(|s| s.opacity(0.82))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.status_notice = None;
                            this.snackbar_seen = None;
                            this.snackbar_deadline = None;
                            cx.notify();
                        }))
                        .child(Icon::Close.render(14.0, t.on_secondary_container)),
                )
                .with_animation(
                    ("m3-snackbar-enter", self.snackbar_gen),
                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                    |el, delta| el.opacity(delta).mb(px(8.0 * (1.0 - delta))),
                );
            main_col = main_col.child(snackbar);
        }

        let mut root = div()
            .relative()
            .track_focus(&self.focus_handle)
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    let mut changed = false;
                    if this.active_field.is_some() {
                        this.active_field = None;
                        this.field_select_all = false;
                        changed = true;
                    }
                    if this.confirm_delete_clip.is_some() {
                        this.confirm_delete_clip = None;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            .size_full()
            .overflow_hidden()
            .flex()
            .bg(t.bg_oled)
            .text_color(t.on_surface)
            .child(nav_rail::render_nav_rail(self, cx))
            .child(main_col);

        if is_csd && !is_maximized {
            if !csd_tiling.is_tiled() {
                root = root
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(t.outline);
            } else {
                if !csd_tiling.top {
                    root = root.border_t_1();
                }
                if !csd_tiling.bottom {
                    root = root.border_b_1();
                }
                if !csd_tiling.left {
                    root = root.border_l_1();
                }
                if !csd_tiling.right {
                    root = root.border_r_1();
                }
                root = root.border_color(t.outline);
            }
            root = attach_csd_resize_handles(root, csd_tiling);
        }

        root
    }
}

fn render_csd_controls(
    t: OledM3,
    prefix: &'static str,
    buttons: &[Option<WindowButton>],
    controls: WindowControls,
    is_maximized: bool,
    close_hides_to_tray: bool,
    cx: &mut Context<StudioView>,
) -> Option<gpui::Div> {
    let visible: Vec<WindowButton> = buttons
        .iter()
        .flatten()
        .copied()
        .filter(|b| match b {
            WindowButton::Minimize => controls.minimize,
            WindowButton::Maximize => controls.maximize,
            WindowButton::Close => true,
        })
        .collect();
    if visible.is_empty() {
        return None;
    }

    let mut row = div().flex_shrink_0().flex().items_center().gap(px(6.0));
    for (idx, btn) in visible.into_iter().enumerate() {
        let (tip_text, is_close) = match btn {
            WindowButton::Minimize => ("Minimize window", false),
            WindowButton::Maximize => (
                if is_maximized {
                    "Restore window"
                } else {
                    "Maximize window"
                },
                false,
            ),
            WindowButton::Close => (
                if close_hides_to_tray {
                    "Hide to system tray (Ctrl+Q to quit)"
                } else {
                    "Close WL ScreenRec"
                },
                true,
            ),
        };

        let glyph = match btn {
            WindowButton::Minimize => div()
                .w(px(10.0))
                .h(px(1.5))
                .rounded_full()
                .bg(t.on_surface_variant)
                .into_any_element(),
            WindowButton::Maximize if is_maximized => div()
                .relative()
                .w(px(10.0))
                .h(px(10.0))
                .child(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .right(px(0.0))
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded_tr(px(1.5))
                        .border_t_1()
                        .border_r_1()
                        .border_color(t.on_surface_variant),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(0.0))
                        .left(px(0.0))
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded(px(1.5))
                        .border_1()
                        .border_color(t.on_surface_variant),
                )
                .into_any_element(),
            WindowButton::Maximize => div()
                .w(px(9.0))
                .h(px(9.0))
                .rounded(px(1.5))
                .border_1()
                .border_color(t.on_surface_variant)
                .into_any_element(),
            WindowButton::Close => Icon::Close
                .render(15.0, t.on_surface)
                .into_any_element(),
        };

        let hover_bg = if is_close {
            t.record_container
        } else {
            t.surface_hover
        };

        row = row.child(
            div()
                .id((prefix, idx))
                .flex_shrink_0()
                .w(px(30.0))
                .h(px(30.0))
                .rounded_full()
                .bg(t.surface_high)
                .hover(move |s| s.bg(hover_bg))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .tooltip(widgets::tip(t, tip_text))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |_, _, window, _| match btn {
                    WindowButton::Minimize => window.minimize_window(),
                    WindowButton::Maximize => window.zoom_window(),
                    WindowButton::Close => window.remove_window(),
                }))
                .child(glyph),
        );
    }
    Some(row)
}

fn attach_csd_resize_handles(mut root: gpui::Div, tiling: Tiling) -> gpui::Div {
    let edge = px(5.0);
    let corner = px(9.0);

    if !tiling.top {
        root = root.child(
            div()
                .id("csd-resize-top")
                .absolute()
                .top(px(0.0))
                .left(corner)
                .right(corner)
                .h(edge)
                .cursor_ns_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::Top);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.bottom {
        root = root.child(
            div()
                .id("csd-resize-bottom")
                .absolute()
                .bottom(px(0.0))
                .left(corner)
                .right(corner)
                .h(edge)
                .cursor_ns_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::Bottom);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.left {
        root = root.child(
            div()
                .id("csd-resize-left")
                .absolute()
                .left(px(0.0))
                .top(corner)
                .bottom(corner)
                .w(edge)
                .cursor_ew_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::Left);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.right {
        root = root.child(
            div()
                .id("csd-resize-right")
                .absolute()
                .right(px(0.0))
                .top(corner)
                .bottom(corner)
                .w(edge)
                .cursor_ew_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::Right);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.top && !tiling.left {
        root = root.child(
            div()
                .id("csd-resize-tl")
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .w(corner)
                .h(corner)
                .cursor_nwse_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::TopLeft);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.top && !tiling.right {
        root = root.child(
            div()
                .id("csd-resize-tr")
                .absolute()
                .top(px(0.0))
                .right(px(0.0))
                .w(corner)
                .h(corner)
                .cursor_nesw_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::TopRight);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.bottom && !tiling.left {
        root = root.child(
            div()
                .id("csd-resize-bl")
                .absolute()
                .bottom(px(0.0))
                .left(px(0.0))
                .w(corner)
                .h(corner)
                .cursor_nesw_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::BottomLeft);
                    cx.stop_propagation();
                }),
        );
    }
    if !tiling.bottom && !tiling.right {
        root = root.child(
            div()
                .id("csd-resize-br")
                .absolute()
                .bottom(px(0.0))
                .right(px(0.0))
                .w(corner)
                .h(corner)
                .cursor_nwse_resize()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.start_window_resize(ResizeEdge::BottomRight);
                    cx.stop_propagation();
                }),
        );
    }

    root
}

fn pick_folder_native_fallback(
    start_dir: &std::path::Path,
    prefer_kde: bool,
) -> Result<Option<PathBuf>, String> {
    let start_str = start_dir.display().to_string();
    let zenity_start = if start_str.ends_with('/') {
        start_str.clone()
    } else {
        format!("{start_str}/")
    };

    let order: &[&str] = if prefer_kde {
        &["kdialog", "zenity", "yad"]
    } else {
        &["zenity", "kdialog", "yad"]
    };

    for &tool in order {
        let mut cmd = std::process::Command::new(tool);
        match tool {
            "kdialog" => {
                cmd.args([
                    "--title",
                    "Choose Folder to Save Recordings",
                    "--getexistingdirectory",
                    &start_str,
                ]);
            }
            "zenity" => {
                cmd.args([
                    "--file-selection",
                    "--directory",
                    "--title=Choose Folder to Save Recordings",
                    &format!("--filename={zenity_start}"),
                ]);
            }
            "yad" => {
                cmd.args([
                    "--file",
                    "--directory",
                    "--title=Choose Folder to Save Recordings",
                    &format!("--filename={zenity_start}"),
                ]);
            }
            _ => continue,
        }

        match cmd.output() {
            Ok(out) => {
                if out.status.success() {
                    let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !chosen.is_empty() {
                        return Ok(Some(PathBuf::from(chosen)));
                    }
                }
                return Ok(None);
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => continue,
        }
    }

    Err("No folder picker available; install xdg-desktop-portal-gtk or type path in Settings -> Output".into())
}
