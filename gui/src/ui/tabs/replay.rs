use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    icons::Icon,
    process::RecordingState,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_replay_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;
    let state = view.process.state();

    let duration_ctrl = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_input(
                t,
                "input-history-secs",
                &cfg.history_seconds,
                "30",
                view.active_field == Some(FieldId::HistorySeconds),
                76.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::HistorySeconds, window, cx);
            })),
        )
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child("sec"),
        )
        .child(
            widgets::m3_segmented_track(t)
                .child(
                    widgets::m3_segment(t, "hist-10", "10s", cfg.history_seconds == "10").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "10".into();
                            this.store.current.history_enabled = true;
                            this.persist();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    widgets::m3_segment(t, "hist-30", "30s", cfg.history_seconds == "30").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "30".into();
                            this.store.current.history_enabled = true;
                            this.persist();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    widgets::m3_segment(t, "hist-60", "60s", cfg.history_seconds == "60").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "60".into();
                            this.store.current.history_enabled = true;
                            this.persist();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    widgets::m3_segment(t, "hist-120", "120s", cfg.history_seconds == "120")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "120".into();
                            this.store.current.history_enabled = true;
                            this.persist();
                            cx.notify();
                        })),
                ),
        );

    let config_card = widgets::m3_card(
        t,
        "Replay History Buffer",
        Some("Encodes rolling N seconds in RAM until SIGUSR1"),
        Some(Icon::Replay),
    )
    .child(widgets::setting_row(
        t,
        "Enable History Mode",
        "--history <SECONDS>",
        widgets::m3_switch(t, "toggle-history", cfg.history_enabled, false).on_click(cx.listener(
            |this, _, _, cx| {
                this.store.current.history_enabled = !this.store.current.history_enabled;
                this.persist();
                cx.notify();
            },
        )),
    ))
    .child(widgets::setting_row(
        t,
        "Buffer Window",
        "Seconds retained before SIGUSR1 flush",
        duration_ctrl,
    ));

    let (badge_color, headline, desc, show_dot) = match state {
        RecordingState::Idle => (
            t.on_surface_variant,
            "Idle: Not Buffering",
            "Press Replay (F10) in the bottom bar or system tray to start buffering. Nothing is written to disk until SIGUSR1 is sent.",
            false,
        ),
        RecordingState::BufferingHistory => (
            t.primary,
            "Buffering in Memory",
            "Rolling ring buffer is active. Press Save Replay (SIGUSR1) below or press F10 to write the buffered clip to disk and continue recording.",
            true,
        ),
        RecordingState::Recording => (
            t.record,
            "Flushed: Recording to Disk",
            "History buffer has been flushed (or recording started directly). Press Stop Recording (SIGINT / F9) when finished to finalize the file.",
            true,
        ),
        RecordingState::Stopping => (
            t.primary,
            "Finalizing Output File",
            "Waiting for wl-screenrec to flush encoders and write the container trailer.",
            true,
        ),
        RecordingState::Compositing => (
            t.primary,
            "Compositing Camera Overlay",
            "Merging the synced webcam overlay into the final video file.",
            true,
        ),
    };

    let mut header_row = div().flex().items_center().gap(px(8.0));
    if show_dot {
        header_row = header_row.child(widgets::status_dot(badge_color));
    }
    header_row = header_row.child(
        div()
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .font_family(FONT_MONO)
            .text_color(badge_color)
            .child(headline),
    );

    let mut live_body = div()
        .mx(t.pad(10.0))
        .px(t.pad(14.0))
        .py(t.pad(14.0))
        .rounded(px(16.0))
        .bg(t.surface_low)
        .flex()
        .flex_col()
        .gap(t.gap(12.0))
        .child(header_row)
        .child(div().text_xs().text_color(t.on_surface_variant).child(desc));

    if state == RecordingState::BufferingHistory {
        live_body = live_body.child(
            div()
                .id("replay-tab-flush")
                .w(t.s(260.0))
                .max_w_full()
                .h(t.s(40.0))
                .px(t.s(16.0))
                .rounded_full()
                .bg(t.amber)
                .hover(move |s| s.bg(t.amber_hover))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.flush_history();
                    cx.notify();
                }))
                .child(Icon::Replay.render(t.icon(16.0), t.on_amber))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.on_amber)
                        .child("Send SIGUSR1 (Save Replay)"),
                ),
        );
    }

    let live_card = widgets::m3_card(
        t,
        "Live Signal Control",
        Some("SIGUSR1 / SIGINT"),
        Some(Icon::Record),
    )
    .child(live_body);

    div()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(config_card)
        .child(live_card)
}
