use std::path::PathBuf;

use gpui::{
    AnimationExt as _, ClipboardItem, Context, InteractiveElement, IntoElement, MouseButton,
    ObjectFit, ParentElement, SpringAnimation, StatefulInteractiveElement, Styled, StyledImage,
    div, img, px, rgb, rgba,
};

use crate::{
    camera::{CameraCorner, CameraShape},
    config::{AudioCaptureMode, CaptureMode, RecorderConfig, SizeUnit},
    icons::Icon,
    probe::abbreviate_home,
    process::{RecordingState, format_duration, open_with_xdg},
    theme::FONT_MONO,
    ui::{AdvancedTab, CameraDrag, FieldId, NavSection, StudioView, widgets},
};

/// Returns fitted stage (width, height) so webcam drag/resize matches recorded output 1:1.
pub fn compute_video_stage_dims(view: &StudioView) -> (f32, f32) {
    let t = view.theme();
    let rail_w = (72.0 * t.scale).round();
    let outer_pad = if t.compact { 32.0 } else { 44.0 } * t.scale;
    let card_pad = if t.compact { 26.0 } else { 36.0 } * t.scale;
    let max_w = (view.viewport_w - rail_w - outer_pad - card_pad - 6.0).max(260.0);
    let max_h = (view.viewport_h * 0.37).clamp(190.0, 440.0);

    let aspect = if view.preview_dims.0 > 0 && view.preview_dims.1 > 0 {
        (view.preview_dims.0 as f32 / view.preview_dims.1 as f32).clamp(0.4, 3.6)
    } else {
        16.0 / 9.0
    };

    let mut w = max_w;
    let mut h = w / aspect;
    if h > max_h {
        h = max_h;
        w = h * aspect;
    }
    (w.round().max(160.0), h.round().max(110.0))
}

pub fn render_home_view(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    let seg_w = (134.0 * t.scale).round();
    let seg_h = (32.0 * t.scale).round();
    let seg_x = if cfg.capture_mode == CaptureMode::Display {
        px(3.0)
    } else {
        px(3.0 + seg_w)
    };

    let sliding_bg = div()
        .absolute()
        .top(px(3.0))
        .w(px(seg_w))
        .h(px(seg_h))
        .rounded_full()
        .bg(t.primary_container)
        .with_spring(
            "home-mode-pill",
            SpringAnimation::new(widgets::m3_spring())
                .to(seg_x)
                .with_epsilon(0.25),
            |el, left| el.left(left),
        );

    let mode_segmented = div()
        .relative()
        .flex_shrink_0()
        .w(px(seg_w * 2.0 + 6.0))
        .h(px(seg_h + 6.0))
        .p(px(3.0))
        .bg(t.surface_low)
        .rounded_full()
        .flex()
        .items_center()
        .child(sliding_bg)
        .child(
            div()
                .id("home-mode-display")
                .w(px(seg_w))
                .h(px(seg_h))
                .rounded_full()
                .cursor_pointer()
                .tooltip(widgets::tip(t, "Record an entire Wayland display (-o)"))
                .active(|s| s.opacity(0.85))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.capture_mode = CaptureMode::Display;
                    this.store
                        .current
                        .clamp_max_fps_to_display(&this.probe.displays);
                    this.persist();
                    this.sync_preview_target();
                    cx.notify();
                }))
                .child(Icon::Display.render(
                    t.icon(15.0),
                    if cfg.capture_mode == CaptureMode::Display {
                        t.on_primary_container
                    } else {
                        t.on_surface_variant
                    },
                ))
                .child(
                    div()
                        .whitespace_nowrap()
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
                .w(px(seg_w))
                .h(px(seg_h))
                .rounded_full()
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Record a custom rectangular area selected via slurp (-g)",
                ))
                .active(|s| s.opacity(0.85))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.capture_mode = CaptureMode::Region;
                    this.store
                        .current
                        .clamp_max_fps_to_display(&this.probe.displays);
                    this.persist();
                    this.sync_preview_target();
                    cx.notify();
                }))
                .child(Icon::Region.render(
                    t.icon(15.0),
                    if cfg.capture_mode == CaptureMode::Region {
                        t.on_primary_container
                    } else {
                        t.on_surface_variant
                    },
                ))
                .child(
                    div()
                        .whitespace_nowrap()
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
    let cam_active = view.store.camera.enabled;
    let quick_actions = div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(t.gap(8.0))
        .child(
            div()
                .id("home-camera-overlay-toggle")
                .flex_shrink_0()
                .h(t.s(34.0))
                .px(t.s(13.0))
                .rounded(if cam_active { px(12.0) } else { px(999.0) })
                .bg(if cam_active {
                    t.primary_container
                } else {
                    t.surface_high
                })
                .hover(move |s| {
                    s.bg(if cam_active {
                        t.primary_container_hover
                    } else {
                        t.surface_hover
                    })
                })
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Add live webcam overlay inside the preview (drag to move, corner handle to resize); composited into your final recording",
                ))
                .flex()
                .items_center()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_camera_overlay(cx);
                }))
                .child(Icon::Videocam.render(
                    t.icon(15.0),
                    if cam_active {
                        t.on_primary_container
                    } else {
                        t.primary
                    },
                ))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if cam_active {
                            t.on_primary_container
                        } else {
                            t.on_surface
                        })
                        .child(if cam_active {
                            "Camera On"
                        } else {
                            "Camera Overlay"
                        }),
                ),
        )
        .child(
            div()
                .id("home-preview-toggle")
                .flex_shrink_0()
                .h(t.s(34.0))
                .px(t.s(13.0))
                .rounded(if view.preview_enabled {
                    px(999.0)
                } else {
                    px(12.0)
                })
                .bg(if view.preview_enabled {
                    t.surface_high
                } else {
                    t.surface_low
                })
                .hover(move |s| s.bg(t.surface_hover))
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Pause or resume live Wayland screen preview (Space). Pausing uses 0% preview CPU.",
                ))
                .flex()
                .items_center()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.preview_enabled = !this.preview_enabled;
                    if !this.preview_enabled
                        && let Some(old) = this.preview_image.take()
                    {
                        cx.drop_image(old, None);
                        this.preview_gen = 0;
                    }
                    this.sync_preview_target();
                    cx.notify();
                }))
                .child(Icon::Display.render(
                    t.icon(15.0),
                    if view.preview_enabled {
                        t.primary
                    } else {
                        t.on_surface_muted
                    },
                ))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if view.preview_enabled {
                            t.on_surface
                        } else {
                            t.on_surface_muted
                        })
                        .child(if view.preview_enabled {
                            "Preview On"
                        } else {
                            "Preview Off"
                        }),
                ),
        )
        .child(
            div()
                .id("home-cursor-chip")
                .flex_shrink_0()
                .h(t.s(34.0))
                .px(t.s(13.0))
                .rounded(if cfg.cap_cursor {
                    px(12.0)
                } else {
                    px(999.0)
                })
                .bg(if cfg.cap_cursor {
                    t.primary_container
                } else {
                    t.surface_high
                })
                .hover(move |s| {
                    s.bg(if cfg.cap_cursor {
                        t.primary_container_hover
                    } else {
                        t.surface_hover
                    })
                })
                .active(|s| s.opacity(0.85))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Show or hide the mouse cursor in recordings (--no-cursor)",
                ))
                .flex()
                .items_center()
                .gap(px(6.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.cap_cursor = !this.store.current.cap_cursor;
                    this.persist();
                    this.sync_preview_target();
                    cx.notify();
                }))
                .child(Icon::Cursor.render(
                    t.icon(15.0),
                    if cfg.cap_cursor {
                        t.on_primary_container
                    } else {
                        t.on_surface_variant
                    },
                ))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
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
            .rounded(if vcam_active { px(12.0) } else { px(999.0) })
            .tooltip(widgets::tip(
                t,
                "Stream your screen as a v4l2loopback virtual camera (--ffmpeg-muxer v4l2)",
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                if vcam_active {
                    this.stop_recording();
                } else if !this.process.is_running() {
                    this.start_virtual_camera();
                } else {
                    this.status_notice =
                        Some("Stop active recording before starting Virtual Cam".into());
                }
                cx.notify();
            })),
        );

    let stage = render_live_preview_viewport(view, cx);
    let source_strip = render_source_selector_strip(view, cx);

    let mut hero_card = div()
        .w_full()
        .min_w_0()
        .p(t.pad(18.0))
        .bg(t.surface_card)
        .rounded(px(22.0))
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
                .child(mode_segmented)
                .child(quick_actions),
        )
        .child(stage)
        .child(source_strip);

    if view.store.camera.enabled {
        hero_card = hero_card.child(render_camera_overlay_controls(view, cx));
    }

    let audio_card = render_simple_audio_card(view, cx);
    let output_card = render_simple_output_card(view, cx);

    let is_compact_cols = view.viewport_w < 880.0 * t.scale;
    let bottom_row = if is_compact_cols {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(t.gap(14.0))
            .child(audio_card)
            .child(output_card)
    } else {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .gap(t.gap(14.0))
            .child(audio_card)
            .child(output_card)
    };

    let mut root = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(hero_card)
        .child(bottom_row);

    if !view.store.recent_clips.is_empty() {
        root = root.child(render_recent_recordings_card(view, cx));
    }

    root
}

