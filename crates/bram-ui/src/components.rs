use iced::widget::{button, container, text, text_input};
use iced::{Background, Border, Color, Element};

use crate::theme::BramPalette;

pub fn primary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([8, 14])
        .style(|_, status| {
            let bg = match status {
                button::Status::Hovered => BramPalette::ACCENT_SECONDARY,
                _ => BramPalette::ACCENT_PRIMARY,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color::WHITE,
                border: Border {
                    radius: 10.0.into(),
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
        .padding([7, 12])
        .style(move |_, status| {
            let bg = if active {
                Color::from_rgba(1.0, 1.0, 1.0, 0.12)
            } else if matches!(status, button::Status::Hovered) {
                Color::from_rgba(1.0, 1.0, 1.0, 0.07)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.03)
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
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(on_press)
        .into()
}

pub fn danger_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([8, 14])
        .style(|_, _| button::Style {
            background: Some(Background::Color(BramPalette::STATUS_DANGER)),
            text_color: Color::WHITE,
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(on_press)
        .into()
}

pub fn lime_hero_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([8, 14])
        .style(|_, _| button::Style {
            background: Some(Background::Color(BramPalette::HERO_LIME)),
            text_color: BramPalette::HERO_LIME_TEXT,
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .on_press(on_press)
        .into()
}

pub fn panel_card<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    container(content)
        .padding(16)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_PANEL)),
            border: Border {
                radius: 8.0.into(),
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
        .padding(10)
        .size(14)
        .into()
}
