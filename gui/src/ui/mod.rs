pub mod home;
pub mod nav_rail;
pub mod presets;
pub mod tabs;
pub mod transport;
pub mod widgets;

use std::time::Duration;

use gpui::{
    ClipboardItem, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, Task, Window, div, px,
};

use crate::{
    config::{AppStore, CompletionShell, IssueSeverity, NamedProfile, RecorderConfig},
    icons::Icon,
    probe::{SystemProbe, run_slurp},
    process::{LogLevel, PollEvent, ProcessController, RecordingState, format_bytes},
    theme::{FONT_MONO, OledM3},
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
            Self::Advanced => "Advanced",
            Self::Console => "Console",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Record => "Screen Recorder",
            Self::Presets => "Presets & Profiles",
            Self::Advanced => "Advanced Settings",
            Self::Console => "Console & Diagnostics",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancedTab {
    Capture,
    Video,
    Audio,
    Output,
    Replay,
}

impl AdvancedTab {
    pub const ALL: &'static [Self] = &[
        Self::Capture,
        Self::Video,
        Self::Audio,
        Self::Output,
        Self::Replay,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Capture => "Capture",
            Self::Video => "Video & GPU",
            Self::Audio => "Audio",
            Self::Output => "Output & Muxer",
            Self::Replay => "Replay Buffer",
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
    Filename,
    FfmpegMuxer,
    MuxerOptKey(usize),
    MuxerOptVal(usize),
    HistorySeconds,
    BinaryPath,
    NewProfileName,
}

pub struct StudioView {
    pub focus_handle: FocusHandle,
    pub nav: NavSection,
    pub adv_tab: AdvancedTab,
    pub active_field: Option<FieldId>,
    pub is_probing: bool,
    pub store: AppStore,
    pub probe: SystemProbe,
    pub process: ProcessController,
    pub new_profile_name: String,
    pub status_notice: Option<String>,
    pub runtime_error: Option<String>,
    _ticker: Task<()>,
}

impl StudioView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut store = AppStore::load();
        let probe = SystemProbe::run(&store.current.binary_path);

        if store.current.output.is_empty() && probe.displays.len() > 1 {
            store.current.output = probe.displays[0].name.clone();
        }

        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep_going = this.update(cx, |view, cx| {
                    match view.process.poll() {
                        PollEvent::ExitedOk { file, size_bytes } => {
                            let size_txt = size_bytes
                                .map(|b| format!(" ({})", format_bytes(b)))
                                .unwrap_or_default();
                            view.status_notice = Some(format!("Saved {file}{size_txt}"));
                            cx.notify();
                        }
                        PollEvent::ExitedErr { code, summary } => {
                            view.status_notice = Some(format!("Recording failed (exit {code})"));
                            view.runtime_error = Some(summary);
                            cx.notify();
                        }
                        PollEvent::StateChanged => {
                            cx.notify();
                        }
                        PollEvent::None => {
                            if view.process.is_running() {
                                cx.notify();
                            }
                        }
                    }
                });
                if keep_going.is_err() {
                    break;
                }
            }
        });

        Self {
            focus_handle: cx.focus_handle(),
            nav: NavSection::Record,
            adv_tab: AdvancedTab::Capture,
            active_field: None,
            is_probing: false,
            store,
            probe,
            process: ProcessController::default(),
            new_profile_name: String::new(),
            status_notice: None,
            runtime_error: None,
            _ticker: ticker,
        }
    }

    pub fn theme(&self) -> OledM3 {
        OledM3::palette()
    }

    pub fn persist(&self) {
        let _ = self.store.save();
    }

    pub fn refresh_probe_async(&mut self, cx: &mut Context<Self>) {
        if self.is_probing {
            return;
        }
        self.is_probing = true;
        self.status_notice = Some("Scanning displays, audio devices, and GPU nodes...".into());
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
                view.status_notice = Some(format!(
                    "Found {} display(s), {} audio source(s), {} GPU node(s)",
                    view.probe.displays.len(),
                    view.probe.audio_sources.len(),
                    view.probe.dri_devices.len(),
                ));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn focus_field(&mut self, field: FieldId, window: &mut Window, cx: &mut Context<Self>) {
        self.active_field = Some(field);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn apply_profile(&mut self, name: String, config: RecorderConfig) {
        self.store.active_profile = name.clone();
        self.store.current = config;
        self.active_field = None;
        self.persist();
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

    pub fn start_recording(&mut self) {
        self.runtime_error = None;
        match self.process.start(&self.store.current) {
            Ok(()) => {
                let target = self
                    .process
                    .active_output_file()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                self.status_notice = Some(format!("Recording to {target}"));
            }
            Err(e) => {
                let msg = format!("{e:#}");
                self.process.push_system_log(LogLevel::Error, msg.clone());
                self.status_notice = Some("Start failed".into());
                self.runtime_error = Some(msg);
            }
        }
    }

    pub fn start_virtual_camera(&mut self) {
        self.runtime_error = None;
        let Some(dev) = self.probe.video_devices.last().cloned() else {
            let msg = "No /dev/video* device found. Load v4l2loopback first (sudo modprobe v4l2loopback).".to_string();
            self.process.push_system_log(LogLevel::Error, msg.clone());
            self.status_notice = Some("Virtual Camera unavailable".into());
            self.runtime_error = Some(msg);
            return;
        };

        let mut vcam_cfg = self.store.current.clone();
        vcam_cfg.ffmpeg_muxer = "v4l2".into();
        if !vcam_cfg.filename.starts_with("/dev/video") {
            vcam_cfg.filename = dev.clone();
        }
        vcam_cfg.audio = false;
        vcam_cfg.auto_timestamp = false;
        vcam_cfg.history_enabled = false;

        match self.process.start(&vcam_cfg) {
            Ok(()) => {
                self.status_notice = Some(format!("Virtual Camera streaming to {}", vcam_cfg.filename));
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
                        view.persist();
                        view.status_notice = Some(format!("Selected region {x},{y} ({w}x{h})"));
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

    fn visible_fields(&self) -> Vec<FieldId> {
        match self.nav {
            NavSection::Record => vec![FieldId::Filename],
            NavSection::Presets => vec![FieldId::NewProfileName],
            NavSection::Console => vec![FieldId::BinaryPath],
            NavSection::Advanced => match self.adv_tab {
                AdvancedTab::Capture => vec![
                    FieldId::OutputName,
                    FieldId::RegionX,
                    FieldId::RegionY,
                    FieldId::RegionW,
                    FieldId::RegionH,
                ],
                AdvancedTab::Video => vec![
                    FieldId::VideoBitrate,
                    FieldId::MaxFps,
                    FieldId::EncodeWidth,
                    FieldId::EncodeHeight,
                    FieldId::EncodePixfmt,
                    FieldId::GopSize,
                    FieldId::DriDevice,
                    FieldId::FfmpegEncoder,
                ],
                AdvancedTab::Audio => vec![
                    FieldId::AudioBackend,
                    FieldId::AudioBitrate,
                    FieldId::FfmpegAudioEncoder,
                    FieldId::AudioDevice,
                ],
                AdvancedTab::Output => vec![FieldId::Filename, FieldId::FfmpegMuxer],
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
            FieldId::Filename => Some(&mut c.filename),
            FieldId::FfmpegMuxer => Some(&mut c.ffmpeg_muxer),
            FieldId::MuxerOptKey(i) => c.ffmpeg_muxer_options.get_mut(i).map(|kv| &mut kv.key),
            FieldId::MuxerOptVal(i) => c.ffmpeg_muxer_options.get_mut(i).map(|kv| &mut kv.value),
            FieldId::HistorySeconds => Some(&mut c.history_seconds),
            FieldId::BinaryPath => Some(&mut c.binary_path),
            FieldId::NewProfileName => Some(&mut self.new_profile_name),
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;

        if ks.key == "escape" {
            self.active_field = None;
            cx.notify();
            return;
        }

        if ks.key == "tab" {
            self.cycle_field(ks.modifiers.shift);
            cx.notify();
            return;
        }

        if ks.key == "f9" {
            if self.process.is_running() {
                self.stop_recording();
            } else if !self.store.current.has_errors(&self.probe.displays) {
                self.start_recording();
            }
            cx.notify();
            return;
        }

        if ks.key == "f10" && self.process.state() == RecordingState::BufferingHistory {
            self.flush_history();
            cx.notify();
            return;
        }

        // Quick section navigation when no text field is active
        if self.active_field.is_none() && !ctrl && !ks.modifiers.alt {
            match ks.key.as_str() {
                "1" => {
                    self.nav = NavSection::Record;
                    cx.notify();
                    return;
                }
                "2" => {
                    self.nav = NavSection::Presets;
                    cx.notify();
                    return;
                }
                "3" => {
                    self.nav = NavSection::Advanced;
                    cx.notify();
                    return;
                }
                "4" => {
                    self.nav = NavSection::Console;
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        let Some(field) = self.active_field else {
            return;
        };

        if ks.key == "enter" {
            if field == FieldId::NewProfileName {
                self.save_current_as_profile();
            } else {
                self.active_field = None;
            }
            cx.notify();
            return;
        }

        if ctrl && ks.key == "v" {
            if let Some(item) = cx.read_from_clipboard()
                && let Some(text) = item.text()
            {
                let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                if let Some(buf) = self.field_mut(field) {
                    buf.push_str(&clean);
                }
                if field != FieldId::NewProfileName {
                    self.persist();
                }
                cx.notify();
            }
            return;
        }

        if ctrl && ks.key == "c" {
            if let Some(buf) = self.field_mut(field) {
                let text = buf.clone();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            return;
        }

        if ctrl && (ks.key == "u" || ks.key == "backspace") {
            if let Some(buf) = self.field_mut(field) {
                buf.clear();
            }
            if field != FieldId::NewProfileName {
                self.persist();
            }
            cx.notify();
            return;
        }

        if ks.key == "backspace" {
            if let Some(buf) = self.field_mut(field) {
                buf.pop();
            }
            if field != FieldId::NewProfileName {
                self.persist();
            }
            cx.notify();
            return;
        }

        if !ctrl
            && !ks.modifiers.alt
            && let Some(ch) = &ks.key_char
        {
            if let Some(buf) = self.field_mut(field) {
                buf.push_str(ch);
            }
            if field != FieldId::NewProfileName {
                self.persist();
            }
            cx.notify();
        }
    }
}

impl Focusable for StudioView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for StudioView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let issues = self.store.current.validate(&self.probe.displays);

        // Clean Google Material 3 top header bar (pure OLED black floor)
        let status_text = self
            .status_notice
            .clone()
            .unwrap_or_else(|| format!("Profile: {}", self.store.active_profile));

        let top_bar = div()
            .w_full()
            .px(px(24.0))
            .pt(px(18.0))
            .pb(px(10.0))
            .bg(t.bg_oled)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(t.on_surface)
                    .child(self.nav.title()),
            )
            .child(
                div()
                    .px(px(12.0))
                    .py(px(5.0))
                    .rounded_full()
                    .bg(t.surface_card)
                    .border_1()
                    .border_color(t.outline_subtle)
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_variant)
                    .child(status_text),
            );

        // Scrollable main content canvas
        let mut content = div()
            .id("oled-main-scroll")
            .flex_1()
            .w_full()
            .overflow_y_scroll()
            .px(px(24.0))
            .pb(px(16.0))
            .flex()
            .flex_col()
            .gap(px(14.0));

        if let Some(err_msg) = &self.runtime_error {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(14.0))
                    .py(px(10.0))
                    .bg(t.record_container)
                    .rounded(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_record_container)
                                    .child("ERROR"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .text_color(t.on_record_container)
                                    .child(err_msg.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                widgets::m3_button(t, "err-open-console", "View Console", None, false)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.nav = NavSection::Console;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("err-dismiss")
                                    .w(px(30.0))
                                    .h(px(30.0))
                                    .rounded_full()
                                    .hover(move |s| s.bg(t.surface_hover))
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
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .px(px(14.0))
                        .py(px(10.0))
                        .bg(t.record_container)
                        .rounded(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.on_record_container)
                                        .child("ERROR"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.on_record_container)
                                        .child(issue.message.clone()),
                                ),
                        )
                        .child(
                            widgets::m3_button(t, "fix-clear-v4l2", "Reset Muxer to Auto", None, true)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.store.current.ffmpeg_muxer.clear();
                                    this.store.active_profile = "Default".into();
                                    this.persist();
                                    this.status_notice = Some("Reset muxer to Auto".into());
                                    cx.notify();
                                })),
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

        match self.nav {
            NavSection::Record => {
                content = content.child(home::render_home_view(self, cx));
            }
            NavSection::Presets => {
                content = content.child(presets::render_presets_view(self, cx));
            }
            NavSection::Advanced => {
                let mut tab_bar = div().flex().items_center().gap(px(8.0)).pb(px(4.0));
                for &tab in AdvancedTab::ALL {
                    let selected = self.adv_tab == tab;
                    tab_bar = tab_bar.child(
                        div()
                            .id(("adv-subtab", tab as usize))
                            .h(px(34.0))
                            .px(px(14.0))
                            .rounded_full()
                            .bg(if selected {
                                t.primary_container
                            } else {
                                t.surface_card
                            })
                            .border_1()
                            .border_color(if selected {
                                t.primary_container
                            } else {
                                t.outline_subtle
                            })
                            .hover(move |s| s.bg(t.surface_hover))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.adv_tab = tab;
                                this.active_field = None;
                                cx.notify();
                            }))
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(if selected {
                                t.on_primary_container
                            } else {
                                t.on_surface
                            })
                            .child(tab.label()),
                    );
                }

                content = content.child(tab_bar);
                match self.adv_tab {
                    AdvancedTab::Capture => {
                        content = content.child(tabs::capture::render_capture_tab(self, cx));
                    }
                    AdvancedTab::Video => {
                        content = content.child(tabs::video::render_video_tab(self, cx));
                    }
                    AdvancedTab::Audio => {
                        content = content.child(tabs::audio::render_audio_tab(self, cx));
                    }
                    AdvancedTab::Output => {
                        content = content.child(tabs::output::render_output_tab(self, cx));
                    }
                    AdvancedTab::Replay => {
                        content = content.child(tabs::replay::render_replay_tab(self, cx));
                    }
                }
            }
            NavSection::Console => {
                content = content.child(tabs::logs::render_logs_tab(self, cx));
            }
        }

        let main_col = div()
            .flex_1()
            .h_full()
            .bg(t.bg_oled)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(top_bar)
            .child(content)
            .child(transport::render_transport_bar(self, cx));

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .flex()
            .bg(t.bg_oled)
            .text_color(t.on_surface)
            .child(nav_rail::render_nav_rail(self, cx))
            .child(main_col)
    }
}
