use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    config::CaptureMode,
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, NavSection, StudioView, widgets},
};

/// Simple, approachable Google Material 3 Home view for everyday screen & audio recording.
pub fn render_home_view(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    // 1. Hero Capture Card (Monitor/Region picker + live visual preview)
    let mode_segmented = div()
        .flex()
        .items_center()
        .p(px(3.0))
        .bg(t.bg_oled)
        .border_1()
        .border_color(t.outline_subtle)
        .rounded_full()
        .child(
            div()
                .id("home-mode-display")
                .h(px(32.0))
                .px(px(14.0))
                .rounded_full()
                .bg(if cfg.capture_mode == CaptureMode::Display {
                    t.primary_container
                } else {
                    t.bg_oled
                })
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(7.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.capture_mode = CaptureMode::Display;
                    this.persist();
                    cx.notify();
                }))
                .child(Icon::Display.render(
                    16.0,
                    if cfg.capture_mode == CaptureMode::Display {
                        t.on_primary_container
                    } else {
                        t.on_surface_variant
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if cfg.capture_mode == CaptureMode::Display {
                            t.on_primary_container
                        } else {
                            t.on_surface_variant
                        })
                        .child("Entire Screen"),
                ),
        )
        .child(
            div()
                .id("home-mode-region")
                .h(px(32.0))
                .px(px(14.0))
                .rounded_full()
                .bg(if cfg.capture_mode == CaptureMode::Region {
                    t.primary_container
                } else {
                    t.bg_oled
                })
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(7.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.capture_mode = CaptureMode::Region;
                    this.persist();
                    cx.notify();
                }))
                .child(Icon::Region.render(
                    16.0,
                    if cfg.capture_mode == CaptureMode::Region {
                        t.on_primary_container
                    } else {
                        t.on_surface_variant
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if cfg.capture_mode == CaptureMode::Region {
                            t.on_primary_container
                        } else {
                            t.on_surface_variant
                        })
                        .child("Select Region"),
                ),
        );

    let vcam_active = view.process.is_vcam_running();
    let quick_actions = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .id("home-cursor-chip")
                .h(px(34.0))
                .px(px(12.0))
                .rounded_full()
                .bg(if cfg.cap_cursor {
                    t.primary_container
                } else {
                    t.surface_high
                })
                .hover(move |s| s.bg(t.surface_hover))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.cap_cursor = !this.store.current.cap_cursor;
                    this.persist();
                    cx.notify();
                }))
                .child(Icon::Cursor.render(
                    15.0,
                    if cfg.cap_cursor {
                        t.on_primary_container
                    } else {
                        t.on_surface_variant
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(if cfg.cap_cursor {
                            t.on_primary_container
                        } else {
                            t.on_surface_variant
                        })
                        .child(if cfg.cap_cursor {
                            "Cursor On"
                        } else {
                            "Cursor Off"
                        }),
                ),
        )
        .child(
            widgets::m3_button(
                t,
                "home-vcam",
                if vcam_active {
                    "Stop Virtual Cam"
                } else {
                    "Virtual Cam"
                },
                Some(Icon::Videocam),
                vcam_active,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if vcam_active {
                    this.stop_recording();
                } else if !this.process.is_running()
                    && !this.store.current.has_errors(&this.probe.displays)
                {
                    this.start_virtual_camera();
                }
                cx.notify();
            })),
        );

    // Visual Monitor Stage inside Hero Card
    let stage = render_display_canvas(view, cx);

    let mut hero_footer = div()
        .flex()
        .items_center()
        .justify_between()
        .pt(px(10.0))
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(match cfg.capture_mode {
                    CaptureMode::Display => {
                        if cfg.output.is_empty() {
                            "Capturing: Auto Display".to_string()
                        } else {
                            format!("Capturing: {}", cfg.output)
                        }
                    }
                    CaptureMode::Region => format!(
                        "Region: {},{} ({}x{})",
                        cfg.region_x, cfg.region_y, cfg.region_w, cfg.region_h
                    ),
                }),
        );

    if cfg.capture_mode == CaptureMode::Region {
        hero_footer = hero_footer.child(
            widgets::m3_button(
                t,
                "home-slurp-pick",
                if view.probe.has_slurp {
                    "Pick Region (slurp)"
                } else {
                    "slurp not installed"
                },
                Some(Icon::Region),
                view.probe.has_slurp,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.pick_region_slurp(cx);
            })),
        );
    } else {
        hero_footer = hero_footer.child(
            div()
                .text_xs()
                .text_color(t.on_surface_muted)
                .child("Click a screen above to switch displays"),
        );
    }

    let hero_card = div()
        .w_full()
        .p(px(18.0))
        .bg(t.surface_card)
        .border_1()
        .border_color(t.outline_subtle)
        .rounded(px(24.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(mode_segmented)
                .child(quick_actions),
        )
        .child(stage)
        .child(hero_footer);

    // 2. Two Calm Everyday Cards (Audio | Save & Instant Replay)
    let audio_card = render_simple_audio_card(view, cx);
    let output_card = render_simple_output_card(view, cx);

    let bottom_row = div()
        .w_full()
        .flex()
        .gap(px(14.0))
        .child(audio_card)
        .child(output_card);

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(hero_card)
        .child(bottom_row)
}

