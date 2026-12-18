use gpui::{
    Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use crate::{
    config::KeyValue,
    icons::Icon,
    probe::{abbreviate_home, free_disk_bytes},
    process::{format_bytes, open_with_xdg},
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_output_tab(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let cfg = &view.store.current;

    let ext_chips = widgets::m3_segmented_track(t)
        .bg(t.surface_card)
        .child(
            widgets::m3_segment(t, "ext-mp4", ".mp4", cfg.filename.ends_with(".mp4")).on_click(
                cx.listener(|this, _, _, cx| {
                    set_extension(&mut this.store.current.filename, "mp4");
                    if this.store.current.ffmpeg_muxer.eq_ignore_ascii_case("v4l2") {
                        this.store.current.ffmpeg_muxer.clear();
                    }
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_segment(t, "ext-mkv", ".mkv", cfg.filename.ends_with(".mkv")).on_click(
                cx.listener(|this, _, _, cx| {
                    set_extension(&mut this.store.current.filename, "mkv");
                    if this.store.current.ffmpeg_muxer.eq_ignore_ascii_case("v4l2") {
                        this.store.current.ffmpeg_muxer.clear();
                    }
                    this.persist();
                    cx.notify();
                }),
            ),
        )
        .child(
            widgets::m3_segment(t, "ext-webm", ".webm", cfg.filename.ends_with(".webm")).on_click(
                cx.listener(|this, _, _, cx| {
                    set_extension(&mut this.store.current.filename, "webm");
                    if this.store.current.ffmpeg_muxer.eq_ignore_ascii_case("v4l2") {
                        this.store.current.ffmpeg_muxer.clear();
                    }
                    this.persist();
                    cx.notify();
                }),
            ),
        );

    let file_ctrl = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            widgets::m3_input(
                t,
                "input-filename",
                &cfg.filename,
                "wlscreenrec.mp4",
                view.active_field == Some(FieldId::Filename),
                250.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::Filename, window, cx);
            })),
        )
        .child(ext_chips);

    let muxer_ctrl = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            widgets::m3_input(
                t,
                "input-muxer",
                &cfg.ffmpeg_muxer,
                "auto (from extension)",
                view.active_field == Some(FieldId::FfmpegMuxer),
                170.0,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::FfmpegMuxer, window, cx);
            })),
        )
        .child(
            widgets::m3_segmented_track(t)
                .bg(t.surface_card)
                .child(
                    widgets::m3_segment(t, "mux-auto", "Auto", cfg.ffmpeg_muxer.is_empty())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.ffmpeg_muxer.clear();
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(t, "mux-v4l2", "v4l2", cfg.ffmpeg_muxer == "v4l2")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.ffmpeg_muxer = "v4l2".into();
                            if !this.store.current.filename.trim().starts_with("/dev/video")
                                && let Some(dev) = this.probe.video_devices.last().cloned()
                            {
                                this.store.current.filename = dev;
                                this.store.current.auto_timestamp = false;
                            }
                            this.persist();
                            cx.notify();
                        })),
                )
                .child(
                    widgets::m3_segment(t, "mux-mkv", "matroska", cfg.ffmpeg_muxer == "matroska")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.store.current.ffmpeg_muxer = "matroska".into();
                            this.persist();
                            cx.notify();
                        })),
                ),
        );

    let resolved_dir = cfg.resolved_output_dir();
    let dir_display = abbreviate_home(&resolved_dir);
    let open_dir_str = resolved_dir.display().to_string();
    let free_label = free_disk_bytes(&resolved_dir)
        .map(|b| format!("{} free", format_bytes(b)))
        .unwrap_or_default();

    let folder_ctrl = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            widgets::m3_input(
                t,
                "input-output-dir",
                &cfg.output_dir,
                &dir_display,
                view.active_field == Some(FieldId::OutputDir),
                235.0,
            )
            .tooltip(widgets::tip(
                t,
                "Custom recordings folder path (leave empty to dynamically use your system Videos folder)",
            ))
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus_field(FieldId::OutputDir, window, cx);
            })),
        )
        .child(
            widgets::m3_button(t, "out-pick-dir", "Choose Folder...", Some(Icon::Folder), true)
                .tooltip(widgets::tip(
                    t,
                    "Choose any directory using your system folder picker (defaults to XDG Videos)",
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.pick_output_folder(cx);
                })),
        )
        .child(
            widgets::m3_icon_button(t, "out-open-dir", Icon::Folder, false)
                .tooltip(widgets::tip(t, "Open recordings folder in file manager"))
                .on_click(cx.listener(move |_, _, _, _| {
                    let _ = std::fs::create_dir_all(&open_dir_str);
                    open_with_xdg(&open_dir_str);
                })),
        )
        .child(
            widgets::m3_chip(t, "out-reset-dir", "Default Videos", cfg.output_dir.is_empty())
                .tooltip(widgets::tip(
                    t,
                    "Reset save folder back to your system XDG Videos directory",
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.store.current.output_dir.clear();
                    this.persist();
                    cx.notify();
                })),
        );

    let file_card = widgets::m3_card(
        t,
        "Save Folder & Container",
        Some(if free_label.is_empty() {
            "Defaults to system Videos folder"
        } else {
            &free_label
        }),
        Some(Icon::Folder),
    )
    .child(widgets::setting_row(
        t,
        "Recordings Folder",
        "Saved here by default (never hardcoded)",
        folder_ctrl,
    ))
    .child(widgets::setting_row(
        t,
        "Filename Template",
        "-f, --filename",
        file_ctrl,
    ))
    .child(widgets::setting_row(
        t,
        "Auto-Timestamp Filename",
        "Appends _YYYY-MM-DD_HH-MM-SS on start",
        widgets::m3_switch(t, "toggle-timestamp", cfg.auto_timestamp, false).on_click(cx.listener(
            |this, _, _, cx| {
                this.store.current.auto_timestamp = !this.store.current.auto_timestamp;
                this.persist();
                cx.notify();
            },
        )),
    ))
    .child(widgets::setting_row(
        t,
        "Resolved Next Path",
        "Preview of next output target",
        div()
            .max_w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_xs()
            .font_family(FONT_MONO)
            .text_color(t.on_surface_variant)
            .child(abbreviate_home(&std::path::PathBuf::from(
                cfg.resolved_filename(),
            ))),
    ))
    .child(widgets::setting_row(
        t,
        "FFmpeg Muxer",
        "--ffmpeg-muxer",
        muxer_ctrl,
    ));

    let mut mux_opts_body = div()
        .mx(t.pad(10.0))
        .px(t.pad(14.0))
        .py(t.pad(12.0))
        .rounded(px(14.0))
        .bg(t.surface_low)
        .flex()
        .flex_col()
        .gap(t.gap(8.0));
    mux_opts_body = mux_opts_body.child(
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
                    .child("--ffmpeg-muxer-options (key=val,key2=val2)"),
            )
            .child(
                widgets::m3_button(t, "add-mux-opt", "Add Option", Some(Icon::Add), false)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let new_idx = this.store.current.ffmpeg_muxer_options.len();
                        this.store
                            .current
                            .ffmpeg_muxer_options
                            .push(KeyValue::default());
                        this.persist();
                        this.focus_field(FieldId::MuxerOptKey(new_idx), window, cx);
                    })),
            ),
    );

    for (idx, kv) in cfg.ffmpeg_muxer_options.iter().enumerate() {
        mux_opts_body = mux_opts_body.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    widgets::m3_input(
                        t,
                        ("mux-opt-k", idx),
                        &kv.key,
                        "key (e.g. movflags)",
                        view.active_field == Some(FieldId::MuxerOptKey(idx)),
                        180.0,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_field(FieldId::MuxerOptKey(idx), window, cx);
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
                        ("mux-opt-v", idx),
                        &kv.value,
                        "value (e.g. faststart)",
                        view.active_field == Some(FieldId::MuxerOptVal(idx)),
                        180.0,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_field(FieldId::MuxerOptVal(idx), window, cx);
                    })),
                )
                .child(
                    widgets::m3_icon_button(t, ("mux-opt-del", idx), Icon::Delete, true)
                        .tooltip(widgets::tip(t, "Remove muxer option"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if idx < this.store.current.ffmpeg_muxer_options.len() {
                                this.store.current.ffmpeg_muxer_options.remove(idx);
                                this.active_field = None;
                                this.persist();
                                cx.notify();
                            }
                        })),
                ),
        );
    }

    let mux_opts_card = widgets::m3_card(
        t,
        "Muxer Options",
        Some("Passed directly to libavformat"),
        Some(Icon::Tune),
    )
    .child(mux_opts_body);

    let mut v4l2_chips = div()
        .mx(t.pad(10.0))
        .px(t.pad(14.0))
        .py(t.pad(12.0))
        .rounded(px(14.0))
        .bg(t.surface_low)
        .flex()
        .flex_wrap()
        .gap(t.gap(8.0));
    if view.probe.video_devices.is_empty() {
        v4l2_chips = v4l2_chips.child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child("No /dev/video* devices detected. Load v4l2loopback (sudo modprobe v4l2loopback) to stream as a virtual camera."),
        );
    } else {
        for (idx, dev) in view.probe.video_devices.iter().enumerate() {
            let dev_clone = dev.clone();
            let active = cfg.ffmpeg_muxer == "v4l2" && cfg.filename == *dev;
            v4l2_chips = v4l2_chips.child(
                widgets::m3_chip(t, ("v4l2-dev", idx), dev.clone(), active).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.store.current.ffmpeg_muxer = "v4l2".into();
                        this.store.current.filename = dev_clone.clone();
                        this.store.current.auto_timestamp = false;
                        this.persist();
                        cx.notify();
                    },
                )),
            );
        }
    }

    let v4l2_card = widgets::m3_card(
        t,
        "v4l2loopback Virtual Camera",
        Some("Click a /dev/video* node to configure --ffmpeg-muxer v4l2"),
        Some(Icon::Videocam),
    )
    .child(v4l2_chips);

    div()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(file_card)
        .child(mux_opts_card)
        .child(v4l2_card)
}

fn set_extension(filename: &mut String, new_ext: &str) {
    if filename.starts_with("/dev/") || filename.trim().is_empty() {
        *filename = format!("wlscreenrec.{new_ext}");
        return;
    }
    if let Some((stem, _)) = filename.rsplit_once('.') {
        *filename = format!("{stem}.{new_ext}");
    } else {
        filename.push('.');
        filename.push_str(new_ext);
    }
}
