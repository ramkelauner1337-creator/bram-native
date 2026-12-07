use bram_core::models::{
    AppRoute, ChannelKind, ChannelSummary, ChatMessage, ConnectionStatus, FriendTab, MemberSummary,
    PresenceStatus, ServerSummary, SettingsTab,
};
use bram_media::{CaptureConfig, EncoderBackend};
use bram_p2p::{HybridIdentity, MigrationJournal, MigrationState};
use bram_storage::SecureStore;
use bram_supabase::{AuthSession, SupabaseAuthClient, SupabaseConfig, SupabaseRestClient};
use iced::gradient;
use iced::widget::{Space, button, column, container, image, row, scrollable, stack, text};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Length, Radians, Task, Theme,
};

use crate::components::{
    FONT_BOLD, FONT_MONO, action_card, avatar_badge, danger_button, ghost_button, icon_pill,
    panel_card, primary_button, secondary_button, status_pill, styled_input,
};
use crate::theme::BramPalette;

const HERO_WEBP: &[u8] = include_bytes!("../../../assets/bram-hero.webp");
const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");

pub fn run() -> iced::Result {
    iced::application(BramApp::boot, BramApp::update, BramApp::view)
        .title("Bram Native — Esports Edition")
        .theme(|_: &BramApp| Theme::Dark)
        .run()
}

pub struct BramApp {
    pub route: AppRoute,
    pub connection: ConnectionStatus,
    pub supabase_url: String,
    pub supabase_anon_key: String,
    pub session: Option<AuthSession>,
    pub servers: Vec<ServerSummary>,
    pub channels: Vec<ChannelSummary>,
    pub messages: Vec<ChatMessage>,
    pub members: Vec<MemberSummary>,
    pub active_server_id: Option<String>,
    pub active_channel_id: Option<String>,
    pub search_query: String,
    // Voice & Media local state
    pub muted: bool,
    pub deafened: bool,
    pub camera_on: bool,
    pub screen_sharing: bool,
    // Auth & MFA form state
    pub auth_email: String,
    pub auth_password: String,
    pub mfa_code: String,
    pub status_banner: Option<String>,
    // Chat composer state
    pub composer_text: String,
    // Settings / Appearance state
    pub reduce_motion: bool,
    pub glass_enabled: bool,
    pub ptt_enabled: bool,
    // P2P & Storage diagnostics
    pub dpapi_ready: bool,
    pub p2p_fingerprint: Option<String>,
    pub migration_state: MigrationState,
    pub tofu_count: usize,
    pub gpu_adapter_summary: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(AppRoute),
    SelectServer(String),
    SelectChannel(String),
    SearchChanged(String),
    ToggleMute,
    ToggleDeafen,
    ToggleCamera,
    ToggleScreenShare,
    GenerateP2pIdentity,
    SupabaseUrlChanged(String),
    SupabaseKeyChanged(String),
    AuthEmailChanged(String),
    AuthPasswordChanged(String),
    MfaCodeChanged(String),
    SubmitAuth,
    SignOut,
    AuthCompleted(Result<AuthSession, String>),
    ServersLoaded(Result<Vec<ServerSummary>, String>),
    ChannelsLoaded(Result<Vec<ChannelSummary>, String>),
    MessagesLoaded(Result<Vec<ChatMessage>, String>),
    MessageSent(Result<ChatMessage, String>),
    SubmitMfa,
    ComposerChanged(String),
    SendMessage,
    ToggleReduceMotion,
    ToggleGlass,
    TogglePtt,
    DismissBanner,
}

impl Default for BramApp {
    fn default() -> Self {
        Self::new()
    }
}

impl BramApp {
    pub fn new() -> Self {
        let env_cfg = SupabaseConfig::from_env().ok();
        let store = SecureStore::default_native();
        let saved_session = SupabaseAuthClient::load_session(&store).ok().flatten();
        let migration_state = MigrationJournal::load(&store)
            .map(|j| j.state)
            .unwrap_or(MigrationState::Idle);
        let capture_cfg = CaptureConfig::default_1080p60();
        let gpu_adapter_summary = match capture_cfg.backend {
            EncoderBackend::NvencHardware => format!(
                "NVENC {}x{}@{}fps",
                capture_cfg.width, capture_cfg.height, capture_cfg.target_fps
            ),
            EncoderBackend::SoftwareFallback => format!(
                "SW {}x{}@{}fps",
                capture_cfg.width, capture_cfg.height, capture_cfg.target_fps
            ),
        };
        let connection = if saved_session.is_some() && env_cfg.is_some() {
            ConnectionStatus::Connecting
        } else {
            ConnectionStatus::Disconnected
        };
        Self {
            route: AppRoute::Overview,
            connection,
            supabase_url: env_cfg.as_ref().map(|c| c.url.clone()).unwrap_or_default(),
            supabase_anon_key: env_cfg
                .as_ref()
                .map(|c| c.anon_key.clone())
                .unwrap_or_default(),
            session: saved_session,
            servers: Vec::new(),
            channels: Vec::new(),
            messages: Vec::new(),
            members: Vec::new(),
            active_server_id: None,
            active_channel_id: None,
            search_query: String::new(),
            muted: false,
            deafened: false,
            camera_on: false,
            screen_sharing: false,
            auth_email: String::new(),
            auth_password: String::new(),
            mfa_code: String::new(),
            status_banner: None,
            composer_text: String::new(),
            reduce_motion: false,
            glass_enabled: true,
            ptt_enabled: false,
            dpapi_ready: true,
            p2p_fingerprint: None,
            migration_state,
            tofu_count: 0,
            gpu_adapter_summary,
        }
    }