fn render_display_canvas(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let t = view.theme();
    let cfg = &view.store.current;
    const STAGE_W: f32 = 760.0;
    const STAGE_H: f32 = 210.0;
    const PAD: f32 = 18.0;

    let mut box_el = div()
        .relative()
        .w_full()
        .h(px(STAGE_H))
        .bg(t.bg_oled)
        .border_1()
        .border_color(t.outline_subtle)
        .rounded(px(16.0))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center();

    if view.is_probing {
        return box_el.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(Icon::Refresh.render(22.0, t.primary))
                .child(
                    div()
                        .text_sm()
                        .text_color(t.on_surface)
                        .child("Scanning displays and audio devices..."),
                ),
        );
    }

    if view.probe.displays.is_empty() {
        let msg = view
            .probe
            .display_error
            .clone()
            .unwrap_or_else(|| "No Wayland displays detected.".into());
        return box_el.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(Icon::Display.render(24.0, t.on_surface_muted))
                .child(
                    div()
                        .text_sm()
                        .text_color(t.on_surface)
                        .child("No displays detected"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_muted)
                        .child(msg),
                )
                .child(
                    widgets::m3_button(t, "home-retry-disp", "Retry Scan", Some(Icon::Refresh), true)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_probe_async(cx);
                        })),
                ),
        );
    }

    let min_x = view.probe.displays.iter().map(|d| d.x).min().unwrap_or(0) as f32;
    let min_y = view.probe.displays.iter().map(|d| d.y).min().unwrap_or(0) as f32;
    let max_x = view
        .probe
        .displays
        .iter()
        .map(|d| d.x + d.logical_width)
        .max()
        .unwrap_or(1920) as f32;
    let max_y = view
        .probe
        .displays
        .iter()
        .map(|d| d.y + d.logical_height)
        .max()
        .unwrap_or(1080) as f32;

    let total_w = (max_x - min_x).max(1.0);
    let total_h = (max_y - min_y).max(1.0);
    let scale = ((STAGE_W - PAD * 2.0) / total_w).min((STAGE_H - PAD * 2.0) / total_h);
    let drawn_w = total_w * scale;
    let drawn_h = total_h * scale;

    let mut inner = div().relative().w(px(drawn_w)).h(px(drawn_h));

    for (idx, disp) in view.probe.displays.iter().enumerate() {
        let x = (disp.x as f32 - min_x) * scale;
        let y = (disp.y as f32 - min_y) * scale;
        let w = (disp.logical_width as f32 * scale).max(96.0);
        let h = (disp.logical_height as f32 * scale).max(64.0);

        let selected = cfg.capture_mode == CaptureMode::Display
            && (cfg.output == disp.name
                || (cfg.output.is_empty() && view.probe.displays.len() == 1));
        let dname = disp.name.clone();

        inner = inner.child(
            div()
                .id(("home-disp", idx))
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .rounded(px(12.0))
                .bg(if selected {
                    t.primary_container
                } else {
                    t.surface_card
                })
                .border_2()
                .border_color(if selected {
                    if view.process.is_running() {
                        t.record
                    } else {
                        t.primary
                    }
                } else {
                    t.outline_subtle
                })
                .hover(move |s| s.bg(t.surface_hover))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.current.capture_mode = CaptureMode::Display;
                    this.store.current.output = dname.clone();
                    this.persist();
                    cx.notify();
                }))
                .p(px(10.0))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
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
                                    t.on_surface_muted
                                })
                                .child(format!("{:.0} Hz", disp.refresh_hz)),
                        ),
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
                        .child(format!("{}x{}", disp.pixel_width, disp.pixel_height)),
                ),
        );
    }

    if cfg.capture_mode == CaptureMode::Region
        && let (Ok(rx), Ok(ry), Ok(rw), Ok(rh)) = (
            cfg.region_x.trim().parse::<i32>(),
            cfg.region_y.trim().parse::<i32>(),
            cfg.region_w.trim().parse::<u32>(),
            cfg.region_h.trim().parse::<u32>(),
        )
        && rw > 0
        && rh > 0
    {
        let bx = (rx as f32 - min_x) * scale;
        let by = (ry as f32 - min_y) * scale;
        let bw = (rw as f32 * scale).max(20.0);
        let bh = (rh as f32 * scale).max(20.0);

        inner = inner.child(
            div()
                .absolute()
                .left(px(bx))
                .top(px(by))
                .w(px(bw))
                .h(px(bh))
                .rounded(px(6.0))
                .bg(gpui::rgba(0xa8c7fa2b))
                .border_2()
                .border_color(t.primary)
                .child(
                    div()
                        .absolute()
                        .left(px(6.0))
                        .top(px(4.0))
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .bg(t.primary)
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_primary)
                        .child(format!("{rw}x{rh}")),
                ),
        );
    }

    box_el = box_el.child(inner);
    box_el
}

