use gpui::{
    Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use crate::{
    config::{KeyValue, LowPowerMode, RecorderConfig, SizeUnit, VideoCodec},
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_video_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;
    let custom_enc_active = !cfg.ffmpeg_encoder.trim().is_empty();

    let mut codec_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &codec) in VideoCodec::ALL.iter().enumerate() {
        codec_chips = codec_chips.child(
            widgets::m3_segment(t, ("vid-codec", idx), codec.label(), cfg.codec == codec)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.current.codec = codec;
                    this.persist();
                    cx.notify();
                })),
        );
    }

    let mut unit_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &unit) in SizeUnit::ALL.iter().enumerate() {
        unit_chips = unit_chips.child(
            widgets::m3_segment(t, ("vbit-unit", idx), unit.label(), cfg.bitrate_unit == unit)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.current.bitrate_unit = unit;
                    this.persist();
                    cx.notify();
                })),
        );
    }

    let bps_label = cfg
        .format_video_bitrate_bps()
        .unwrap_or_else(|| "invalid".into());
    let bitrate_control = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            widgets::m3_input(
                t,
                "input-bitrate",
                &cfg.bitrate_value,
                "5",
                view.active_field == Some(FieldId::VideoBitrate),
                70.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::VideoBitrate, window, cx);
            })),
        )
        .child(unit_chips)
        .child(
            div()
                .min_w(t.s(84.0))
                .whitespace_nowrap()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(format!("= {bps_label}")),
        );

    let max_hz = cfg.active_display_max_hz(&view.probe.displays);
    let active_disp_name = cfg
        .active_display(&view.probe.displays)
        .map(|d| d.name.clone());
    let max_fps_placeholder = max_hz
        .map(|hz| format!("max {hz}"))
        .unwrap_or_else(|| "max Hz".into());
    let max_fps_chip_label = max_hz
        .map(|hz| format!("Max ({hz}Hz)"))
        .unwrap_or_else(|| "Max Hz".into());
    let max_fps_input_tip = match max_hz {
        Some(hz) => format!(
            "Custom capture framerate limit (1 to {hz} Hz, capped to your display's detected refresh rate). Leave empty to capture full {hz} Hz."
        ),
        None => "Custom capture framerate limit (-m, --max-fps). Leave empty for full native display refresh rate.".into(),
    };
    let max_fps_row_sub = match (&active_disp_name, max_hz) {
        (Some(name), Some(hz)) => format!("-m, --max-fps ({name} @ {hz} Hz ceiling)"),
        (None, Some(hz)) => format!("-m, --max-fps ({hz} Hz display ceiling)"),
        _ => "-m, --max-fps (native display Hz by default)".into(),
    };

    let mut max_fps_control = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_input(
                t,
                "input-max-fps",
                &cfg.max_fps,
                &max_fps_placeholder,
                view.active_field == Some(FieldId::MaxFps),
                86.0,
            )
            .tooltip(widgets::tip(t, max_fps_input_tip))
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::MaxFps, window, cx);
            })),
        )
        .child(
            widgets::m3_chip(
                t,
                "fps-unlim",
                max_fps_chip_label,
                cfg.max_fps.trim().is_empty(),
            )
            .tooltip(widgets::tip(
                t,
                match max_hz {
                    Some(hz) => format!(
                        "Capture at your monitor's full detected {hz} Hz refresh rate (omits -m)"
                    ),
                    None => "Capture at your monitor's full native refresh rate (omits -m)".into(),
                },
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.current.max_fps.clear();
                this.persist();
                cx.notify();
            })),
        );

    for (idx, stop) in RecorderConfig::dynamic_fps_stops(max_hz)
        .into_iter()
        .enumerate()
    {
        let stop_str = stop.to_string();
        let selected = cfg.max_fps.trim() == stop_str;
        max_fps_control = max_fps_control.child(
            widgets::m3_chip(t, ("fps-stop", idx), stop_str.clone(), selected)
                .tooltip(widgets::tip(
                    t,
                    format!("Cap capture framerate to {stop} fps (-m {stop})"),
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.current.max_fps = stop_str.clone();
                    this.persist();
                    cx.notify();
                })),
        );
    }

    if let Some(hz) = max_hz {
        max_fps_control = max_fps_control.child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child(format!("limit: {hz} Hz")),
        );
    }

    let res_control = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_input(
                t,
                "input-enc-w",
                &cfg.encode_width,
                "width",
                view.active_field == Some(FieldId::EncodeWidth),
                70.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::EncodeWidth, window, cx);
            })),
        )
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child("x"),
        )
        .child(
            widgets::m3_input(
                t,
                "input-enc-h",
                &cfg.encode_height,
                "height",
                view.active_field == Some(FieldId::EncodeHeight),
                70.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::EncodeHeight, window, cx);
            })),
        )
        .child(
            widgets::m3_segmented_track(t)
                .bg(t.surface_card)
                .child(
                    widgets::m3_segment(
                        t,
                        "res-native",
                        "Native",
                        cfg.encode_width.is_empty() && cfg.encode_height.is_empty(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.encode_width.clear();
                        this.store.current.encode_height.clear();
                        this.persist();
                        cx.notify();
                    })),
                )
                .child(
                    widgets::m3_segment(
                        t,
                        "res-1080",
                        "1080p",
                        cfg.encode_width == "1920" && cfg.encode_height == "1080",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.encode_width = "1920".into();
                        this.store.current.encode_height = "1080".into();
                        this.persist();
                        cx.notify();
                    })),
                )
                .child(
                    widgets::m3_segment(
                        t,
                        "res-720",
                        "720p",
                        cfg.encode_width == "1280" && cfg.encode_height == "720",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.encode_width = "1280".into();
                        this.store.current.encode_height = "720".into();
                        this.persist();
                        cx.notify();
                    })),
                ),
        );

    let pixfmt_control = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_input(
                t,
                "input-pixfmt",
                &cfg.encode_pixfmt,
                "auto (nv12)",
                view.active_field == Some(FieldId::EncodePixfmt),
                110.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::EncodePixfmt, window, cx);
            })),
        )
        .child(
            widgets::m3_segmented_track(t)
                .bg(t.surface_card)
                .child(
                    widgets::m3_segment(t, "pf-auto", "Auto", cfg.encode_pixfmt.is_empty())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.encode_pixfmt.clear();
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(t, "pf-nv12", "nv12", cfg.encode_pixfmt == "nv12")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.encode_pixfmt = "nv12".into();
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(t, "pf-vuyx", "vuyx", cfg.encode_pixfmt == "vuyx")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.encode_pixfmt = "vuyx".into();
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(
                        t,
                        "pf-x2rgb10",
                        "x2rgb10",
                        cfg.encode_pixfmt == "x2rgb10",
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.current.encode_pixfmt = "x2rgb10".into();
                        this.persist();
                        cx.notify();
                    })),
                ),
        );

    let encoding_card = widgets::m3_card(
        t,
        "Video Encoding",
        Some("Codec, rate control & scaling"),
        Some(Icon::Videocam),
    )
    .child(widgets::setting_row(
        t,
        "Hardware GPU Encoding",
        "omits --no-hw when On",
        widgets::m3_switch(t, "toggle-hw", cfg.hw, custom_enc_active)
            .tooltip(widgets::tip(
                t,
                if custom_enc_active {
                    "Ignored while a custom --ffmpeg-encoder is set below"
                } else {
                    "Use VAAPI GPU hardware acceleration (disable to pass --no-hw for software CPU encoding)"
                },
            ))
            .on_click(cx.listener(
            move |this, _, _, cx| {
                if custom_enc_active {
                    return;
                }
                this.store.current.hw = !this.store.current.hw;
                this.persist();
                cx.notify();
            },
        )),
    ))
    .child(widgets::setting_row(t, "Video Codec", "--codec", codec_chips))
    .child(widgets::setting_row(
        t,
        "Target Bitrate",
        "-b, --bitrate (bytes/sec)",
        bitrate_control,
    ))
    .child(widgets::setting_row(
        t,
        "Max Framerate",
        &max_fps_row_sub,
        max_fps_control,
    ))
    .child(widgets::setting_row(
        t,
        "Encode Resolution",
        "--encode-resolution",
        res_control,
    ))
    .child(widgets::setting_row(
        t,
        "Encode Pixel Format",
        "--encode-pixfmt",
        pixfmt_control,
    ))
    .child(widgets::setting_row(
        t,
        "GOP Size",
        "--gop-size (keyframe interval)",
        widgets::m3_input(
            t,
            "input-gop",
            &cfg.gop_size,
            "default",
            view.active_field == Some(FieldId::GopSize),
            110.0,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_field(FieldId::GopSize, window, cx);
        })),
    ));

    let mut lp_chips = widgets::m3_segmented_track(t).bg(t.surface_card);
    for (idx, &mode) in LowPowerMode::ALL.iter().enumerate() {
        lp_chips = lp_chips.child(
            widgets::m3_segment(t, ("lp-mode", idx), mode.label(), cfg.low_power == mode).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.store.current.low_power = mode;
                    this.persist();
                    cx.notify();
                }),
            ),
        );
    }

    let mut dri_chips = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_chip(t, "dri-auto", "Auto", cfg.dri_device.is_empty()).on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.dri_device.clear();
                    this.persist();
                    cx.notify();
                }),
            ),
        );
    for (idx, dev) in view.probe.dri_devices.iter().enumerate() {
        let dev_clone = dev.clone();
        let short = dev.strip_prefix("/dev/dri/").unwrap_or(dev).to_string();
        dri_chips = dri_chips.child(
            widgets::m3_chip(t, ("dri-dev", idx), short, cfg.dri_device == *dev).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.store.current.dri_device = dev_clone.clone();
                    this.persist();
                    cx.notify();
                }),
            ),
        );
    }
    dri_chips = dri_chips.child(
        widgets::m3_input(
            t,
            "input-dri",
            &cfg.dri_device,
            "auto",
            view.active_field == Some(FieldId::DriDevice),
            165.0,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_field(FieldId::DriDevice, window, cx);
        })),
    );

    let hw_card = widgets::m3_card(
        t,
        "GPU & VAAPI / Vulkan",
        Some("Hardware acceleration"),
        Some(Icon::Tune),
    )
    .child(widgets::setting_row(
        t,
        "Low Power Mode",
        "--low-power (Intel fixed-function)",
        lp_chips,
    ))
    .child(widgets::setting_row(
        t,
        "DRI Render Node",
        "--dri-device",
        dri_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Experimental Vulkan",
        "--experimental-vulkan (requires feature build)",
        widgets::m3_switch(t, "toggle-vulkan", cfg.experimental_vulkan, false)
            .tooltip(widgets::tip(
                t,
                "Use experimental Vulkan video encoder (requires wl-screenrec built with --features experimental-vulkan)",
            ))
            .on_click(
            cx.listener(|this, _, _, cx| {
                this.store.current.experimental_vulkan = !this.store.current.experimental_vulkan;
                this.persist();
                cx.notify();
            }),
        ),
    ));

    let mut enc_opts_list = div()
        .mx(t.pad(10.0))
        .px(t.pad(14.0))
        .py(t.pad(12.0))
        .rounded(px(14.0))
        .bg(t.surface_low)
        .flex()
        .flex_col()
        .gap(t.gap(8.0));
    enc_opts_list = enc_opts_list.child(
        div()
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
                    .child("--ffmpeg-encoder-options (key=val,key2=val2)"),
            )
            .child(
                widgets::m3_button(t, "add-enc-opt", "Add Option", Some(Icon::Add), false)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let new_idx = this.store.current.ffmpeg_encoder_options.len();
                        this.store
                            .current
                            .ffmpeg_encoder_options
                            .push(KeyValue::default());
                        this.persist();
                        this.focus_field(FieldId::EncoderOptKey(new_idx), window, cx);
                    })),
            ),
    );

    for (idx, kv) in cfg.ffmpeg_encoder_options.iter().enumerate() {
        enc_opts_list = enc_opts_list.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    widgets::m3_input(
                        t,
                        ("enc-opt-k", idx),
                        &kv.key,
                        "key (e.g. preset)",
                        view.active_field == Some(FieldId::EncoderOptKey(idx)),
                        180.0,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_field(FieldId::EncoderOptKey(idx), window, cx);
                    })),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_muted)
                        .child("="),
                )
                .child(
                    widgets::m3_input(
                        t,
                        ("enc-opt-v", idx),
                        &kv.value,
                        "value",
                        view.active_field == Some(FieldId::EncoderOptVal(idx)),
                        180.0,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_field(FieldId::EncoderOptVal(idx), window, cx);
                    })),
                )
                .child(
                    widgets::m3_icon_button(t, ("enc-opt-del", idx), Icon::Delete, true)
                        .tooltip(widgets::tip(t, "Remove encoder option"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if idx < this.store.current.ffmpeg_encoder_options.len() {
                                this.store.current.ffmpeg_encoder_options.remove(idx);
                                this.active_field = None;
                                this.persist();
                                cx.notify();
                            }
                        })),
                ),
        );
    }

    let advanced_card = widgets::m3_card(
        t,
        "FFmpeg Video Overrides",
        Some("Direct libavcodec control"),
        Some(Icon::Terminal),
    )
    .child(widgets::setting_row(
        t,
        "Custom Video Encoder",
        "--ffmpeg-encoder (overrides --codec & --no-hw)",
        widgets::m3_input(
            t,
            "input-ffmpeg-enc",
            &cfg.ffmpeg_encoder,
            "e.g. libx264, h264_vaapi",
            view.active_field == Some(FieldId::FfmpegEncoder),
            220.0,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_field(FieldId::FfmpegEncoder, window, cx);
        })),
    ))
    .child(enc_opts_list);

    div()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(encoding_card)
        .child(hw_card)
        .child(advanced_card)
}
