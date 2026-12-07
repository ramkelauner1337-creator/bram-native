use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Background, Border, Color, Element, Length, Theme};

fn main() -> iced::Result {
    iced::application(BenchApp::new, BenchApp::update, BenchApp::view)
        .title("Bram UI Bench — Iced")
        .theme(|_: &BenchApp| Theme::Dark)
        .run()
}

struct BenchApp {
    active_server: usize,
    active_channel: usize,
    muted: bool,
    deafened: bool,
    messages: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
enum Message {
    SelectServer(usize),
    SelectChannel(usize),
    ToggleMute,
    ToggleDeafen,
}

impl BenchApp {
    fn new() -> Self {
        let messages = (0..200)
            .map(|i| {
                (
                    format!("User{}", (i % 12) + 1),
                    format!("Synthetic benchmark message #{i} — testing scrolling, typography, and layout."),
                )
            })
            .collect();
        Self {
            active_server: 0,
            active_channel: 0,
            muted: false,
            deafened: false,
            messages,
        }
    }

    fn update(&mut self, msg: Message) {
        match msg {
            Message::SelectServer(s) => self.active_server = s,
            Message::SelectChannel(c) => self.active_channel = c,
            Message::ToggleMute => self.muted = !self.muted,
            Message::ToggleDeafen => self.deafened = !self.deafened,
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let bg_app = Color::from_rgb8(0x11, 0x12, 0x12);
        let bg_panel = Color::from_rgb8(0x19, 0x1a, 0x19);
        let accent = Color::from_rgb8(0xb4, 0x48, 0x14);
        let text_muted = Color::from_rgb8(0x94, 0xa3, 0xb8);

        // 1. Server Rail
        let mut rail = column![].spacing(8).padding(10);
        for i in 0..8 {
            let active = i == self.active_server;
            let btn = button(text(format!("S{}", i + 1)).size(14))
                .width(44)
                .height(44)
                .style(move |_theme, _status| button::Style {
                    background: Some(Background::Color(if active { accent } else { bg_panel })),
                    text_color: Color::WHITE,
                    border: Border { radius: 12.0.into(), ..Default::default() },
                    ..Default::default()
                })
                .on_press(Message::SelectServer(i));
            rail = rail.push(btn);
        }
        let server_rail = container(rail)
            .width(68)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(bg_app)),
                ..Default::default()
            });

        // 2. Channel Sidebar + Bottom Voice/User Panel
        let mut channels = column![text(format!("Server {}", self.active_server + 1)).size(16)]
            .spacing(6)
            .padding(12);
        for c in 0..10 {
            let active = c == self.active_channel;
            let label = if c < 7 { format!("# channel-{}", c + 1) } else { format!("🔊 voice-{}", c - 6) };
            channels = channels.push(
                button(text(label).size(14))
                    .width(Length::Fill)
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(if active {
                            Color::from_rgba8(255, 255, 255, 0.1)
                        } else {
                            Color::TRANSPARENT
                        })),
                        text_color: if active { Color::WHITE } else { text_muted },
                        border: Border { radius: 6.0.into(), ..Default::default() },
                        ..Default::default()
                    })
                    .on_press(Message::SelectChannel(c)),
            );
        }
        let user_panel = container(
            row![
                text("BramUser").size(13),
                Space::new().width(Length::Fill),
                button(text(if self.muted { "Unmute" } else { "Mute" }).size(12)).on_press(Message::ToggleMute),
                button(text(if self.deafened { "Undeaf" } else { "Deaf" }).size(12)).on_press(Message::ToggleDeafen),
            ]
            .spacing(6),
        )
        .padding(10)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgb8(0x16, 0x17, 0x16))),
            ..Default::default()
        });

        let sidebar = container(
            column![scrollable(channels).height(Length::Fill), user_panel].height(Length::Fill),
        )
        .width(240)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(bg_panel)),
            ..Default::default()
        });

        // 3. Chat Area
        let mut msg_col = column![].spacing(10).padding(16);
        for (author, body) in &self.messages {
            msg_col = msg_col.push(
                column![
                    text(author).size(14).color(Color::from_rgb8(0xf2, 0xa0, 0x67)),
                    text(body).size(14).color(Color::from_rgb8(0xe2, 0xe8, 0xf0)),
                ]
                .spacing(2),
            );
        }
        let chat = container(scrollable(msg_col).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(bg_app)),
                ..Default::default()
            });

        // 4. Member List
        let mut members = column![text("ONLINE — 24").size(12).color(text_muted)].spacing(8).padding(12);
        for m in 1..=24 {
            members = members.push(text(format!("● Member {m}")).size(14));
        }
        let member_list = container(scrollable(members).height(Length::Fill))
            .width(220)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(bg_panel)),
                ..Default::default()
            });

        row![server_rail, sidebar, chat, member_list].into()
    }
}
