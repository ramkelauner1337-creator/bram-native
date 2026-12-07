use iced::widget::{button, container, text, text_input};
use iced::{Background, Border, Color, Element, Length};

use crate::theme::BramPalette;

pub fn primary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([9, 16])
        .style(|_, status| {
            let bg = match status {
                button::Status::Hovered => BramPalette::ACCENT_HOVER,
                _ => BramPalette::ACCENT_PRIMARY,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color::WHITE,
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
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
    button(text(label.into()).size(13))
        .padding([8, 12])
        .style(move |_, status| {
            let bg = if active {
                BramPalette::ACCENT_SOFT
            } else if matches!(status, button::Status::Hovered) {
                BramPalette::BG_ELEVATED
            } else {
                Color::TRANSPARENT
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: if active {
                    Color::WHITE
                } else {
                    BramPalette::TEXT_PRIMARY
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

pub fn danger_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([9, 16])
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

pub fn lime_hero_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([9, 16])
        .style(|_, _| button::Style {
            background: Some(Background::Color(BramPalette::HERO_LIME)),
            text_color: BramPalette::HERO_LIME_TEXT,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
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
    button(text(icon).size(14))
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
            ..Default::default()
        })
        .into()
}

pub fn status_pill<'a, M: 'a>(label: impl Into<String>, color: Color) -> Element<'a, M> {
    container(text(label.into()).size(11).color(color))
        .padding([4, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                color.r, color.g, color.b, 0.14,
            ))),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: Color::from_rgba(color.r, color.g, color.b, 0.35),
            },
            ..Default::default()
        })
        .into()
}

pub fn avatar_badge<'a, M: 'a>(initials: impl Into<String>, accent: Color) -> Element<'a, M> {
    container(text(initials.into()).size(13).color(Color::WHITE))
        .width(34)
        .height(34)
        .center_x(34)
        .center_y(34)
        .style(move |_| container::Style {
            background: Some(Background::Color(accent)),
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        })
        .into()
}

pub fn styled_input<'a, M: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    text_input(placeholder, value)
        .on_input(on_input)
        .padding([10, 12])
        .size(14)
        .into()
}
