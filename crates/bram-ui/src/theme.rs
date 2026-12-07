use iced::Color;

/// FACEIT Desktop + Discord Tactical Dark Palette for Bram Native.
pub struct BramPalette;

impl BramPalette {
    // Structural depth (void -> canvas -> surface -> elevated -> hover)
    pub const BG_VOID: Color = Color::from_rgb(
        0x0B as f32 / 255.0,
        0x0C as f32 / 255.0,
        0x0E as f32 / 255.0,
    );
    pub const BG_APP: Color = Color::from_rgb(
        0x10 as f32 / 255.0,
        0x12 as f32 / 255.0,
        0x15 as f32 / 255.0,
    );
    pub const BG_SIDEBAR: Color = Color::from_rgb(
        0x13 as f32 / 255.0,
        0x15 as f32 / 255.0,
        0x19 as f32 / 255.0,
    );
    pub const BG_PANEL: Color = Color::from_rgb(
        0x18 as f32 / 255.0,
        0x1B as f32 / 255.0,
        0x20 as f32 / 255.0,
    );
    pub const BG_ELEVATED: Color = Color::from_rgb(
        0x1E as f32 / 255.0,
        0x22 as f32 / 255.0,
        0x29 as f32 / 255.0,
    );
    pub const BG_GLASS_STRONG: Color = Color::from_rgb(
        0x0F as f32 / 255.0,
        0x11 as f32 / 255.0,
        0x14 as f32 / 255.0,
    );
    pub const BG_HERO: Color = Color::from_rgb(
        0x16 as f32 / 255.0,
        0x13 as f32 / 255.0,
        0x12 as f32 / 255.0,
    );

    // FACEIT Esports Orange + Bram Tactical Lime
    pub const ACCENT_PRIMARY: Color = Color::from_rgb(
        0xFF as f32 / 255.0,
        0x55 as f32 / 255.0,
        0x00 as f32 / 255.0,
    );
    pub const ACCENT_HOVER: Color = Color::from_rgb(
        0xFF as f32 / 255.0,
        0x6E as f32 / 255.0,
        0x24 as f32 / 255.0,
    );
    pub const ACCENT_SOFT: Color = Color::from_rgba(1.0, 0x55 as f32 / 255.0, 0.0, 0.14);
    pub const HERO_LIME: Color = Color::from_rgb(
        0xCE as f32 / 255.0,
        0xF3 as f32 / 255.0,
        0x59 as f32 / 255.0,
    );
    pub const HERO_LIME_TEXT: Color = Color::from_rgb(
        0x0E as f32 / 255.0,
        0x12 as f32 / 255.0,
        0x06 as f32 / 255.0,
    );
    pub const CARD_INK: Color = Color::from_rgb(
        0xFF as f32 / 255.0,
        0x9B as f32 / 255.0,
        0x54 as f32 / 255.0,
    );

    // Typography & Borders
    pub const TEXT_PRIMARY: Color = Color::from_rgb(
        0xE6 as f32 / 255.0,
        0xEA as f32 / 255.0,
        0xF0 as f32 / 255.0,
    );
    pub const TEXT_MUTED: Color = Color::from_rgb(
        0x8B as f32 / 255.0,
        0x94 as f32 / 255.0,
        0x9E as f32 / 255.0,
    );
    pub const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.07);
    pub const BORDER_ACCENT: Color = Color::from_rgba(1.0, 0x55 as f32 / 255.0, 0.0, 0.45);

    // Semantic Status (Discord-grade)
    pub const STATUS_ONLINE: Color = Color::from_rgb(
        0x23 as f32 / 255.0,
        0xA5 as f32 / 255.0,
        0x5A as f32 / 255.0,
    );
    pub const STATUS_IDLE: Color = Color::from_rgb(
        0xF0 as f32 / 255.0,
        0xB2 as f32 / 255.0,
        0x32 as f32 / 255.0,
    );
    pub const STATUS_DANGER: Color = Color::from_rgb(
        0xF2 as f32 / 255.0,
        0x3F as f32 / 255.0,
        0x43 as f32 / 255.0,
    );
}
