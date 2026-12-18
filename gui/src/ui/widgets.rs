use gpui::{
    AnyElement, AnyView, AnimationExt as _, App, AppContext as _, Context, Div, ElementId,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Rgba, SpringAnimation,
    SpringConfig, StatefulInteractiveElement, Styled, Window, div, px, rgba,
};

use crate::{
    icons::Icon,
    theme::{FONT_MONO, OledM3},
};

pub fn m3_spring() -> SpringConfig {
    SpringConfig::new(360.0, 30.0, 1.0)
}

pub fn m3_card(t: OledM3, title: &'static str, subtitle: Option<&str>, icon: Option<Icon>) -> Div {
    let mut left = div().flex().items_center().gap(t.gap(10.0)).min_w_0();
    if let Some(ic) = icon {
        left = left.child(
            div()
                .flex_shrink_0()
                .w(t.s(30.0))
                .h(t.s(30.0))
                .rounded(px(10.0))
                .bg(t.primary_container)
                .flex()
                .items_center()
                .justify_center()
                .child(ic.render(t.icon(16.0), t.on_primary_container)),
        );
    }
    left = left.child(
        div()
            .text_sm()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(t.on_surface)
            .child(title),
    );

    let mut header = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(t.gap(8.0))
        .px(t.pad(18.0))
        .pt(t.pad(16.0))
        .pb(t.pad(12.0))
        .child(left);

    if let Some(sub) = subtitle {
        header = header.child(
            div()
                .min_w_0()
                .max_w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .px(px(10.0))
                .py(px(3.0))
                .rounded_full()
                .bg(t.surface_high)
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_variant)
                .child(sub.to_string()),
        );
    }

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .pb(t.pad(10.0))
        .bg(t.surface_card)
        .rounded(px(22.0))
        .overflow_hidden()
        .child(header)
}

pub fn grouped_corners(el: Div, idx: usize, total: usize) -> Div {
    if total <= 1 {
        el.rounded(px(16.0))
    } else if idx == 0 {
        el.rounded_t(px(16.0)).rounded_b(px(6.0))
    } else if idx + 1 == total {
        el.rounded_t(px(6.0)).rounded_b(px(16.0))
    } else {
        el.rounded(px(6.0))
    }
}

pub fn grouped_stateful_corners(
    el: gpui::Stateful<Div>,
    idx: usize,
    total: usize,
) -> gpui::Stateful<Div> {
    if total <= 1 {
        el.rounded(px(16.0))
    } else if idx == 0 {
        el.rounded_t(px(16.0)).rounded_b(px(6.0))
    } else if idx + 1 == total {
        el.rounded_t(px(6.0)).rounded_b(px(16.0))
    } else {
        el.rounded(px(6.0))
    }
}

pub fn setting_row(
    t: OledM3,
    label: impl Into<String>,
    hint: impl Into<String>,
    control: impl IntoElement,
) -> Div {
    div()
        .mx(t.pad(10.0))
        .mb(px(3.0))
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(t.gap(12.0))
        .px(t.pad(14.0))
        .py(t.pad(11.0))
        .rounded(px(14.0))
        .bg(t.surface_low)
        .hover(move |s| s.bg(t.surface_high))
        .child(
            div()
                .flex_1()
                .min_w(t.s(160.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(t.on_surface)
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(FONT_MONO)
                        .text_color(t.on_surface_muted)
                        .child(hint.into()),
                ),
        )
        .child(
            div()
                .min_w_0()
                .max_w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(t.gap(8.0))
                .child(control),
        )
}

pub fn m3_switch(
    t: OledM3,
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
) -> gpui::Stateful<Div> {
    let elem_id: ElementId = id.into();
    let spring_id = elem_id.clone();

    let (track_bg, track_border, thumb_bg, thumb_size, target_x) = if disabled {
        (
            t.surface_high,
            t.outline_subtle,
            t.on_surface_muted,
            14.0,
            if checked { px(26.0) } else { px(6.0) },
        )
    } else if checked {
        (t.primary, t.primary, t.on_primary, 20.0, px(23.0))
    } else {
        (t.surface_high, t.outline, t.outline, 14.0, px(6.0))
    };

    let thumb_top = (26.0 - thumb_size) * 0.5;
    let mut thumb = div()
        .absolute()
        .top(px(thumb_top))
        .w(px(thumb_size))
        .h(px(thumb_size))
        .rounded_full()
        .bg(thumb_bg)
        .flex()
        .items_center()
        .justify_center();

    if checked && !disabled {
        thumb = thumb.child(Icon::Check.render(12.0, t.primary));
    }

    let animated_thumb = thumb.with_spring(
        (spring_id, "thumb"),
        SpringAnimation::new(m3_spring())
            .to(target_x)
            .with_epsilon(0.2),
        |el, left| el.left(left),
    );

    div()
        .id(elem_id)
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.0))
        .when(!disabled, |d| d.cursor_pointer())
        .child(
            div()
                .relative()
                .w(px(48.0))
                .h(px(28.0))
                .bg(track_bg)
                .border_1()
                .border_color(track_border)
                .rounded_full()
                .child(animated_thumb),
        )
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(if disabled {
                    t.on_surface_muted
                } else if checked {
                    t.on_surface
                } else {
                    t.on_surface_variant
                })
                .child(if checked { "On" } else { "Off" }),
        )
}

