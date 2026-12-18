use std::sync::Arc;

use gpui::{Pixels, RenderImage, Rgba, px, rgb, rgba};
use image::{Frame, RgbaImage};
use serde::{Deserialize, Serialize};
use smallvec::smallvec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    OledBlack,
    Dark,
    Light,
}

impl ThemeMode {
    pub const ALL: &'static [Self] = &[Self::OledBlack, Self::Dark, Self::Light];

    pub fn label(self) -> &'static str {
        match self {
            Self::OledBlack => "OLED Black",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::OledBlack => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::OledBlack,
        }
    }
}

pub const ACCENT_SWATCHES: &[(&str, &str)] = &[
    ("Blue", "#1A73E8"),
    ("Sky", "#0288D1"),
    ("Teal", "#00897B"),
    ("Emerald", "#2E7D32"),
    ("Lime", "#7CB342"),
    ("Amber", "#F59E0B"),
    ("Orange", "#EF6C00"),
    ("Crimson", "#D32F2F"),
    ("Rose", "#E91E63"),
    ("Orchid", "#AB47BC"),
    ("Violet", "#673AB7"),
    ("Indigo", "#3F51B5"),
];

pub fn default_accent_hex() -> String {
    "#1A73E8".into()
}

pub fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiScale {
    S90,
    #[default]
    S100,
    S110,
    S125,
}

impl UiScale {
    pub const ALL: &'static [Self] = &[Self::S90, Self::S100, Self::S110, Self::S125];

