use gpui::{
    ClipboardItem, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::{
    config::CompletionShell,
    icons::Icon,
    process::LogLevel,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_logs_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    let mut verb_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    let levels = [
        (0u8, "Warn (0)"),
        (1u8, "-v Info"),
        (2u8, "-vv Debug"),
        (3u8, "-vvv Trace"),
    ];
    for (idx, (val, label)) in levels.iter().enumerate() {
        let v = *val;
        verb_chips = verb_chips.child(
            widgets::m3_segment(t, ("verb-lvl", idx), *label, cfg.verbose == v).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.store.current.verbose = v;
                    this.persist();
                    cx.notify();
                }),
            ),
        );
    }

    let bin_status = match &view.probe.resolved_binary {
        Some(p) => format!("Resolved: {}", p.display()),
        None => "Binary not found in target/ or PATH".into(),
    };

    let diag_card = widgets::m3_card(
        t,
        "Diagnostics & Binary",
        Some(&bin_status),
        Some(Icon::Tune),
    )
    .child(widgets::setting_row(
        t,
        "Logging Verbosity",
        "-v, --verbose (repeatable)",
        verb_chips,
    ))
    .child(widgets::setting_row(
        t,
        "wl-screenrec Binary Path",
        "Leave empty for auto-discovery",
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                widgets::m3_input(
                    t,
                    "input-bin-path",
                    &cfg.binary_path,
                    "auto (sibling or PATH)",
                    view.active_field == Some(FieldId::BinaryPath),
                    240.0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_field(FieldId::BinaryPath, window, cx);
                })),
            )
            .child(
                widgets::m3_button(t, "reprobe-bin", "Re-scan", Some(Icon::Refresh), false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.refresh_probe_async(cx);
                    })),
            ),
    ));

    let preview_cmd = cfg.preview_command();
    let preview_for_copy = preview_cmd.clone();
    let cli_card = widgets::m3_card(
        t,
        "Generated CLI Command",
        Some("Exact invocation"),
        Some(Icon::Terminal),
    )
    .child(
        div()
            .mx(t.pad(10.0))
            .px(t.pad(14.0))
            .py(t.pad(12.0))
            .rounded(px(16.0))
            .bg(t.surface_low)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(t.gap(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.0))
                    .p(t.pad(12.0))
                    .bg(t.bg_oled)
                    .rounded(px(12.0))
                    .overflow_hidden()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface)
                    .child(preview_cmd),
            )
            .child(
                widgets::m3_button(t, "copy-cli", "Copy CLI", Some(Icon::Copy), true)
                    .tooltip(widgets::tip(
                        t,
                        "Copy the exact wl-screenrec command to your clipboard",
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(preview_for_copy.clone()));
                        this.status_notice = Some("Copied CLI command to clipboard".into());
                        cx.notify();
                    })),
            ),
    );

    let logs = view.process.logs_snapshot();
    let mut log_rows = div()
        .id("log-console-scroll")
        .flex()
        .flex_col()
        .gap(px(3.0))
        .h(px(210.0))
        .p(px(14.0))
        .bg(t.bg_oled)
        .overflow_y_scroll();

    if logs.is_empty() {
        log_rows = log_rows.child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child("No process output yet. Start a recording to stream live wl-screenrec stderr and stdout."),
        );
    } else {
        for entry in &logs {
            let color = match entry.level {
                LogLevel::Error => {
                    if t.is_light {
                        t.record
                    } else {
                        t.on_record_container
                    }
                }
                LogLevel::Warn => {
                    if t.is_light {
                        t.on_amber_container
                    } else {
                        t.amber
                    }
                }
                LogLevel::System => {
                    if t.is_light {
                        t.primary_hover
                    } else {
                        t.primary
                    }
                }
                LogLevel::Info => t.on_surface_variant,
            };
            log_rows = log_rows.child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(color)
                    .child(entry.text.clone()),
            );
        }
    }

    let logs_for_copy: String = logs
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let log_count = logs.len();
    let log_sub = if log_count == 0 {
        "Real-time stderr and lifecycle events".to_string()
    } else {
        format!("{log_count} line(s) captured")
    };

    let console_card = widgets::m3_card(
        t,
        "Live Process Console",
        Some(&log_sub),
        Some(Icon::Terminal),
    )
    .child(
        div()
            .mx(t.pad(10.0))
            .p(t.pad(10.0))
            .rounded(px(16.0))
            .bg(t.surface_low)
            .flex()
            .flex_col()
            .gap(t.gap(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(t.gap(8.0))
                    .px(px(4.0))
                    .child(
                        div()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(t.on_surface_muted)
                            .child("stdout & stderr stream"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                widgets::m3_button(
                                    t,
                                    "copy-logs",
                                    "Copy Logs",
                                    Some(Icon::Copy),
                                    false,
                                )
                                .tooltip(widgets::tip(t, "Copy all console log lines to clipboard"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        logs_for_copy.clone(),
                                    ));
                                    this.status_notice =
                                        Some("Copied process logs to clipboard".into());
                                    cx.notify();
                                })),
                            )
                            .child(
                                widgets::m3_icon_button(t, "clear-logs", Icon::Delete, true)
                                    .tooltip(widgets::tip(t, "Clear console output history"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.process.clear_logs();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(log_rows.rounded(px(12.0))),
    );

    let mut shell_btns = div().flex().flex_wrap().items_center().gap(px(6.0));
    for (idx, &shell) in CompletionShell::ALL.iter().enumerate() {
        shell_btns = shell_btns.child(
            widgets::m3_button(t, ("gen-comp", idx), shell.label(), None, false).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.generate_and_copy_completions(shell, cx);
                }),
            ),
        );
    }

    let comp_card = widgets::m3_card(
        t,
        "Shell Completions",
        Some("--generate-completions <SHELL> (copies to clipboard)"),
        Some(Icon::Copy),
    )
    .child(widgets::setting_row(
        t,
        "Export Completions",
        "bash | zsh | fish | elvish | powershell",
        shell_btns,
    ));

    div()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(cli_card)
        .child(console_card)
        .child(diag_card)
        .child(comp_card)
}