    pub fn boot() -> (Self, Task<Message>) {
        let app = Self::new();
        if let (Ok(cfg), Some(sess)) = (app.current_config(), app.session.clone()) {
            let task = Task::perform(
                async move {
                    let rest = SupabaseRestClient::new(cfg).map_err(|e| e.to_string())?;
                    rest.fetch_servers(&sess.access_token)
                        .await
                        .map_err(|e| e.to_string())
                },
                Message::ServersLoaded,
            );
            return (app, task);
        }
        (app, Task::none())
    }

    fn current_config(&self) -> Result<SupabaseConfig, String> {
        SupabaseConfig::new(self.supabase_url.clone(), self.supabase_anon_key.clone())
            .map_err(|e| e.to_string())
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Navigate(route) => {
                self.route = route;
                if matches!(route, AppRoute::Overview | AppRoute::Friends(_)) {
                    self.active_server_id = None;
                }
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
                Task::none()
            }
            Message::SelectServer(id) => {
                self.active_server_id = Some(id.clone());
                self.active_channel_id = None;
                self.messages.clear();
                self.route = AppRoute::Channel;
                if let (Ok(cfg), Some(sess)) = (self.current_config(), self.session.clone()) {
                    return Task::perform(
                        async move {
                            let rest = SupabaseRestClient::new(cfg).map_err(|e| e.to_string())?;
                            rest.fetch_channels(&sess.access_token, &id)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        Message::ChannelsLoaded,
                    );
                }
                Task::none()
            }
            Message::SelectChannel(id) => {
                let kind = self
                    .channels
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.kind)
                    .unwrap_or(ChannelKind::Text);
                self.active_channel_id = Some(id.clone());
                self.route = match kind {
                    ChannelKind::Text => AppRoute::Channel,
                    ChannelKind::Voice => AppRoute::Voice,
                };
                if kind == ChannelKind::Text
                    && let (Ok(cfg), Some(sess)) = (self.current_config(), self.session.clone())
                {
                    return Task::perform(
                        async move {
                            let rest = SupabaseRestClient::new(cfg).map_err(|e| e.to_string())?;
                            rest.fetch_messages(&sess.access_token, &id, 50)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        Message::MessagesLoaded,
                    );
                }
                Task::none()
            }
            Message::ToggleMute => {
                self.muted = !self.muted;
                Task::none()
            }
            Message::ToggleDeafen => {
                self.deafened = !self.deafened;
                if self.deafened {
                    self.muted = true;
                }
                Task::none()
            }
            Message::ToggleCamera => {
                self.camera_on = !self.camera_on;
                Task::none()
            }
            Message::ToggleScreenShare => {
                self.screen_sharing = !self.screen_sharing;
                Task::none()
            }
            Message::GenerateP2pIdentity => {
                match HybridIdentity::generate() {
                    Ok(id) => {
                        let fp = id.fingerprint();
                        self.p2p_fingerprint = Some(fp.clone());
                        self.status_banner =
                            Some(format!("Сгенерирована гибридная P2P Identity: {fp}"));
                    }
                    Err(e) => {
                        self.status_banner = Some(format!("Ошибка генерации P2P Identity: {e}"));
                    }
                }
                Task::none()
            }
            Message::SupabaseUrlChanged(v) => {
                self.supabase_url = v;
                Task::none()
            }
            Message::SupabaseKeyChanged(v) => {
                self.supabase_anon_key = v;
                Task::none()
            }
            Message::AuthEmailChanged(v) => {
                self.auth_email = v;
                Task::none()
            }
            Message::AuthPasswordChanged(v) => {
                self.auth_password = v;
                Task::none()
            }
            Message::MfaCodeChanged(v) => {
                self.mfa_code = v;
                Task::none()
            }
            Message::SubmitAuth => {
                if self.auth_email.trim().is_empty() || self.auth_password.is_empty() {
                    self.status_banner = Some("Введите email и пароль.".into());
                    return Task::none();
                }
                let cfg = match self.current_config() {
                    Ok(c) => c,
                    Err(e) => {
                        self.status_banner = Some(format!("Ошибка конфигурации Supabase: {e}"));
                        return Task::none();
                    }
                };
                let email = self.auth_email.trim().to_string();
                let password = self.auth_password.clone();
                self.connection = ConnectionStatus::Connecting;
                self.status_banner = None;
                Task::perform(
                    async move {
                        let auth = SupabaseAuthClient::new(cfg).map_err(|e| e.to_string())?;
                        let session = auth
                            .sign_in_with_password(&email, &password)
                            .await
                            .map_err(|e| e.to_string())?;
                        let store = SecureStore::default_native();
                        SupabaseAuthClient::persist_session(&store, &session)
                            .map_err(|e| e.to_string())?;
                        Ok(session)
                    },
                    Message::AuthCompleted,
                )
            }
            Message::AuthCompleted(res) => match res {
                Ok(session) => {
                    self.auth_password.clear();
                    self.connection = ConnectionStatus::Connected;
                    self.session = Some(session.clone());
                    self.route = AppRoute::Overview;
                    self.status_banner =
                        Some("Авторизация успешна, сессия сохранена в Windows DPAPI.".into());
                    if let Ok(cfg) = self.current_config() {
                        return Task::perform(
                            async move {
                                let rest =
                                    SupabaseRestClient::new(cfg).map_err(|e| e.to_string())?;
                                rest.fetch_servers(&session.access_token)
                                    .await
                                    .map_err(|e| e.to_string())
                            },
                            Message::ServersLoaded,
                        );
                    }
                    Task::none()
                }
                Err(err) => {
                    self.connection = ConnectionStatus::Disconnected;
                    self.status_banner = Some(format!("Ошибка входа: {err}"));
                    Task::none()
                }
            },
            Message::SignOut => {
                let store = SecureStore::default_native();
                let _ = SupabaseAuthClient::clear_session(&store);
                self.session = None;
                self.servers.clear();
                self.channels.clear();
                self.messages.clear();
                self.active_server_id = None;
                self.active_channel_id = None;
                self.connection = ConnectionStatus::Disconnected;
                self.route = AppRoute::Auth;
                self.status_banner = Some("Сессия очищена из DPAPI.".into());
                Task::none()
            }
            Message::ServersLoaded(res) => {
                match res {
                    Ok(servers) => {
                        self.servers = servers;
                        self.connection = ConnectionStatus::Connected;
                    }
                    Err(err) => {
                        self.connection = ConnectionStatus::Disconnected;
                        self.status_banner = Some(format!("Не удалось загрузить серверы: {err}"));
                    }
                }
                Task::none()
            }
            Message::ChannelsLoaded(res) => {
                match res {
                    Ok(channels) => {
                        let first_text = channels
                            .iter()
                            .find(|c| c.kind == ChannelKind::Text)
                            .map(|c| c.id.clone());
                        self.channels = channels;
                        if let Some(ch_id) = first_text {
                            return self.update(Message::SelectChannel(ch_id));
                        }
                    }
                    Err(err) => {
                        self.status_banner = Some(format!("Не удалось загрузить каналы: {err}"));
                    }
                }
                Task::none()
            }
            Message::MessagesLoaded(res) => {
                match res {
                    Ok(msgs) => self.messages = msgs,
                    Err(err) => {
                        self.status_banner = Some(format!("Не удалось загрузить сообщения: {err}"));
                    }
                }
                Task::none()
            }
            Message::SubmitMfa => {
                if self.mfa_code.trim().len() != 6 {
                    self.status_banner = Some("Код MFA должен содержать 6 цифр.".into());
                } else {
                    self.status_banner = Some("Нет активной MFA-сессии Supabase.".into());
                }
                Task::none()
            }
            Message::ComposerChanged(v) => {
                self.composer_text = v;
                Task::none()
            }
            Message::SendMessage => {
                let text_body = self.composer_text.trim().to_string();
                if text_body.is_empty() {
                    return Task::none();
                }
                let (Ok(cfg), Some(sess), Some(ch_id)) = (
                    self.current_config(),
                    self.session.clone(),
                    self.active_channel_id.clone(),
                ) else {
                    self.status_banner = Some(
                        "Отправка невозможна: клиент не подключён к Supabase или не выбран канал."
                            .into(),
                    );
                    return Task::none();
                };
                self.composer_text.clear();
                Task::perform(
                    async move {
                        let rest = SupabaseRestClient::new(cfg).map_err(|e| e.to_string())?;
                        rest.send_message(&sess.access_token, &ch_id, &text_body)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::MessageSent,
                )
            }
            Message::MessageSent(res) => {
                match res {
                    Ok(msg) => self.messages.push(msg),
                    Err(err) => {
                        self.status_banner = Some(format!("Ошибка отправки сообщения: {err}"));
                    }
                }
                Task::none()
            }
            Message::ToggleReduceMotion => {
                self.reduce_motion = !self.reduce_motion;
                Task::none()
            }
            Message::ToggleGlass => {
                self.glass_enabled = !self.glass_enabled;
                Task::none()
            }
            Message::TogglePtt => {
                self.ptt_enabled = !self.ptt_enabled;
                Task::none()
            }
            Message::DismissBanner => {
                self.status_banner = None;
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        column![
            self.view_top_command_bar(),
            row![
                self.view_server_rail(),
                self.view_sidebar(),
                self.view_main(),
                self.view_member_list(),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_top_command_bar(&self) -> Element<'_, Message> {
        let breadcrumb = match self.route {
            AppRoute::Overview => "HUB // OVERVIEW",
            AppRoute::Friends(_) => "HUB // FRIENDS",
            AppRoute::Channel => "COMMS // TEXT CHANNEL",
            AppRoute::Voice => "COMMS // VOICE & SCREEN LOBBY",
            AppRoute::Auth => "AUTH // SUPABASE SIGN-IN",
            AppRoute::Mfa => "AUTH // MFA TOTP",
            AppRoute::Settings(tab) => match tab {
                SettingsTab::Account => "SETTINGS // ACCOUNT",
                SettingsTab::Appearance => "SETTINGS // APPEARANCE",
                SettingsTab::VoiceAndVideo => "SETTINGS // VOICE & VIDEO",
                SettingsTab::Network => "SETTINGS // NETWORK",
                SettingsTab::Security => "SETTINGS // SECURITY & P2P",
                SettingsTab::Updates => "SETTINGS // UPDATES",
                SettingsTab::Admin => "SETTINGS // ADMIN",
            },
        };

        let (conn_label, conn_color) = match self.connection {
            ConnectionStatus::Connected => ("ONLINE", BramPalette::STATUS_ONLINE),
            ConnectionStatus::Connecting => ("CONNECTING", BramPalette::STATUS_IDLE),
            ConnectionStatus::Reconnecting => ("RECONNECTING", BramPalette::STATUS_IDLE),
            ConnectionStatus::Disconnected => ("OFFLINE", BramPalette::TEXT_MUTED),
        };

        let brand = row![
            image(image::Handle::from_bytes(LOGO_PNG))
                .width(26)
                .height(26)
                .content_fit(ContentFit::Contain),
            text("BRAM").size(15).font(FONT_BOLD).color(Color::WHITE),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let auth_action: Element<'_, Message> = if self.session.is_some() {
            status_pill(conn_label, conn_color)
        } else {
            primary_button("Войти", Message::Navigate(AppRoute::Auth))
        };

        container(
            row![
                brand,
                text(breadcrumb)
                    .size(11)
                    .font(FONT_BOLD)
                    .color(BramPalette::TEXT_MUTED),
                Space::new().width(16),
                container(styled_input(
                    "Поиск серверов, каналов и друзей…",
                    &self.search_query,
                    Message::SearchChanged
                ))
                .width(280),
                Space::new().width(Length::Fill),
                auth_action,
                icon_pill(
                    "⚙",
                    matches!(self.route, AppRoute::Settings(_)),
                    false,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Security))
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(50)
        .padding([0, 14])
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_VOID)),
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    }

    fn view_server_rail(&self) -> Element<'_, Message> {
        let home_active = matches!(self.route, AppRoute::Overview | AppRoute::Friends(_));
        let mut col =
            column![self.rail_item("BR", home_active, Message::Navigate(AppRoute::Overview))]
                .spacing(10)
                .padding([12, 0]);

        for srv in &self.servers {
            let active = self.active_server_id.as_deref() == Some(srv.id.as_str());
            col = col.push(self.rail_item(
                &srv.initials,
                active,
                Message::SelectServer(srv.id.clone()),
            ));
        }

        container(col)
            .width(72)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_VOID)),
                border: Border {
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    fn rail_item<'a>(&self, label: &str, active: bool, on_press: Message) -> Element<'a, Message> {
        let indicator =
            container(Space::new().width(3).height(if active { 26 } else { 8 })).style(move |_| {
                container::Style {
                    background: Some(Background::Color(if active {
                        BramPalette::ACCENT_PRIMARY
                    } else {
                        Color::TRANSPARENT
                    })),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            });

        let btn = button(text(label.to_string()).size(14))
            .width(46)
            .height(46)
            .style(move |_, status| {
                let bg = if active {
                    BramPalette::ACCENT_PRIMARY
                } else if matches!(status, button::Status::Hovered) {
                    BramPalette::BG_ELEVATED
                } else {
                    BramPalette::BG_PANEL
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: if active { 12.0.into() } else { 15.0.into() },
                        width: 1.0,
                        color: if active {
                            BramPalette::ACCENT_HOVER
                        } else {
                            BramPalette::BORDER_SUBTLE
                        },
                    },
                    ..Default::default()
                }
            })
            .on_press(on_press);

        row![indicator, Space::new().width(9), btn]
            .align_y(Alignment::Center)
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
                .unwrap_or("SERVER");
            nav = nav.push(
                text(srv_name.to_uppercase())
                    .size(12)
                    .color(BramPalette::CARD_INK),
            );
            for ch in self.channels.iter().filter(|c| &c.server_id == srv_id) {
                let prefix = match ch.kind {
                    ChannelKind::Text => "# ",
                    ChannelKind::Voice => "🔊 ",
                };
                let active = self.active_channel_id.as_deref() == Some(ch.id.as_str());
                nav = nav.push(ghost_button(
                    format!("{prefix}{}", ch.name),
                    active,
                    Message::SelectChannel(ch.id.clone()),
                ));
            }
        } else {
            nav = nav.push(text("HUB").size(11).color(BramPalette::TEXT_MUTED));
            nav = nav.push(ghost_button(
                "⚡ Обзор",
                self.route == AppRoute::Overview,
                Message::Navigate(AppRoute::Overview),
            ));
            nav = nav.push(ghost_button(
                "👥 Друзья",
                matches!(self.route, AppRoute::Friends(_)),
                Message::Navigate(AppRoute::Friends(FriendTab::Online)),
            ));
            nav = nav.push(Space::new().height(8));
            nav = nav.push(text("КОММУНИКАЦИЯ").size(11).color(BramPalette::TEXT_MUTED));
            nav = nav.push(ghost_button(
                "# Чат канала",
                self.route == AppRoute::Channel,
                Message::Navigate(AppRoute::Channel),
            ));
            nav = nav.push(ghost_button(
                "🎙 Голос и экран",
                self.route == AppRoute::Voice,
                Message::Navigate(AppRoute::Voice),
            ));
            nav = nav.push(Space::new().height(8));
            nav = nav.push(text("СИСТЕМА").size(11).color(BramPalette::TEXT_MUTED));
            nav = nav.push(ghost_button(
                "🔑 Вход / Supabase",
                matches!(self.route, AppRoute::Auth | AppRoute::Mfa),
                Message::Navigate(AppRoute::Auth),
            ));
            nav = nav.push(ghost_button(
                "🛡 Безопасность и P2P",
                matches!(self.route, AppRoute::Settings(SettingsTab::Security)),
                Message::Navigate(AppRoute::Settings(SettingsTab::Security)),
            ));
        }

        let user_label = self
            .session
            .as_ref()
            .and_then(|s| s.user_id.as_deref())
            .unwrap_or("Гость");

        let user_panel = container(
            row![
                avatar_badge("BR", BramPalette::ACCENT_PRIMARY),
                column![
                    text(user_label).size(13).color(Color::WHITE),
                    text(match self.connection {
                        ConnectionStatus::Connected => "● В сети",
                        ConnectionStatus::Connecting => "● Подключение…",
                        ConnectionStatus::Reconnecting => "● Реконнект…",
                        ConnectionStatus::Disconnected => "● Офлайн",
                    })
                    .size(11)
                    .color(
                        if self.connection == ConnectionStatus::Connected {
                            BramPalette::STATUS_ONLINE
                        } else {
                            BramPalette::TEXT_MUTED
                        }
                    ),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                icon_pill(
                    if self.muted { "🔇" } else { "🎙" },
                    false,
                    self.muted,
                    Message::ToggleMute
                ),
                icon_pill(
                    if self.deafened { "🔕" } else { "🎧" },
                    false,
                    self.deafened,
                    Message::ToggleDeafen
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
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
            .width(252)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_SIDEBAR)),
                border: Border {
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let mut root = column![].spacing(14).padding(20).width(Length::Fill);

        if let Some(banner) = &self.status_banner {
            root = root.push(panel_card(
                row![
                    text(banner.as_str()).size(13).color(BramPalette::CARD_INK),
                    Space::new().width(Length::Fill),
                    ghost_button("Скрыть", false, Message::DismissBanner),
                ]
                .align_y(Alignment::Center)
                .into(),
            ));
        }

        let body: Element<'_, Message> = match self.route {
            AppRoute::Overview => self.view_overview(),
            AppRoute::Auth => self.view_auth(),
            AppRoute::Mfa => self.view_mfa(),
            AppRoute::Friends(tab) => self.view_friends(tab),
            AppRoute::Channel => self.view_chat(),
            AppRoute::Voice => self.view_voice(),
            AppRoute::Settings(tab) => self.view_settings(tab),
        };

        root = root.push(body);

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_APP)),
                ..Default::default()
            })
            .into()
    }

