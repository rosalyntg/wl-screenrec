use gpui::{
    Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use crate::{
    config::{KeyValue, LowPowerMode, SizeUnit, VideoCodec},
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_video_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;
    let custom_enc_active = !cfg.ffmpeg_encoder.trim().is_empty();

    let mut codec_chips = div().flex().flex_wrap().gap(px(6.0));
    for (idx, &codec) in VideoCodec::ALL.iter().enumerate() {
        codec_chips = codec_chips.child(
            widgets::m3_chip(t, ("vid-codec", idx), codec.label(), cfg.codec == codec).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.store.current.codec = codec;
                    this.persist();
                    cx.notify();
                }),
            ),
        );
    }

    let mut unit_chips = div().flex().items_center().gap(px(4.0));
    for (idx, &unit) in SizeUnit::ALL.iter().enumerate() {
        unit_chips = unit_chips.child(
            widgets::m3_chip(t, ("vbit-unit", idx), unit.label(), cfg.bitrate_unit == unit)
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
                .w(px(78.0))
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(format!("= {bps_label}")),
        );

    let max_fps_control = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_input(
                t,
                "input-max-fps",
                &cfg.max_fps,
                "unlimited",
                view.active_field == Some(FieldId::MaxFps),
                86.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::MaxFps, window, cx);
            })),
        )
        .child(
            widgets::m3_chip(t, "fps-unlim", "Auto", cfg.max_fps.is_empty()).on_click(cx.listener(
                |this, _, _, cx| {
                    this.store.current.max_fps.clear();
                    this.persist();
                    cx.notify();
                },
            )),
        )
        .child(
            widgets::m3_chip(t, "fps-30", "30", cfg.max_fps == "30").on_click(cx.listener(
                |this, _, _, cx| {
                    this.store.current.max_fps = "30".into();
                    this.persist();
                    cx.notify();
                },
            )),
        )
        .child(
            widgets::m3_chip(t, "fps-60", "60", cfg.max_fps == "60").on_click(cx.listener(
                |this, _, _, cx| {
                    this.store.current.max_fps = "60".into();
                    this.persist();
                    cx.notify();
                },
            )),
        )
        .child(
            widgets::m3_chip(t, "fps-120", "120", cfg.max_fps == "120").on_click(cx.listener(
                |this, _, _, cx| {
                    this.store.current.max_fps = "120".into();
                    this.persist();
                    cx.notify();
                },
            )),
        );

    let res_control = div()
        .flex()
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
            widgets::m3_chip(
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
            widgets::m3_chip(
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
            widgets::m3_chip(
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
        );

    let pixfmt_control = div()
        .flex()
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
            widgets::m3_chip(t, "pf-auto", "Auto", cfg.encode_pixfmt.is_empty()).on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.encode_pixfmt.clear();
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_chip(t, "pf-nv12", "nv12", cfg.encode_pixfmt == "nv12").on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.encode_pixfmt = "nv12".into();
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_chip(t, "pf-vuyx", "vuyx", cfg.encode_pixfmt == "vuyx").on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.encode_pixfmt = "vuyx".into();
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_chip(t, "pf-x2rgb10", "x2rgb10", cfg.encode_pixfmt == "x2rgb10").on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.encode_pixfmt = "x2rgb10".into();
                    this.persist();
                    cx.notify();
                }),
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
        widgets::m3_switch(t, "toggle-hw", cfg.hw, custom_enc_active).on_click(cx.listener(
            |this, _, _, cx| {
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
        "-m, --max-fps",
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

    let mut lp_chips = div().flex().items_center().gap(px(6.0));
    for (idx, &mode) in LowPowerMode::ALL.iter().enumerate() {
        lp_chips = lp_chips.child(
            widgets::m3_chip(t, ("lp-mode", idx), mode.label(), cfg.low_power == mode).on_click(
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
        widgets::m3_switch(t, "toggle-vulkan", cfg.experimental_vulkan, false).on_click(
            cx.listener(|this, _, _, cx| {
                this.store.current.experimental_vulkan = !this.store.current.experimental_vulkan;
                this.persist();
                cx.notify();
            }),
        ),
    ));

    let mut enc_opts_list = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(16.0))
        .border_t_1()
        .border_color(t.outline_subtle);
    enc_opts_list = enc_opts_list.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_muted)
                    .child("--ffmpeg-encoder-options (key=val,key2=val2)"),
            )
            .child(
                widgets::m3_button(t, "add-enc-opt", "Add Option", Some(Icon::Add), false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store
                            .current
                            .ffmpeg_encoder_options
                            .push(KeyValue::default());
                        this.persist();
                        cx.notify();
                    })),
            ),
    );

    for (idx, kv) in cfg.ffmpeg_encoder_options.iter().enumerate() {
        enc_opts_list = enc_opts_list.child(
            div()
                .flex()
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
                    widgets::m3_button(t, ("enc-opt-del", idx), "Remove", Some(Icon::Delete), false)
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
        .gap(px(14.0))
        .child(encoding_card)
        .child(hw_card)
        .child(advanced_card)
}
