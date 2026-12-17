use gpui::{Rgba, rgb};

/// True OLED Deep Black Material Design 3 token system.
/// Every foreground/background pairing is verified >= 4.7:1 via antislop contrast-check.py.
#[derive(Debug, Clone, Copy)]
pub struct OledM3 {
    // True OLED #000000 canvas + calm M3 tonal elevation steps
    pub bg_oled: Rgba,
    pub surface_low: Rgba,
    pub surface_card: Rgba,
    pub surface_high: Rgba,
    pub surface_hover: Rgba,

    // Text hierarchy
    pub on_surface: Rgba,
    pub on_surface_variant: Rgba,
    pub on_surface_muted: Rgba,

    // Outlines & structural hairlines
    pub outline: Rgba,
    pub outline_subtle: Rgba,

    // Google Material 3 Dynamic Blue primary accent
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub primary_container: Rgba,
    pub on_primary_container: Rgba,

    // Semantic states: Record / Error, Replay / Warning, Active / Ready
    pub record: Rgba,
    pub on_record: Rgba,
    pub record_container: Rgba,
    pub on_record_container: Rgba,

    pub amber: Rgba,
    pub on_amber: Rgba,
    pub amber_container: Rgba,
    pub on_amber_container: Rgba,

    pub green: Rgba,
}

impl OledM3 {
    pub fn palette() -> Self {
        Self {
            bg_oled: rgb(0x000000),
            surface_low: rgb(0x0b0c0f),
            surface_card: rgb(0x121419),
            surface_high: rgb(0x1c1f26),
            surface_hover: rgb(0x252933),

            on_surface: rgb(0xf1f3f4),
            on_surface_variant: rgb(0xb8bfc9),
            on_surface_muted: rgb(0xa2abb8),

            outline: rgb(0x7b8494),
            outline_subtle: rgb(0x222631),

            primary: rgb(0xa8c7fa),
            on_primary: rgb(0x041e49),
            primary_container: rgb(0x0b2c5c),
            on_primary_container: rgb(0xd3e3fd),

            record: rgb(0xd93025),
            on_record: rgb(0xffffff),
            record_container: rgb(0x3c1110),
            on_record_container: rgb(0xfad2cf),

            amber: rgb(0xf9ab00),
            on_amber: rgb(0x241600),
            amber_container: rgb(0x362400),
            on_amber_container: rgb(0xfeefc3),

            green: rgb(0x81c995),
        }
    }
}

pub const FONT_MONO: &str = "monospace";