    fn view_overview(&self) -> Element<'_, Message> {
        let hero_img = image(image::Handle::from_bytes(HERO_WEBP))
            .width(Length::Fill)
            .height(230)
            .content_fit(ContentFit::Cover);

        let hero_overlay = container(
            column![
                text("BRAM // COMPETITIVE VOICE & COMMS")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::ACCENT_PRIMARY),
                text("Твой командный центр для голоса и чатов")
                    .size(28)
                    .font(FONT_BOLD)
                    .color(Color::WHITE),
                text("Собирай состав в голосовых лобби, общайся на серверах и стримь экран 1080p60 без лишней нагрузки.")
                    .size(14)
                    .color(BramPalette::TEXT_PRIMARY),
                Space::new().height(8),
                row![
                    primary_button("Голосовое лобби", Message::Navigate(AppRoute::Voice)),
                    secondary_button("Войти в аккаунт", Message::Navigate(AppRoute::Auth)),
                ]
                .spacing(10),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .height(230)
        .padding(28)
        .style(|_| {
            let grad = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                .add_stop(0.0, Color::from_rgba(0.04, 0.05, 0.06, 0.94))
                .add_stop(0.58, Color::from_rgba(0.04, 0.05, 0.06, 0.72))
                .add_stop(1.0, Color::from_rgba(0.04, 0.05, 0.06, 0.18));
            container::Style {
                background: Some(Background::Gradient(grad.into())),
                ..Default::default()
            }
        });

        let hero = container(stack![hero_img, hero_overlay])
            .width(Length::Fill)
            .height(230)
            .style(|_| container::Style {
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                },
                ..Default::default()
            });