    pub fn label(self) -> &'static str {
        match self {
            Self::S90 => "90%",
            Self::S100 => "100%",
            Self::S110 => "110%",
            Self::S125 => "125%",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::S90 => 0.90,
            Self::S100 => 1.00,
            Self::S110 => 1.10,
            Self::S125 => 1.25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiDensity {
    #[default]
    Comfortable,
    Compact,
}

impl UiDensity {
    pub const ALL: &'static [Self] = &[Self::Comfortable, Self::Compact];

    pub fn label(self) -> &'static str {
        match self {
            Self::Comfortable => "Comfortable",
            Self::Compact => "Compact",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PreviewFps {
    Fps5,
    #[default]
    Fps15,
    Fps30,
}

impl PreviewFps {
    pub const ALL: &'static [Self] = &[Self::Fps5, Self::Fps15, Self::Fps30];

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps5 => "5 fps (Saver)",
            Self::Fps15 => "15 fps (Balanced)",
            Self::Fps30 => "30 fps (Smooth)",
        }
    }

    pub fn interval_ms(self) -> u64 {
        match self {
            Self::Fps5 => 200,
            Self::Fps15 => 67,
            Self::Fps30 => 33,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: ThemeMode,
    #[serde(default = "default_accent_hex")]
    pub accent_hex: String,
    pub scale: UiScale,
    pub density: UiDensity,
    pub preview_fps: PreviewFps,
    pub countdown_secs: u8,
    pub auto_stop_minutes: u32,
    #[serde(default = "default_true")]
    pub desktop_notifications: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::OledBlack,
            accent_hex: default_accent_hex(),
            scale: UiScale::S100,
            density: UiDensity::Comfortable,
            preview_fps: PreviewFps::Fps15,
            countdown_secs: 0,
            auto_stop_minutes: 0,
            desktop_notifications: true,
            close_to_tray: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OledM3 {
    pub is_light: bool,
    pub scale: f32,
    pub compact: bool,

    pub bg_oled: Rgba,
    pub surface_low: Rgba,
    pub surface_card: Rgba,
    pub surface_high: Rgba,
    pub surface_hover: Rgba,
    /// Always dark so screen and camera previews keep contrast in light mode.
    pub stage_bg: Rgba,
    pub overlay_scrim: Rgba,

    pub on_surface: Rgba,
    pub on_surface_variant: Rgba,
    pub on_surface_muted: Rgba,

    pub outline: Rgba,
    pub outline_subtle: Rgba,

    pub primary: Rgba,
    pub primary_hover: Rgba,
    pub primary_active: Rgba,
    pub on_primary: Rgba,
    pub primary_container: Rgba,
    pub primary_container_hover: Rgba,
    pub on_primary_container: Rgba,

    pub secondary_container: Rgba,
    pub secondary_container_hover: Rgba,
    pub on_secondary_container: Rgba,

    pub record: Rgba,
    pub record_hover: Rgba,
    pub on_record: Rgba,
    pub record_container: Rgba,
    pub on_record_container: Rgba,

    pub amber: Rgba,
    pub amber_hover: Rgba,
    pub on_amber: Rgba,
    pub amber_container: Rgba,
    pub on_amber_container: Rgba,

    pub green: Rgba,
    pub green_container: Rgba,
    pub on_green_container: Rgba,
}

pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let val = u32::from_str_radix(clean, 16).ok()?;
    Some((
        ((val >> 16) & 0xff) as u8,
        ((val >> 8) & 0xff) as u8,
        (val & 0xff) as u8,
    ))
}

pub fn format_hex_rgb(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - rf).abs() < 1e-5 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-5 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h *= 60.0;
    (h.rem_euclid(360.0), s, l)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0) / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s < 1e-5 {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let r = (hue2rgb(h + 1.0 / 3.0) * 255.0).round() as u8;
    let g = (hue2rgb(h) * 255.0).round() as u8;
    let b = (hue2rgb(h - 1.0 / 3.0) * 255.0).round() as u8;
    (r, g, b)
}

fn srgb_to_linear(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(r: u8, g: u8, b: u8) -> f64 {
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

pub fn contrast_ratio(c1: (u8, u8, u8), c2: (u8, u8, u8)) -> f64 {
    let l1 = relative_luminance(c1.0, c1.1, c1.2);
    let l2 = relative_luminance(c2.0, c2.1, c2.2);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn tuple_to_rgba((r, g, b): (u8, u8, u8)) -> Rgba {
    rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
}

/// Derives accent tokens from any seed RGB with WCAG AA contrast (>= 4.7:1).
pub fn derive_accent_tokens(
    seed: (u8, u8, u8),
    is_light: bool,
) -> (Rgba, Rgba, Rgba, Rgba, Rgba, Rgba, Rgba) {
    let (h, raw_s, _) = rgb_to_hsl(seed.0, seed.1, seed.2);
    let is_neutral = raw_s < 0.08;
    let sat = if is_neutral {
        0.04
    } else {
        raw_s.clamp(0.50, 0.88)
    };

    if !is_light {
        let on_primary = hsl_to_rgb(h, (sat * 0.85).min(0.75), 0.13);
        let mut p_l = 0.78f32;
        let mut primary = hsl_to_rgb(h, (sat * 0.90).min(0.84), p_l);
        while contrast_ratio(primary, on_primary) < 7.0 && p_l < 0.90 {
            p_l += 0.02;
            primary = hsl_to_rgb(h, (sat * 0.90).min(0.84), p_l);
        }
        let primary_hover = hsl_to_rgb(h, (sat * 0.88).min(0.84), (p_l + 0.06).min(0.93));
        let primary_active = hsl_to_rgb(h, (sat * 0.90).min(0.84), (p_l - 0.06).max(0.66));

        let mut c_l = 0.21f32;
        let mut container = hsl_to_rgb(h, (sat * 0.85).min(0.78), c_l);
        let on_container = hsl_to_rgb(h, (sat * 0.90).min(0.88), 0.91);
        while contrast_ratio(container, on_container) < 7.5 && c_l > 0.12 {
            c_l -= 0.02;
            container = hsl_to_rgb(h, (sat * 0.85).min(0.78), c_l);
        }
        let mut ch_l = (c_l + 0.055).min(0.30);
        let mut container_hover = hsl_to_rgb(h, (sat * 0.85).min(0.78), ch_l);
        while contrast_ratio(container_hover, on_container) < 5.5 && ch_l > c_l {
            ch_l -= 0.015;
            container_hover = hsl_to_rgb(h, (sat * 0.85).min(0.78), ch_l);
        }

        (
            tuple_to_rgba(primary),
            tuple_to_rgba(primary_hover),
            tuple_to_rgba(primary_active),
            tuple_to_rgba(on_primary),
            tuple_to_rgba(container),
            tuple_to_rgba(container_hover),
            tuple_to_rgba(on_container),
        )
    } else {
        let on_primary = (255u8, 255u8, 255u8);
        let mut p_l = 0.44f32;
        let mut primary = hsl_to_rgb(h, sat.clamp(0.04, 0.88), p_l);
        while contrast_ratio(primary, on_primary) < 4.75 && p_l > 0.16 {
            p_l -= 0.015;
            primary = hsl_to_rgb(h, sat.clamp(0.04, 0.88), p_l);
        }
        let primary_hover = hsl_to_rgb(h, sat.clamp(0.04, 0.88), (p_l - 0.06).max(0.12));
        let primary_active = hsl_to_rgb(h, sat.clamp(0.04, 0.88), (p_l - 0.10).max(0.09));

        let container = hsl_to_rgb(h, (sat * 0.92).min(0.88), 0.90);
        let container_hover = hsl_to_rgb(h, (sat * 0.92).min(0.88), 0.84);
        let on_container = hsl_to_rgb(h, (sat * 0.90).min(0.85), 0.16);

        (
            tuple_to_rgba(primary),
            tuple_to_rgba(primary_hover),
            tuple_to_rgba(primary_active),
            tuple_to_rgba(on_primary),
            tuple_to_rgba(container),
            tuple_to_rgba(container_hover),
            tuple_to_rgba(on_container),
        )
    }
}

pub fn derive_secondary_tokens(seed: (u8, u8, u8), is_light: bool) -> (Rgba, Rgba, Rgba) {
    let (h, raw_s, _) = rgb_to_hsl(seed.0, seed.1, seed.2);
    let sat = if raw_s < 0.08 {
        0.03
    } else {
        (raw_s * 0.28).clamp(0.14, 0.28)
    };
    if !is_light {
        let mut l = 0.23f32;
        let mut bg = hsl_to_rgb(h, sat, l);
        let fg = hsl_to_rgb(h, (sat * 1.4).min(0.45), 0.90);
        while contrast_ratio(bg, fg) < 7.0 && l > 0.14 {
            l -= 0.015;
            bg = hsl_to_rgb(h, sat, l);
        }
        let hover = hsl_to_rgb(h, sat, (l + 0.055).min(0.32));
        (tuple_to_rgba(bg), tuple_to_rgba(hover), tuple_to_rgba(fg))
    } else {
        let bg = hsl_to_rgb(h, (sat * 1.35).min(0.38), 0.91);
        let hover = hsl_to_rgb(h, (sat * 1.35).min(0.38), 0.85);
        let fg = hsl_to_rgb(h, (sat * 1.5).min(0.42), 0.16);
        (tuple_to_rgba(bg), tuple_to_rgba(hover), tuple_to_rgba(fg))
    }
}

fn derive_surface_ladder(
    seed: (u8, u8, u8),
    mode: ThemeMode,
) -> (Rgba, Rgba, Rgba, Rgba, Rgba, Rgba, Rgba) {
    let (h, raw_s, _) = rgb_to_hsl(seed.0, seed.1, seed.2);
    let tint_s = if raw_s < 0.08 { 0.02 } else { 0.14 };
    match mode {
        ThemeMode::OledBlack => (
            rgb(0x000000),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.055)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.085)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.125)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.165)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.48)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.165)),
        ),
        ThemeMode::Dark => (
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.075)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.105)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.135)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.175)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s, 0.215)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.85, 0.56)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.85, 0.23)),
        ),
        ThemeMode::Light => (
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.975)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.945)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.915)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.885)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.9, 0.845)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.85, 0.45)),
            tuple_to_rgba(hsl_to_rgb(h, tint_s * 0.85, 0.80)),
        ),
    }
}

