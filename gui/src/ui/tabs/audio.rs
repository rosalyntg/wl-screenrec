use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    config::{AudioCaptureMode, AudioCodec, SizeUnit},
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_audio_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    let mut mode_cards = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap(t.gap(10.0))
        .p(t.pad(16.0));

    for (idx, &mode) in AudioCaptureMode::ALL.iter().enumerate() {
        let selected = cfg.audio_mode == mode;
        let icon = match mode {
            AudioCaptureMode::Muted => Icon::VolumeOff,
            AudioCaptureMode::Desktop => Icon::VolumeUp,
            AudioCaptureMode::Mic => Icon::Mic,
            AudioCaptureMode::DesktopAndMic => Icon::VolumeUp,
        };
        mode_cards = mode_cards.child(
            div()
                .id(("aud-mode-card", idx))
                .flex_1()
                .min_w(t.s(155.0))
                .p(t.pad(12.0))
                .rounded(px(14.0))
                .bg(if selected {
                    t.primary_container
                } else {
                    t.surface_low
                })
                .border_1()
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
                    .border_color(if selected { t.primary } else { t.outline })
                })
                .active(|s| s.opacity(0.86))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_audio_mode(mode, cx);
                }))
                .flex()
                .items_start()
                .gap(t.gap(10.0))
                .child(icon.render(
                    t.icon(18.0),
                    if selected {
                        t.on_primary_container
                    } else {
                        t.primary
                    },
                ))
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
                                .child(mode.description()),
                        ),
                ),
        );
    }

    let mode_card = widgets::m3_card(
        t,
        "What Audio to Capture",
        Some("Choose Off, Desktop, Mic, or both mixed together"),
        Some(Icon::VolumeUp),
    )
    .child(mode_cards);

    let app_filter_card = if matches!(
        cfg.audio_mode,
        AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
    ) {
        let mut app_body = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(t.gap(10.0))
            .p(t.pad(16.0))
            .border_t_1()
            .border_color(t.outline_subtle);

        app_body = app_body.child(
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
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            widgets::m3_chip(
                                t,
                                "aud-apps-all",
                                "All Desktop Apps",
                                !cfg.app_audio_filter,
                            )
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
                            widgets::m3_chip(
                                t,
                                "aud-apps-sel",
                                format!("Selected Apps Only ({})", cfg.selected_audio_apps.len()),
                                cfg.app_audio_filter,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.current.app_audio_filter = true;
                                this.store
                                    .current
                                    .sync_audio_from_mode(&this.probe.audio_sources);
                                this.persist();
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            widgets::m3_button(
                                t,
                                "aud-scan-apps",
                                "Scan Active Apps",
                                Some(Icon::Refresh),
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_audio_apps_async(cx);
                            })),
                        ),
                ),
        );

        if cfg.app_audio_filter {
            if view.probe.active_audio_apps.is_empty() {
                app_body = app_body.child(
                    div()
                        .p(t.pad(12.0))
                        .rounded(px(12.0))
                        .bg(t.surface_low)
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_muted)
                        .child("No active apps playing audio right now. Start playing audio in apps (e.g. Firefox, Spotify, Discord) and click Scan Active Apps."),
                );
            } else {
                let mut app_list = div().flex().flex_col().gap(px(6.0));
                for (idx, app) in view.probe.active_audio_apps.iter().enumerate() {
                    let checked = cfg
                        .selected_audio_apps
                        .iter()
                        .any(|n| n.eq_ignore_ascii_case(&app.app_name));
                    let name_clone = app.app_name.clone();
                    let sub = if !app.media_name.is_empty() {
                        format!("{} ({} stream)", app.media_name, app.sink_input_ids.len())
                    } else if !app.binary.is_empty() {
                        app.binary.clone()
                    } else {
                        format!("{} active stream(s)", app.sink_input_ids.len())
                    };
                    app_list = app_list.child(
                        div()
                            .id(("aud-app-row", idx))
                            .px(t.pad(12.0))
                            .py(t.pad(9.0))
                            .rounded(px(12.0))
                            .bg(if checked {
                                t.primary_container
                            } else {
                                t.surface_low
                            })
                            .border_1()
                            .border_color(if checked {
                                t.primary
                            } else {
                                t.outline_subtle
                            })
                            .hover(move |s| {
                                s.bg(if checked {
                                    t.primary_container_hover
                                } else {
                                    t.surface_hover
                                })
                            })
                            .active(|s| s.opacity(0.85))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_audio_app(name_clone.clone(), cx);
                            }))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .w(px(18.0))
                                            .h(px(18.0))
                                            .rounded(px(5.0))
                                            .bg(if checked { t.primary } else { t.surface_high })
                                            .border_1()
                                            .border_color(if checked {
                                                t.primary
                                            } else {
                                                t.outline
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .children(if checked {
                                                Some(Icon::Check.render(12.0, t.on_primary))
                                            } else {
                                                None
                                            }),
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
                                                    .text_color(if checked {
                                                        t.on_primary_container
                                                    } else {
                                                        t.on_surface
                                                    })
                                                    .child(app.app_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_xs()
                                                    .font_family(FONT_MONO)
                                                    .text_color(if checked {
                                                        t.on_primary_container
                                                    } else {
                                                        t.on_surface_muted
                                                    })
                                                    .child(sub),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .font_family(FONT_MONO)
                                    .text_color(if checked {
                                        t.on_primary_container
                                    } else {
                                        t.on_surface_muted
                                    })
                                    .child(if checked { "Included" } else { "Excluded" }),
                            ),
                    );
                }
                app_body = app_body.child(app_list);
            }
        }

        Some(
            widgets::m3_card(
                t,
                "Per-App Audio Capture",
                Some("Select multiple active apps to record while excluding others"),
                Some(Icon::Tune),
            )
            .child(app_body),
        )
    } else {
        None
    };

    let desktop_sources: Vec<_> = view
        .probe
        .audio_sources
        .iter()
        .filter(|s| s.is_monitor)
        .collect();
    let mic_sources: Vec<_> = view
        .probe
        .audio_sources
        .iter()
        .filter(|s| !s.is_monitor)
        .collect();

    let mut devices_body = div()
        .flex()
        .flex_col()
        .gap(t.gap(10.0))
        .p(t.pad(16.0))
        .border_t_1()
        .border_color(t.outline_subtle);

    devices_body = devices_body.child(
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
                    .child(format!(
                        "{} Desktop monitor(s) / {} Microphone(s)",
                        desktop_sources.len(),
                        mic_sources.len()
                    )),
            )
            .child(
                widgets::m3_button(t, "refresh-audio", "Refresh", Some(Icon::Refresh), false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.refresh_probe_async(cx);
                    })),
            ),
    );

    if matches!(
        cfg.audio_mode,
        AudioCaptureMode::Desktop | AudioCaptureMode::DesktopAndMic
    ) {
        devices_body = devices_body.child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(t.on_surface_variant)
                .child("Desktop Audio Source (System / App Output)"),
        );
        let auto_desk_sel = cfg.desktop_audio_device.trim().is_empty();
        let active_desk_sub = crate::probe::preferred_desktop_monitor(
            &view.probe.audio_sources,
            "",
        )
        .map(|s| format!("Currently active: {}", s.description))
        .unwrap_or_else(|| "Follows your live PipeWire/PulseAudio default output".into());
        devices_body = devices_body.child(
            div()
                .id("aud-desk-auto")
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(t.pad(14.0))
                .py(t.pad(9.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(if auto_desk_sel { t.primary } else { t.surface_low })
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
                .on_click(cx.listener(|this, _, _, cx| {
                    this.select_desktop_audio(String::new(), cx);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .overflow_hidden()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(if auto_desk_sel {
                                    t.on_primary_container
                                } else {
                                    t.on_surface
                                })
                                .child("Auto (Active System Output)"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(if auto_desk_sel {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_muted
                                })
                                .child(active_desk_sub),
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

        if desktop_sources.is_empty() {
            devices_body = devices_body.child(
                div()
                    .text_xs()
                    .font_family(FONT_MONO)
                    .text_color(t.on_surface_muted)
                    .child("No .monitor desktop audio sources detected by pactl."),
            );
        } else {
            for (idx, src) in desktop_sources.iter().enumerate() {
                let selected = cfg.desktop_audio_device == src.name;
                let name_clone = src.name.clone();
                devices_body = devices_body.child(
                    div()
                        .id(("aud-desk-src", idx))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .px(t.pad(14.0))
                        .py(t.pad(9.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(if selected { t.primary } else { t.surface_low })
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
                        .active(|s| s.opacity(0.85))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_desktop_audio(name_clone.clone(), cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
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
                                .flex_shrink_0()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(8.0))
                                .bg(t.surface_high)
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(if src.is_default {
                                    t.primary
                                } else if t.is_light {
                                    t.on_amber_container
                                } else {
                                    t.amber
                                })
                                .child(if src.is_default { "Active" } else { "Desktop" }),
                        ),
                );
            }
        }
    }

    if matches!(
        cfg.audio_mode,
        AudioCaptureMode::Mic | AudioCaptureMode::DesktopAndMic
    ) {
        devices_body = devices_body.child(
            div()
                .pt(px(4.0))
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(t.on_surface_variant)
                .child("Microphone Input Source"),
        );

        let def_mic_sel =
            cfg.mic_audio_device.is_empty() || cfg.mic_audio_device == "default";
        devices_body = devices_body.child(
            div()
                .id("aud-mic-default")
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(t.pad(14.0))
                .py(t.pad(9.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(if def_mic_sel { t.primary } else { t.surface_low })
                .bg(if def_mic_sel {
                    t.primary_container
                } else {
                    t.surface_low
                })
                .hover(move |s| {
                    s.bg(if def_mic_sel {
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
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if def_mic_sel {
                            t.on_primary_container
                        } else {
                            t.on_surface
                        })
                        .child("System Default Microphone (default)"),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(8.0))
                        .bg(t.surface_high)
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.green)
                        .child("Mic"),
                ),
        );

        for (idx, src) in mic_sources.iter().enumerate() {
            let selected = cfg.mic_audio_device == src.name;
            let name_clone = src.name.clone();
            devices_body = devices_body.child(
                div()
                    .id(("aud-mic-src", idx))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .px(t.pad(14.0))
                    .py(t.pad(9.0))
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(if selected { t.primary } else { t.surface_low })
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
                    .active(|s| s.opacity(0.85))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_mic_audio(name_clone.clone(), cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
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
                            .flex_shrink_0()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(8.0))
                            .bg(t.surface_high)
                            .text_xs()
                            .font_family(FONT_MONO)
                            .text_color(t.green)
                            .child("Mic"),
                    ),
            );
        }
    }

    devices_body = devices_body.child(
        div()
            .pt(px(6.0))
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
                    .child("Manual device override (--audio-device)"),
            )
            .child(
                widgets::m3_input(
                    t,
                    "input-audio-device",
                    &cfg.audio_device,
                    "default",
                    view.active_field == Some(FieldId::AudioDevice),
                    260.0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_field(FieldId::AudioDevice, window, cx);
                })),
            ),
    );

    let device_card = widgets::m3_card(
        t,
        "Audio Devices",
        Some("PipeWire / PulseAudio source routing"),
        Some(Icon::Mic),
    )
    .child(devices_body);

    let mut codec_chips = div().flex().flex_wrap().items_center().gap(px(6.0));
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
        .flex_wrap()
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
                .min_w(t.s(84.0))
                .whitespace_nowrap()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(kbps_str),
        );

    let backend_ctrl = div()
        .flex()
        .flex_wrap()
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

    let encoding_card = widgets::m3_card(
        t,
        "Audio Encoding & Backend",
        Some("Synchronized with first video PTS"),
        Some(Icon::Tune),
    )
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

    let mut page = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(mode_card);

    if let Some(card) = app_filter_card {
        page = page.child(card);
    }

    page.child(device_card).child(encoding_card)
}
