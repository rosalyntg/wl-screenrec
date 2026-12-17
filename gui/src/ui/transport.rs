use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, bounce, div, ease_in_out, px,
};

use crate::{
    config::AudioCaptureMode,
    icons::Icon,
    process::{RecordingState, format_bytes, format_duration},
    theme::FONT_MONO,
    ui::{
        AdvancedTab, NavSection, StudioView,
        widgets::{self, WhenExt},
    },
};

pub fn render_transport_bar(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;
    let state = view.process.state();
    let is_running = view.process.is_running();
    let is_vcam = view.process.is_vcam_running();
    let is_compositing = state == RecordingState::Compositing;
    let is_counting = view.countdown_remaining.is_some();
    let has_errors = cfg.has_errors(&view.probe.displays);
    let has_bin = view.probe.resolved_binary.is_some();
    let can_start = !is_running && !is_counting && !has_errors && has_bin;

    let elapsed = format_duration(view.process.elapsed_secs());
    let max_hz = cfg.active_display_max_hz(&view.probe.displays);
    let fps_str = match view.process.current_fps() {
        Some(fps) => format!("{fps} fps"),
        None if !is_running => {
            if cfg.max_fps.trim().is_empty() {
                max_hz
                    .map(|hz| format!("Max {hz}Hz"))
                    .unwrap_or_else(|| "Max Hz".into())
            } else {
                format!("{} fps cap", cfg.max_fps.trim())
            }
        }
        None => "-- fps".into(),
    };
    let size_str = match view.process.active_file_size_bytes() {
        Some(b) => format_bytes(b),
        None => cfg
            .estimated_mb_per_min()
            .unwrap_or_else(|| "0 B".into()),
    };

    let mut left_info = div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(t.gap(10.0));
    match state {
        RecordingState::Recording => {
            left_info = left_info.child(
                widgets::status_dot(t.record).with_animation(
                    "rec-live-pulse",
                    Animation::new(Duration::from_millis(1400))
                        .repeat()
                        .with_easing(bounce(ease_in_out)),
                    |el, delta| el.opacity(0.45 + 0.55 * delta),
                ),
            );
        }
        RecordingState::BufferingHistory
        | RecordingState::Stopping
        | RecordingState::Compositing => {
            left_info = left_info.child(
                widgets::status_dot(t.primary).with_animation(
                    "buf-live-pulse",
                    Animation::new(Duration::from_millis(1400))
                        .repeat()
                        .with_easing(bounce(ease_in_out)),
                    |el, delta| el.opacity(0.45 + 0.55 * delta),
                ),
            );
        }
        RecordingState::Idle => {}
    }

    left_info = left_info
        .child(
            div()
                .text_lg()
                .font_weight(gpui::FontWeight::BOLD)
                .font_family(FONT_MONO)
                .text_color(t.on_surface)
                .child(elapsed),
        )
        .child(div().w(px(1.0)).h(px(18.0)).bg(t.outline_subtle))
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(fps_str),
        )
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child(size_str),
        );

    let auto_stop_mins = view.store.appearance.auto_stop_minutes;
    if state == RecordingState::Recording && !is_vcam && auto_stop_mins > 0 {
        let total = (auto_stop_mins as u64) * 60;
        let rem = total.saturating_sub(view.process.elapsed_secs());
        left_info = left_info.child(
            div()
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .bg(t.secondary_container)
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_secondary_container)
                .child(format!("Auto-stop in {}", format_duration(rem))),
        );
    }

    if !is_running && !is_counting {
        let (aud_icon, aud_col) = match cfg.audio_mode {
            AudioCaptureMode::Muted => (Icon::VolumeOff, t.on_surface_muted),
            AudioCaptureMode::Mic => (Icon::Mic, t.primary),
            AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic => {
                (Icon::VolumeUp, t.primary)
            }
        };
        let aud_label = if cfg.app_audio_filter
            && !cfg.selected_audio_apps.is_empty()
            && matches!(
                cfg.audio_mode,
                AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
            )
        {
            format!(
                "{} ({} app{})",
                cfg.audio_mode.label(),
                cfg.selected_audio_apps.len(),
                if cfg.selected_audio_apps.len() == 1 {
                    ""
                } else {
                    "s"
                }
            )
        } else {
            cfg.audio_mode.label().to_string()
        };
        left_info = left_info.child(
            div()
                .id("transport-pill-audio")
                .px(px(10.0))
                .py(px(5.0))
                .rounded_full()
                .bg(t.surface_high)
                .hover(move |s| s.bg(t.surface_hover))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Active audio routing (click to cycle Off / Desktop / Mic / Desktop + Mic)",
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = match this.store.current.audio_mode {
                        AudioCaptureMode::Muted => AudioCaptureMode::Desktop,
                        AudioCaptureMode::Desktop => AudioCaptureMode::Mic,
                        AudioCaptureMode::Mic => AudioCaptureMode::DesktopAndMic,
                        AudioCaptureMode::DesktopAndMic => AudioCaptureMode::Muted,
                    };
                    this.set_audio_mode(next, cx);
                }))
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(aud_icon.render(t.icon(13.0), aud_col))
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if cfg.audio_mode == AudioCaptureMode::Muted {
                            t.on_surface_muted
                        } else {
                            t.on_surface
                        })
                        .child(aud_label),
                ),
        );

        if view.store.camera.enabled {
            left_info = left_info.child(
                div()
                    .id("transport-pill-cam")
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded_full()
                    .bg(t.primary_container)
                    .hover(move |s| s.bg(t.primary_container_hover))
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .tooltip(widgets::tip(
                        t,
                        "Webcam overlay active (click to disable, Ctrl+K)",
                    ))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_camera_overlay(cx);
                    }))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(Icon::Videocam.render(t.icon(13.0), t.on_primary_container))
                    .child(
                        div()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(t.on_primary_container)
                            .child("Cam"),
                    ),
            );
        }

        if view.store.appearance.countdown_secs > 0 {
            left_info = left_info.child(
                div()
                    .id("transport-pill-delay")
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded_full()
                    .bg(t.surface_high)
                    .hover(move |s| s.bg(t.surface_hover))
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .tooltip(widgets::tip(
                        t,
                        "Pre-recording delay (click to cycle Off / 3s / 5s)",
                    ))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.appearance.countdown_secs =
                            match this.store.appearance.countdown_secs {
                                0 => 3,
                                3 => 5,
                                _ => 0,
                            };
                        this.persist();
                        cx.notify();
                    }))
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_variant)
                    .child(format!("{}s delay", view.store.appearance.countdown_secs)),
            );
        }

        if auto_stop_mins > 0 {
            left_info = left_info.child(
                div()
                    .id("transport-pill-autostop")
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded_full()
                    .bg(t.surface_high)
                    .hover(move |s| s.bg(t.surface_hover))
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .tooltip(widgets::tip(
                        t,
                        "Click to customize Auto-Stop timer in Settings",
                    ))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.nav = NavSection::Advanced;
                        this.adv_tab = AdvancedTab::Appearance;
                        this.sync_preview_target();
                        cx.notify();
                    }))
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_variant)
                    .child(format!("Auto-stop {auto_stop_mins}m")),
            );
        }
    }

    let mut right_actions = div()
        .flex_shrink_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(t.gap(10.0));

    if let Some(rem) = view.countdown_remaining {
        right_actions = right_actions.child(
            div()
                .id("transport-cancel-countdown")
                .flex_shrink_0()
                .h(t.s(42.0))
                .px(t.s(20.0))
                .rounded(px(14.0))
                .bg(t.secondary_container)
                .hover(move |s| s.bg(t.secondary_container_hover))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Cancel pre-recording countdown (Esc or F9 / Ctrl+R)",
                ))
                .flex()
                .items_center()
                .gap(px(8.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cancel_countdown();
                    this.sync_tray();
                    cx.notify();
                }))
                .child(Icon::Close.render(t.icon(18.0), t.on_secondary_container))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.on_secondary_container)
                        .child(format!("Starting in {rem}s (Cancel)")),
                ),
        );
    } else if is_compositing {
        right_actions = right_actions.child(
            div()
                .id("transport-compositing")
                .flex_shrink_0()
                .h(t.s(42.0))
                .px(t.s(18.0))
                .rounded(px(14.0))
                .bg(t.secondary_container)
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(Icon::Videocam.render(t.icon(18.0), t.on_secondary_container))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.on_secondary_container)
                        .child("Compositing Camera..."),
                ),
        );
    } else if state == RecordingState::BufferingHistory {
        right_actions = right_actions
            .child(
                div()
                    .id("transport-flush")
                    .flex_shrink_0()
                    .h(t.s(42.0))
                    .px(t.s(18.0))
                    .rounded(px(14.0))
                    .bg(t.primary)
                    .hover(move |s| s.bg(t.primary_hover))
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .tooltip(widgets::tip(
                        t,
                        "Flush rolling replay buffer to disk via SIGUSR1 (F10 / Ctrl+S)",
                    ))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.flush_history();
                        this.sync_tray();
                        cx.notify();
                    }))
                    .child(Icon::Replay.render(t.icon(18.0), t.on_primary))
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.on_primary)
                            .child("Save Replay"),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(gpui::rgba(0x00000024))
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(t.on_primary)
                            .child("F10"),
                    ),
            )
            .child(
                div()
                    .id("transport-stop-buffer")
                    .flex_shrink_0()
                    .h(t.s(42.0))
                    .px(t.s(18.0))
                    .rounded(px(14.0))
                    .bg(t.record)
                    .hover(move |s| s.bg(t.record_hover))
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .tooltip(widgets::tip(t, "Stop replay buffer without saving (F9 / Ctrl+R)"))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.stop_recording();
                        this.sync_tray();
                        cx.notify();
                    }))
                    .child(Icon::Stop.render(t.icon(18.0), t.on_record))
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.on_record)
                            .child("Stop Buffer"),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(gpui::rgba(0x00000033))
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(t.on_record)
                            .child("F9"),
                    ),
            );
    } else if is_running {
        let stop_label = if state == RecordingState::Stopping {
            "Stopping... (click to force)"
        } else if is_vcam {
            "Stop Virtual Cam"
        } else {
            "Stop Recording"
        };
        right_actions = right_actions.child(
            div()
                .id("transport-stop")
                .flex_shrink_0()
                .h(t.s(42.0))
                .px(t.s(20.0))
                .rounded(px(14.0))
                .bg(t.record)
                .hover(move |s| s.bg(t.record_hover))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Stop and finalize recording cleanly via SIGINT (F9 / Ctrl+R). Click again if hung to force terminate.",
                ))
                .flex()
                .items_center()
                .gap(px(8.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.stop_recording();
                    this.sync_tray();
                    cx.notify();
                }))
                .child(Icon::Stop.render(t.icon(20.0), t.on_record))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.on_record)
                        .child(stop_label),
                )
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .bg(gpui::rgba(0x00000033))
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_record)
                        .child("F9"),
                ),
        );
    } else {
        let secs = if cfg.history_seconds.trim().is_empty() {
            "30"
        } else {
            cfg.history_seconds.trim()
        };
        let (rep_bg, rep_hover, rep_fg) = if can_start {
            (
                t.secondary_container,
                t.secondary_container_hover,
                t.on_secondary_container,
            )
        } else {
            (t.surface_high, t.surface_high, t.on_surface_muted)
        };
        let (rec_bg, rec_hover, rec_fg) = if can_start {
            (t.primary, t.primary_hover, t.on_primary)
        } else {
            (t.surface_high, t.surface_high, t.on_surface_muted)
        };

        let start_tip = if !has_bin {
            "wl-screenrec binary not found; click to show setup instructions"
        } else if has_errors {
            "Click to inspect the configuration issue blocking recording"
        } else {
            "Start screen recording (F9 or Ctrl+R)"
        };
        let replay_tip = format!(
            "Start rolling {secs}s in-memory replay buffer (F10 or Ctrl+S). Press F10 again to save."
        );

        right_actions = right_actions
            .child(
                div()
                    .id("transport-start-replay")
                    .flex_shrink_0()
                    .h(t.s(42.0))
                    .px(t.s(16.0))
                    .rounded_full()
                    .bg(rep_bg)
                    .tooltip(widgets::tip(t, replay_tip))
                    .cursor_pointer()
                    .when(can_start, |d| {
                        d.hover(move |s| s.bg(rep_hover))
                            .active(|s| s.opacity(0.85))
                    })
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_replay_buffer();
                        cx.notify();
                    }))
                    .child(Icon::Replay.render(t.icon(18.0), rep_fg))
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rep_fg)
                            .child(format!("Replay ({secs}s)")),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(gpui::rgba(0x00000024))
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(rep_fg)
                            .child("F10"),
                    ),
            )
            .child(
                div()
                    .id("transport-start")
                    .flex_shrink_0()
                    .h(t.s(42.0))
                    .px(t.s(20.0))
                    .rounded_full()
                    .bg(rec_bg)
                    .tooltip(widgets::tip(t, start_tip))
                    .cursor_pointer()
                    .when(can_start, |d| {
                        d.hover(move |s| s.bg(rec_hover))
                            .active(|s| s.opacity(0.85))
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_or_stop_standard_recording();
                        cx.notify();
                    }))
                    .child(Icon::Record.render(t.icon(20.0), rec_fg))
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rec_fg)
                            .child("Start Recording"),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(gpui::rgba(0x00000024))
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(rec_fg)
                            .child("F9"),
                    ),
            );
    }

    div()
        .w_full()
        .min_w_0()
        .px(t.pad(20.0))
        .pb(t.pad(14.0))
        .pt(t.pad(6.0))
        .bg(t.bg_oled)
        .child(
            div()
                .w_full()
                .min_w_0()
                .min_h(t.s(62.0))
                .px(t.pad(18.0))
                .py(t.pad(10.0))
                .bg(t.surface_card)
                .rounded(px(22.0))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(t.gap(10.0))
                .child(left_info)
                .child(right_actions),
        )
}