fn render_live_preview_viewport(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement + use<> {
    let t = view.theme();
    let cfg = &view.store.current;
    let state = view.process.state();
    let (video_w, video_h) = compute_video_stage_dims(view);
    let stage_h = (video_h + 12.0).max(200.0);

    let mut viewport = div()
        .relative()
        .w_full()
        .h(px(stage_h))
        .bg(t.stage_bg)
        .border_1()
        .border_color(if state == RecordingState::Recording {
            t.record
        } else if matches!(
            state,
            RecordingState::BufferingHistory | RecordingState::Compositing
        ) {
            t.amber
        } else {
            t.outline_subtle
        })
        .rounded(px(16.0))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center();

    let mut video_box = div()
        .relative()
        .w(px(video_w))
        .h(px(video_h))
        .bg(t.stage_bg)
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center();

    if !view.preview_enabled {
        video_box = video_box.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(Icon::Display.render(t.icon(24.0), rgb(0xa2abb8)))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xd0d6df))
                        .child("Live screen preview paused"),
                )
                .child(
                    widgets::m3_button(
                        t,
                        "resume-preview",
                        "Enable Live Preview",
                        Some(Icon::Display),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.preview_enabled = true;
                        this.sync_preview_target();
                        cx.notify();
                    })),
                ),
        );
    } else if let Some(frame_img) = &view.preview_image {
        video_box = video_box.child(
            img(frame_img.clone())
                .size_full()
                .object_fit(ObjectFit::Contain),
        );
    } else if view.is_probing {
        video_box = video_box.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(Icon::Refresh.render(t.icon(22.0), t.primary))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xf1f3f4))
                        .child("Scanning displays and starting live preview..."),
                ),
        );
    } else if view.preview_handle.is_protocol_unsupported()
        || !view.probe.is_wayland
        || (!view.probe.has_capture_protocol() && !view.probe.displays.is_empty())
    {
        let compact_topo = view.probe.displays.len() > 2 || video_h < 230.0;
        let card_w = if compact_topo { 132.0 } else { 172.0 };
        let card_h = if compact_topo { 74.0 } else { 98.0 };

        let mut monitor_cards = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(px(if compact_topo { 8.0 } else { 12.0 }));

        for (idx, disp) in view.probe.displays.iter().enumerate() {
            let selected = cfg.capture_mode == CaptureMode::Display
                && (cfg.output == disp.name || (cfg.output.is_empty() && idx == 0));
            let disp_name = disp.name.clone();
            let hz_label = if disp.refresh_hz > 0.0 {
                format!("{:.0} Hz", disp.refresh_hz.round())
            } else {
                "60 Hz".into()
            };
            monitor_cards = monitor_cards.child(
                div()
                    .id(("topo-disp", idx))
                    .w(px(card_w))
                    .h(px(card_h))
                    .p(px(if compact_topo { 8.0 } else { 12.0 }))
                    .rounded(px(12.0))
                    .bg(if selected {
                        t.primary_container
                    } else {
                        t.surface_high
                    })
                    .border_2()
                    .border_color(if selected {
                        t.primary
                    } else {
                        t.outline_subtle
                    })
                    .hover(move |s| {
                        s.bg(if selected {
                            t.primary_container_hover
                        } else {
                            t.surface_hover
                        })
                        .border_color(t.primary)
                    })
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.current.capture_mode = CaptureMode::Display;
                        this.store.current.output = disp_name.clone();
                        this.store
                            .current
                            .clamp_max_fps_to_display(&this.probe.displays);
                        this.persist();
                        this.sync_preview_target();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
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
                                    .child(hz_label),
                            ),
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
                            .child(format!("{}x{}", disp.pixel_width, disp.pixel_height)),
                    ),
            );
        }

        let compat_note = if !view.probe.is_wayland {
            format!(
                "Session: {} (X11). Live preview and wl-screenrec require a Wayland compositor.",
                view.probe.desktop_env
            )
        } else {
            format!(
                "Session: {}. Live preview requires wlr-screencopy or ext-image-copy-capture.",
                view.probe.desktop_env
            )
        };

        video_box = video_box.child(
            div()
                .w_full()
                .px(px(16.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(if compact_topo { 8.0 } else { 12.0 }))
                .children((!view.probe.displays.is_empty()).then_some(monitor_cards))
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .bg(t.overlay_scrim)
                        .border_1()
                        .border_color(t.outline_subtle)
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(rgb(0xd0d6df))
                        .child(compat_note),
                ),
        );
    } else if let Some(err) = view
        .preview_handle
        .error()
        .or_else(|| view.probe.display_error.clone())
    {
        video_box = video_box.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .px(px(20.0))
                .child(Icon::Display.render(t.icon(24.0), rgb(0xa2abb8)))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xf1f3f4))
                        .child("Live preview unavailable"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(rgb(0xb8bfc9))
                        .child(err),
                )
                .child(
                    widgets::m3_button(t, "retry-preview", "Retry Scan", Some(Icon::Refresh), false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_probe_async(cx);
                        })),
                ),
        );
    } else {
        video_box = video_box.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(Icon::Display.render(t.icon(22.0), t.primary))
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(rgb(0xb8bfc9))
                        .child("Waiting for compositor frame..."),
                ),
        );
    }

    if view.store.camera.enabled {
        let cam = &view.store.camera;
        let (cx_px, cy_px, cw_px, ch_px) = cam.rect_in_stage(video_w, video_h);
        let is_circle = cam.shape == CameraShape::Circle;
        let is_dragging = view.camera_drag.is_some();

        let mut cam_content = div()
            .size_full()
            .bg(rgb(0x121419))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center();
        cam_content = if is_circle {
            cam_content.rounded_full()
        } else {
            cam_content.rounded(px(12.0))
        };

        if let Some(cam_img) = &view.camera_image {
            cam_content = cam_content.child(
                img(cam_img.clone())
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            );
        } else {
            cam_content = cam_content.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(Icon::Videocam.render(18.0, t.primary))
                    .child(
                        div()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(rgb(0xb8bfc9))
                            .child("Camera..."),
                    ),
            );
        }

        let start_pos_x = cam.pos_x;
        let start_pos_y = cam.pos_y;
        let start_w_frac = cam.width_frac;

        let resize_handle = div()
            .id("cam-resize-handle")
            .absolute()
            .right(px(-4.0))
            .bottom(px(-4.0))
            .w(px(16.0))
            .h(px(16.0))
            .rounded_full()
            .bg(t.primary)
            .border_2()
            .border_color(t.on_primary)
            .cursor_nwse_resize()
            .tooltip(widgets::tip(t, "Drag to resize webcam overlay"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.camera_drag = Some(CameraDrag::Resize {
                        start_mouse: event.position,
                        start_width_frac: start_w_frac,
                        stage_w: video_w,
                        stage_h: video_h,
                    });
                    cx.stop_propagation();
                    cx.notify();
                }),
            );

        let mut cam_layer = div()
            .id("cam-canvas-pip")
            .absolute()
            .left(px(cx_px))
            .top(px(cy_px))
            .w(px(cw_px))
            .h(px(ch_px))
            .border_2()
            .border_color(if is_dragging {
                t.primary
            } else {
                rgba(0xffffff77)
            })
            .hover(move |s| s.border_color(t.primary))
            .cursor_grab()
            .tooltip(widgets::tip(t, "Drag anywhere inside preview to move webcam"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    this.camera_drag = Some(CameraDrag::Move {
                        start_mouse: event.position,
                        start_pos_x,
                        start_pos_y,
                        stage_w: video_w,
                        stage_h: video_h,
                    });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .child(cam_content)
            .child(resize_handle);

        cam_layer = if is_circle {
            cam_layer.rounded_full()
        } else {
            cam_layer.rounded(px(12.0))
        };

        video_box = video_box.child(cam_layer);

        if is_dragging {
            let xp = (cam.pos_x * 100.0).round() as u32;
            let yp = (cam.pos_y * 100.0).round() as u32;
            let wp = (cam.width_frac * 100.0).round() as u32;
            video_box = video_box.child(
                div()
                    .absolute()
                    .bottom(px(10.0))
                    .left(px(10.0))
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded_full()
                    .bg(t.overlay_scrim)
                    .border_1()
                    .border_color(t.primary)
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(rgb(0xf1f3f4))
                    .child(format!("Camera  X:{xp}%  Y:{yp}%  W:{wp}%")),
            );
        }
    }

    viewport = viewport.child(video_box);

    let bracket_col = if state == RecordingState::Recording {
        t.record
    } else if matches!(
        state,
        RecordingState::BufferingHistory | RecordingState::Compositing
    ) {
        t.amber
    } else {
        rgba(0xffffff38)
    };
    viewport = viewport
        .child(
            div()
                .absolute()
                .top(px(8.0))
                .left(px(8.0))
                .w(px(12.0))
                .h(px(12.0))
                .border_t_2()
                .border_l_2()
                .border_color(bracket_col),
        )
        .child(
            div()
                .absolute()
                .top(px(8.0))
                .right(px(8.0))
                .w(px(12.0))
                .h(px(12.0))
                .border_t_2()
                .border_r_2()
                .border_color(bracket_col),
        )
        .child(
            div()
                .absolute()
                .bottom(px(8.0))
                .left(px(8.0))
                .w(px(12.0))
                .h(px(12.0))
                .border_b_2()
                .border_l_2()
                .border_color(bracket_col),
        )
        .child(
            div()
                .absolute()
                .bottom(px(8.0))
                .right(px(8.0))
                .w(px(12.0))
                .h(px(12.0))
                .border_b_2()
                .border_r_2()
                .border_color(bracket_col),
        );

    if view.preview_enabled && view.preview_image.is_some() {
        let source_text = if view.preview_source_label.is_empty() {
            "Live Preview".to_string()
        } else {
            view.preview_source_label.clone()
        };

        viewport = viewport.child(
            div()
                .absolute()
                .top(px(14.0))
                .left(px(16.0))
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .bg(t.overlay_scrim)
                .border_1()
                .border_color(rgba(0xffffff22))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(widgets::status_dot(rgb(0x81c995)))
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(rgb(0xf1f3f4))
                        .child(format!("LIVE  {source_text}")),
                ),
        );
    }

    if view.preview_enabled
        && view.preview_image.is_some()
        && view.countdown_remaining.is_none()
        && view.camera_drag.is_none()
    {
        let hud_audio = cfg.audio_mode.label();
        let hud_cam = if view.store.camera.enabled {
            "Cam On"
        } else {
            "Cam Off"
        };
        let max_hz = cfg.active_display_max_hz(&view.probe.displays);
        let hud_fps = if cfg.max_fps.trim().is_empty() {
            match max_hz {
                Some(hz) => format!("Max ({hz}Hz)"),
                None => "Max Hz".to_string(),
            }
        } else {
            match max_hz {
                Some(hz) => format!("{} / {}Hz", cfg.max_fps.trim(), hz),
                None => format!("{} fps", cfg.max_fps.trim()),
            }
        };
        viewport = viewport.child(
            div()
                .absolute()
                .bottom(px(12.0))
                .px(px(6.0))
                .py(px(3.0))
                .rounded_full()
                .bg(t.overlay_scrim)
                .border_1()
                .border_color(rgba(0xffffff22))
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .id("stage-hud-fps")
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded_full()
                        .hover(|s| s.bg(rgba(0xffffff1a)))
                        .cursor_pointer()
                        .tooltip(widgets::tip(
                            t,
                            "Open Video & GPU framerate settings (-m, --max-fps)",
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.nav = NavSection::Advanced;
                            this.adv_tab = AdvancedTab::Video;
                            this.active_field = None;
                            this.sync_preview_target();
                            cx.notify();
                        }))
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(rgb(0xe2e7ef))
                        .child(hud_fps),
                )
                .child(div().w(px(1.0)).h(px(10.0)).bg(rgba(0xffffff28)))
                .child(
                    div()
                        .id("stage-hud-audio")
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded_full()
                        .hover(|s| s.bg(rgba(0xffffff1a)))
                        .cursor_pointer()
                        .tooltip(widgets::tip(
                            t,
                            "Click to cycle audio capture mode (Ctrl+M)",
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let next = match this.store.current.audio_mode {
                                AudioCaptureMode::Muted => AudioCaptureMode::Desktop,
                                AudioCaptureMode::Desktop => AudioCaptureMode::Mic,
                                AudioCaptureMode::Mic => AudioCaptureMode::DesktopAndMic,
                                AudioCaptureMode::DesktopAndMic => AudioCaptureMode::Muted,
                            };
                            this.set_audio_mode(next, cx);
                        }))
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if cfg.audio_mode == AudioCaptureMode::Muted {
                            rgb(0x9aa3b2)
                        } else {
                            rgb(0xe2e7ef)
                        })
                        .child(format!("Audio: {hud_audio}")),
                )
                .child(div().w(px(1.0)).h(px(10.0)).bg(rgba(0xffffff28)))
                .child(
                    div()
                        .id("stage-hud-cam")
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded_full()
                        .hover(|s| s.bg(rgba(0xffffff1a)))
                        .cursor_pointer()
                        .tooltip(widgets::tip(t, "Click to toggle webcam overlay (Ctrl+K)"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_camera_overlay(cx);
                        }))
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if view.store.camera.enabled {
                            t.primary
                        } else {
                            rgb(0x9aa3b2)
                        })
                        .child(hud_cam),
                ),
        );
    }

    if state != RecordingState::Idle {
        let (badge_bg, badge_fg, label) = match state {
            RecordingState::Recording => (
                t.record,
                t.on_record,
                format!("REC  {}", format_duration(view.process.elapsed_secs())),
            ),
            RecordingState::BufferingHistory => (
                t.amber,
                t.on_amber,
                format!("REPLAY  {}s", cfg.history_seconds.trim()),
            ),
            RecordingState::Stopping => (t.amber, t.on_amber, "STOPPING".into()),
            RecordingState::Compositing => (t.amber, t.on_amber, "COMPOSITING CAM".into()),
            RecordingState::Idle => unreachable!(),
        };

        viewport = viewport.child(
            div()
                .absolute()
                .top(px(14.0))
                .right(px(16.0))
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .bg(badge_bg)
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(widgets::status_dot(badge_fg))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .font_family(FONT_MONO)
                        .text_color(badge_fg)
                        .child(label),
                ),
        );
    } else if view.preview_enabled
        && view.preview_image.is_some()
        && let Some(disp) = cfg.active_display(&view.probe.displays)
    {
        let spec_label = if cfg.capture_mode == CaptureMode::Region {
            format!(
                "{}x{}  {:.0}Hz",
                cfg.region_w.trim(),
                cfg.region_h.trim(),
                disp.refresh_hz
            )
        } else {
            format!(
                "{}x{}  {:.0}Hz",
                disp.pixel_width, disp.pixel_height, disp.refresh_hz
            )
        };
        viewport = viewport.child(
            div()
                .absolute()
                .top(px(14.0))
                .right(px(16.0))
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .bg(t.overlay_scrim)
                .border_1()
                .border_color(rgba(0xffffff20))
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(rgb(0xd0d6df))
                .child(spec_label),
        );
    }

    if let Some(rem) = view.countdown_remaining {
        viewport = viewport.child(
            div()
                .absolute()
                .inset_0()
                .bg(rgba(0x000000aa))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(84.0))
                        .h(px(84.0))
                        .rounded_full()
                        .bg(t.primary)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_3xl()
                        .font_weight(gpui::FontWeight::BOLD)
                        .font_family(FONT_MONO)
                        .text_color(t.on_primary)
                        .child(rem.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(rgb(0xf1f3f4))
                        .child("Recording starts shortly (Esc to cancel)"),
                ),
        );
    }

    viewport
}