impl OledM3 {
    pub fn from_appearance(app: &AppearanceSettings) -> Self {
        let scale = app.scale.factor();
        let compact = app.density == UiDensity::Compact;
        let is_light = app.theme == ThemeMode::Light;

        let seed = parse_hex_rgb(&app.accent_hex).unwrap_or((0x1a, 0x73, 0xe8));
        let (
            primary,
            primary_hover,
            primary_active,
            on_primary,
            primary_container,
            primary_container_hover,
            on_primary_container,
        ) = derive_accent_tokens(seed, is_light);
        let (secondary_container, secondary_container_hover, on_secondary_container) =
            derive_secondary_tokens(seed, is_light);
        let (bg_oled, surface_low, surface_card, surface_high, surface_hover, outline, outline_subtle) =
            derive_surface_ladder(seed, app.theme);

        match app.theme {
            ThemeMode::OledBlack => Self {
                is_light: false,
                scale,
                compact,
                bg_oled,
                surface_low,
                surface_card,
                surface_high,
                surface_hover,
                stage_bg: rgb(0x000000),
                overlay_scrim: rgba(0x000000d4),

                on_surface: rgb(0xf3f5f8),
                on_surface_variant: rgb(0xc4cbd6),
                on_surface_muted: rgb(0xa3adbc),

                outline,
                outline_subtle,

                primary,
                primary_hover,
                primary_active,
                on_primary,
                primary_container,
                primary_container_hover,
                on_primary_container,

                secondary_container,
                secondary_container_hover,
                on_secondary_container,

                record: rgb(0xd93025),
                record_hover: rgb(0xe84c42),
                on_record: rgb(0xffffff),
                record_container: rgb(0x3c1110),
                on_record_container: rgb(0xfad2cf),

                amber: rgb(0xf9ab00),
                amber_hover: rgb(0xfce08a),
                on_amber: rgb(0x241600),
                amber_container: rgb(0x362400),
                on_amber_container: rgb(0xfeefc3),

                green: rgb(0x81c995),
                green_container: rgb(0x0f2f1c),
                on_green_container: rgb(0xc4eed0),
            },
            ThemeMode::Dark => Self {
                is_light: false,
                scale,
                compact,
                bg_oled,
                surface_low,
                surface_card,
                surface_high,
                surface_hover,
                stage_bg: rgb(0x090a0d),
                overlay_scrim: rgba(0x000000cc),

                on_surface: rgb(0xf1f3f4),
                on_surface_variant: rgb(0xc2c8d2),
                on_surface_muted: rgb(0xa6afbc),

                outline,
                outline_subtle,

                primary,
                primary_hover,
                primary_active,
                on_primary,
                primary_container,
                primary_container_hover,
                on_primary_container,

                secondary_container,
                secondary_container_hover,
                on_secondary_container,

                record: rgb(0xd93025),
                record_hover: rgb(0xe84c42),
                on_record: rgb(0xffffff),
                record_container: rgb(0x3c1110),
                on_record_container: rgb(0xfad2cf),

                amber: rgb(0xf9ab00),
                amber_hover: rgb(0xfce08a),
                on_amber: rgb(0x241600),
                amber_container: rgb(0x362400),
                on_amber_container: rgb(0xfeefc3),

                green: rgb(0x81c995),
                green_container: rgb(0x0f2f1c),
                on_green_container: rgb(0xc4eed0),
            },
            ThemeMode::Light => Self {
                is_light: true,
                scale,
                compact,
                bg_oled,
                surface_low,
                surface_card,
                surface_high,
                surface_hover,
                stage_bg: rgb(0x0d0f14),
                overlay_scrim: rgba(0x000000cc),

                on_surface: rgb(0x181a1f),
                on_surface_variant: rgb(0x424752),
                on_surface_muted: rgb(0x555c69),

                outline,
                outline_subtle,

                primary,
                primary_hover,
                primary_active,
                on_primary,
                primary_container,
                primary_container_hover,
                on_primary_container,

                secondary_container,
                secondary_container_hover,
                on_secondary_container,

                record: rgb(0xc5221f),
                record_hover: rgb(0xa50e0e),
                on_record: rgb(0xffffff),
                record_container: rgb(0xfad2cf),
                on_record_container: rgb(0x410e0b),

                amber: rgb(0xf9ab00),
                amber_hover: rgb(0xe09900),
                on_amber: rgb(0x241600),
                amber_container: rgb(0xfef0c7),
                on_amber_container: rgb(0x4e2f00),

                green: rgb(0x137333),
                green_container: rgb(0xd7f5e1),
                on_green_container: rgb(0x073b1a),
            },
        }
    }