pub fn m3_button(
    t: OledM3,
    id: impl Into<ElementId>,
    label: impl Into<String>,
    icon: Option<Icon>,
    filled: bool,
) -> gpui::Stateful<Div> {
    let (bg, fg, hover_bg, active_bg) = if filled {
        (t.primary, t.on_primary, t.primary_hover, t.primary_active)
    } else {
        (
            t.secondary_container,
            t.on_secondary_container,
            t.secondary_container_hover,
            t.secondary_container,
        )
    };

    let mut btn = div()
        .id(id)
        .flex_shrink_0()
        .h(t.s(36.0))
        .px(t.s(15.0))
        .rounded_full()
        .bg(bg)
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg).opacity(0.90))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(t.gap(7.0));

    if let Some(ic) = icon {
        btn = btn.child(ic.render(t.icon(16.0), fg));
    }

    btn.child(
        div()
            .whitespace_nowrap()
            .text_xs()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(fg)
            .child(label.into()),
    )
}

pub fn m3_tonal_pill(
    t: OledM3,
    id: impl Into<ElementId>,
    label: impl Into<String>,
    icon: Option<Icon>,
) -> gpui::Stateful<Div> {
    let mut btn = div()
        .id(id)
        .flex_shrink_0()
        .h(t.s(32.0))
        .px(t.s(13.0))
        .rounded_full()
        .bg(t.surface_high)
        .hover(move |s| s.bg(t.surface_hover))
        .active(move |s| s.bg(t.surface_low).opacity(0.88))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(t.gap(6.0));

    if let Some(ic) = icon {
        btn = btn.child(ic.render(t.icon(15.0), t.primary));
    }

    btn.child(
        div()
            .whitespace_nowrap()
            .text_xs()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(t.on_surface)
            .child(label.into()),
    )
}

pub fn m3_icon_button(
    t: OledM3,
    id: impl Into<ElementId>,
    icon: Icon,
    destructive: bool,
) -> gpui::Stateful<Div> {
    let hover_bg = if destructive {
        t.record_container
    } else {
        t.surface_hover
    };
    let icon_fg = if destructive {
        t.on_record_container
    } else {
        t.on_surface
    };

    div()
        .id(id)
        .flex_shrink_0()
        .w(t.s(34.0))
        .h(t.s(34.0))
        .rounded_full()
        .bg(t.surface_high)
        .hover(move |s| s.bg(hover_bg))
        .active(|s| s.opacity(0.85))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .child(icon.render(t.icon(16.0), icon_fg))
}

pub fn m3_chip(
    t: OledM3,
    id: impl Into<ElementId>,
    label: impl Into<String>,
    selected: bool,
) -> gpui::Stateful<Div> {
    let hover_bg = if selected {
        t.primary_container_hover
    } else {
        t.surface_hover
    };
    let active_bg = if selected {
        t.primary_container
    } else {
        t.surface_low
    };

    let mut chip = div()
        .id(id)
        .flex_shrink_0()
        .h(t.s(32.0))
        .px(t.s(13.0))
        .rounded(px(10.0))
        .bg(if selected {
            t.primary_container
        } else {
            t.surface_high
        })
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg).opacity(0.88))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(5.0));

    if selected {
        chip = chip.child(Icon::Check.render(t.icon(13.0), t.on_primary_container));
    }

    chip.child(
        div()
            .whitespace_nowrap()
            .text_xs()
            .font_family(FONT_MONO)
            .font_weight(if selected {
                gpui::FontWeight::MEDIUM
            } else {
                gpui::FontWeight::NORMAL
            })
            .text_color(if selected {
                t.on_primary_container
            } else {
                t.on_surface_variant
            })
            .child(label.into()),
    )
}