        let action_cards = row![
            action_card(
                "VOICE // 1080p60",
                "Голосовое лобби",
                "Комнаты с низкой задержкой, управление микрофоном и стрим экрана.",
                BramPalette::ACCENT_PRIMARY,
                Message::Navigate(AppRoute::Voice),
            ),
            action_card(
                "SOCIAL // SQUAD",
                "Друзья и чаты",
                "Личные переписки, статусы игроков и быстрый сбор команды.",
                BramPalette::STATUS_ONLINE,
                Message::Navigate(AppRoute::Friends(FriendTab::Online)),
            ),
            action_card(
                "SECURITY // E2EE",
                "Безопасность и P2P",
                "Гибридные ключи Ed25519 + ML-DSA-65, TOFU и защищённое хранилище.",
                BramPalette::CARD_INK,
                Message::Navigate(AppRoute::Settings(SettingsTab::Security)),
            ),
        ]
        .spacing(14);

        let bottom_deck = row![
            panel_card(
                column![
                    text("СЕРВЕРЫ И КАНАЛЫ")
                        .size(11)
                        .font(FONT_MONO)
                        .color(BramPalette::TEXT_MUTED),
                    text(if self.servers.is_empty() {
                        "Войдите в аккаунт, чтобы загрузить ваши серверы и каналы."
                    } else {
                        "Выберите сервер на левой панели для перехода к каналам."
                    })
                    .size(13)
                    .color(BramPalette::TEXT_PRIMARY),
                    secondary_button("Перейти ко входу", Message::Navigate(AppRoute::Auth)),
                ]
                .spacing(10)
                .into(),
            ),
            panel_card(
                column![
                    text("АКТИВНОСТЬ СОСТАВА")
                        .size(11)
                        .font(FONT_MONO)
                        .color(BramPalette::TEXT_MUTED),
                    text("Здесь отображаются друзья в сети и текущие голосовые комнаты.")
                        .size(13)
                        .color(BramPalette::TEXT_PRIMARY),
                    secondary_button(
                        "Открыть друзей",
                        Message::Navigate(AppRoute::Friends(FriendTab::Online))
                    ),
                ]
                .spacing(10)
                .into(),
            ),
        ]
        .spacing(14);

