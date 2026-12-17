use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, Context, InteractiveElement, IntoElement, ParentElement,
    SpringAnimation, StatefulInteractiveElement, Styled, Transformation, div, percentage, px,
};

use crate::{
    icons::Icon,
    process::RecordingState,
    theme::{FONT_MONO, ThemeMode},
    ui::{NavSection, StudioView, widgets},
};

/// Material Design 3 vertical Navigation Rail with spring-sliding active stadium indicator
/// and quick one-click Theme Switcher.
pub fn render_nav_rail(view: &StudioView, cx: &mut Context<StudioView>) -> impl IntoElement {
    let t = view.theme();
    let rail_w = (72.0 * t.scale).round();
    let item_h = (56.0 * t.scale).round();
    let item_gap = if t.compact { 8.0 } else { 12.0 } * t.scale;
    let step = item_h + item_gap;
    let pill_w = (56.0 * t.scale).round();
    let pill_h = (32.0 * t.scale).round();
    let pill_left = ((rail_w - pill_w) * 0.5).round();

    let active_idx = NavSection::ALL
        .iter()
        .position(|&s| s == view.nav)
        .unwrap_or(0);
    let indicator_top = px(active_idx as f32 * step);

    let active_pill = div()
        .absolute()
        .left(px(pill_left))
        .w(px(pill_w))
        .h(px(pill_h))
        .rounded_full()
        .bg(t.primary_container)
        .with_spring(
            "nav-rail-pill",
            SpringAnimation::new(widgets::m3_spring())
                .to(indicator_top)
                .with_epsilon(0.25),
            |el, top| el.top(top),
        );

    let mut nav_rows = div()
        .relative()
        .w(px(rail_w))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(item_gap))
        .child(active_pill);

    for &section in NavSection::ALL {
        let selected = view.nav == section;
        let icon = match section {
            NavSection::Record => Icon::Record,
            NavSection::Presets => Icon::Bookmarks,
            NavSection::Advanced => Icon::Tune,
            NavSection::Console => Icon::Terminal,
        };

        let tip_text = match section {
            NavSection::Record => "Live preview, webcam overlay, audio, and recording (1)",
            NavSection::Presets => "One-click presets and custom saved profiles (2)",
            NavSection::Advanced => "Appearance, capture, video, audio, output, and replay settings (3)",
            NavSection::Console => "Generated CLI command, live stderr logs, and shell completions (4)",
        };

        let show_rec_badge =
            section == NavSection::Record && view.process.is_running() && !selected;
        let show_err_badge =
            section == NavSection::Console && view.runtime_error.is_some() && !selected;

        nav_rows = nav_rows.child(
            div()
                .id(("nav-rail", section as usize))
                .w(px(rail_w))
                .h(px(item_h))
                .flex()
                .flex_col()
                .items_center()
                .justify_start()
                .gap(px(4.0))
                .cursor_pointer()
                .tooltip(widgets::tip(t, tip_text))
                .active(move |s| s.opacity(0.82))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.nav = section;
                    this.active_field = None;
                    this.sync_preview_target();
                    cx.notify();
                }))
                .child(
                    div()
                        .relative()
                        .w(px(pill_w))
                        .h(px(pill_h))
                        .rounded_full()
                        .hover(move |s| {
                            if selected {
                                s
                            } else {
                                s.bg(t.surface_hover)
                            }
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon.render(
                            t.icon(20.0),
                            if selected {
                                t.on_primary_container
                            } else {
                                t.on_surface_variant
                            },
                        ))
                        .children((show_rec_badge || show_err_badge).then(|| {
                            div()
                                .absolute()
                                .top(px(5.0))
                                .right(px(12.0))
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(t.record)
                        })),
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

    let theme_mode = view.store.appearance.theme;
    let theme_icon = match theme_mode {
        ThemeMode::Light => Icon::LightMode,
        ThemeMode::Dark | ThemeMode::OledBlack => Icon::DarkMode,
    };
    let theme_short = match theme_mode {
        ThemeMode::OledBlack => "OLED",
        ThemeMode::Dark => "Dark",
        ThemeMode::Light => "Light",
    };

    let refresh_icon = if view.is_probing {
        Icon::Refresh
            .render(t.icon(18.0), t.primary)
            .with_animation(
                "rail-refresh-spin",
                Animation::new(Duration::from_millis(850)).repeat(),
                |el, delta| el.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    } else {
        Icon::Refresh
            .render(t.icon(18.0), t.on_surface_variant)
            .into_any_element()
    };

    let footer = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(t.gap(8.0))
        .pb(t.pad(14.0))
        .child(
            div()
                .id("rail-theme-cycle")
                .w(t.s(44.0))
                .h(t.s(44.0))
                .rounded_full()
                .bg(t.surface_card)
                .border_1()
                .border_color(t.outline_subtle)
                .hover(move |s| s.bg(t.surface_hover))
                .active(|s| s.opacity(0.82))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    format!(
                        "Theme: {} (click to cycle OLED Black / Dark / Light)",
                        theme_mode.label()
                    ),
                ))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = this.store.appearance.theme.next();
                    this.store.appearance.theme = next;
                    this.persist();
                    this.status_notice = Some(format!("Theme: {}", next.label()));
                    cx.notify();
                }))
                .child(theme_icon.render(t.icon(18.0), t.primary)),
        )
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child(theme_short),
        )
        .child(
            div()
                .id("rail-refresh")
                .w(t.s(40.0))
                .h(t.s(40.0))
                .rounded_full()
                .hover(move |s| s.bg(t.surface_hover))
                .active(|s| s.opacity(0.82))
                .cursor_pointer()
                .tooltip(widgets::tip(
                    t,
                    "Rescan displays, webcams, audio devices, active apps, and GPU nodes",
                ))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_probe_async(cx);
                }))
                .child(refresh_icon),
        );

    let is_live = view.process.state() == RecordingState::Recording;
    let brand_mark = div()
        .id("rail-brand-home")
        .w(t.s(42.0))
        .h(t.s(42.0))
        .rounded(px(14.0))
        .bg(if is_live {
            t.record_container
        } else {
            t.surface_card
        })
        .border_1()
        .border_color(if is_live {
            t.record
        } else {
            t.outline_subtle
        })
        .hover(move |s| {
            s.bg(if is_live {
                t.record_container
            } else {
                t.surface_hover
            })
            .border_color(if is_live { t.record } else { t.outline })
        })
        .active(|s| s.opacity(0.84))
        .cursor_pointer()
        .tooltip(widgets::tip(t, "WL ScreenRec: Return to Record Stage (1)"))
        .on_click(cx.listener(|this, _, _, cx| {
            this.nav = NavSection::Record;
            this.active_field = None;
            this.sync_preview_target();
            cx.notify();
        }))
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::Record.render(t.icon(20.0), t.record));

    div()
        .flex_shrink_0()
        .w(px(rail_w))
        .h_full()
        .bg(t.bg_oled)
        .border_r_1()
        .border_color(t.outline_subtle)
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .pt(t.pad(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(t.gap(20.0))
                .child(brand_mark)
                .child(nav_rows),
        )
        .child(footer)
}
