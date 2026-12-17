use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    icons::Icon,
    process::{RecordingState, format_bytes, format_duration},
    theme::FONT_MONO,
    ui::{StudioView, widgets::{self, WhenExt}},
};

/// Google Pixel Recorder-inspired floating Material 3 OLED bottom transport bar.
pub fn render_transport_bar(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let state = view.process.state();
    let is_running = view.process.is_running();
    let has_errors = view.store.current.has_errors(&view.probe.displays);
    let has_bin = view.probe.resolved_binary.is_some();
    let can_start = !is_running && !has_errors && has_bin;

    let elapsed = format_duration(view.process.elapsed_secs());
    let fps_str = match view.process.current_fps() {
        Some(fps) => format!("{fps} fps"),
        None => "-- fps".into(),
    };
    let size_str = match view.process.active_file_size_bytes() {
        Some(b) => format_bytes(b),
        None => "0 B".into(),
    };

    // Left live telemetry cluster
    let mut left_info = div().flex().items_center().gap(px(14.0));
    match state {
        RecordingState::Recording => {
            left_info = left_info.child(widgets::status_dot(t.record));
        }
        RecordingState::BufferingHistory | RecordingState::Stopping => {
            left_info = left_info.child(widgets::status_dot(t.amber));
        }
        RecordingState::Idle => {}
    }

    left_info = left_info
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .font_family(FONT_MONO)
                .text_color(t.on_surface)
                .child(elapsed),
        )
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

    // Right primary Material 3 action controls
    let mut right_actions = div().flex().items_center().gap(px(10.0));

    if state == RecordingState::BufferingHistory {
        right_actions = right_actions.child(
            div()
                .id("transport-flush")
                .h(px(44.0))
                .px(px(18.0))
                .rounded_full()
                .bg(t.amber)
                .hover(move |s| s.bg(t.amber_container))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(8.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.flush_history();
                    cx.notify();
                }))
                .child(Icon::Replay.render(18.0, t.on_amber))
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.on_amber)
                        .child("Save Replay"),
                ),
        );
    }

    let primary_cta = if is_running {
        div()
            .id("transport-stop")
            .h(px(44.0))
            .px(px(22.0))
            .rounded_full()
            .bg(t.record)
            .hover(move |s| s.bg(t.record_container))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(8.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.stop_recording();
                cx.notify();
            }))
            .child(Icon::Stop.render(20.0, t.on_record))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(t.on_record)
                    .child(if state == RecordingState::Stopping {
                        "Stopping..."
                    } else {
                        "Stop Recording"
                    }),
            )
    } else {
        let is_replay = view.store.current.history_enabled;
        let (bg, fg, icon, label) = if !can_start {
            (
                t.surface_high,
                t.on_surface_muted,
                Icon::Record,
                if is_replay {
                    "Start Replay Buffer"
                } else {
                    "Start Recording"
                },
            )
        } else if is_replay {
            (t.amber, t.on_amber, Icon::Replay, "Start Replay Buffer")
        } else {
            (t.primary, t.on_primary, Icon::Record, "Start Recording")
        };

        div()
            .id("transport-start")
            .h(px(44.0))
            .px(px(22.0))
            .rounded_full()
            .bg(bg)
            .when(can_start, |d| {
                d.cursor_pointer().hover(move |s| {
                    s.bg(if is_replay {
                        t.amber_container
                    } else {
                        t.primary_container
                    })
                })
            })
            .flex()
            .items_center()
            .gap(px(8.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                if can_start {
                    this.start_recording();
                    cx.notify();
                }
            }))
            .child(icon.render(20.0, fg))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(label),
            )
    };

    right_actions = right_actions.child(primary_cta);

    div()
        .w_full()
        .px(px(20.0))
        .pb(px(16.0))
        .pt(px(8.0))
        .bg(t.bg_oled)
        .child(
            div()
                .w_full()
                .h(px(64.0))
                .px(px(18.0))
                .bg(t.surface_card)
                .border_1()
                .border_color(t.outline_subtle)
                .rounded(px(24.0))
                .flex()
                .items_center()
                .justify_between()
                .child(left_info)
                .child(right_actions),
        )
}
