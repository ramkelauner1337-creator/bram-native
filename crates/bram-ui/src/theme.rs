use iced::Color;

/// Exact visual theme tokens audited from Bram Electron 0.1.3 (`src/index.css`).
pub struct BramPalette;

impl BramPalette {
    pub const BG_APP: Color = Color::from_rgb(
        0x11 as f32 / 255.0,
        0x12 as f32 / 255.0,
        0x12 as f32 / 255.0,
    );
    pub const BG_PANEL: Color = Color::from_rgb(
        0x19 as f32 / 255.0,
        0x1a as f32 / 255.0,
        0x19 as f32 / 255.0,
    );
    pub const BG_GLASS_STRONG: Color = Color::from_rgb(
        0x16 as f32 / 255.0,
        0x17 as f32 / 255.0,
        0x16 as f32 / 255.0,
    );
    pub const BG_HERO: Color = Color::from_rgb(
        0x11 as f32 / 255.0,
        0x1a as f32 / 255.0,
        0x0a as f32 / 255.0,
    );

    pub const ACCENT_PRIMARY: Color = Color::from_rgb(
        0xa6 as f32 / 255.0,
        0x36 as f32 / 255.0,
        0x0a as f32 / 255.0,
    );
    pub const ACCENT_SECONDARY: Color = Color::from_rgb(
        0xb4 as f32 / 255.0,
        0x48 as f32 / 255.0,
        0x14 as f32 / 255.0,
    );
    pub const HERO_LIME: Color = Color::from_rgb(
        0xce as f32 / 255.0,
        0xf3 as f32 / 255.0,
        0x59 as f32 / 255.0,
    );
    pub const HERO_LIME_TEXT: Color = Color::from_rgb(
        0x14 as f32 / 255.0,
        0x19 as f32 / 255.0,
        0x06 as f32 / 255.0,
    );
    pub const CARD_INK: Color = Color::from_rgb(
        0xf2 as f32 / 255.0,
        0xa0 as f32 / 255.0,
        0x67 as f32 / 255.0,
    );

    pub const TEXT_PRIMARY: Color = Color::from_rgb(
        0xe2 as f32 / 255.0,
        0xe8 as f32 / 255.0,
        0xf0 as f32 / 255.0,
    );
    pub const TEXT_MUTED: Color = Color::from_rgb(
        0x94 as f32 / 255.0,
        0xa3 as f32 / 255.0,
        0xb8 as f32 / 255.0,
    );
    pub const BORDER_SUBTLE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.08);
    pub const STATUS_ONLINE: Color = Color::from_rgb(
        0x22 as f32 / 255.0,
        0xc5 as f32 / 255.0,
        0x5e as f32 / 255.0,
    );
    pub const STATUS_DANGER: Color = Color::from_rgb(
        0xf4 as f32 / 255.0,
        0x3f as f32 / 255.0,
        0x5e as f32 / 255.0,
    );
}
