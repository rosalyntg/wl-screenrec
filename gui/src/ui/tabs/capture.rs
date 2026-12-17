use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    config::{CaptureBackend, CaptureMode},
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_capture_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    let mode_control = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_chip(
                t,
                "adv-mode-disp",
                "Full Display (-o)",
                cfg.capture_mode == CaptureMode::Display,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.current.capture_mode = CaptureMode::Display;
                this.persist();
                cx.notify();
            })),
        )
        .child(
            widgets::m3_chip(
                t,
                "adv-mode-reg",
                "Region (-g)",
                cfg.capture_mode == CaptureMode::Region,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.current.capture_mode = CaptureMode::Region;
                this.persist();
                cx.notify();
            })),
        );

    let mut source_card = widgets::m3_card(
        t,
        "Capture Source",
        Some(if cfg.capture_mode == CaptureMode::Display {
            "Mutually exclusive with --geometry"
        } else {
            "Must fit inside a single display"
        }),
        Some(Icon::Display),
    )
    .child(widgets::setting_row(t, "Capture Mode", "-o / -g", mode_control));

    if cfg.capture_mode == CaptureMode::Display {
        let mut display_grid = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(16.0))
            .border_t_1()
            .border_color(t.outline_subtle);

        display_grid = display_grid.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_muted)
                        .child(if view.is_probing {
                            "Probing Wayland outputs...".to_string()
                        } else {
                            format!("Detected Wayland Outputs ({})", view.probe.displays.len())
                        }),
                )
                .child(
                    widgets::m3_button(t, "refresh-displays", "Refresh", Some(Icon::Refresh), false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_probe_async(cx);
                        })),
                ),
        );

        if let Some(err) = &view.probe.display_error {
            display_grid = display_grid.child(widgets::callout_strip(t, false, err.clone()));
        }

        let auto_selected = cfg.output.is_empty();
        display_grid = display_grid.child(
            div()
                .id("disp-auto")
                .flex()
                .items_center()
                .justify_between()
                .px(px(14.0))
                .py(px(10.0))
                .rounded(px(12.0))
                .bg(if auto_selected {
                    t.primary_container
                } else {
                    t.surface_low
                })
                .hover(move |s| s.bg(t.surface_hover))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.output.clear();
                    this.persist();
                    cx.notify();
                }))
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if auto_selected {
                            t.on_primary_container
                        } else {
                            t.on_surface
                        })
                        .child("Auto (default when single display)"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if auto_selected {
                            t.on_primary_container
                        } else {
                            t.on_surface_muted
                        })
                        .child("omit -o"),
                ),
        );

        for (idx, disp) in view.probe.displays.iter().enumerate() {
            let selected = cfg.output == disp.name;
            let disp_name = disp.name.clone();
            display_grid = display_grid.child(
                div()
                    .id(("disp-item", idx))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(12.0))
                    .bg(if selected {
                        t.primary_container
                    } else {
                        t.surface_low
                    })
                    .hover(move |s| s.bg(t.surface_hover))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.current.output = disp_name.clone();
                        this.persist();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .font_family(FONT_MONO)
                            .text_color(if selected {
                                t.on_primary_container
                            } else {
                                t.on_surface
                            })
                            .child(disp.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(if selected {
                                t.on_primary_container
                            } else {
                                t.on_surface_variant
                            })
                            .child(disp.summary()),
                    ),
            );
        }

        display_grid = display_grid.child(
            div()
                .pt(px(6.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_muted)
                        .child("Manual output name (-o)"),
                )
                .child(
                    widgets::m3_input(
                        t,
                        "input-output-name",
                        &cfg.output,
                        "e.g. DP-1",
                        view.active_field == Some(FieldId::OutputName),
                        200.0,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus_field(FieldId::OutputName, window, cx);
                    })),
                ),
        );

        source_card = source_card.child(display_grid);
    } else {
        let slurp_row = widgets::m3_button(
            t,
            "btn-slurp",
            if view.probe.has_slurp {
                "Pick Region (slurp)"
            } else {
                "slurp not found in PATH"
            },
            Some(Icon::Region),
            view.probe.has_slurp,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.pick_region_slurp(cx);
        }));

        let coords_row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(coord_field(view, cx, "X", FieldId::RegionX, &cfg.region_x))
            .child(coord_field(view, cx, "Y", FieldId::RegionY, &cfg.region_y))
            .child(coord_field(view, cx, "W", FieldId::RegionW, &cfg.region_w))
            .child(coord_field(view, cx, "H", FieldId::RegionH, &cfg.region_h));

        source_card = source_card
            .child(widgets::setting_row(
                t,
                "Interactive Selection",
                "slurp -> -g \"x,y WxH\"",
                slurp_row,
            ))
            .child(widgets::setting_row(
                t,
                "Manual Geometry",
                "-g, --geometry",
                coords_row,
            ));
    }

    let mut backend_chips = div().flex().items_center().gap(px(6.0));
    for (idx, &backend) in CaptureBackend::ALL.iter().enumerate() {
        backend_chips = backend_chips.child(
            widgets::m3_chip(
                t,
                ("cap-backend", idx),
                backend.label(),
                cfg.capture_backend == backend,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store.current.capture_backend = backend;
                this.persist();
                cx.notify();
            })),
        );
    }

    let behavior_card = widgets::m3_card(
        t,
        "Capture Pipeline",
        Some("Wayland protocol options"),
        Some(Icon::Cursor),
    )
    .child(widgets::setting_row(
        t,
        "Capture Cursor",
        "omits --no-cursor when On",
        widgets::m3_switch(t, "toggle-cursor", cfg.cap_cursor, false).on_click(cx.listener(
            |this, _, _, cx| {
                this.store.current.cap_cursor = !this.store.current.cap_cursor;
                this.persist();
                cx.notify();
            },
        )),
    ))
    .child(widgets::setting_row(
        t,
        "Damage-Aware Copying",
        "omits --no-damage when On (recommended)",
        widgets::m3_switch(t, "toggle-damage", cfg.damage, false).on_click(cx.listener(
            |this, _, _, cx| {
                this.store.current.damage = !this.store.current.damage;
                this.persist();
                cx.notify();
            },
        )),
    ))
    .child(widgets::setting_row(
        t,
        "Capture Backend",
        "--capture-backend",
        backend_chips,
    ));

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(source_card)
        .child(behavior_card)
}

fn coord_field(
    view: &StudioView,
    cx: &mut Context<StudioView>,
    label: &'static str,
    field: FieldId,
    value: &str,
) -> impl IntoElement {
    let t = view.theme();
    div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child(label),
        )
        .child(
            widgets::m3_input(
                t,
                label,
                value,
                "0",
                view.active_field == Some(field),
                66.0,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus_field(field, window, cx);
            })),
        )
}
