use gpui::{
    AnyElement, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Rgba, Styled, div,
    px,
};

use crate::{
    icons::Icon,
    theme::{FONT_MONO, OledM3},
};

/// Material 3 OLED tonal card surface (20px radius, zero nested boxes).
pub fn m3_card(t: OledM3, title: &'static str, subtitle: Option<&str>, icon: Option<Icon>) -> Div {
    let mut left = div().flex().items_center().gap(px(10.0));
    if let Some(ic) = icon {
        left = left.child(ic.render(18.0, t.primary));
    }
    left = left.child(
        div()
            .text_sm()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(t.on_surface)
            .child(title),
    );

    let mut header = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(18.0))
        .pt(px(16.0))
        .pb(px(12.0))
        .child(left);

    if let Some(sub) = subtitle {
        header = header.child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .text_color(t.on_surface_muted)
                .child(sub.to_string()),
        );
    }

    div()
        .flex()
        .flex_col()
        .bg(t.surface_card)
        .border_1()
        .border_color(t.outline_subtle)
        .rounded(px(20.0))
        .overflow_hidden()
        .child(header)
}

/// Clean two-column Material 3 settings row inside a card.
pub fn setting_row(
    t: OledM3,
    label: impl Into<String>,
    hint: impl Into<String>,
    control: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .px(px(18.0))
        .py(px(11.0))
        .border_t_1()
        .border_color(t.outline_subtle)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w(px(195.0))
                .child(
                    div()
                        .text_sm()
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
        .child(div().flex().items_center().gap(px(8.0)).child(control))
}

/// Material 3 Switch with check icon inside thumb when On and explicit On/Off text.
pub fn m3_switch(
    t: OledM3,
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
) -> gpui::Stateful<Div> {
    let (track_bg, track_border, thumb_bg, thumb_size) = if disabled {
        (t.surface_high, t.outline_subtle, t.on_surface_muted, 14.0)
    } else if checked {
        (t.primary, t.primary, t.on_primary, 20.0)
    } else {
        (t.surface_high, t.outline, t.outline, 14.0)
    };

    let mut thumb = div()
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

    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.0))
        .when(!disabled, |d| d.cursor_pointer())
        .child(
            div()
                .w(px(48.0))
                .h(px(28.0))
                .px(px(4.0))
                .flex()
                .items_center()
                .justify_start()
                .when(checked, |d| d.justify_end())
                .bg(track_bg)
                .border_1()
                .border_color(track_border)
                .rounded_full()
                .child(thumb),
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

/// Material 3 Tonal / Outlined / Filled action button with optional Material Symbol icon.
pub fn m3_button(
    t: OledM3,
    id: impl Into<ElementId>,
    label: impl Into<String>,
    icon: Option<Icon>,
    filled: bool,
) -> gpui::Stateful<Div> {
    let (bg, border, fg, hover_bg) = if filled {
        (t.primary, t.primary, t.on_primary, t.primary_container)
    } else {
        (t.surface_high, t.outline_subtle, t.on_surface, t.surface_hover)
    };

    let mut btn = div()
        .id(id)
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(18.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .hover(move |s| {
            let s = s.bg(hover_bg);
            if filled {
                s.text_color(t.on_primary_container)
            } else {
                s
            }
        })
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(8.0));

    if let Some(ic) = icon {
        btn = btn.child(ic.render(16.0, fg));
    }

    btn.child(
        div()
            .text_xs()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(fg)
            .child(label.into()),
    )
}

/// Material 3 Filter Chip (8px corners, distinct from stadium primary CTAs).
pub fn m3_chip(
    t: OledM3,
    id: impl Into<ElementId>,
    label: impl Into<String>,
    selected: bool,
) -> gpui::Stateful<Div> {
    let mut chip = div()
        .id(id)
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if selected {
            t.primary_container
        } else {
            t.outline
        })
        .bg(if selected {
            t.primary_container
        } else {
            t.surface_low
        })
        .hover(move |s| s.bg(t.surface_hover))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(5.0));

    if selected {
        chip = chip.child(Icon::Check.render(13.0, t.on_primary_container));
    }

    chip.child(
        div()
            .text_xs()
            .font_family(FONT_MONO)
            .text_color(if selected {
                t.on_primary_container
            } else {
                t.on_surface
            })
            .child(label.into()),
    )
}

/// Material 3 Outlined Text Field with high-contrast 2px primary focus ring.
pub fn m3_input(
    t: OledM3,
    id: impl Into<ElementId>,
    value: &str,
    placeholder: &str,
    focused: bool,
    width: f32,
) -> gpui::Stateful<Div> {
    let display_text = if value.is_empty() && !focused {
        placeholder.to_string()
    } else if focused {
        format!("{value}|")
    } else {
        value.to_string()
    };

    let text_color = if value.is_empty() && !focused {
        t.on_surface_muted
    } else {
        t.on_surface
    };

    let base = div()
        .id(id)
        .w(px(width))
        .h(px(34.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .bg(t.bg_oled)
        .rounded(px(10.0))
        .cursor_text()
        .overflow_hidden()
        .text_xs()
        .font_family(FONT_MONO)
        .text_color(text_color)
        .child(display_text);

    if focused {
        base.border_2().border_color(t.primary)
    } else {
        base.border_1().border_color(t.outline)
    }
}

/// Material 3 Tonal Banner for validation errors or warnings.
pub fn callout_strip(t: OledM3, is_error: bool, message: impl Into<String>) -> AnyElement {
    let (bg, fg, tag) = if is_error {
        (t.record_container, t.on_record_container, "ERROR")
    } else {
        (t.amber_container, t.on_amber_container, "WARNING")
    };

    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(14.0))
        .py(px(10.0))
        .bg(bg)
        .rounded(px(12.0))
        .child(
            div()
                .text_xs()
                .font_family(FONT_MONO)
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(fg)
                .child(tag),
        )
        .child(div().text_xs().text_color(fg).child(message.into()))
        .into_any_element()
}

/// Live-state indicator dot (rendered strictly when recording or buffering).
pub fn status_dot(color: Rgba) -> Div {
    div().w(px(8.0)).h(px(8.0)).rounded_full().bg(color)
}

pub trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }
}

impl<T> WhenExt for T {}