fn render_simple_audio_card(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let t = view.theme();
    let cfg = &view.store.current;

    let mut source_list = div()
        .id("home-audio-list")
        .max_h(px(164.0))
        .overflow_y_scroll()
        .px(px(14.0))
        .pb(px(14.0))
        .flex()
        .flex_col()
        .gap(px(5.0));

    let def_sel = cfg.audio_device.is_empty() || cfg.audio_device == "default";
    source_list = source_list.child(
        div()
            .id("home-aud-def")
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(12.0))
            .bg(if cfg.audio && def_sel {
                t.primary_container
            } else {
                t.surface_low
            })
            .hover(move |s| s.bg(t.surface_hover))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.current.audio = true;
                this.store.current.audio_device = "default".into();
                this.persist();
                cx.notify();
            }))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(Icon::Mic.render(
                16.0,
                if cfg.audio && def_sel {
                    t.on_primary_container
                } else {
                    t.on_surface_variant
                },
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(if cfg.audio && def_sel {
                        t.on_primary_container
                    } else {
                        t.on_surface
                    })
                    .child("System Default Audio"),
            ),
    );

    for (idx, src) in view.probe.audio_sources.iter().enumerate() {
        let sel = cfg.audio && cfg.audio_device == src.name;
        let name = src.name.clone();
        let ic = if src.is_monitor {
            Icon::VolumeUp
        } else {
            Icon::Mic
        };
        source_list = source_list.child(
            div()
                .id(("home-aud-src", idx))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(12.0))
                .bg(if sel {
                    t.primary_container
                } else {
                    t.surface_low
                })
                .hover(move |s| s.bg(t.surface_hover))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.current.audio = true;
                    this.store.current.audio_device = name.clone();
                    this.persist();
                    cx.notify();
                }))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .overflow_hidden()
                        .child(ic.render(
                            16.0,
                            if sel {
                                t.on_primary_container
                            } else {
                                t.on_surface_variant
                            },
                        ))
                        .child(
                            div()
                                .text_xs()
                                .text_color(if sel {
                                    t.on_primary_container
                                } else {
                                    t.on_surface
                                })
                                .child(src.description.clone()),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if sel {
                            t.on_primary_container
                        } else {
                            t.on_surface_muted
                        })
                        .child(if src.is_monitor { "Desktop" } else { "Mic" }),
                ),
        );
    }

    div()
        .flex_1()
        .bg(t.surface_card)
        .border_1()
        .border_color(t.outline_subtle)
        .rounded(px(20.0))
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(18.0))
                .py(px(14.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            if cfg.audio {
                                Icon::VolumeUp
                            } else {
                                Icon::VolumeOff
                            }
                            .render(
                                18.0,
                                if cfg.audio {
                                    t.primary
                                } else {
                                    t.on_surface_muted
                                },
                            ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface)
                                .child("Audio"),
                        ),
                )
                .child(
                    widgets::m3_switch(t, "home-audio-sw", cfg.audio, false).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.store.current.audio = !this.store.current.audio;
                            this.persist();
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(source_list)
}

