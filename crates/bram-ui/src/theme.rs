use iced::Color;

/// Discord + FACEIT Unified Tactical Dark Palette (zero color clash).
pub struct BramPalette;

impl BramPalette {
    // 5-tier dark elevation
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
    pub const BG_INPUT: Color = Color::from_rgb(
        0x0D as f32 / 255.0,
        0x0F as f32 / 255.0,
        0x12 as f32 / 255.0,
    );
    pub const BG_GLASS_STRONG: Color = Color::from_rgb(
        0x0E as f32 / 255.0,
        0x10 as f32 / 255.0,
        0x13 as f32 / 255.0,
    );

    // Single Brand Accent (FACEIT Warm Esports Orange)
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
    pub const ACCENT_DEEP: Color = Color::from_rgb(
        0xC9 as f32 / 255.0,
        0x3D as f32 / 255.0,
        0x00 as f32 / 255.0,
    );
    pub const ACCENT_SOFT: Color = Color::from_rgba(1.0, 0x55 as f32 / 255.0, 0.0, 0.14);
    pub const CARD_INK: Color = Color::from_rgb(
        0xFF as f32 / 255.0,
        0x92 as f32 / 255.0,
        0x4D as f32 / 255.0,
    );

    // Typography & Hairline Borders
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
    pub const TEXT_DIM: Color = Color::from_rgb(
        0x63 as f32 / 255.0,
        0x6B as f32 / 255.0,
        0x75 as f32 / 255.0,
    );
    pub const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.06);
    pub const BORDER_ACCENT: Color = Color::from_rgba(1.0, 0x55 as f32 / 255.0, 0.0, 0.48);

    // Strict Semantic Statuses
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