fn render_source_selector_strip(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement + use<> {
    let t = view.theme();
    let cfg = &view.store.current;

    let max_hz = cfg.active_display_max_hz(&view.probe.displays);
    let fps_label = if cfg.max_fps.trim().is_empty() {
        match max_hz {
            Some(hz) => format!("Max ({hz}Hz)"),
            None => "Max Hz".to_string(),
        }
    } else {
        format!("{} fps", cfg.max_fps.trim())
    };
    let fps_tip = match max_hz {
        Some(hz) if cfg.max_fps.trim().is_empty() => format!(
            "Capturing at your display's full {hz} Hz refresh rate. Click to cycle custom caps (up to {hz} Hz) or customize in Settings -> Video & GPU (-m)."
        ),
        Some(hz) => format!(
            "Custom capture cap: {} fps (display limit: {hz} Hz). Click to cycle presets or return to Max ({hz} Hz).",
            cfg.max_fps.trim()
        ),
        None => "Cycle capture framerate presets or customize in Settings -> Video & GPU (-m)."
            .to_string(),
    };
    let fps_chip = widgets::m3_chip(t, "hq-fps", fps_label, !cfg.max_fps.trim().is_empty())
        .tooltip(widgets::tip(t, fps_tip))
        .on_click(cx.listener(|this, _, _, cx| {
            let hz = this
                .store
                .current
                .active_display_max_hz(&this.probe.displays);
            let mut cycle = vec![String::new()];
            for stop in RecorderConfig::dynamic_fps_stops(hz).into_iter().rev() {
                cycle.push(stop.to_string());
            }
            let cur = this.store.current.max_fps.trim();
            let next = match cycle.iter().position(|s| s == cur) {
                Some(i) => cycle[(i + 1) % cycle.len()].clone(),
                None => String::new(),
            };
            this.store.current.max_fps = next;
            this.persist();
            cx.notify();
        }));

    if cfg.capture_mode == CaptureMode::Region {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(t.gap(8.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(t.gap(8.0))
                    .child(
                        div()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(t.on_surface_variant)
                            .child(format!(
                                "Area: {},{}  {}x{}",
                                cfg.region_x, cfg.region_y, cfg.region_w, cfg.region_h
                            )),
                    )
                    .child(
                        widgets::m3_chip(
                            t,
                            "region-crop-toggle",
                            if view.preview_crop_to_area {
                                "Preview: Area Only"
                            } else {
                                "Preview: Full Display"
                            },
                            view.preview_crop_to_area,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.preview_crop_to_area = !this.preview_crop_to_area;
                            this.sync_preview_target();
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(t.gap(6.0))
                    .child(fps_chip)
                    .child(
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
                    ),
            )
    } else {
        let mut pills = div().flex().flex_wrap().items_center().gap(t.gap(6.0));
        if view.probe.displays.is_empty() {
            pills = pills.child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_muted)
                    .child("Auto Display (no outputs probed)"),
            );
        } else {
            for (idx, disp) in view.probe.displays.iter().enumerate() {
                let selected = cfg.output == disp.name
                    || (cfg.output.is_empty() && view.probe.displays.len() == 1);
                let dname = disp.name.clone();
                let label = format!(
                    "{}  {}x{} @ {:.0}Hz",
                    disp.name, disp.pixel_width, disp.pixel_height, disp.refresh_hz
                );
                pills = pills.child(
                    widgets::m3_chip(t, ("home-disp-chip", idx), label, selected).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.store.current.capture_mode = CaptureMode::Display;
                            this.store.current.output = dname.clone();
                            if let Some(clamped_hz) = this
                                .store
                                .current
                                .clamp_max_fps_to_display(&this.probe.displays)
                            {
                                this.status_notice = Some(format!(
                                    "Adjusted Max FPS to display limit ({clamped_hz} Hz)"
                                ));
                            }
                            this.persist();
                            this.sync_preview_target();
                            cx.notify();
                        }),
                    ),
                );
            }
        }

        let is_12m = cfg.bitrate_unit == SizeUnit::MB && cfg.bitrate_value == "1.5";
        let is_40m = cfg.bitrate_unit == SizeUnit::MB && cfg.bitrate_value == "5";
        let is_80m = cfg.bitrate_unit == SizeUnit::MB && cfg.bitrate_value == "10";

        let quick_quality = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                widgets::m3_segmented_track(t)
                    .child(
                        widgets::m3_segment(t, "hq-12", "12M", is_12m)
                            .tooltip(widgets::tip(t, "12 Mbps compact quality (~90 MB/min)"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.current.bitrate_value = "1.5".into();
                                this.store.current.bitrate_unit = SizeUnit::MB;
                                this.persist();
                                cx.notify();
                            })),
                    )
                    .child(
                        widgets::m3_segment(t, "hq-40", "40M", is_40m)
                            .tooltip(widgets::tip(
                                t,
                                "40 Mbps balanced quality (~300 MB/min, default)",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.current.bitrate_value = "5".into();
                                this.store.current.bitrate_unit = SizeUnit::MB;
                                this.persist();
                                cx.notify();
                            })),
                    )
                    .child(
                        widgets::m3_segment(t, "hq-80", "80M", is_80m)
                            .tooltip(widgets::tip(
                                t,
                                "80 Mbps studio high bitrate (~600 MB/min)",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.current.bitrate_value = "10".into();
                                this.store.current.bitrate_unit = SizeUnit::MB;
                                this.persist();
                                cx.notify();
                            })),
                    ),
            )
            .child(fps_chip);

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(t.gap(8.0))
            .child(pills)
            .child(quick_quality)
    }
}

