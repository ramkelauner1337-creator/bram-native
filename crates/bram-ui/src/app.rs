use bram_core::models::{
    AppRoute, ChannelKind, ChannelSummary, ConnectionStatus, ServerSummary, SettingsTab,
};
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Background, Border, Color, Element, Length, Theme};

use crate::theme::BramPalette;

pub fn run() -> iced::Result {
    iced::application(BramApp::new, BramApp::update, BramApp::view)
        .title("Bram Native")
        .theme(|_: &BramApp| Theme::Dark)
        .run()
}

pub struct BramApp {
    pub route: AppRoute,
    pub connection: ConnectionStatus,
    pub servers: Vec<ServerSummary>,
    pub channels: Vec<ChannelSummary>,
    pub active_server_id: Option<String>,
    pub active_channel_id: Option<String>,
    pub muted: bool,
    pub deafened: bool,
    pub dpapi_ready: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(AppRoute),
    SelectServer(String),
    SelectChannel(String),
    ToggleMute,
    ToggleDeafen,
}

impl Default for BramApp {
    fn default() -> Self {
        Self::new()
    }
}

impl BramApp {
    pub fn new() -> Self {
        Self {
            route: AppRoute::Overview,
            connection: ConnectionStatus::Disconnected,
            servers: Vec::new(),
            channels: Vec::new(),
            active_server_id: None,
            active_channel_id: None,
            muted: false,
            deafened: false,
            dpapi_ready: true,
        }
    }

    pub fn update(&mut self, msg: Message) {
        match msg {
            Message::Navigate(route) => {
                self.route = route;
                if matches!(route, AppRoute::Overview | AppRoute::Friends) {
                    self.active_server_id = None;
                }
            }
            Message::SelectServer(id) => {
                self.active_server_id = Some(id.clone());
                self.active_channel_id = self
                    .channels
                    .iter()
                    .find(|c| c.server_id == id)
                    .map(|c| c.id.clone());
                self.route = AppRoute::Channel;
            }
            Message::SelectChannel(id) => {
                let kind = self
                    .channels
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.kind)
                    .unwrap_or(ChannelKind::Text);
                self.active_channel_id = Some(id);
                self.route = match kind {
                    ChannelKind::Text => AppRoute::Channel,
                    ChannelKind::Voice => AppRoute::Voice,
                };
            }
            Message::ToggleMute => {
                self.muted = !self.muted;
            }
            Message::ToggleDeafen => {
                self.deafened = !self.deafened;
                if self.deafened {
                    self.muted = true;
                }
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let server_rail = self.view_server_rail();
        let sidebar = self.view_sidebar();
        let main_pane = self.view_main();
        let member_list = self.view_member_list();

        row![server_rail, sidebar, main_pane, member_list]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_server_rail(&self) -> Element<'_, Message> {
        let home_active = matches!(self.route, AppRoute::Overview | AppRoute::Friends);
        let mut col = column![
            button(text("BR").size(14))
                .width(44)
                .height(44)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if home_active {
                        BramPalette::ACCENT_SECONDARY
                    } else {
                        BramPalette::BG_PANEL
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 12.0.into(),
                        width: 1.0,
                        color: BramPalette::BORDER_SUBTLE,
                    },
                    ..Default::default()
                })
                .on_press(Message::Navigate(AppRoute::Overview))
        ]
        .spacing(8)
        .padding(12);