        scrollable(
            column![hero, action_cards, bottom_deck]
                .spacing(18)
                .width(Length::Fill),
        )
        .height(Length::Fill)
        .into()
    }

    fn view_auth(&self) -> Element<'_, Message> {
        let mut actions = row![
            primary_button("Войти", Message::SubmitAuth),
            ghost_button("Ввести код MFA", false, Message::Navigate(AppRoute::Mfa)),
        ]
        .spacing(10);

        if self.session.is_some() {
            actions = actions.push(danger_button("Выйти", Message::SignOut));
        }

        panel_card(
            column![
                text("АВТОРИЗАЦИЯ SUPABASE").size(18).color(Color::WHITE),
                styled_input(
                    "Supabase URL (https://...supabase.co)",
                    &self.supabase_url,
                    Message::SupabaseUrlChanged
                ),
                styled_input(
                    "Supabase Anon Key",
                    &self.supabase_anon_key,
                    Message::SupabaseKeyChanged
                ),
                styled_input("Email", &self.auth_email, Message::AuthEmailChanged),
                styled_input("Пароль", &self.auth_password, Message::AuthPasswordChanged),
                actions,
            ]
            .spacing(12)
            .into(),
        )
    }

    fn view_mfa(&self) -> Element<'_, Message> {
        panel_card(
            column![
                text("ДВУХФАКТОРНАЯ АУТЕНТИФИКАЦИЯ (TOTP)")
                    .size(18)
                    .color(Color::WHITE),
                styled_input("6-значный код", &self.mfa_code, Message::MfaCodeChanged),
                row![
                    primary_button("Подтвердить", Message::SubmitMfa),
                    ghost_button("Назад", false, Message::Navigate(AppRoute::Auth)),
                ]
                .spacing(10),
            ]
            .spacing(12)
            .into(),
        )
    }

    fn view_friends(&self, tab: FriendTab) -> Element<'_, Message> {
        let tabs = row![
            ghost_button(
                "В сети",
                tab == FriendTab::Online,
                Message::Navigate(AppRoute::Friends(FriendTab::Online))
            ),
            ghost_button(
                "Все",
                tab == FriendTab::All,
                Message::Navigate(AppRoute::Friends(FriendTab::All))
            ),
            ghost_button(
                "Ожидающие",
                tab == FriendTab::Pending,
                Message::Navigate(AppRoute::Friends(FriendTab::Pending))
            ),
            ghost_button(
                "Заблокированные",
                tab == FriendTab::Blocked,
                Message::Navigate(AppRoute::Friends(FriendTab::Blocked))
            ),
        ]
        .spacing(6);

        column![
            text("ДРУЗЬЯ").size(20).color(Color::WHITE),
            tabs,
            panel_card(
                text("Список друзей синхронизируется после входа в Supabase.")
                    .size(13)
                    .color(BramPalette::TEXT_MUTED)
                    .into(),
            ),
        ]
        .spacing(12)
        .into()
    }

    fn view_chat(&self) -> Element<'_, Message> {
        let mut msg_list = column![].spacing(12);
        if self.messages.is_empty() {
            msg_list = msg_list.push(panel_card(
                text("Сообщений пока нет. Выберите сервер и канал после авторизации.")
                    .size(13)
                    .color(BramPalette::TEXT_MUTED)
                    .into(),
            ));
        } else {
            for m in &self.messages {
                let initials: String = m.author.chars().take(2).collect::<String>().to_uppercase();
                msg_list = msg_list.push(
                    row![
                        avatar_badge(initials, BramPalette::BG_ELEVATED),
                        column![
                            row![
                                text(m.author.as_str())
                                    .size(14)
                                    .color(BramPalette::CARD_INK),
                                text(m.timestamp.as_str())
                                    .size(11)
                                    .color(BramPalette::TEXT_MUTED),
                            ]
                            .spacing(8),
                            text(m.content.as_str())
                                .size(14)
                                .color(BramPalette::TEXT_PRIMARY),
                        ]
                        .spacing(3),
                    ]
                    .spacing(10),
                );
            }
        }

        let composer = panel_card(
            row![
                styled_input(
                    "Написать сообщение в канал…",
                    &self.composer_text,
                    Message::ComposerChanged
                ),
                primary_button("Отправить", Message::SendMessage),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );

        column![
            row![
                text("# ЧАТ КАНАЛА").size(16).color(Color::WHITE),
                Space::new().width(Length::Fill),
                status_pill("E2EE READY", BramPalette::STATUS_ONLINE),
            ]
            .align_y(Alignment::Center),
            scrollable(msg_list).height(Length::Fill),
            composer,
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    }

    fn view_voice(&self) -> Element<'_, Message> {
        let stage = panel_card(
            column![
                row![
                    text("VOICE & SCREEN LOBBY").size(16).color(Color::WHITE),
                    Space::new().width(Length::Fill),
                    status_pill(
                        self.gpu_adapter_summary.clone(),
                        BramPalette::ACCENT_PRIMARY
                    ),
                ]
                .align_y(Alignment::Center),
                Space::new().height(20),
                row![
                    panel_card(
                        column![
                            avatar_badge("YOU", BramPalette::ACCENT_PRIMARY),
                            text("Вы").size(14).color(Color::WHITE),
                            status_pill(
                                if self.muted { "MUTED" } else { "MIC LIVE" },
                                if self.muted {
                                    BramPalette::STATUS_DANGER
                                } else {
                                    BramPalette::STATUS_ONLINE
                                }
                            ),
                        ]
                        .spacing(8)
                        .align_x(Alignment::Center)
                        .into(),
                    ),
                    panel_card(
                        column![
                            avatar_badge("SC", BramPalette::BG_ELEVATED),
                            text("Screen Share").size(14).color(Color::WHITE),
                            status_pill(
                                if self.screen_sharing {
                                    "1080p60 LIVE"
                                } else {
                                    "STANDBY"
                                },
                                if self.screen_sharing {
                                    BramPalette::STATUS_ONLINE
                                } else {
                                    BramPalette::TEXT_MUTED
                                }
                            ),
                        ]
                        .spacing(8)
                        .align_x(Alignment::Center)
                        .into(),
                    ),
                ]
                .spacing(12),
            ]
            .spacing(12)
            .into(),
        );

        let dock = container(
            row![
                ghost_button(
                    if self.muted {
                        "🔇 Вкл. мик"
                    } else {
                        "🎙 Выкл. мик"
                    },
                    self.muted,
                    Message::ToggleMute
                ),
                ghost_button(
                    if self.deafened {
                        "🔕 Вкл. звук"
                    } else {
                        "🎧 Выкл. звук"
                    },
                    self.deafened,
                    Message::ToggleDeafen
                ),
                ghost_button(
                    if self.camera_on {
                        "📹 Камера: ВКЛ"
                    } else {
                        "📹 Камера"
                    },
                    self.camera_on,
                    Message::ToggleCamera
                ),
                ghost_button(
                    if self.screen_sharing {
                        "🖥 Экран: ВКЛ"
                    } else {
                        "🖥 Экран 1080p60"
                    },
                    self.screen_sharing,
                    Message::ToggleScreenShare
                ),
                danger_button("Выйти из лобби", Message::Navigate(AppRoute::Overview)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(12)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_GLASS_STRONG)),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        });

        column![stage, Space::new().height(Length::Fill), dock]
            .spacing(14)
            .height(Length::Fill)
            .into()
    }

    fn view_settings(&self, tab: SettingsTab) -> Element<'_, Message> {
        let tabs = row![
            ghost_button(
                "Аккаунт",
                tab == SettingsTab::Account,
                Message::Navigate(AppRoute::Settings(SettingsTab::Account))
            ),
            ghost_button(
                "Внешний вид",
                tab == SettingsTab::Appearance,
                Message::Navigate(AppRoute::Settings(SettingsTab::Appearance))
            ),
            ghost_button(
                "Голос и видео",
                tab == SettingsTab::VoiceAndVideo,
                Message::Navigate(AppRoute::Settings(SettingsTab::VoiceAndVideo))
            ),
            ghost_button(
                "Сеть",
                tab == SettingsTab::Network,
                Message::Navigate(AppRoute::Settings(SettingsTab::Network))
            ),
            ghost_button(
                "Безопасность",
                tab == SettingsTab::Security,
                Message::Navigate(AppRoute::Settings(SettingsTab::Security))
            ),
            ghost_button(
                "Обновления",
                tab == SettingsTab::Updates,
                Message::Navigate(AppRoute::Settings(SettingsTab::Updates))
            ),
            ghost_button(
                "Админ",
                tab == SettingsTab::Admin,
                Message::Navigate(AppRoute::Settings(SettingsTab::Admin))
            ),
        ]
        .spacing(6);

        let content: Element<'_, Message> = match tab {
            SettingsTab::Appearance => panel_card(
                column![
                    ghost_button(
                        if self.reduce_motion {
                            "Уменьшение анимаций: ВКЛ"
                        } else {
                            "Уменьшение анимаций: ВЫКЛ"
                        },
                        self.reduce_motion,
                        Message::ToggleReduceMotion,
                    ),
                    ghost_button(
                        if self.glass_enabled {
                            "Эффект стекла: ВКЛ"
                        } else {
                            "Эффект стекла: ВЫКЛ"
                        },
                        self.glass_enabled,
                        Message::ToggleGlass,
                    ),
                ]
                .spacing(8)
                .into(),
            ),
            SettingsTab::VoiceAndVideo => panel_card(
                column![
                    ghost_button(
                        if self.ptt_enabled {
                            "Push-to-Talk: ВКЛ"
                        } else {
                            "Push-to-Talk: ВЫКЛ"
                        },
                        self.ptt_enabled,
                        Message::TogglePtt,
                    ),
                    text(format!("GPU / Media: {}", self.gpu_adapter_summary))
                        .size(13)
                        .color(BramPalette::TEXT_MUTED),
                ]
                .spacing(8)
                .into(),
            ),
            SettingsTab::Security => panel_card(
                column![
                    text("P2P IDENTITY (ED25519 + ML-DSA-65)")
                        .size(15)
                        .color(Color::WHITE),
                    text(format!(
                        "Fingerprint: {}",
                        self.p2p_fingerprint.as_deref().unwrap_or("не задан")
                    ))
                    .size(13)
                    .color(BramPalette::CARD_INK),
                    text(format!("Migration Journal: {:?}", self.migration_state))
                        .size(13)
                        .color(BramPalette::TEXT_PRIMARY),
                    text(format!("TOFU записей: {}", self.tofu_count))
                        .size(13)
                        .color(BramPalette::TEXT_MUTED),
                    primary_button(
                        "Сгенерировать тестовую Identity",
                        Message::GenerateP2pIdentity
                    ),
                ]
                .spacing(8)
                .into(),
            ),
            _ => panel_card(
                text(format!("Раздел настроек: {tab:?}"))
                    .size(14)
                    .color(BramPalette::TEXT_PRIMARY)
                    .into(),
            ),
        };

        column![
            text("НАСТРОЙКИ").size(20).color(Color::WHITE),
            tabs,
            content
        ]
        .spacing(14)
        .into()
    }

    fn view_member_list(&self) -> Element<'_, Message> {
        let mut col = column![text("УЧАСТНИКИ").size(11).color(BramPalette::TEXT_MUTED)]
            .spacing(8)
            .padding(14);

        if self.members.is_empty() {
            col = col.push(
                text("Нет активного сервера")
                    .size(13)
                    .color(BramPalette::TEXT_MUTED),
            );
        } else {
            for m in &self.members {
                let dot_color = match m.status {
                    PresenceStatus::Online => BramPalette::STATUS_ONLINE,
                    PresenceStatus::Idle => BramPalette::STATUS_IDLE,
                    PresenceStatus::Dnd => BramPalette::STATUS_DANGER,
                    PresenceStatus::Offline => BramPalette::TEXT_MUTED,
                };
                col = col.push(
                    row![
                        text("●").size(12).color(dot_color),
                        column![
                            text(m.username.as_str())
                                .size(13)
                                .color(BramPalette::TEXT_PRIMARY),
                            text(m.activity.as_deref().unwrap_or(m.role.as_str()))
                                .size(11)
                                .color(BramPalette::TEXT_MUTED),
                        ]
                        .spacing(1),
                    ]
                    .spacing(6),
                );
            }
        }

        container(scrollable(col).height(Length::Fill))
            .width(232)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_SIDEBAR)),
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
        let _ = app.update(Message::ToggleDeafen);
        assert!(app.deafened && app.muted);
        let _ = app.update(Message::Navigate(AppRoute::Settings(SettingsTab::Security)));
        assert_eq!(app.route, AppRoute::Settings(SettingsTab::Security));
    }

    #[test]
    fn offline_send_and_auth_never_fake_success() {
        let mut app = BramApp::new();
        let _ = app.update(Message::ComposerChanged("hello".into()));
        let _ = app.update(Message::SendMessage);
        assert!(app.messages.is_empty());
        assert!(app.status_banner.is_some());

        let _ = app.update(Message::SubmitAuth);
        assert!(app.status_banner.as_deref().unwrap().contains("email"));
    }

    #[test]
    fn settings_toggles_update_state() {
        let mut app = BramApp::new();
        let _ = app.update(Message::ToggleReduceMotion);
        let _ = app.update(Message::ToggleGlass);
        let _ = app.update(Message::TogglePtt);
        assert!(app.reduce_motion);
        assert!(!app.glass_enabled);
        assert!(app.ptt_enabled);
    }
}