pub fn m3_segmented_track(t: OledM3) -> Div {
    div()
        .flex_shrink_0()
        .max_w_full()
        .p(px(3.0))
        .rounded_full()
        .bg(t.surface_low)
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(2.0))
}

pub fn m3_segment(
    t: OledM3,
    id: impl Into<ElementId>,
    label: impl Into<String>,
    selected: bool,
) -> gpui::Stateful<Div> {
    let hover_bg = if selected {
        t.primary_container_hover
    } else {
        t.surface_hover
    };
    let active_bg = if selected {
        t.primary_container
    } else {
        t.surface_high
    };

    let mut seg = div()
        .id(id)
        .flex_shrink_0()
        .h(t.s(30.0))
        .px(t.s(12.0))
        .rounded_full()
        .bg(if selected {
            t.primary_container
        } else {
            rgba(0x00000000)
        })
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg).opacity(0.88))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(5.0));

    if selected {
        seg = seg.child(Icon::Check.render(t.icon(13.0), t.on_primary_container));
    }

    seg.child(
        div()
            .whitespace_nowrap()
            .text_xs()
            .font_family(FONT_MONO)
            .font_weight(if selected {
                gpui::FontWeight::MEDIUM
            } else {
                gpui::FontWeight::NORMAL
            })
            .text_color(if selected {
                t.on_primary_container
            } else {
                t.on_surface_variant
            })
            .child(label.into()),
    )
}

pub fn m3_input(
    t: OledM3,
    id: impl Into<ElementId>,
    value: &str,
    placeholder: &str,
    focused: bool,
    width: f32,
) -> gpui::Stateful<Div> {
    let is_placeholder = value.is_empty() && !focused;
    let text_color = if is_placeholder {
        t.on_surface_muted
    } else {
        t.on_surface
    };

    let mut base = div()
        .id(id)
        .w(t.s(width))
        .max_w_full()
        .h(t.s(36.0))
        .px(if focused { t.s(12.0) } else { t.s(14.0) })
        .flex()
        .items_center()
        .bg(if focused {
            if !t.is_light {
                t.bg_oled
            } else {
                t.surface_low
            }
        } else {
            t.surface_high
        })
        .rounded(px(12.0))
        .cursor_text()
        .overflow_hidden()
        .whitespace_nowrap()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .text_xs()
        .font_family(FONT_MONO)
        .text_color(text_color);

    if is_placeholder {
        base = base.child(placeholder.to_string());
    } else if focused {
        base = base
            .child(value.to_string())
            .child(div().w(px(1.5)).h(t.s(14.0)).ml(px(1.0)).bg(t.primary));
    } else {
        base = base.child(value.to_string());
    }

    if focused {
        base.border_2().border_color(t.primary)
    } else {
        base.hover(move |s| s.bg(t.surface_hover))
    }
}

pub fn callout_strip(t: OledM3, is_error: bool, message: impl Into<String>) -> AnyElement {
    let (bg, fg, tag) = if is_error {
        (t.record_container, t.on_record_container, "ERROR")
    } else {
        (t.amber_container, t.on_amber_container, "WARNING")
    };

    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap(px(10.0))
        .px(t.pad(14.0))
        .py(t.pad(10.0))
        .bg(bg)
        .rounded(px(12.0))
        .child(
            div()
                .flex_shrink_0()
                .pt(px(1.0))
                .text_xs()
                .font_family(FONT_MONO)
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(fg)
                .child(tag),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(fg)
                .child(message.into()),
        )
        .into_any_element()
}

pub fn status_dot(color: Rgba) -> Div {
    div()
        .flex_shrink_0()
        .w(px(8.0))
        .h(px(8.0))
        .rounded_full()
        .bg(color)
}

pub trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }
}

impl<T> WhenExt for T {}

struct M3Tooltip {
    text: String,
    t: OledM3,
}

impl Render for M3Tooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(300.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(if self.t.is_light {
                gpui::rgb(0x1f2229)
            } else {
                self.t.surface_high
            })
            .border_1()
            .border_color(if self.t.is_light {
                gpui::rgb(0x323742)
            } else {
                self.t.outline
            })
            .shadow_md()
            .text_xs()
            .text_color(if self.t.is_light {
                gpui::rgb(0xf6f7fa)
            } else {
                self.t.on_surface
            })
            .child(self.text.clone())
    }
}

pub fn tip(
    t: OledM3,
    text: impl Into<String>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(move |_| M3Tooltip { text, t }).into()
    }
}