    #[inline]
    pub fn s(self, val: f32) -> Pixels {
        px((val * self.scale).round())
    }

    #[inline]
    pub fn icon(self, val: f32) -> f32 {
        (val * self.scale).round()
    }

    #[inline]
    pub fn pad(self, normal: f32) -> Pixels {
        let d = if self.compact { 0.72 } else { 1.0 };
        px((normal * self.scale * d).round())
    }

    #[inline]
    pub fn gap(self, normal: f32) -> Pixels {
        let d = if self.compact { 0.75 } else { 1.0 };
        px((normal * self.scale * d).round())
    }
}

pub const FONT_MONO: &str = "monospace";

pub fn build_hue_spectrum_image(width: u32, height: u32) -> Arc<RenderImage> {
    let w = width.max(64);
    let h = height.max(12);
    let r = h as f32 * 0.5;
    let mut bgra = vec![0u8; (w * h * 4) as usize];

    for y in 0..h {
        let py = y as f32 + 0.5;
        let dy = (py - r).abs();
        for x in 0..w {
            let px_x = x as f32 + 0.5;
            let dx = if px_x < r {
                r - px_x
            } else if px_x > (w as f32 - r) {
                px_x - (w as f32 - r)
            } else {
                0.0
            };
            let dist = (dx * dx + dy * dy).sqrt() - (r - 0.5);
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            let a_u8 = (alpha * 255.0).round() as u8;
            if a_u8 == 0 {
                continue;
            }
            let hue = (x as f32 / (w - 1).max(1) as f32) * 360.0;
            let (rc, gc, bc) = hsl_to_rgb(hue, 0.86, 0.54);
            // GPUI RenderImage expects premultiplied BGRA8.
            let off = ((y * w + x) * 4) as usize;
            bgra[off] = ((bc as u16 * a_u8 as u16) / 255) as u8;
            bgra[off + 1] = ((gc as u16 * a_u8 as u16) / 255) as u8;
            bgra[off + 2] = ((rc as u16 * a_u8 as u16) / 255) as u8;
            bgra[off + 3] = a_u8;
        }
    }

    let img = RgbaImage::from_raw(w, h, bgra).expect("valid spectrum buffer");
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_to_u8(c: Rgba) -> (u8, u8, u8) {
        (
            (c.r * 255.0).round() as u8,
            (c.g * 255.0).round() as u8,
            (c.b * 255.0).round() as u8,
        )
    }

    #[test]
    fn every_hue_passes_wcag_aa_in_both_light_and_dark() {
        for deg in (0..360).step_by(10) {
            let seed = hsl_to_rgb(deg as f32, 0.85, 0.52);
            for is_light in [false, true] {
                let (pri, hov, _, on_pri, cont, cont_hov, on_cont) =
                    derive_accent_tokens(seed, is_light);
                let r_pri = contrast_ratio(rgba_to_u8(pri), rgba_to_u8(on_pri));
                let r_hov = contrast_ratio(rgba_to_u8(hov), rgba_to_u8(on_pri));
                let r_cont = contrast_ratio(rgba_to_u8(cont), rgba_to_u8(on_cont));
                let r_cont_hov = contrast_ratio(rgba_to_u8(cont_hov), rgba_to_u8(on_cont));
                assert!(
                    r_pri >= 4.5,
                    "Hue {deg} light={is_light} primary contrast {r_pri:.2} < 4.5"
                );
                assert!(
                    r_hov >= 4.5,
                    "Hue {deg} light={is_light} hover contrast {r_hov:.2} < 4.5"
                );
                assert!(
                    r_cont >= 7.0,
                    "Hue {deg} light={is_light} container contrast {r_cont:.2} < 7.0"
                );
                assert!(
                    r_cont_hov >= 5.0,
                    "Hue {deg} light={is_light} container_hover contrast {r_cont_hov:.2} < 5.0"
                );
                let (sec, sec_hov, on_sec) = derive_secondary_tokens(seed, is_light);
                let r_sec = contrast_ratio(rgba_to_u8(sec), rgba_to_u8(on_sec));
                let r_sec_hov = contrast_ratio(rgba_to_u8(sec_hov), rgba_to_u8(on_sec));
                assert!(
                    r_sec >= 7.0,
                    "Hue {deg} light={is_light} secondary contrast {r_sec:.2} < 7.0"
                );
                assert!(
                    r_sec_hov >= 5.0,
                    "Hue {deg} light={is_light} secondary_hover contrast {r_sec_hov:.2} < 5.0"
                );
            }
        }
    }

    #[test]
    fn all_preset_swatches_parse_and_pass_wcag() {
        for (name, hex) in ACCENT_SWATCHES {
            let seed = parse_hex_rgb(hex).expect("valid preset hex");
            for is_light in [false, true] {
                let (pri, _, _, on_pri, cont, cont_hov, on_cont) =
                    derive_accent_tokens(seed, is_light);
                assert!(
                    contrast_ratio(rgba_to_u8(pri), rgba_to_u8(on_pri)) >= 4.5,
                    "Swatch {name} light={is_light} failed primary contrast"
                );
                assert!(
                    contrast_ratio(rgba_to_u8(cont), rgba_to_u8(on_cont)) >= 7.0,
                    "Swatch {name} light={is_light} failed container contrast"
                );
                assert!(
                    contrast_ratio(rgba_to_u8(cont_hov), rgba_to_u8(on_cont)) >= 5.0,
                    "Swatch {name} light={is_light} failed container_hover contrast"
                );
            }
        }
    }
}