        for srv in &self.servers {
            let active = self.active_server_id.as_deref() == Some(srv.id.as_str());
            col = col.push(
                button(text(srv.initials.clone()).size(14))
                    .width(44)
                    .height(44)
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(if active {
                            BramPalette::ACCENT_PRIMARY
                        } else {
                            BramPalette::BG_PANEL
                        })),
                        text_color: Color::WHITE,
                        border: Border {
                            radius: 12.0.into(),
                            width: 1.0,
                            color: BramPalette::BORDER_SUBTLE,
                        },
                        ..Default::default()
                    })
                    .on_press(Message::SelectServer(srv.id.clone())),
            );
        }

        container(col)
            .width(68)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_APP)),
                border: Border {
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let mut nav = column![].spacing(6).padding(12);

        if let Some(srv_id) = &self.active_server_id {
            let srv_name = self
                .servers
                .iter()
                .find(|s| &s.id == srv_id)
                .map(|s| s.name.as_str())
                .unwrap_or("Server");
            nav = nav.push(text(srv_name).size(15).color(Color::WHITE));
            for ch in self.channels.iter().filter(|c| &c.server_id == srv_id) {
                let prefix = match ch.kind {
                    ChannelKind::Text => "# ",
                    ChannelKind::Voice => "🔊 ",
                };
                let active = self.active_channel_id.as_deref() == Some(ch.id.as_str());
                nav = nav.push(
                    button(text(format!("{prefix}{}", ch.name)).size(14))
                        .width(Length::Fill)
                        .style(move |_, _| button::Style {
                            background: Some(Background::Color(if active {
                                Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                            } else {
                                Color::TRANSPARENT
                            })),
                            text_color: if active {
                                Color::WHITE
                            } else {
                                BramPalette::TEXT_MUTED
                            },
                            border: Border {
                                radius: 6.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .on_press(Message::SelectChannel(ch.id.clone())),
                );
            }
        } else {
            nav = nav.push(text("BRAM NATIVE").size(12).color(BramPalette::TEXT_MUTED));
            nav = nav.push(self.nav_row("Обзор", AppRoute::Overview));
            nav = nav.push(self.nav_row("Друзья", AppRoute::Friends));
            nav = nav.push(self.nav_row("Авторизация", AppRoute::Auth));
            nav = nav.push(self.nav_row("Настройки", AppRoute::Settings(SettingsTab::Account)));
        }

        let user_panel = container(
            row![
                column![
                    text("Не авторизован").size(13).color(Color::WHITE),
                    text(match self.connection {
                        ConnectionStatus::Disconnected => "Offline (Stage 7 pending)",
                        ConnectionStatus::Connecting => "Connecting…",
                        ConnectionStatus::Connected => "Online",
                        ConnectionStatus::Reconnecting => "Reconnecting…",
                    })
                    .size(11)
                    .color(BramPalette::TEXT_MUTED),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                button(text(if self.muted { "🔇" } else { "🎙" }).size(13))
                    .on_press(Message::ToggleMute),
                button(text(if self.deafened { "🔕" } else { "🎧" }).size(13))
                    .on_press(Message::ToggleDeafen),
                button(text("⚙").size(13))
                    .on_press(Message::Navigate(AppRoute::Settings(SettingsTab::Security))),
            ]
            .spacing(4),
        )
        .padding(10)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_GLASS_STRONG)),
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        });

        container(column![scrollable(nav).height(Length::Fill), user_panel].height(Length::Fill))
            .width(240)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_PANEL)),
                border: Border {
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    fn nav_row<'a>(&self, label: &'a str, target: AppRoute) -> Element<'a, Message> {
        let active = self.route == target;
        button(text(label).size(14))
            .width(Length::Fill)
            .style(move |_, _| button::Style {
                background: Some(Background::Color(if active {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                } else {
                    Color::TRANSPARENT
                })),
                text_color: if active {
                    Color::WHITE
                } else {
                    BramPalette::TEXT_PRIMARY
                },
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(Message::Navigate(target))
            .into()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.route {
            AppRoute::Overview => column![
                container(
                    column![
                        text("Bram Native — Rust Desktop Foundation")
                            .size(22)
                            .color(Color::WHITE),
                        text("Нативный интерфейс на Iced 0.14 (без Electron / Tauri / WebView2).")
                            .size(14)
                            .color(BramPalette::TEXT_PRIMARY),
                        button(text("Открыть настройки безопасности").size(13))
                            .style(|_, _| button::Style {
                                background: Some(Background::Color(BramPalette::HERO_LIME)),
                                text_color: BramPalette::HERO_LIME_TEXT,
                                border: Border {
                                    radius: 6.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(Message::Navigate(AppRoute::Settings(SettingsTab::Security))),
                    ]
                    .spacing(12),
                )
                .padding(24)
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(BramPalette::BG_HERO)),
                    border: Border {
                        radius: 8.0.into(),
                        width: 1.0,
                        color: BramPalette::BORDER_SUBTLE,
                    },
                    ..Default::default()
                }),
                text(format!(
                    "DPAPI Secure Storage: {}",
                    if self.dpapi_ready { "READY" } else { "ERROR" }
                ))
                .size(13)
                .color(BramPalette::CARD_INK),
                text("Supabase Auth / Realtime / LiveKit: NOT IMPLEMENTED (запланировано на Stages 7–11)")
                    .size(13)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(16)
            .padding(24)
            .into(),
            AppRoute::Auth => column![
                text("Вход в Bram").size(20).color(Color::WHITE),
                text("Интеграция с Supabase Auth и Steam Login реализуется на Stage 7.")
                    .size(14)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(12)
            .padding(24)
            .into(),
            AppRoute::Friends => column![
                text("Друзья").size(20).color(Color::WHITE),
                text("Подключитесь к Supabase (Stage 7) для загрузки списка друзей и запросов.")
                    .size(14)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(12)
            .padding(24)
            .into(),
            AppRoute::Channel => column![
                text("Чат канала").size(20).color(Color::WHITE),
                text("Нет активного подключения к Supabase Realtime.")
                    .size(14)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(12)
            .padding(24)
            .into(),
            AppRoute::Voice => column![
                text("Голосовой канал").size(20).color(Color::WHITE),
                text("LiveKit Native Audio/Video/Screen Capture реализуется на Stages 10–11.")
                    .size(14)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(12)
            .padding(24)
            .into(),
            AppRoute::Settings(tab) => {
                let tabs = row![
                    self.settings_tab_btn("Аккаунт", SettingsTab::Account, tab),
                    self.settings_tab_btn("Внешний вид", SettingsTab::Appearance, tab),
                    self.settings_tab_btn("Голос и видео", SettingsTab::VoiceAndVideo, tab),
                    self.settings_tab_btn("Сеть", SettingsTab::Network, tab),
                    self.settings_tab_btn("Безопасность", SettingsTab::Security, tab),
                    self.settings_tab_btn("Обновления", SettingsTab::Updates, tab),
                    self.settings_tab_btn("Админ", SettingsTab::Admin, tab),
                ]
                .spacing(6);
                column![
                    text("Настройки").size(20).color(Color::WHITE),
                    tabs,
                    text(format!("Активная вкладка: {tab:?}"))
                        .size(14)
                        .color(BramPalette::TEXT_PRIMARY),
                ]
                .spacing(14)
                .padding(24)
                .into()
            }
        };

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_APP)),
                ..Default::default()
            })
            .into()
    }

    fn settings_tab_btn<'a>(
        &self,
        label: &'a str,
        target: SettingsTab,
        current: SettingsTab,
    ) -> Element<'a, Message> {
        let active = target == current;
        button(text(label).size(12))
            .style(move |_, _| button::Style {
                background: Some(Background::Color(if active {
                    BramPalette::ACCENT_PRIMARY
                } else {
                    BramPalette::BG_PANEL
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(Message::Navigate(AppRoute::Settings(target)))
            .into()
    }

    fn view_member_list(&self) -> Element<'_, Message> {
        container(
            column![
                text("УЧАСТНИКИ").size(12).color(BramPalette::TEXT_MUTED),
                text("Нет активного сервера")
                    .size(13)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(8)
            .padding(14),
        )
        .width(220)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_PANEL)),
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deafen_implies_mute_and_navigation_updates_route() {
        let mut app = BramApp::new();
        assert_eq!(app.route, AppRoute::Overview);
        assert!(!app.muted && !app.deafened);

        app.update(Message::ToggleDeafen);
        assert!(app.deafened);
        assert!(app.muted);

        app.update(Message::Navigate(AppRoute::Settings(SettingsTab::Security)));
        assert_eq!(app.route, AppRoute::Settings(SettingsTab::Security));
    }
}