fn render_camera_overlay_controls(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement + use<> {
    let t = view.theme();
    let cam = &view.store.camera;

    let cam_name = view
        .probe
        .camera_devices
        .iter()
        .find(|c| c.path == cam.device)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| cam.device.clone());

    let mut snap_chips = div().flex().flex_wrap().items_center().gap(px(4.0));
    for (idx, &corner) in CameraCorner::ALL.iter().enumerate() {
        let corner_name = match corner {
            CameraCorner::BottomRight => "Bottom-Right",
            CameraCorner::BottomLeft => "Bottom-Left",
            CameraCorner::TopRight => "Top-Right",
            CameraCorner::TopLeft => "Top-Left",
        };
        snap_chips = snap_chips.child(
            widgets::m3_chip(t, ("cam-snap", idx), corner.compact_label(), false)
                .tooltip(widgets::tip(t, format!("Snap webcam to {corner_name} corner")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.snap_camera_corner(corner, cx);
                })),
        );
    }

    let mut shape_chips = widgets::m3_segmented_track(t);
    for (idx, &shape) in CameraShape::ALL.iter().enumerate() {
        let shape_tip = match shape {
            CameraShape::Rounded => "16:9 widescreen webcam overlay",
            CameraShape::Circle => "1:1 circular alpha cutout in preview and recorded video",
        };
        shape_chips = shape_chips.child(
            widgets::m3_segment(t, ("cam-shape", idx), shape.label(), cam.shape == shape)
                .tooltip(widgets::tip(t, shape_tip))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_camera_shape(shape, cx);
                })),
        );
    }

    let mirror_chip = widgets::m3_chip(t, "cam-mirror", "Mirror", cam.mirror)
        .tooltip(widgets::tip(t, "Flip webcam image horizontally"))
        .on_click(cx.listener(|this, _, _, cx| {
            this.toggle_camera_mirror(cx);
        }));

    let size_pct = (cam.width_frac * 100.0).round() as u32;

    let mut bar = div()
        .w_full()
        .min_w_0()
        .pt(t.pad(10.0))
        .border_t_1()
        .border_color(t.outline_subtle)
        .flex()
        .flex_col()
        .gap(t.gap(8.0))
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
                        .flex_1()
                        .min_w(px(190.0))
                        .flex()
                        .items_center()
                        .gap(t.gap(10.0))
                        .child(Icon::Videocam.render(t.icon(18.0), t.primary))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.on_surface)
                                        .child(format!("{cam_name}  ({size_pct}% width)")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(FONT_MONO)
                                        .text_color(t.on_surface_muted)
                                        .child("Drag webcam in preview to move, corner dot to resize"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(t.gap(8.0))
                        .child(snap_chips)
                        .child(shape_chips)
                        .child(mirror_chip),
                ),
        );

    if view.probe.camera_devices.len() > 1 {
        let mut dev_row = div().flex().flex_wrap().items_center().gap(px(6.0));
        for (idx, dev) in view.probe.camera_devices.iter().enumerate() {
            let path = dev.path.clone();
            dev_row = dev_row.child(
                widgets::m3_chip(
                    t,
                    ("cam-dev", idx),
                    format!("{} ({})", dev.name, dev.path),
                    cam.device == dev.path,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_camera_device(path.clone(), cx);
                })),
            );
        }
        bar = bar.child(dev_row);
    }

    if let Some(err) = view.camera_capture.error() {
        bar = bar.child(widgets::callout_strip(t, true, err));
    }

    bar
}

