use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    config::{AppStore, RecorderConfig},
    icons::Icon,
    theme::FONT_MONO,
    ui::{FieldId, StudioView, widgets},
};

pub fn render_presets_view(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();

    let builtins = AppStore::builtin_profiles();
    let builtin_total = builtins.len();
    let mut builtin_list = div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .px(t.pad(12.0))
        .pb(t.pad(4.0));
    for (idx, preset) in builtins.into_iter().enumerate() {
        let active = view.store.active_profile == preset.name;
        let name = preset.name.clone();
        let cfg = preset.config.clone();
        let cmd_hint = preset.config.preview_command();

        let item = widgets::grouped_stateful_corners(
            div().id(("preset-card-b", idx)),
            idx,
            builtin_total,
        )
        .px(t.pad(14.0))
        .py(t.pad(11.0))
        .bg(if active {
            t.primary_container
        } else {
            t.surface_low
        })
        .hover(move |s| {
            s.bg(if active {
                t.primary_container_hover
            } else {
                t.surface_hover
            })
        })
        .active(|s| s.opacity(0.85))
        .cursor_pointer()
        .tooltip(widgets::tip(
            t,
            format!("Apply '{}' recording preset", preset.name),
        ))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.apply_profile(name.clone(), cfg.clone());
            cx.notify();
        }))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .overflow_hidden()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if active {
                            t.on_primary_container
                        } else {
                            t.on_surface
                        })
                        .child(preset.name),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if active {
                            t.on_primary_container
                        } else {
                            t.on_surface_muted
                        })
                        .child(cmd_hint),
                ),
        )
        .child(if active {
            Icon::Check.render(18.0, t.on_primary_container)
        } else {
            Icon::Bookmarks.render(18.0, t.on_surface_muted)
        });
        builtin_list = builtin_list.child(item);
    }

    let builtins_card =
        widgets::m3_card(t, "Built-in Presets", Some("One-tap configurations"), Some(Icon::Bookmarks))
            .child(builtin_list);

    let mut custom_body = div()
        .flex()
        .flex_col()
        .gap(t.gap(10.0))
        .px(t.pad(12.0))
        .pb(t.pad(4.0));
    custom_body = custom_body.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(
                widgets::m3_input(
                    t,
                    "preset-new-name",
                    &view.new_profile_name,
                    "New profile name...",
                    view.active_field == Some(FieldId::NewProfileName),
                    280.0,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.focus_field(FieldId::NewProfileName, window, cx);
                })),
            )
            .child(
                widgets::m3_button(t, "preset-save-btn", "Save Current", Some(Icon::Add), true)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_current_as_profile();
                        cx.notify();
                    })),
            )
            .child(
                widgets::m3_button(t, "preset-reset-btn", "Reset Defaults", Some(Icon::Refresh), false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.apply_profile("Default".into(), RecorderConfig::default());
                        cx.notify();
                    })),
            ),
    );

    if view.store.custom_profiles.is_empty() {
        custom_body = custom_body.child(
            div()
                .py(px(10.0))
                .text_xs()
                .text_color(t.on_surface_muted)
                .child("No saved profiles yet. Name your current setup above and click Save Current."),
        );
    } else {
        let custom_total = view.store.custom_profiles.len();
        let mut custom_list = div().flex().flex_col().gap(px(3.0));
        for (idx, profile) in view.store.custom_profiles.iter().enumerate() {
            let active = view.store.active_profile == profile.name;
            let name = profile.name.clone();
            let cfg = profile.config.clone();
            let del_name = profile.name.clone();
            let cmd_hint = profile.config.preview_command();

            let row = widgets::grouped_corners(div(), idx, custom_total)
                .w_full()
                .min_w_0()
                .px(t.pad(14.0))
                .py(t.pad(10.0))
                .bg(if active {
                    t.primary_container
                } else {
                    t.surface_low
                })
                .hover(move |s| {
                    s.bg(if active {
                        t.primary_container_hover
                    } else {
                        t.surface_hover
                    })
                })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .id(("preset-card-c", idx))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .tooltip(widgets::tip(
                            t,
                            format!("Load saved profile '{}'", profile.name),
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.apply_profile(name.clone(), cfg.clone());
                            cx.notify();
                        }))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .overflow_hidden()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(if active {
                                    t.on_primary_container
                                } else {
                                    t.on_surface
                                })
                                .child(profile.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(FONT_MONO)
                                .text_color(if active {
                                    t.on_primary_container
                                } else {
                                    t.on_surface_muted
                                })
                                .child(cmd_hint),
                        ),
                )
                .child(
                    widgets::m3_icon_button(t, ("preset-del-c", idx), Icon::Delete, true)
                        .tooltip(widgets::tip(t, "Delete custom profile"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_custom_profile(&del_name);
                            cx.notify();
                        })),
                );
            custom_list = custom_list.child(row);
        }
        custom_body = custom_body.child(custom_list);
    }

    let custom_card = widgets::m3_card(
        t,
        "Saved Profiles",
        Some("Stored in ~/.config/wl-screenrec-gui/config.toml"),
        Some(Icon::Add),
    )
    .child(custom_body);

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(t.gap(14.0))
        .child(builtins_card)
        .child(custom_card)
}
