use iced::font::{Font, Weight};
use iced::gradient;
use iced::widget::{Space, button, column, container, text, text_input};
use iced::{Background, Border, Color, Element, Length, Radians, Shadow, Vector};

use crate::theme::BramPalette;

pub const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

pub const FONT_SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

pub const FONT_MONO: Font = Font::MONOSPACE;

pub fn primary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13).font(FONT_BOLD))
        .padding([10, 18])
        .style(|_, status| {
            let (c1, c2) = match status {
                button::Status::Hovered => (BramPalette::ACCENT_HOVER, BramPalette::ACCENT_PRIMARY),
                _ => (BramPalette::ACCENT_PRIMARY, BramPalette::ACCENT_DEEP),
            };
            let grad = gradient::Linear::new(Radians(2.2))
                .add_stop(0.0, c1)
                .add_stop(1.0, c2);
            button::Style {
                background: Some(Background::Gradient(grad.into())),
                text_color: Color::WHITE,
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                shadow: Shadow {
                    color: Color::from_rgba(1.0, 0.33, 0.0, 0.28),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 14.0,
                },
                snap: false,
            }
        })
        .on_press(on_press)
        .into()
}

pub fn secondary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13).font(FONT_SEMIBOLD))
        .padding([10, 16])
        .style(|_, status| {
            let bg = match status {
                button::Status::Hovered => BramPalette::BG_ELEVATED,
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.06),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: BramPalette::TEXT_PRIMARY,
                border: Border {
                    radius: 8.0.into(),
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                },
                ..Default::default()
            }
        })
        .on_press(on_press)
        .into()
}

pub fn ghost_button<'a, M: Clone + 'a>(
    label: impl Into<String>,
    active: bool,
    on_press: M,
) -> Element<'a, M> {
    button(
        text(label.into())
            .size(13)
            .font(if active { FONT_SEMIBOLD } else { Font::DEFAULT }),
    )
    .width(Length::Fill)
    .padding([8, 12])
    .style(move |_, status| {
        let bg = if active {
            BramPalette::BG_ELEVATED
        } else if matches!(status, button::Status::Hovered) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.04)
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active {
                Color::WHITE
            } else {
                BramPalette::TEXT_MUTED
            },
            border: Border {
                radius: 7.0.into(),
                width: if active { 1.0 } else { 0.0 },
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        }
    })
    .on_press(on_press)
    .into()
}

pub fn danger_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13).font(FONT_BOLD))
        .padding([10, 18])
        .style(|_, _| button::Style {
            background: Some(Background::Color(BramPalette::STATUS_DANGER)),
            text_color: Color::WHITE,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(on_press)
        .into()
}

pub fn action_card<'a, M: Clone + 'a>(
    tag: &'a str,
    title: &'a str,
    subtitle: &'a str,
    accent: Color,
    on_press: M,
) -> Element<'a, M> {
    let top_bar =
        container(Space::new().width(Length::Fill).height(3)).style(move |_| container::Style {
            background: Some(Background::Color(accent)),
            ..Default::default()
        });

    let body = container(
        column![
            text(tag).size(11).font(FONT_MONO).color(accent),
            text(title).size(17).font(FONT_BOLD).color(Color::WHITE),
            text(subtitle).size(13).color(BramPalette::TEXT_MUTED),
        ]
        .spacing(6),
    )
    .width(Length::Fill)
    .padding(16);

    button(column![top_bar, body].width(Length::Fill))
        .width(Length::Fill)
        .padding(0)
        .style(|_, status| {
            let (bg, border_color) = match status {
                button::Status::Hovered => (BramPalette::BG_ELEVATED, BramPalette::BORDER_ACCENT),
                _ => (BramPalette::BG_PANEL, BramPalette::BORDER_SUBTLE),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: BramPalette::TEXT_PRIMARY,
                border: Border {
                    radius: 10.0.into(),
                    width: 1.0,
                    color: border_color,
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 16.0,
                },
                snap: false,
            }
        })
        .on_press(on_press)
        .into()
}

pub fn icon_pill<'a, M: Clone + 'a>(
    icon: &'a str,
    active: bool,
    danger: bool,
    on_press: M,
) -> Element<'a, M> {
    button(text(icon).size(13).font(FONT_BOLD))
        .width(34)
        .height(34)
        .style(move |_, status| {
            let bg = if danger {
                Color::from_rgba(0.95, 0.25, 0.26, 0.22)
            } else if active {
                BramPalette::ACCENT_SOFT
            } else if matches!(status, button::Status::Hovered) {
                BramPalette::BG_ELEVATED
            } else {
                BramPalette::BG_PANEL
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: if danger {
                    BramPalette::STATUS_DANGER
                } else if active {
                    BramPalette::ACCENT_PRIMARY
                } else {
                    BramPalette::TEXT_PRIMARY
                },
                border: Border {
                    radius: 8.0.into(),
                    width: 1.0,
                    color: if danger {
                        BramPalette::STATUS_DANGER
                    } else {
                        BramPalette::BORDER_SUBTLE
                    },
                },
                ..Default::default()
            }
        })
        .on_press(on_press)
        .into()
}

pub fn panel_card<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_PANEL)),
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.22),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
            snap: false,
            text_color: None,
        })
        .into()
}

pub fn status_pill<'a, M: 'a>(label: impl Into<String>, color: Color) -> Element<'a, M> {
    container(text(label.into()).size(11).font(FONT_MONO).color(color))
        .padding([4, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                color.r, color.g, color.b, 0.14,
            ))),
            border: Border {
                radius: 6.0.into(),
                width: 1.0,
                color: Color::from_rgba(color.r, color.g, color.b, 0.35),
            },
            ..Default::default()
        })
        .into()
}

pub fn avatar_badge<'a, M: 'a>(initials: impl Into<String>, accent: Color) -> Element<'a, M> {
    container(
        text(initials.into())
            .size(12)
            .font(FONT_BOLD)
            .color(Color::WHITE),
    )
    .width(34)
    .height(34)
    .center_x(34)
    .center_y(34)
    .style(move |_| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            radius: 9.0.into(),
            width: 1.0,
            color: BramPalette::BORDER_SUBTLE,
        },
        ..Default::default()
    })
    .into()
}

/// Custom dark `iced 0.14.0` `text_input::Style` with focus orange hairline border.
pub fn styled_input<'a, M: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    text_input(placeholder, value)
        .on_input(on_input)
        .padding([9, 12])
        .size(13)
        .style(|_, status| {
            let border_color = match status {
                text_input::Status::Focused { .. } => BramPalette::ACCENT_PRIMARY,
                text_input::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                _ => BramPalette::BORDER_SUBTLE,
            };
            text_input::Style {
                background: Background::Color(BramPalette::BG_INPUT),
                border: Border {
                    radius: 8.0.into(),
                    width: 1.0,
                    color: border_color,
                },
                icon: BramPalette::TEXT_MUTED,
                placeholder: BramPalette::TEXT_DIM,
                value: BramPalette::TEXT_PRIMARY,
                selection: BramPalette::ACCENT_SOFT,
            }
        })
        .into()
}
