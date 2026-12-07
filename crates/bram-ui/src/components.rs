use iced::font::{Font, Weight};
use iced::gradient;
use iced::widget::{Space, button, column, container, row, stack, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length, Radians, Shadow, Vector};

use crate::icons;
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

pub fn nav_item<'a, M: Clone + 'a>(
    icon: Element<'a, M>,
    label: impl Into<String>,
    active: bool,
    on_press: M,
) -> Element<'a, M> {
    button(
        row![
            icon,
            text(label.into())
                .size(13)
                .font(if active { FONT_SEMIBOLD } else { Font::DEFAULT }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(move |_, status| {
        let bg = if active {
            BramPalette::ACCENT_SOFT
        } else if matches!(status, button::Status::Hovered) {
            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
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
                radius: 8.0.into(),
                width: if active { 1.0 } else { 0.0 },
                color: BramPalette::BORDER_ACCENT,
            },
            ..Default::default()
        }
    })
    .on_press(on_press)
    .into()
}

pub fn action_card<'a, M: Clone + 'a>(
    icon: Element<'a, M>,
    title: &'a str,
    subtitle: &'a str,
    glow_color: Color,
    on_press: M,
) -> Element<'a, M> {
    let art = container(stack![
        container(icon)
            .width(Length::Fill)
            .height(108)
            .center_x(Length::Fill)
            .center_y(108),
        container(icons::arrow_up_right(
            14.0,
            Color::from_rgba(1.0, 1.0, 1.0, 0.35)
        ))
        .width(Length::Fill)
        .height(108)
        .padding(10)
        .align_x(iced::alignment::Horizontal::Right)
        .align_y(iced::alignment::Vertical::Top),
    ])
    .width(Length::Fill)
    .height(108)
    .clip(true)
    .style(move |_| {
        let grad = gradient::Linear::new(Radians(2.4))
            .add_stop(0.0, Color::from_rgb(0.10, 0.10, 0.12))
            .add_stop(1.0, glow_color);
        container::Style {
            background: Some(Background::Gradient(grad.into())),
            border: Border {
                radius: iced::border::Radius {
                    top_left: 10.0,
                    top_right: 10.0,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
                ..Default::default()
            },
            ..Default::default()
        }
    });

    let body = container(
        column![
            text(title).size(15).font(FONT_BOLD).color(Color::WHITE),
            text(subtitle).size(12).color(BramPalette::TEXT_MUTED),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .padding([12, 16]);

    button(column![art, hairline(), body].width(Length::Fill))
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
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.28),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 16.0,
                },
                snap: false,
            }
        })
        .on_press(on_press)
        .into()
}

pub fn svg_icon_btn<'a, M: Clone + 'a>(
    icon: Element<'a, M>,
    size: f32,
    active: bool,
    danger: bool,
    circular: bool,
    on_press: M,
) -> Element<'a, M> {
    button(
        container(icon)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(size)
    .height(size)
    .padding(0)
    .style(move |_, status| {
        let bg = if danger {
            BramPalette::STATUS_DANGER
        } else if active {
            BramPalette::ACCENT_SOFT
        } else if matches!(status, button::Status::Hovered) {
            BramPalette::BG_ELEVATED
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.05)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::WHITE,
            border: Border {
                radius: if circular {
                    (size / 2.0).into()
                } else {
                    8.0.into()
                },
                width: 1.0,
                color: if danger {
                    BramPalette::STATUS_DANGER
                } else if active {
                    BramPalette::BORDER_ACCENT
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

pub fn hairline<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new().width(Length::Fill).height(1))
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BORDER_SUBTLE)),
            ..Default::default()
        })
        .into()
}

pub fn composer_input<'a, M: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    text_input(placeholder, value)
        .on_input(on_input)
        .padding([10, 6])
        .size(14)
        .style(|_, _| text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border {
                radius: 0.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            icon: BramPalette::TEXT_MUTED,
            placeholder: BramPalette::TEXT_DIM,
            value: BramPalette::TEXT_PRIMARY,
            selection: BramPalette::ACCENT_SOFT,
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
