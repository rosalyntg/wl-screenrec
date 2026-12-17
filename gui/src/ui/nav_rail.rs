use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::{
    icons::Icon,
    theme::FONT_MONO,
    ui::{NavSection, StudioView},
};

/// Material Design 3 vertical Navigation Rail on true OLED deep black (#000000).
pub fn render_nav_rail(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();

    let mut items = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.0))
        .pt(px(18.0));

    for &section in NavSection::ALL {
        let selected = view.nav == section;
        let icon = match section {
            NavSection::Record => Icon::Record,
            NavSection::Presets => Icon::Bookmarks,
            NavSection::Advanced => Icon::Tune,
            NavSection::Console => Icon::Terminal,
        };

        items = items.child(
            div()
                .id(("nav-rail", section as usize))
                .w(px(72.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.nav = section;
                    this.active_field = None;
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(56.0))
                        .h(px(32.0))
                        .rounded_full()
                        .bg(if selected {
                            t.primary_container
                        } else {
                            t.bg_oled
                        })
                        .hover(move |s| s.bg(t.surface_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon.render(
                            20.0,
                            if selected {
                                t.on_primary_container
                            } else {
                                t.on_surface_variant
                            },
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(if selected {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if selected {
                            t.on_surface
                        } else {
                            t.on_surface_variant
                        })
                        .child(section.label()),
                ),
        );
    }

    div()
        .w(px(86.0))
        .h_full()
        .bg(t.bg_oled)
        .border_r_1()
        .border_color(t.outline_subtle)
        .py(px(14.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(44.0))
                        .h(px(44.0))
                        .rounded(px(14.0))
                        .bg(t.surface_card)
                        .border_1()
                        .border_color(t.outline_subtle)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::Record.render(22.0, t.record)),
                )
                .child(items),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .id("rail-refresh")
                        .w(px(40.0))
                        .h(px(40.0))
                        .rounded_full()
                        .bg(t.surface_card)
                        .border_1()
                        .border_color(t.outline_subtle)
                        .hover(move |s| s.bg(t.surface_hover))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_probe_async(cx);
                        }))
                        .child(Icon::Refresh.render(18.0, t.on_surface_variant)),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(if view.probe.resolved_binary.is_some() {
                            t.green
                        } else {
                            t.on_record_container
                        })
                        .child(if view.probe.resolved_binary.is_some() {
                            "Ready"
                        } else {
                            "No CLI"
                        }),
                ),
        )
}