fn render_simple_output_card(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement + use<> {
    let t = view.theme();
    let cfg = &view.store.current;

    let enc_label = if !cfg.ffmpeg_encoder.trim().is_empty() {
        cfg.ffmpeg_encoder.trim().to_string()
    } else {
        format!(
            "{} / {} / {}",
            if cfg.experimental_vulkan {
                "Vulkan"
            } else if cfg.hw {
                "GPU"
            } else {
                "CPU"
            },
            cfg.codec.label(),
            cfg.format_video_bitrate_bps()
                .unwrap_or_else(|| "Custom".into())
        )
    };

    div()
        .flex_1()
        .bg(t.surface_card)
        .border_1()
        .border_color(t.outline_subtle)
        .rounded(px(20.0))
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(Icon::Folder.render(18.0, t.primary))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface)
                                .child("Save & Instant Replay"),
                        ),
                )
                .child(
                    div()
                        .id("home-open-adv")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(8.0))
                        .bg(t.surface_high)
                        .hover(move |s| s.bg(t.surface_hover))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.nav = NavSection::Advanced;
                            cx.notify();
                        }))
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_variant)
                        .child(enc_label),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    widgets::m3_input(
                        t,
                        "home-filename",
                        &cfg.filename,
                        "screenrecord.mp4",
                        view.active_field == Some(FieldId::Filename),
                        220.0,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus_field(FieldId::Filename, window, cx);
                    })),
                )
                .child(
                    widgets::m3_chip(t, "h-ext-mp4", "mp4", cfg.filename.ends_with(".mp4"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            set_ext(&mut this.store.current.filename, "mp4");
                            if this.store.current.ffmpeg_muxer.eq_ignore_ascii_case("v4l2") {
                                this.store.current.ffmpeg_muxer.clear();
                            }
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_chip(t, "h-ext-mkv", "mkv", cfg.filename.ends_with(".mkv"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            set_ext(&mut this.store.current.filename, "mkv");
                            if this.store.current.ffmpeg_muxer.eq_ignore_ascii_case("v4l2") {
                                this.store.current.ffmpeg_muxer.clear();
                            }
                            this.persist();
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .pt(px(10.0))
                .border_t_1()
                .border_color(t.outline_subtle)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(Icon::Replay.render(
                            18.0,
                            if cfg.history_enabled {
                                t.amber
                            } else {
                                t.on_surface_muted
                            },
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.on_surface)
                                        .child("Instant Replay Buffer"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.on_surface_muted)
                                        .child("Keep last N seconds in memory until saved"),
                                ),
                        ),
                )
                .child(
                    widgets::m3_switch(t, "home-replay-sw", cfg.history_enabled, false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.store.current.history_enabled =
                                !this.store.current.history_enabled;
                            this.persist();
                            cx.notify();
                        }),
                    ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    widgets::m3_chip(
                        t,
                        "h-rep-10",
                        "10s",
                        cfg.history_enabled && cfg.history_seconds == "10",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.history_enabled = true;
                        this.store.current.history_seconds = "10".into();
                        this.persist();
                        cx.notify();
                    })),
                )
                .child(
                    widgets::m3_chip(
                        t,
                        "h-rep-30",
                        "30s",
                        cfg.history_enabled && cfg.history_seconds == "30",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.history_enabled = true;
                        this.store.current.history_seconds = "30".into();
                        this.persist();
                        cx.notify();
                    })),
                )
                .child(
                    widgets::m3_chip(
                        t,
                        "h-rep-60",
                        "60s",
                        cfg.history_enabled && cfg.history_seconds == "60",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.history_enabled = true;
                        this.store.current.history_seconds = "60".into();
                        this.persist();
                        cx.notify();
                    })),
                )
                .child(
                    widgets::m3_chip(
                        t,
                        "h-rep-120",
                        "120s",
                        cfg.history_enabled && cfg.history_seconds == "120",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.history_enabled = true;
                        this.store.current.history_seconds = "120".into();
                        this.persist();
                        cx.notify();
                    })),
                ),
        )
}

fn set_ext(filename: &mut String, ext: &str) {
    if filename.starts_with("/dev/") || filename.trim().is_empty() {
        *filename = format!("screenrecord.{ext}");
        return;
    }
    if let Some((stem, _)) = filename.rsplit_once('.') {
        *filename = format!("{stem}.{ext}");
    } else {
        filename.push('.');
        filename.push_str(ext);
    }
}