fn render_simple_audio_card(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement + use<> {
    let t = view.theme();
    let cfg = &view.store.current;

    let mut mode_track = widgets::m3_segmented_track(t).w_full();
    for (idx, &mode) in AudioCaptureMode::ALL.iter().enumerate() {
        mode_track = mode_track.child(
            widgets::m3_segment(t, ("home-aud-mode", idx), mode.label(), cfg.audio_mode == mode)
                .flex_1()
                .justify_center()
                .tooltip(widgets::tip(t, mode.description()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_audio_mode(mode, cx);
                })),
        );
    }
    let mode_bar = div()
        .w_full()
        .min_w_0()
        .px(t.pad(16.0))
        .pb(t.pad(12.0))
        .child(mode_track);

    let mut source_list = div()
        .id("home-audio-list")
        .max_h(t.s(265.0))
        .overflow_y_scroll()
        .px(t.pad(16.0))
        .pb(t.pad(16.0))
        .flex()
        .flex_col()
        .gap(t.gap(12.0));

    match cfg.audio_mode {
        AudioCaptureMode::Muted => {
            source_list = source_list.child(
                div()
                    .px(t.pad(14.0))
                    .py(t.pad(14.0))
                    .rounded(px(16.0))
                    .bg(t.surface_low)
                    .text_xs()
                    .text_color(t.on_surface_muted)
                    .child("Audio capture is off. Select Desktop, Mic, or Desktop + Mic above to record sound."),
            );
        }
        AudioCaptureMode::Desktop | AudioCaptureMode::Mic | AudioCaptureMode::DesktopAndMic => {
            let show_desk = matches!(
                cfg.audio_mode,
                AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
            );
            let show_mic = matches!(
                cfg.audio_mode,
                AudioCaptureMode::Mic | AudioCaptureMode::DesktopAndMic
            );

            if show_desk {
                let mut app_filter_box = div()
                    .w_full()
                    .min_w_0()
                    .px(t.pad(14.0))
                    .py(t.pad(11.0))
                    .rounded(px(16.0))
                    .bg(t.surface_low)
                    .flex()
                    .flex_col()
                    .gap(t.gap(8.0))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(t.on_surface)
                                            .child("App Filter"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.on_surface_muted)
                                            .child(if !cfg.app_audio_filter {
                                                "Recording all desktop apps".to_string()
                                            } else if cfg.selected_audio_apps.is_empty() {
                                                "Select apps below to isolate".to_string()
                                            } else {
                                                format!(
                                                    "{} app{} selected",
                                                    cfg.selected_audio_apps.len(),
                                                    if cfg.selected_audio_apps.len() == 1 {
                                                        ""
                                                    } else {
                                                        "s"
                                                    }
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                widgets::m3_segmented_track(t)
                                    .bg(t.surface_card)
                                    .child(
                                        widgets::m3_segment(
                                            t,
                                            "home-apps-all",
                                            "All Apps",
                                            !cfg.app_audio_filter,
                                        )
                                        .tooltip(widgets::tip(
                                            t,
                                            "Record audio from all desktop applications",
                                        ))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.store.current.app_audio_filter = false;
                                            this.store
                                                .current
                                                .sync_audio_from_mode(&this.probe.audio_sources);
                                            this.persist();
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        widgets::m3_segment(
                                            t,
                                            "home-apps-pick",
                                            "Pick Apps",
                                            cfg.app_audio_filter,
                                        )
                                        .tooltip(widgets::tip(
                                            t,
                                            "Record only selected active apps while your speakers keep playing everything normally",
                                        ))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.store.current.app_audio_filter = true;
                                            this.store
                                                .current
                                                .sync_audio_from_mode(&this.probe.audio_sources);
                                            this.persist();
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    );

                if cfg.app_audio_filter {
                    let scan_row = div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(t.on_surface_muted)
                                .child(if view.probe.active_audio_apps.is_empty() {
                                    "No active audio apps found"
                                } else {
                                    "Tap apps to include:"
                                }),
                        )
                        .child(
                            widgets::m3_tonal_pill(
                                t,
                                "home-apps-scan",
                                "Scan",
                                Some(Icon::Refresh),
                            )
                            .tooltip(widgets::tip(
                                t,
                                "Refresh active applications currently playing audio",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_audio_apps_async(cx);
                            })),
                        );
                    app_filter_box = app_filter_box.child(scan_row);

                    if !view.probe.active_audio_apps.is_empty() {
                        let mut app_chips = div().flex().flex_wrap().gap(px(6.0));
                        for (idx, app) in view.probe.active_audio_apps.iter().enumerate() {
                            let checked = cfg
                                .selected_audio_apps
                                .iter()
                                .any(|n| n.eq_ignore_ascii_case(&app.app_name));
                            let name_clone = app.app_name.clone();
                            app_chips = app_chips.child(
                                widgets::m3_chip(
                                    t,
                                    ("home-app-chk", idx),
                                    app.app_name.clone(),
                                    checked,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_audio_app(name_clone.clone(), cx);
                                })),
                            );
                        }
                        app_filter_box = app_filter_box.child(app_chips);
                    }
                }

                source_list = source_list.child(app_filter_box);

                let monitor_sources: Vec<_> = view
                    .probe
                    .audio_sources
                    .iter()
                    .filter(|s| s.is_monitor)
                    .collect();
                let desk_total = 1 + monitor_sources.len();
                let mut desk_group = div().flex().flex_col().gap(px(3.0));

                let auto_desk_sel = cfg.desktop_audio_device.trim().is_empty();
                let active_desk_label = crate::probe::preferred_desktop_monitor(
                    &view.probe.audio_sources,
                    "",
                )
                .map(|s| format!("Auto ({})", s.description))
                .unwrap_or_else(|| "Auto (Active System Output)".into());
                desk_group = desk_group.child(
                    widgets::grouped_stateful_corners(
                        div().id("home-desk-auto"),
                        0,
                        desk_total,
                    )
                    .px(t.pad(12.0))
                    .py(t.pad(9.0))
                    .bg(if auto_desk_sel {
                        t.primary_container
                    } else {
                        t.surface_low
                    })
                    .hover(move |s| {
                        s.bg(if auto_desk_sel {
                            t.primary_container_hover
                        } else {
                            t.surface_hover
                        })
                    })
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .tooltip(widgets::tip(
                        t,
                        "Automatically captures whichever speaker, Bluetooth headset, or USB output is currently active",
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.select_desktop_audio(String::new(), cx);
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(Icon::VolumeUp.render(
                                t.icon(15.0),
                                if auto_desk_sel {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_variant
                                },
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(if auto_desk_sel {
                                        gpui::FontWeight::MEDIUM
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(if auto_desk_sel {
                                        t.on_primary_container
                                    } else {
                                        t.on_surface
                                    })
                                    .child(active_desk_label),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(if auto_desk_sel {
                                t.on_primary_container
                            } else {
                                t.on_surface_muted
                            })
                            .child("Auto"),
                    ),
                );

                for (idx, src) in monitor_sources.into_iter().enumerate() {
                    let sel = cfg.desktop_audio_device == src.name;
                    let name = src.name.clone();
                    let badge = if src.is_default { "Active" } else { "Desktop" };
                    desk_group = desk_group.child(
                        widgets::grouped_stateful_corners(
                            div().id(("home-desk-src", idx)),
                            idx + 1,
                            desk_total,
                        )
                        .px(t.pad(12.0))
                        .py(t.pad(9.0))
                        .bg(if sel {
                            t.primary_container
                        } else {
                            t.surface_low
                        })
                        .hover(move |s| {
                            s.bg(if sel {
                                t.primary_container_hover
                            } else {
                                t.surface_hover
                            })
                        })
                        .active(|s| s.opacity(0.85))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_desktop_audio(name.clone(), cx);
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(Icon::VolumeUp.render(
                                    t.icon(15.0),
                                    if sel {
                                        t.on_primary_container
                                    } else {
                                        t.on_surface_variant
                                    },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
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
                                .flex_shrink_0()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(if sel {
                                    t.on_primary_container
                                } else if src.is_default {
                                    t.primary
                                } else {
                                    t.on_surface_muted
                                })
                                .child(badge),
                        ),
                    );
                }

                source_list = source_list.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(4.0))
                                .text_xs()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface_muted)
                                .child("OUTPUT DEVICE"),
                        )
                        .child(desk_group),
                );
            }

            if show_mic {
                let mic_sources: Vec<_> = view
                    .probe
                    .audio_sources
                    .iter()
                    .filter(|s| !s.is_monitor)
                    .collect();
                let mic_total = 1 + mic_sources.len();
                let mut mic_group = div().flex().flex_col().gap(px(3.0));

                let def_sel =
                    cfg.mic_audio_device.is_empty() || cfg.mic_audio_device == "default";
                mic_group = mic_group.child(
                    widgets::grouped_stateful_corners(
                        div().id("home-mic-def"),
                        0,
                        mic_total,
                    )
                    .px(t.pad(12.0))
                    .py(t.pad(9.0))
                    .bg(if def_sel {
                        t.primary_container
                    } else {
                        t.surface_low
                    })
                    .hover(move |s| {
                        s.bg(if def_sel {
                            t.primary_container_hover
                        } else {
                            t.surface_hover
                        })
                    })
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.select_mic_audio("default".into(), cx);
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(Icon::Mic.render(
                                t.icon(15.0),
                                if def_sel {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_variant
                                },
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(if def_sel {
                                        t.on_primary_container
                                    } else {
                                        t.on_surface
                                    })
                                    .child("System Default Microphone"),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(if def_sel {
                                t.on_primary_container
                            } else {
                                t.on_surface_muted
                            })
                            .child("Mic"),
                    ),
                );

                for (idx, src) in mic_sources.into_iter().enumerate() {
                    let sel = cfg.mic_audio_device == src.name;
                    let name = src.name.clone();
                    mic_group = mic_group.child(
                        widgets::grouped_stateful_corners(
                            div().id(("home-mic-src", idx)),
                            idx + 1,
                            mic_total,
                        )
                        .px(t.pad(12.0))
                        .py(t.pad(9.0))
                        .bg(if sel {
                            t.primary_container
                        } else {
                            t.surface_low
                        })
                        .hover(move |s| {
                            s.bg(if sel {
                                t.primary_container_hover
                            } else {
                                t.surface_hover
                            })
                        })
                        .active(|s| s.opacity(0.85))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_mic_audio(name.clone(), cx);
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(Icon::Mic.render(
                                    t.icon(15.0),
                                    if sel {
                                        t.on_primary_container
                                    } else {
                                        t.on_surface_variant
                                    },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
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
                                .flex_shrink_0()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(if sel {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_muted
                                })
                                .child("Mic"),
                        ),
                    );
                }
                source_list = source_list.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(4.0))
                                .text_xs()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface_muted)
                                .child("MICROPHONE"),
                        )
                        .child(mic_group),
                );
            }
        }
    }

    let audio_muted = cfg.audio_mode == AudioCaptureMode::Muted;
    let status_pill_text = if audio_muted {
        "Muted".to_string()
    } else if cfg.app_audio_filter
        && matches!(
            cfg.audio_mode,
            AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
        )
    {
        if cfg.selected_audio_apps.is_empty() {
            "All apps".to_string()
        } else {
            format!("{} app(s)", cfg.selected_audio_apps.len())
        }
    } else {
        let count = view.probe.audio_sources.len();
        format!("{count} device{}", if count == 1 { "" } else { "s" })
    };

    div()
        .flex_1()
        .min_w_0()
        .bg(t.surface_card)
        .rounded(px(22.0))
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .px(t.pad(18.0))
                .pt(t.pad(16.0))
                .pb(t.pad(12.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.gap(10.0))
                        .child(
                            div()
                                .w(t.s(30.0))
                                .h(t.s(30.0))
                                .rounded(px(10.0))
                                .bg(if audio_muted {
                                    t.surface_high
                                } else {
                                    t.primary_container
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    if audio_muted {
                                        Icon::VolumeOff
                                    } else if cfg.audio_mode == AudioCaptureMode::Mic {
                                        Icon::Mic
                                    } else {
                                        Icon::VolumeUp
                                    }
                                    .render(
                                        t.icon(16.0),
                                        if audio_muted {
                                            t.on_surface_muted
                                        } else {
                                            t.on_primary_container
                                        },
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface)
                                .child("Audio Capture"),
                        ),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(3.0))
                        .rounded_full()
                        .bg(if !audio_muted && cfg.app_audio_filter && !cfg.selected_audio_apps.is_empty() {
                            t.secondary_container
                        } else {
                            t.surface_high
                        })
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if !audio_muted && cfg.app_audio_filter && !cfg.selected_audio_apps.is_empty() {
                            t.on_secondary_container
                        } else {
                            t.on_surface_variant
                        })
                        .child(status_pill_text),
                ),
        )
        .child(mode_bar)
        .child(source_list)
}

