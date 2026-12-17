use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, canvas, div, img, px, relative, rgb,
};

use crate::{
    icons::Icon,
    theme::{
        ACCENT_SWATCHES, AppearanceSettings, FONT_MONO, PreviewFps, ThemeMode, UiDensity, UiScale,
        parse_hex_rgb, rgb_to_hsl,
    },
    ui::{FieldId, StudioView, widgets},
};

pub fn render_appearance_tab(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement {
    let t = view.theme();
    let app = &view.store.appearance;

    let mut theme_cards = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(t.gap(8.0))
        .px(t.pad(10.0))
        .pb(t.pad(6.0));
    for (idx, &mode) in ThemeMode::ALL.iter().enumerate() {
        let selected = app.theme == mode;
        let (swatch_bg, swatch_card, swatch_ink, desc) = match mode {
            ThemeMode::OledBlack => (
                rgb(0x000000),
                rgb(0x121419),
                rgb(0xf1f3f4),
                "True #000000 black canvas",
            ),
            ThemeMode::Dark => (
                rgb(0x111318),
                rgb(0x1b1e24),
                rgb(0xf1f3f4),
                "Material 3 dark graphite",
            ),
            ThemeMode::Light => (
                rgb(0xf6f7fa),
                rgb(0xffffff),
                rgb(0x181a1f),
                "Crisp daytime surface",
            ),
        };

        theme_cards = theme_cards.child(
            div()
                .id(("app-theme", idx))
                .flex_1()
                .min_w(t.s(150.0))
                .p(t.pad(12.0))
                .rounded(px(16.0))
                .bg(if selected {
                    t.primary_container
                } else {
                    t.surface_low
                })
                .hover(move |s| {
                    s.bg(if selected {
                        t.primary_container_hover
                    } else {
                        t.surface_hover
                    })
                })
                .active(|s| s.opacity(0.86))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.appearance.theme = mode;
                    this.persist();
                    this.status_notice = Some(format!("Theme: {}", mode.label()));
                    cx.notify();
                }))
                .flex()
                .items_center()
                .gap(t.gap(10.0))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(t.s(36.0))
                        .h(t.s(28.0))
                        .rounded(px(8.0))
                        .bg(swatch_bg)
                        .border_1()
                        .border_color(t.outline)
                        .p(px(4.0))
                        .flex()
                        .items_end()
                        .justify_end()
                        .child(
                            div()
                                .w(t.s(16.0))
                                .h(t.s(12.0))
                                .rounded(px(3.0))
                                .bg(swatch_card)
                                .border_1()
                                .border_color(swatch_ink),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if selected {
                                    t.on_primary_container
                                } else {
                                    t.on_surface
                                })
                                .child(mode.label()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if selected {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_muted
                                })
                                .child(desc),
                        ),
                )
                .children(selected.then(|| Icon::Check.render(t.icon(16.0), t.on_primary_container))),
        );
    }

    let current_hex = app.accent_hex.trim().to_ascii_uppercase();
    let current_seed = parse_hex_rgb(&current_hex).unwrap_or((0x1a, 0x73, 0xe8));
    let (current_hue, _, _) = rgb_to_hsl(current_seed.0, current_seed.1, current_seed.2);

    let mut swatch_grid = div().flex().flex_wrap().items_center().gap(t.gap(8.0));
    for (idx, &(name, hex)) in ACCENT_SWATCHES.iter().enumerate() {
        let (r, g, b) = parse_hex_rgb(hex).unwrap_or((0x1a, 0x73, 0xe8));
        let swatch_col = rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32));
        let selected = current_hex == hex;
        let hex_owned = hex.to_string();

        let mut dot = div()
            .id(("app-swatch", idx))
            .flex_shrink_0()
            .w(t.s(30.0))
            .h(t.s(30.0))
            .rounded_full()
            .bg(swatch_col)
            .border_2()
            .border_color(if selected {
                t.on_surface
            } else {
                t.outline_subtle
            })
            .hover(|s| s.opacity(0.88))
            .active(|s| s.opacity(0.75))
            .cursor_pointer()
            .tooltip(widgets::tip(t, format!("{name} ({hex})")))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store.appearance.accent_hex = hex_owned.clone();
                this.persist();
                this.sync_preview_target();
                cx.notify();
            }));
        if selected {
            dot = dot.child(Icon::Check.render(t.icon(15.0), rgb(0xffffff)));
        }
        swatch_grid = swatch_grid.child(dot);
    }

    let bounds_capture = view.hue_bar_bounds.clone();
    let bounds_tracker = canvas(
        move |bounds, _, _| {
            if let Ok(mut slot) = bounds_capture.lock() {
                *slot = Some(bounds);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0();

    let thumb_frac = (current_hue / 360.0).clamp(0.015, 0.985);
    let spectrum_bar = div()
        .id("hue-spectrum-drag")
        .relative()
        .w_full()
        .h(t.s(26.0))
        .cursor_ew_resize()
        .tooltip(widgets::tip(
            t,
            "Click or drag smoothly left and right to pick any accent hue",
        ))
        .flex()
        .items_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.is_dragging_hue = true;
                this.update_hue_from_mouse_x(event.position.x);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .child(
            img(view.hue_spectrum_img.clone())
                .size_full()
                .object_fit(ObjectFit::Fill),
        )
        .child(bounds_tracker)
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(relative(thumb_frac))
                .ml(px(-7.0))
                .w(px(14.0))
                .h(t.s(20.0))
                .rounded_full()
                .bg(rgb(0xffffff))
                .border_2()
                .border_color(rgb(0x111318)),
        );

    let palette_section = div()
        .mx(t.pad(10.0))
        .min_w_0()
        .px(t.pad(14.0))
        .py(t.pad(14.0))
        .rounded(px(16.0))
        .bg(t.surface_low)
        .flex()
        .flex_col()
        .gap(t.gap(12.0))
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(t.gap(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_sm()
                                .text_color(t.on_surface)
                                .child("Accent Color Palette"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(t.on_surface_muted)
                                .child("Pick a swatch, drag across the spectrum, or type #RRGGBB"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(t.s(26.0))
                                .h(t.s(26.0))
                                .rounded_full()
                                .bg(t.primary)
                                .border_1()
                                .border_color(t.outline),
                        )
                        .child(
                            widgets::m3_input(
                                t,
                                "input-accent-hex",
                                &app.accent_hex,
                                "#1A73E8",
                                view.active_field == Some(FieldId::AccentHex),
                                108.0,
                            )
                            .tooltip(widgets::tip(
                                t,
                                "Enter any custom #RRGGBB hex color (auto-calibrated for WCAG AA contrast)",
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.focus_field(FieldId::AccentHex, window, cx);
                            })),
                        ),
                ),
        )
        .child(swatch_grid)
        .child(spectrum_bar);

    let theme_card = widgets::m3_card(
        t,
        "Theme & Color Palette",
        Some("Auto-calibrated WCAG AA Material 3 tones"),
        Some(Icon::Palette),
    )
    .child(theme_cards)
    .child(palette_section);

    let mut scale_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &scale) in UiScale::ALL.iter().enumerate() {
        scale_chips = scale_chips.child(
            widgets::m3_segment(t, ("app-scale", idx), scale.label(), app.scale == scale).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.store.appearance.scale = scale;
                    window.set_rem_size(px(16.0 * scale.factor()));
                    this.persist();
                    this.status_notice = Some(format!("UI Scale: {}", scale.label()));
                    cx.notify();
                }),
            ),
        );
    }

    let mut density_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &density) in UiDensity::ALL.iter().enumerate() {
        density_chips = density_chips.child(
            widgets::m3_segment(t, ("app-density", idx), density.label(), app.density == density)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.appearance.density = density;
                    this.persist();
                    cx.notify();
                })),
        );
    }

    let mut fps_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &fps) in PreviewFps::ALL.iter().enumerate() {
        fps_chips = fps_chips.child(
            widgets::m3_segment(t, ("app-pfps", idx), fps.label(), app.preview_fps == fps)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.appearance.preview_fps = fps;
                    this.persist();
                    this.sync_preview_target();
                    cx.notify();
                })),
        );
    }

    let countdown_chips = widgets::m3_segmented_track(t)
        .bg(t.surface_card)
        .child(
            widgets::m3_segment(t, "app-cd-0", "Off", app.countdown_secs == 0).on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.appearance.countdown_secs = 0;
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_segment(t, "app-cd-3", "3s", app.countdown_secs == 3).on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.appearance.countdown_secs = 3;
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_segment(t, "app-cd-5", "5s", app.countdown_secs == 5).on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.appearance.countdown_secs = 5;
                    this.persist();
                    cx.notify();
                }),
            ),
        );

    let mut autostop_preset_track = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &(mins, label)) in [
        (0u32, "Off"),
        (5, "5m"),
        (15, "15m"),
        (30, "30m"),
        (60, "60m"),
    ]
    .iter()
    .enumerate()
    {
        autostop_preset_track = autostop_preset_track.child(
            widgets::m3_segment(t, ("app-as", idx), label, app.auto_stop_minutes == mins).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.set_auto_stop_minutes(mins);
                    cx.notify();
                }),
            ),
        );
    }

    let autostop_chips = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(t.gap(8.0))
        .child(
            widgets::m3_input(
                t,
                "app-as-custom",
                &view.auto_stop_input,
                "custom min",
                view.active_field == Some(FieldId::AutoStopMinutes),
                104.0,
            )
            .tooltip(widgets::tip(
                t,
                "Type any custom auto-stop limit in minutes (1 to 1440), or leave empty for no limit",
            ))
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::AutoStopMinutes, window, cx);
            })),
        )
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child("min"),
        )
        .child(autostop_preset_track);

    let layout_card = widgets::m3_card(
        t,
        "Display & Layout",
        Some("Adapts smoothly to any screen or tiled window"),
        Some(Icon::Display),
    )
    .child(widgets::setting_row(
        t,
        "UI Scale",
        "Scales text, icons, controls, and spacing",
        scale_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Layout Density",
        "Compact tightens card padding for smaller tiles",
        density_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Live Preview Refresh Rate",
        "Lower rates reduce CPU load on battery",
        fps_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Reset Appearance",
        "Restore OLED Black, Blue accent, 100% scale",
        widgets::m3_button(t, "app-reset", "Reset Defaults", Some(Icon::Refresh), false).on_click(
            cx.listener(|this, _, window, cx| {
                this.store.appearance = AppearanceSettings::default();
                this.auto_stop_input.clear();
                window.set_rem_size(px(16.0));
                this.persist();
                this.sync_preview_target();
                this.status_notice = Some("Appearance reset to defaults".into());
                cx.notify();
            }),
        ),
    ));

    let behavior_card = widgets::m3_card(
        t,
        "Timers, Tray & Notifications",
        Some("Background behavior and recording helpers"),
        Some(Icon::Tune),
    )
    .child(widgets::setting_row(
        t,
        "Pre-Recording Countdown",
        "Gives time to switch windows before capture starts",
        countdown_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Auto-Stop Recording Timer",
        "Gracefully finalizes recording after set duration",
        autostop_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Desktop Notifications",
        "Alerts via notify-send on start, save, and replay flush",
        widgets::m3_switch(t, "app-notify-sw", app.desktop_notifications, false).on_click(
            cx.listener(|this, _, _, cx| {
                this.store.appearance.desktop_notifications =
                    !this.store.appearance.desktop_notifications;
                this.persist();
                cx.notify();
            }),
        ),
    ))
    .child(widgets::setting_row(
        t,
        "Close to System Tray",
        if view.tray_handle.is_registered() {
            "System tray detected; closing the window keeps running in tray (quit via tray or Ctrl+Q)"
        } else {
            "No system tray host detected; closing quits when idle and keeps active recordings alive"
        },
        widgets::m3_switch(t, "app-tray-sw", app.close_to_tray, false).on_click(cx.listener(
            |this, _, _, cx| {
                this.store.appearance.close_to_tray = !this.store.appearance.close_to_tray;
                this.persist();
                this.status_notice = Some(if this.store.appearance.close_to_tray {
                    "Closing the window will keep WL ScreenRec running in the tray".into()
                } else {
                    "Closing the window will quit WL ScreenRec".into()
                });
                cx.notify();
            },
        )),
    ));

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(theme_card)
        .child(layout_card)
        .child(behavior_card)
}
