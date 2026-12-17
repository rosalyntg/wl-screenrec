use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    config::{AudioCodec, SizeUnit},
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_audio_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    let mut codec_chips = div().flex().items_center().gap(px(6.0));
    for (idx, &codec) in AudioCodec::ALL.iter().enumerate() {
        codec_chips = codec_chips.child(
            widgets::m3_chip(t, ("aud-codec", idx), codec.label(), cfg.audio_codec == codec)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.current.audio_codec = codec;
                    this.persist();
                    cx.notify();
                })),
        );
    }

    let mut unit_chips = div().flex().items_center().gap(px(4.0));
    for (idx, &unit) in [SizeUnit::KB, SizeUnit::MB].iter().enumerate() {
        unit_chips = unit_chips.child(
            widgets::m3_chip(
                t,
                ("abit-unit", idx),
                unit.label(),
                cfg.audio_bitrate_unit == unit,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store.current.audio_bitrate_unit = unit;
                this.persist();
                cx.notify();
            })),
        );
    }

    let kbps_str = cfg
        .format_audio_bitrate_bps()
        .map(|s| format!("= {s}"))
        .unwrap_or_else(|| "default".into());

    let audio_bitrate_ctrl = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            widgets::m3_input(
                t,
                "input-audio-bitrate",
                &cfg.audio_bitrate_value,
                "16",
                view.active_field == Some(FieldId::AudioBitrate),
                72.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::AudioBitrate, window, cx);
            })),
        )
        .child(unit_chips)
        .child(
            div()
                .w(px(78.0))
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(kbps_str),
        );

    let backend_ctrl = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_chip(t, "ab-pulse", "pulse", cfg.audio_backend == "pulse").on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.audio_backend = "pulse".into();
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_chip(t, "ab-alsa", "alsa", cfg.audio_backend == "alsa").on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.audio_backend = "alsa".into();
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_chip(t, "ab-jack", "jack", cfg.audio_backend == "jack").on_click(
                cx.listener(|this, _, _, cx| {
                    this.store.current.audio_backend = "jack".into();
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_input(
                t,
                "input-audio-backend",
                &cfg.audio_backend,
                "pulse",
                view.active_field == Some(FieldId::AudioBackend),
                110.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::AudioBackend, window, cx);
            })),
        );

    let main_card = widgets::m3_card(
        t,
        "Audio Capture",
        Some("Synchronized with first video PTS"),
        Some(Icon::VolumeUp),
    )
    .child(widgets::setting_row(
        t,
        "Record Audio",
        "--audio",
        widgets::m3_switch(t, "toggle-audio", cfg.audio, false).on_click(cx.listener(
            |this, _, _, cx| {
                this.store.current.audio = !this.store.current.audio;
                this.persist();
                cx.notify();
            },
        )),
    ))
    .child(widgets::setting_row(
        t,
        "Audio Backend",
        "--audio-backend",
        backend_ctrl,
    ))
    .child(widgets::setting_row(
        t,
        "Audio Codec",
        "--audio-codec",
        codec_chips,
    ))
    .child(widgets::setting_row(
        t,
        "Audio Bitrate",
        "--audio-bitrate (bytes/sec; 16 kB = 128 kbps)",
        audio_bitrate_ctrl,
    ))
    .child(widgets::setting_row(
        t,
        "Custom Audio Encoder",
        "--ffmpeg-audio-encoder (overrides --audio-codec)",
        widgets::m3_input(
            t,
            "input-ffmpeg-audio-enc",
            &cfg.ffmpeg_audio_encoder,
            "e.g. libopus, aac",
            view.active_field == Some(FieldId::FfmpegAudioEncoder),
            210.0,
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.focus_field(FieldId::FfmpegAudioEncoder, window, cx);
        })),
    ));

    let mut devices_body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(16.0))
        .border_t_1()
        .border_color(t.outline_subtle);
    devices_body = devices_body.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_muted)
                    .child(format!(
                        "Detected Pulse/PipeWire Sources ({})",
                        view.probe.audio_sources.len()
                    )),
            )
            .child(
                widgets::m3_button(t, "refresh-audio", "Refresh", Some(Icon::Refresh), false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.refresh_probe_async(cx);
                    })),
            ),
    );

    let default_selected = cfg.audio_device == "default" || cfg.audio_device.is_empty();
    devices_body = devices_body.child(
        div()
            .id("aud-src-default")
            .flex()
            .items_center()
            .justify_between()
            .px(px(14.0))
            .py(px(10.0))
            .rounded(px(12.0))
            .bg(if default_selected {
                t.primary_container
            } else {
                t.surface_low
            })
            .hover(move |s| s.bg(t.surface_hover))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.current.audio_device = "default".into();
                this.persist();
                cx.notify();
            }))
            .child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(if default_selected {
                        t.on_primary_container
                    } else {
                        t.on_surface
                    })
                    .child("default (System Default Input)"),
            )
            .child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(if default_selected {
                        t.on_primary_container
                    } else {
                        t.on_surface_muted
                    })
                    .child("DEFAULT"),
            ),
    );

    for (idx, src) in view.probe.audio_sources.iter().enumerate() {
        let selected = cfg.audio_device == src.name;
        let name_clone = src.name.clone();
        devices_body = devices_body.child(
            div()
                .id(("aud-src", idx))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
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
                    this.store.current.audio_device = name_clone.clone();
                    this.store.current.audio = true;
                    this.persist();
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .overflow_hidden()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(if selected {
                                    t.on_primary_container
                                } else {
                                    t.on_surface
                                })
                                .child(src.description.clone()),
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
                                .child(src.name.clone()),
                        ),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(8.0))
                        .bg(t.surface_high)
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if src.is_monitor { t.amber } else { t.green })
                        .child(if src.is_monitor { "Desktop" } else { "Mic" }),
                ),
        );
    }

    devices_body = devices_body.child(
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
                    .child("Manual device string (--audio-device)"),
            )
            .child(
                widgets::m3_input(
                    t,
                    "input-audio-device",
                    &cfg.audio_device,
                    "default",
                    view.active_field == Some(FieldId::AudioDevice),
                    280.0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_field(FieldId::AudioDevice, window, cx);
                })),
            ),
    );

    let device_card = widgets::m3_card(
        t,
        "Audio Device",
        Some("Select a .monitor source for desktop audio"),
        Some(Icon::Mic),
    )
    .child(devices_body);

    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(main_card)
        .child(device_card)
}