fn render_simple_output_card(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement + use<> {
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

    let resolved_dir = cfg.resolved_output_dir();
    let dir_display = abbreviate_home(&resolved_dir);
    let open_dir_str = resolved_dir.display().to_string();

    let destination_block = widgets::grouped_corners(div(), 0, 3)
        .w_full()
        .min_w_0()
        .px(t.pad(14.0))
        .py(t.pad(12.0))
        .bg(t.surface_low)
        .flex()
        .flex_col()
        .gap(t.gap(10.0))
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(130.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(t.on_surface_muted)
                                .child(if cfg.output_dir.is_empty() {
                                    "SAVE FOLDER · DEFAULT"
                                } else {
                                    "SAVE FOLDER"
                                }),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface)
                                .child(dir_display),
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
                                "home-pick-folder",
                                "Choose Folder",
                                Some(Icon::Folder),
                                true,
                            )
                            .tooltip(widgets::tip(
                                t,
                                "Pick where recordings are saved (defaults dynamically to your system Videos folder)",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_output_folder(cx);
                            })),
                        )
                        .child(
                            widgets::m3_icon_button(t, "home-open-folder", Icon::Folder, false)
                                .tooltip(widgets::tip(t, "Open recordings folder in file manager"))
                                .on_click(cx.listener(move |_, _, _, _| {
                                    let _ = std::fs::create_dir_all(&open_dir_str);
                                    open_with_xdg(&open_dir_str);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(t.gap(8.0))
                .child(
                    widgets::m3_input(
                        t,
                        "home-filename",
                        &cfg.filename,
                        "wlscreenrec.mp4",
                        view.active_field == Some(FieldId::Filename),
                        160.0,
                    )
                    .flex_1()
                    .min_w(t.s(135.0))
                    .tooltip(widgets::tip(
                        t,
                        "Base filename (default saves as wlscreenrec_<timestamp>.mp4; edit freely to customize)",
                    ))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus_field(FieldId::Filename, window, cx);
                    })),
                )
                .child(
                    widgets::m3_segmented_track(t)
                        .bg(t.surface_card)
                        .child(
                            widgets::m3_segment(
                                t,
                                "h-ext-mp4",
                                "mp4",
                                cfg.filename.ends_with(".mp4"),
                            )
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
                            widgets::m3_segment(
                                t,
                                "h-ext-mkv",
                                "mkv",
                                cfg.filename.ends_with(".mkv"),
                            )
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
                    widgets::m3_chip(t, "h-ts-toggle", "Timestamp", cfg.auto_timestamp)
                        .tooltip(widgets::tip(
                            t,
                            "Appends _YYYY-MM-DD_HH-MM-SS to filenames so recordings never overwrite each other",
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.auto_timestamp = !this.store.current.auto_timestamp;
                            this.persist();
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child(format!(
                    "Next: {}",
                    abbreviate_home(&PathBuf::from(cfg.resolved_filename()))
                )),
        );

    let cd_secs = view.store.appearance.countdown_secs;
    let timers_block = widgets::grouped_corners(div(), 1, 3)
        .w_full()
        .min_w_0()
        .px(t.pad(14.0))
        .py(t.pad(11.0))
        .bg(t.surface_low)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(t.gap(12.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_surface_variant)
                        .child("Countdown"),
                )
                .child(
                    widgets::m3_segmented_track(t)
                        .bg(t.surface_card)
                        .child(
                            widgets::m3_segment(t, "h-cd-0", "Off", cd_secs == 0)
                                .tooltip(widgets::tip(t, "Start recording immediately"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.store.appearance.countdown_secs = 0;
                                    this.persist();
                                    cx.notify();
                                })),
                        )
                        .child(
                            widgets::m3_segment(t, "h-cd-3", "3s", cd_secs == 3)
                                .tooltip(widgets::tip(t, "3-second countdown before recording starts"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.store.appearance.countdown_secs = 3;
                                    this.persist();
                                    cx.notify();
                                })),
                        )
                        .child(
                            widgets::m3_segment(t, "h-cd-5", "5s", cd_secs == 5)
                                .tooltip(widgets::tip(t, "5-second countdown before recording starts"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.store.appearance.countdown_secs = 5;
                                    this.persist();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_surface_variant)
                        .child("Auto-Stop"),
                )
                .child(
                    widgets::m3_input(
                        t,
                        "home-autostop-min",
                        &view.auto_stop_input,
                        "Off",
                        view.active_field == Some(FieldId::AutoStopMinutes),
                        64.0,
                    )
                    .tooltip(widgets::tip(
                        t,
                        "Custom auto-stop timer in minutes (type 1 to 1440, or leave empty for Off)",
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
                ),
        );

    let replay_block = widgets::grouped_corners(div(), 2, 3)
        .w_full()
        .min_w_0()
        .px(t.pad(14.0))
        .py(t.pad(12.0))
        .bg(t.surface_low)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(t.gap(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(Icon::Replay.render(t.icon(17.0), t.primary))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface)
                                .child("Replay Buffer"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.on_surface_muted)
                                .child("F10 to buffer · F10 to save"),
                        ),
                ),
        )
        .child(
            widgets::m3_segmented_track(t)
                .bg(t.surface_card)
                .child(
                    widgets::m3_segment(t, "h-rep-10", "10s", cfg.history_seconds == "10")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "10".into();
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(
                        t,
                        "h-rep-30",
                        "30s",
                        cfg.history_seconds.trim().is_empty() || cfg.history_seconds == "30",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.history_seconds = "30".into();
                        this.persist();
                        cx.notify();
                    })),
                )
                .child(
                    widgets::m3_segment(t, "h-rep-60", "60s", cfg.history_seconds == "60")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "60".into();
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(t, "h-rep-120", "120s", cfg.history_seconds == "120")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.history_seconds = "120".into();
                            this.persist();
                            cx.notify();
                        })),
                ),
        );

    div()
        .flex_1()
        .min_w_0()
        .bg(t.surface_card)
        .rounded(px(22.0))
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .min_w_0()
                .px(t.pad(18.0))
                .pt(t.pad(16.0))
                .pb(t.pad(12.0))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.gap(10.0))
                        .child(
                            div()
                                .w(t.s(30.0))
                                .h(t.s(30.0))
                                .rounded(px(10.0))
                                .bg(t.primary_container)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::Folder.render(t.icon(16.0), t.on_primary_container)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.on_surface)
                                .child("Output & Recording"),
                        ),
                )
                .child(
                    widgets::m3_tonal_pill(t, "home-open-adv", enc_label, Some(Icon::Tune))
                        .tooltip(widgets::tip(
                            t,
                            "Open Video & GPU encoding settings (codec, bitrate, VAAPI/Vulkan)",
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.nav = NavSection::Advanced;
                            this.adv_tab = AdvancedTab::Video;
                            this.sync_preview_target();
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .w_full()
                .min_w_0()
                .px(t.pad(16.0))
                .pb(t.pad(16.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(destination_block)
                .child(timers_block)
                .child(replay_block),
        )
}

fn render_recent_recordings_card(
    view: &StudioView,
    cx: &mut Context<StudioView>,
) -> impl IntoElement + use<> {
    let t = view.theme();
    let total_clips = view.store.recent_clips.len();
    let mut rows = div()
        .w_full()
        .min_w_0()
        .px(t.pad(16.0))
        .pb(t.pad(16.0))
        .flex()
        .flex_col()
        .gap(px(3.0));

    for (idx, clip) in view.store.recent_clips.iter().enumerate() {
        let thumb_play_path = clip.full_path.clone();
        let play_path = clip.full_path.clone();
        let folder_path = PathBuf::from(&clip.full_path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| ".".into());
        let copy_path = clip.full_path.clone();
        let copy_name = clip.display_name.clone();
        let del_path = clip.full_path.clone();
        let confirming = view.confirm_delete_clip.as_deref() == Some(clip.full_path.as_str());
        let ext_tag = PathBuf::from(&clip.display_name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_uppercase())
            .unwrap_or_else(|| "VID".into());

        let delete_action = if confirming {
            div()
                .id(("rec-del", idx))
                .flex_shrink_0()
                .h(t.s(34.0))
                .px(t.s(13.0))
                .rounded_full()
                .bg(t.record)
                .hover(move |s| s.bg(t.record_hover))
                .active(|s| s.opacity(0.88))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(5.0))
                .tooltip(widgets::tip(
                    t,
                    "Click again to permanently delete this recording file from disk",
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.delete_saved_clip(&del_path, cx);
                }))
                .child(Icon::Delete.render(t.icon(15.0), t.on_record))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_record)
                        .child("Confirm"),
                )
        } else {
            widgets::m3_icon_button(t, ("rec-del", idx), Icon::Delete, true)
                .tooltip(widgets::tip(
                    t,
                    "Delete recording from disk (requires second click to confirm)",
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.delete_saved_clip(&del_path, cx);
                }))
        };

        rows = rows.child(
            widgets::grouped_corners(div(), idx, total_clips)
                .w_full()
                .min_w_0()
                .px(t.pad(14.0))
                .py(t.pad(11.0))
                .bg(t.surface_low)
                .hover(move |s| s.bg(t.surface_high))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(t.gap(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(180.0))
                        .flex()
                        .items_center()
                        .gap(t.gap(12.0))
                        .child(
                            div()
                                .id(("rec-thumb-play", idx))
                                .flex_shrink_0()
                                .w(t.s(40.0))
                                .h(t.s(40.0))
                                .rounded(px(12.0))
                                .bg(t.primary_container)
                                .hover(move |s| s.bg(t.primary_container_hover))
                                .active(|s| s.opacity(0.86))
                                .cursor_pointer()
                                .tooltip(widgets::tip(
                                    t,
                                    "Play recording in your default video player",
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.play_saved_clip(&thumb_play_path, cx);
                                }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::Play.render(t.icon(19.0), t.on_primary_container)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.on_surface)
                                        .child(clip.display_name.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .px(px(7.0))
                                                .py(px(1.0))
                                                .rounded(px(6.0))
                                                .bg(t.surface_high)
                                                .text_xs()
                                                .font_family(FONT_MONO)
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(t.on_surface_variant)
                                                .child(ext_tag),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(FONT_MONO)
                                                .text_color(t.on_surface_muted)
                                                .child(format!(
                                                    "{}  ·  {}",
                                                    clip.size_label, clip.saved_at
                                                )),
                                        ),
                                ),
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
                                ("rec-play", idx),
                                "Play",
                                Some(Icon::Play),
                                false,
                            )
                            .tooltip(widgets::tip(
                                t,
                                "Play recording in your default video player",
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.play_saved_clip(&play_path, cx);
                            })),
                        )
                        .child(
                            widgets::m3_icon_button(t, ("rec-dir", idx), Icon::Folder, false)
                                .tooltip(widgets::tip(
                                    t,
                                    "Open containing folder in file manager",
                                ))
                                .on_click(cx.listener(move |_, _, _, _| {
                                    open_with_xdg(&folder_path);
                                })),
                        )
                        .child(
                            widgets::m3_icon_button(t, ("rec-copy", idx), Icon::Copy, false)
                                .tooltip(widgets::tip(t, "Copy full file path to clipboard"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_path.clone(),
                                    ));
                                    this.set_notice(format!("Copied {copy_name} path"));
                                    cx.notify();
                                })),
                        )
                        .child(delete_action),
                ),
        );
    }

    let count = view.store.recent_clips.len();
    let header_bar = div()
        .w_full()
        .min_w_0()
        .px(t.pad(18.0))
        .pt(t.pad(16.0))
        .pb(t.pad(12.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(t.gap(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.gap(10.0))
                .child(
                    div()
                        .w(t.s(30.0))
                        .h(t.s(30.0))
                        .rounded(px(10.0))
                        .bg(t.primary_container)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::Videocam.render(t.icon(16.0), t.on_primary_container)),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_surface)
                        .child("Recent Recordings"),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded_full()
                        .bg(t.secondary_container)
                        .text_xs()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_secondary_container)
                        .child(count.to_string()),
                ),
        )
        .child(
            div()
                .id("rec-clear-list")
                .flex_shrink_0()
                .h(t.s(30.0))
                .px(t.s(12.0))
                .rounded_full()
                .bg(t.surface_high)
                .text_color(t.on_surface_variant)
                .hover(move |s| s.bg(t.record_container).text_color(t.on_record_container))
                .active(|s| s.opacity(0.86))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(5.0))
                .tooltip(widgets::tip(
                    t,
                    "Clear recent recordings list (keeps all video files on disk)",
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.clear_recent_clips(cx);
                }))
                .child(Icon::Close.render(t.icon(14.0), t.on_surface))
                .child(
                    div()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child("Clear list"),
                ),
        );

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(t.surface_card)
        .rounded(px(22.0))
        .overflow_hidden()
        .child(header_bar)
        .child(rows)
}

fn set_ext(filename: &mut String, ext: &str) {
    if filename.starts_with("/dev/") || filename.trim().is_empty() {
        *filename = format!("wlscreenrec.{ext}");
        return;
    }
    if let Some((stem, _)) = filename.rsplit_once('.') {
        *filename = format!("{stem}.{ext}");
    } else {
        filename.push('.');
        filename.push_str(ext);
    }
}
