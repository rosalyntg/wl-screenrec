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

    let mut builtin_list = div()
        .flex()
        .flex_col()
        .gap(t.gap(8.0))
        .p(t.pad(16.0))
        .border_t_1()
        .border_color(t.outline_subtle);
    for (idx, preset) in AppStore::builtin_profiles().into_iter().enumerate() {
        let active = view.store.active_profile == preset.name;
        let name = preset.name.clone();
        let cfg = preset.config.clone();
        let cmd_hint = preset.config.preview_command();

        builtin_list = builtin_list.child(
            div()
                .id(("preset-card-b", idx))
                .px(t.pad(14.0))
                .py(t.pad(11.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(if active { t.primary } else { t.surface_low })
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
                    .border_color(if active { t.primary } else { t.outline_subtle })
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
                }),
        );
    }

    let builtins_card =
        widgets::m3_card(t, "Built-in Presets", Some("One-tap configurations"), Some(Icon::Bookmarks))
            .child(builtin_list);

    // Custom profiles card
    let mut custom_body = div()
        .flex()
        .flex_col()
        .gap(t.gap(10.0))
        .p(t.pad(16.0))
        .border_t_1()
        .border_color(t.outline_subtle);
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
        for (idx, profile) in view.store.custom_profiles.iter().enumerate() {
            let active = view.store.active_profile == profile.name;
            let name = profile.name.clone();
            let cfg = profile.config.clone();
            let del_name = profile.name.clone();
            let cmd_hint = profile.config.preview_command();

            custom_body = custom_body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id(("preset-card-c", idx))
                            .flex_1()
                            .min_w_0()
                            .px(t.pad(14.0))
                            .py(t.pad(10.0))
                            .rounded(px(14.0))
                            .border_1()
                            .border_color(if active { t.primary } else { t.surface_low })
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
                                .border_color(if active { t.primary } else { t.outline_subtle })
                            })
                            .active(|s| s.opacity(0.85))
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
                        div()
                            .id(("preset-del-c", idx))
                            .flex_shrink_0()
                            .w(t.s(36.0))
                            .h(t.s(36.0))
                            .rounded_full()
                            .bg(t.surface_high)
                            .border_1()
                            .border_color(t.outline_subtle)
                            .hover(move |s| s.bg(t.record_container).border_color(t.record))
                            .active(|s| s.opacity(0.85))
                            .cursor_pointer()
                            .tooltip(widgets::tip(t, "Delete custom profile"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.delete_custom_profile(&del_name);
                                cx.notify();
                            }))
                            .child(Icon::Delete.render(t.icon(17.0), t.on_surface_variant)),
                    ),
            );
        }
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
