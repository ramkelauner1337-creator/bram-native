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
    Alignment, Background, Border, Color, ContentFit, Element, Length, Radians, Shadow, Task,
    Theme, Vector,
};

use crate::components::{
    FONT_BOLD, FONT_MONO, action_card, avatar_badge, composer_input, danger_button, ghost_button,
    hairline, nav_item, panel_card, primary_button, secondary_button, status_pill, styled_input,
    svg_icon_btn,
};
use crate::icons;
use crate::theme::BramPalette;

const HERO_WEBP: &[u8] = include_bytes!("../../../assets/bram-hero.webp");
const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");

pub fn run() -> iced::Result {
    iced::application(BramApp::boot, BramApp::update, BramApp::view)
        .title("Bram")
        .window(iced::window::Settings {
            size: iced::Size::new(1280.0, 780.0),
            min_size: Some(iced::Size::new(960.0, 620.0)),
            ..Default::default()
        })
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
    pub show_server_config: bool,
    pub invite_code: String,
    pub status_banner: Option<String>,
    // Profile editor state
    pub profile_name: String,
    pub profile_status: String,
    pub profile_bio: String,
    pub profile_accent_idx: usize,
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
    ToggleServerConfig,
    InviteCodeChanged(String),
    ProfileNameChanged(String),
    ProfileStatusChanged(String),
    ProfileBioChanged(String),
    SelectProfileAccent(usize),
    SaveProfile,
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
            show_server_config: env_cfg.is_none(),
            invite_code: String::new(),
            status_banner: None,
            profile_name: "RAMKELAUNER".to_string(),
            profile_status: "В лобби Bram".to_string(),
            profile_bio: String::new(),
            profile_accent_idx: 0,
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
            Message::ToggleServerConfig => {
                self.show_server_config = !self.show_server_config;
                Task::none()
            }
            Message::InviteCodeChanged(v) => {
                self.invite_code = v;
                Task::none()
            }
            Message::ProfileNameChanged(v) => {
                self.profile_name = v;
                Task::none()
            }
            Message::ProfileStatusChanged(v) => {
                self.profile_status = v;
                Task::none()
            }
            Message::ProfileBioChanged(v) => {
                self.profile_bio = v;
                Task::none()
            }
            Message::SelectProfileAccent(idx) => {
                self.profile_accent_idx = idx;
                Task::none()
            }
            Message::SaveProfile => {
                self.status_banner = Some("Профиль обновлён локально.".into());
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
        // Full-screen 2-column Settings just like original Bram & Discord
        if let AppRoute::Settings(tab) = self.route {
            return self.view_settings_fullscreen(tab);
        }

        let mut layout = row![
            self.view_server_rail(),
            self.view_sidebar(),
            self.view_main(),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        // MemberList ONLY appears inside a Server Text Channel (never on Главная or Voice)
        if self.route == AppRoute::Channel {
            layout = layout.push(self.view_member_list());
        }

        layout.into()
    }

    fn view_server_rail(&self) -> Element<'_, Message> {
        let home_active = matches!(self.route, AppRoute::Overview | AppRoute::Friends(_));
        let home_btn = button(
            image(image::Handle::from_bytes(LOGO_PNG))
                .width(26)
                .height(26)
                .content_fit(ContentFit::Contain),
        )
        .width(44)
        .height(44)
        .style(move |_, status| {
            let bg = if home_active {
                BramPalette::BG_ELEVATED
            } else if matches!(status, button::Status::Hovered) {
                BramPalette::BG_PANEL
            } else {
                BramPalette::BG_SIDEBAR
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    radius: 14.0.into(),
                    width: 1.0,
                    color: if home_active {
                        BramPalette::BORDER_ACCENT
                    } else {
                        BramPalette::BORDER_SUBTLE
                    },
                },
                ..Default::default()
            }
        })
        .on_press(Message::Navigate(AppRoute::Overview));

        let mut col = column![
            row![
                container(
                    Space::new()
                        .width(3)
                        .height(if home_active { 26 } else { 0 })
                )
                .style(move |_| container::Style {
                    background: Some(Background::Color(BramPalette::ACCENT_PRIMARY)),
                    border: Border {
                        radius: 3.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                Space::new().width(9),
                home_btn,
            ]
            .align_y(Alignment::Center)
        ]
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

        col = col.push(container(hairline()).width(32).center_x(Length::Fill));
        col = col.push(
            container(svg_icon_btn(
                icons::plus(18.0, BramPalette::STATUS_ONLINE),
                44.0,
                false,
                false,
                true,
                Message::Navigate(AppRoute::Auth),
            ))
            .width(Length::Fill)
            .center_x(Length::Fill),
        );
        col = col.push(
            container(svg_icon_btn(
                icons::compass(18.0, BramPalette::TEXT_MUTED),
                44.0,
                false,
                false,
                true,
                Message::Navigate(AppRoute::Overview),
            ))
            .width(Length::Fill)
            .center_x(Length::Fill),
        );

        container(col)
            .width(68)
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
            container(Space::new().width(3).height(if active { 26 } else { 0 })).style(move |_| {
                container::Style {
                    background: Some(Background::Color(BramPalette::ACCENT_PRIMARY)),
                    border: Border {
                        radius: 3.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            });

        let btn = button(text(label.to_string()).size(14).font(FONT_BOLD))
            .width(44)
            .height(44)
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
                        radius: if active { 12.0.into() } else { 22.0.into() },
                        width: 1.0,
                        color: BramPalette::BORDER_SUBTLE,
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
                .unwrap_or("Сервер");
            nav = nav.push(text(srv_name).size(15).font(FONT_BOLD).color(Color::WHITE));
            nav = nav.push(Space::new().height(6));
            nav = nav.push(
                text("ТЕКСТОВЫЕ КАНАЛЫ")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_DIM),
            );
            for ch in self
                .channels
                .iter()
                .filter(|c| &c.server_id == srv_id && c.kind == ChannelKind::Text)
            {
                let active = self.active_channel_id.as_deref() == Some(ch.id.as_str());
                nav = nav.push(ghost_button(
                    format!("# {}", ch.name),
                    active,
                    Message::SelectChannel(ch.id.clone()),
                ));
            }
            nav = nav.push(Space::new().height(8));
            nav = nav.push(
                text("ГОЛОСОВЫЕ КАНАЛЫ")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_DIM),
            );
            for ch in self
                .channels
                .iter()
                .filter(|c| &c.server_id == srv_id && c.kind == ChannelKind::Voice)
            {
                let active = self.active_channel_id.as_deref() == Some(ch.id.as_str());
                nav = nav.push(ghost_button(
                    format!("🔊 {}", ch.name),
                    active,
                    Message::SelectChannel(ch.id.clone()),
                ));
            }
        } else {
            nav = nav.push(styled_input(
                "Найти пользователя",
                &self.search_query,
                Message::SearchChanged,
            ));
            nav = nav.push(Space::new().height(6));
            nav = nav.push(nav_item(
                icons::home(
                    16.0,
                    if self.route == AppRoute::Overview {
                        BramPalette::ACCENT_PRIMARY
                    } else {
                        BramPalette::TEXT_MUTED
                    },
                ),
                "Главная",
                self.route == AppRoute::Overview,
                Message::Navigate(AppRoute::Overview),
            ));
            nav = nav.push(nav_item(
                icons::users(
                    16.0,
                    if matches!(self.route, AppRoute::Friends(_)) {
                        BramPalette::ACCENT_PRIMARY
                    } else {
                        BramPalette::TEXT_MUTED
                    },
                ),
                "Друзья",
                matches!(self.route, AppRoute::Friends(_)),
                Message::Navigate(AppRoute::Friends(FriendTab::Online)),
            ));
            nav = nav.push(nav_item(
                icons::volume(
                    16.0,
                    if self.route == AppRoute::Voice {
                        BramPalette::ACCENT_PRIMARY
                    } else {
                        BramPalette::TEXT_MUTED
                    },
                ),
                "Голосовое лобби",
                self.route == AppRoute::Voice,
                Message::Navigate(AppRoute::Voice),
            ));
            nav = nav.push(Space::new().height(10));
            nav = nav.push(
                text("ПЕРЕПИСКИ")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_DIM),
            );
            nav = nav.push(nav_item(
                icons::hash(
                    16.0,
                    if self.route == AppRoute::Channel {
                        BramPalette::ACCENT_PRIMARY
                    } else {
                        BramPalette::TEXT_MUTED
                    },
                ),
                "общий",
                self.route == AppRoute::Channel,
                Message::Navigate(AppRoute::Channel),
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
                    text(user_label)
                        .size(13)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text(if self.connection == ConnectionStatus::Connected {
                        "● В сети"
                    } else {
                        "● Не в сети"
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
                .spacing(1),
                Space::new().width(Length::Fill),
                svg_icon_btn(
                    if self.muted {
                        icons::mic_off(16.0, Color::WHITE)
                    } else {
                        icons::mic(16.0, BramPalette::TEXT_PRIMARY)
                    },
                    32.0,
                    false,
                    self.muted,
                    false,
                    Message::ToggleMute,
                ),
                svg_icon_btn(
                    icons::headphones(
                        16.0,
                        if self.deafened {
                            Color::WHITE
                        } else {
                            BramPalette::TEXT_PRIMARY
                        }
                    ),
                    32.0,
                    false,
                    self.deafened,
                    false,
                    Message::ToggleDeafen,
                ),
                svg_icon_btn(
                    icons::settings(16.0, BramPalette::TEXT_PRIMARY),
                    32.0,
                    false,
                    false,
                    false,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Account)),
                ),
            ]
            .spacing(4)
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

        let mut sidebar_col = column![scrollable(nav).height(Length::Fill)].height(Length::Fill);

        if self.route == AppRoute::Voice {
            let voice_bar = container(
                column![
                    row![
                        status_pill("● Голосовая связь", BramPalette::STATUS_ONLINE),
                        Space::new().width(Length::Fill),
                        svg_icon_btn(
                            icons::phone_off(14.0, Color::WHITE),
                            28.0,
                            false,
                            true,
                            false,
                            Message::Navigate(AppRoute::Overview),
                        ),
                    ]
                    .align_y(Alignment::Center),
                    row![
                        secondary_button(
                            if self.camera_on {
                                "Камера: ВКЛ"
                            } else {
                                "Камера"
                            },
                            Message::ToggleCamera
                        ),
                        secondary_button(
                            if self.screen_sharing {
                                "Экран: ВКЛ"
                            } else {
                                "Экран"
                            },
                            Message::ToggleScreenShare
                        ),
                    ]
                    .spacing(6),
                ]
                .spacing(8),
            )
            .padding(10)
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_PANEL)),
                border: Border {
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                    ..Default::default()
                },
                ..Default::default()
            });
            sidebar_col = sidebar_col.push(voice_bar);
        }

        sidebar_col = sidebar_col.push(user_panel);

        container(sidebar_col)
            .width(244)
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
        let mut root = column![].width(Length::Fill).height(Length::Fill);

        if let Some(banner) = &self.status_banner {
            root = root.push(
                container(
                    row![
                        text(banner.as_str()).size(13).color(BramPalette::CARD_INK),
                        Space::new().width(Length::Fill),
                        secondary_button("Скрыть", Message::DismissBanner),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([8, 20])
                .style(|_| container::Style {
                    background: Some(Background::Color(BramPalette::BG_PANEL)),
                    border: Border {
                        width: 1.0,
                        color: BramPalette::BORDER_ACCENT,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
        }

        let body: Element<'_, Message> = match self.route {
            AppRoute::Overview => self.view_overview(),
            AppRoute::Auth => self.view_auth(),
            AppRoute::Mfa => self.view_mfa(),
            AppRoute::Friends(tab) => self.view_friends(tab),
            AppRoute::Channel => self.view_chat(),
            AppRoute::Voice => self.view_voice(),
            AppRoute::Settings(tab) => self.view_settings_fullscreen(tab),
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
        let header = container(
            row![
                text("Главная").size(15).font(FONT_BOLD).color(Color::WHITE),
                Space::new().width(Length::Fill),
                if self.session.is_some() {
                    secondary_button(
                        "Друзья",
                        Message::Navigate(AppRoute::Friends(FriendTab::Online)),
                    )
                } else {
                    primary_button("Войти", Message::Navigate(AppRoute::Auth))
                },
            ]
            .align_y(Alignment::Center),
        )
        .height(54)
        .padding([0, 24])
        .width(Length::Fill)
        .style(|_| container::Style {
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        });

        let hero_img = image(image::Handle::from_bytes(HERO_WEBP))
            .width(Length::Fill)
            .height(224)
            .content_fit(ContentFit::Cover);

        let hero_overlay = container(
            column![
                text("Твоя команда\nна связи")
                    .size(30)
                    .font(FONT_BOLD)
                    .color(Color::WHITE),
                text("Создай сервер для друзей или присоединяйся по приглашению.")
                    .size(13)
                    .color(BramPalette::TEXT_PRIMARY),
                Space::new().height(8),
                row![
                    primary_button("+ Создать сервер", Message::Navigate(AppRoute::Auth)),
                    secondary_button("Голосовое лобби", Message::Navigate(AppRoute::Voice)),
                ]
                .spacing(10),
            ]
            .spacing(8),
        )
        .width(Length::Fill)
        .height(224)
        .padding(28)
        .style(|_| {
            let grad = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                .add_stop(0.0, Color::from_rgba(0.05, 0.06, 0.07, 0.94))
                .add_stop(0.55, Color::from_rgba(0.05, 0.06, 0.07, 0.65))
                .add_stop(1.0, Color::from_rgba(0.05, 0.06, 0.07, 0.12));
            container::Style {
                background: Some(Background::Gradient(grad.into())),
                ..Default::default()
            }
        });

        let hero = container(stack![hero_img, hero_overlay])
            .width(Length::Fill)
            .height(224)
            .clip(true)
            .style(|_| container::Style {
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                },
                ..Default::default()
            });

        // Original Bram 3+1 layout: 3 atmospheric gradient art cards on left + 2 stacked widgets on right
        let left_3_cards = row![
            action_card(
                icons::server(30.0, BramPalette::CARD_INK),
                "Создать сервер",
                "Соберите свою команду",
                Color::from_rgb(
                    0x4A as f32 / 255.0,
                    0x1F as f32 / 255.0,
                    0x0F as f32 / 255.0
                ),
                Message::Navigate(AppRoute::Auth),
            ),
            action_card(
                icons::share(30.0, BramPalette::STATUS_ONLINE),
                "Присоединиться",
                "Войти по приглашению",
                Color::from_rgb(
                    0x1E as f32 / 255.0,
                    0x33 as f32 / 255.0,
                    0x1A as f32 / 255.0
                ),
                Message::Navigate(AppRoute::Auth),
            ),
            action_card(
                icons::user_plus(30.0, BramPalette::ACCENT_HOVER),
                "Найти друзей",
                "Поиск по имени или нику",
                Color::from_rgb(
                    0x40 as f32 / 255.0,
                    0x1C as f32 / 255.0,
                    0x14 as f32 / 255.0
                ),
                Message::Navigate(AppRoute::Friends(FriendTab::Online)),
            ),
        ]
        .spacing(12)
        .width(Length::FillPortion(3));

        let right_2_widgets = column![
            panel_card(
                column![
                    row![
                        icons::headphones(14.0, BramPalette::ACCENT_PRIMARY),
                        text("Голосовая связь")
                            .size(13)
                            .font(FONT_BOLD)
                            .color(Color::WHITE),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                    text("Выбери голосовой канал на сервере или позвони другу.")
                        .size(12)
                        .color(BramPalette::TEXT_MUTED),
                ]
                .spacing(6)
                .into(),
            ),
            panel_card(
                column![
                    row![
                        icons::users(14.0, BramPalette::STATUS_ONLINE),
                        text("Друзья в сети")
                            .size(13)
                            .font(FONT_BOLD)
                            .color(Color::WHITE),
                        Space::new().width(Length::Fill),
                        text("0")
                            .size(12)
                            .font(FONT_MONO)
                            .color(BramPalette::TEXT_MUTED),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                    text("Пока никого нет в сети.")
                        .size(12)
                        .color(BramPalette::TEXT_MUTED),
                ]
                .spacing(6)
                .into(),
            ),
        ]
        .spacing(12)
        .width(Length::FillPortion(1));

        let mut servers_col = column![
            row![
                text("Мои серверы")
                    .size(14)
                    .font(FONT_BOLD)
                    .color(Color::WHITE),
                Space::new().width(Length::Fill),
                text(format!("{}", self.servers.len()))
                    .size(12)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_MUTED),
            ]
            .align_y(Alignment::Center)
        ]
        .spacing(10);

        if self.servers.is_empty() {
            servers_col = servers_col.push(
                row![
                    container(styled_input(
                        "Вставьте код приглашения (например, bram://invite/ABC)...",
                        &self.invite_code,
                        Message::InviteCodeChanged
                    ))
                    .width(Length::Fill),
                    primary_button("Присоединиться", Message::Navigate(AppRoute::Auth)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        } else {
            for s in &self.servers {
                servers_col = servers_col.push(ghost_button(
                    s.name.clone(),
                    false,
                    Message::SelectServer(s.id.clone()),
                ));
            }
        }

        let center_content = container(
            column![
                hero,
                row![left_3_cards, right_2_widgets].spacing(14),
                panel_card(servers_col.into()),
            ]
            .spacing(16)
            .max_width(1060),
        )
        .width(Length::Fill)
        .padding(24)
        .center_x(Length::Fill);

        column![header, scrollable(center_content).height(Length::Fill)]
            .height(Length::Fill)
            .into()
    }

    fn view_auth(&self) -> Element<'_, Message> {
        let left_art = container(stack![
            image(image::Handle::from_bytes(HERO_WEBP))
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover),
            container(
                column![
                    row![
                        image(image::Handle::from_bytes(LOGO_PNG))
                            .width(34)
                            .height(34)
                            .content_fit(ContentFit::Contain),
                        text("BRAM").size(22).font(FONT_BOLD).color(Color::WHITE),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    Space::new().height(Length::Fill),
                    text("Твоя команда.\nБез задержек.")
                        .size(32)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text("Голосовые комнаты, стрим экрана 1080p60 и сквозное P2P-шифрование в нативном Rust-клиенте.")
                        .size(14)
                        .color(BramPalette::TEXT_PRIMARY),
                ]
                .spacing(12)
                .padding(36),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| {
                let grad = gradient::Linear::new(Radians(0.0))
                    .add_stop(0.0, Color::from_rgba(0.04, 0.05, 0.06, 0.92))
                    .add_stop(0.6, Color::from_rgba(0.04, 0.05, 0.06, 0.55))
                    .add_stop(1.0, Color::from_rgba(0.04, 0.05, 0.06, 0.78));
                container::Style {
                    background: Some(Background::Gradient(grad.into())),
                    ..Default::default()
                }
            }),
        ])
        .width(Length::FillPortion(5))
        .height(Length::Fill)
        .clip(true);

        let mut actions = row![
            primary_button("Войти", Message::SubmitAuth),
            secondary_button("Код MFA", Message::Navigate(AppRoute::Mfa)),
        ]
        .spacing(10);

        if self.session.is_some() {
            actions = actions.push(danger_button("Выйти", Message::SignOut));
        }

        let mut form = column![
            text("С возвращением")
                .size(24)
                .font(FONT_BOLD)
                .color(Color::WHITE),
            text("Войдите в свой аккаунт Bram")
                .size(13)
                .color(BramPalette::TEXT_MUTED),
            Space::new().height(6),
            styled_input("Email", &self.auth_email, Message::AuthEmailChanged),
            styled_input("Пароль", &self.auth_password, Message::AuthPasswordChanged),
            actions,
            hairline(),
            secondary_button(
                if self.show_server_config {
                    "Скрыть настройки сервера"
                } else {
                    "Настройки сервера Supabase"
                },
                Message::ToggleServerConfig
            ),
        ]
        .spacing(12);

        if self.show_server_config {
            form = form.push(styled_input(
                "Supabase URL (https://...supabase.co)",
                &self.supabase_url,
                Message::SupabaseUrlChanged,
            ));
            form = form.push(styled_input(
                "Supabase Anon Key",
                &self.supabase_anon_key,
                Message::SupabaseKeyChanged,
            ));
        }

        let right_panel = container(container(panel_card(form.into())).max_width(420))
            .width(Length::FillPortion(4))
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(28);

        row![left_art, right_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_mfa(&self) -> Element<'_, Message> {
        container(
            container(panel_card(
                column![
                    text("Двухфакторная аутентификация (TOTP)")
                        .size(18)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    styled_input("6-значный код", &self.mfa_code, Message::MfaCodeChanged),
                    row![
                        primary_button("Подтвердить", Message::SubmitMfa),
                        secondary_button("Назад", Message::Navigate(AppRoute::Auth)),
                    ]
                    .spacing(10),
                ]
                .spacing(12)
                .into(),
            ))
            .max_width(440),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(24)
        .into()
    }

    fn view_friends(&self, tab: FriendTab) -> Element<'_, Message> {
        let tabs = row![
            secondary_button(
                "В сети",
                Message::Navigate(AppRoute::Friends(FriendTab::Online))
            ),
            secondary_button("Все", Message::Navigate(AppRoute::Friends(FriendTab::All))),
            secondary_button(
                "Ожидающие",
                Message::Navigate(AppRoute::Friends(FriendTab::Pending))
            ),
            secondary_button(
                "Заблокированные",
                Message::Navigate(AppRoute::Friends(FriendTab::Blocked))
            ),
        ]
        .spacing(8);

        column![
            container(
                row![
                    text("Друзья").size(15).font(FONT_BOLD).color(Color::WHITE),
                    Space::new().width(16),
                    tabs,
                ]
                .align_y(Alignment::Center),
            )
            .height(52)
            .padding([0, 20])
            .width(Length::Fill)
            .style(|_| container::Style {
                border: Border {
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                    ..Default::default()
                },
                ..Default::default()
            }),
            container(panel_card(
                text(format!(
                    "Вкладка: {tab:?}. Войдите в аккаунт для загрузки друзей."
                ))
                .size(13)
                .color(BramPalette::TEXT_MUTED)
                .into(),
            ))
            .padding(20),
        ]
        .height(Length::Fill)
        .into()
    }

    fn view_chat(&self) -> Element<'_, Message> {
        let header = container(
            row![
                text("# общий").size(15).font(FONT_BOLD).color(Color::WHITE),
                Space::new().width(Length::Fill),
                status_pill("E2EE READY", BramPalette::STATUS_ONLINE),
            ]
            .align_y(Alignment::Center),
        )
        .height(48)
        .padding([0, 20])
        .width(Length::Fill)
        .style(|_| container::Style {
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        });

        let mut msg_list = column![
            Space::new().height(Length::Fill),
            text("Добро пожаловать в #общий!")
                .size(22)
                .font(FONT_BOLD)
                .color(Color::WHITE),
            text("Это начало канала.")
                .size(13)
                .color(BramPalette::TEXT_MUTED),
            Space::new().height(12),
        ]
        .spacing(10)
        .padding(20);

        for m in &self.messages {
            let initials: String = m.author.chars().take(2).collect::<String>().to_uppercase();
            msg_list = msg_list.push(
                row![
                    avatar_badge(initials, BramPalette::BG_ELEVATED),
                    column![
                        row![
                            text(m.author.as_str())
                                .size(14)
                                .font(FONT_BOLD)
                                .color(Color::WHITE),
                            text(m.timestamp.as_str())
                                .size(11)
                                .font(FONT_MONO)
                                .color(BramPalette::TEXT_DIM),
                        ]
                        .spacing(8),
                        text(m.content.as_str())
                            .size(14)
                            .color(BramPalette::TEXT_PRIMARY),
                    ]
                    .spacing(2),
                ]
                .spacing(10),
            );
        }

        let composer = container(
            container(
                row![
                    svg_icon_btn(
                        icons::plus(16.0, BramPalette::TEXT_MUTED),
                        34.0,
                        false,
                        false,
                        true,
                        Message::Navigate(AppRoute::Auth),
                    ),
                    composer_input(
                        "Написать в #общий",
                        &self.composer_text,
                        Message::ComposerChanged
                    ),
                    svg_icon_btn(
                        icons::mic(16.0, BramPalette::TEXT_MUTED),
                        34.0,
                        false,
                        false,
                        true,
                        Message::ToggleMute,
                    ),
                    svg_icon_btn(
                        icons::send(16.0, Color::WHITE),
                        34.0,
                        true,
                        false,
                        true,
                        Message::SendMessage,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(|_| container::Style {
                background: Some(Background::Color(BramPalette::BG_PANEL)),
                border: Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: BramPalette::BORDER_SUBTLE,
                },
                ..Default::default()
            }),
        )
        .padding([12, 20]);

        column![header, scrollable(msg_list).height(Length::Fill), composer]
            .height(Length::Fill)
            .into()
    }

    fn view_voice(&self) -> Element<'_, Message> {
        let header = container(
            row![
                text("🔊 Общий")
                    .size(15)
                    .font(FONT_BOLD)
                    .color(Color::WHITE),
                Space::new().width(10),
                status_pill("● Подключено", BramPalette::STATUS_ONLINE),
                status_pill(
                    self.gpu_adapter_summary.clone(),
                    BramPalette::ACCENT_PRIMARY
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .height(48)
        .padding([0, 20])
        .width(Length::Fill)
        .style(|_| container::Style {
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        });

        // Clean dark stage like original Bram VoiceView
        let stage = container(
            column![
                Space::new().height(Length::Fill),
                container(avatar_badge("BR", BramPalette::ACCENT_PRIMARY)).center_x(Length::Fill),
                Space::new().height(Length::Fill),
                row![status_pill(
                    if self.muted {
                        "🔇 Вы (мут)"
                    } else {
                        "🎙 Вы"
                    },
                    if self.muted {
                        BramPalette::STATUS_DANGER
                    } else {
                        BramPalette::TEXT_PRIMARY
                    }
                ),],
            ]
            .padding(16),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.03, 0.04, 0.05))),
            border: Border {
                radius: 14.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        });

        // Centered floating pill dock with crisp circular SVG controls
        let dock = container(
            row![
                svg_icon_btn(
                    if self.muted {
                        icons::mic_off(18.0, Color::WHITE)
                    } else {
                        icons::mic(18.0, Color::WHITE)
                    },
                    44.0,
                    false,
                    self.muted,
                    true,
                    Message::ToggleMute,
                ),
                svg_icon_btn(
                    icons::headphones(18.0, Color::WHITE),
                    44.0,
                    false,
                    self.deafened,
                    true,
                    Message::ToggleDeafen,
                ),
                svg_icon_btn(
                    icons::video(18.0, Color::WHITE),
                    44.0,
                    self.camera_on,
                    false,
                    true,
                    Message::ToggleCamera,
                ),
                svg_icon_btn(
                    icons::monitor(18.0, Color::WHITE),
                    44.0,
                    self.screen_sharing,
                    false,
                    true,
                    Message::ToggleScreenShare,
                ),
                svg_icon_btn(
                    icons::settings(18.0, Color::WHITE),
                    44.0,
                    false,
                    false,
                    true,
                    Message::Navigate(AppRoute::Settings(SettingsTab::VoiceAndVideo)),
                ),
                svg_icon_btn(
                    icons::phone_off(18.0, Color::WHITE),
                    44.0,
                    false,
                    true,
                    true,
                    Message::Navigate(AppRoute::Overview),
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([10, 16])
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_PANEL)),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 24.0,
            },
            snap: false,
            text_color: None,
        });

        column![
            header,
            container(stage).padding(20).height(Length::Fill),
            container(dock)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([0, 0]),
            Space::new().height(16),
        ]
        .height(Length::Fill)
        .into()
    }

    fn view_settings_fullscreen(&self, tab: SettingsTab) -> Element<'_, Message> {
        let left_nav = container(
            column![
                text("НАСТРОЙКИ ПОЛЬЗОВАТЕЛЯ")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_DIM),
                ghost_button(
                    "Мой аккаунт",
                    tab == SettingsTab::Account,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Account))
                ),
                ghost_button(
                    "Безопасность и P2P",
                    tab == SettingsTab::Security,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Security))
                ),
                Space::new().height(12),
                text("НАСТРОЙКИ ПРИЛОЖЕНИЯ")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_DIM),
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
                    "Обновления",
                    tab == SettingsTab::Updates,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Updates))
                ),
                ghost_button(
                    "Админ",
                    tab == SettingsTab::Admin,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Admin))
                ),
                Space::new().height(Length::Fill),
                danger_button("Выйти", Message::SignOut),
            ]
            .spacing(6)
            .padding(20),
        )
        .width(248)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_SIDEBAR)),
            border: Border {
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
                ..Default::default()
            },
            ..Default::default()
        });

        let content: Element<'_, Message> = match tab {
            SettingsTab::Account => {
                let accents = [
                    BramPalette::ACCENT_PRIMARY,
                    BramPalette::STATUS_ONLINE,
                    Color::from_rgb(
                        0x7C as f32 / 255.0,
                        0x3A as f32 / 255.0,
                        0xED as f32 / 255.0,
                    ),
                    BramPalette::STATUS_DANGER,
                ];
                let banner_accent = accents[self.profile_accent_idx % accents.len()];

                let mut swatch_row = row![].spacing(8);
                for (i, c) in accents.iter().enumerate() {
                    let selected = i == self.profile_accent_idx;
                    let color = *c;
                    swatch_row = swatch_row.push(
                        button(Space::new().width(28).height(28))
                            .style(move |_, _| button::Style {
                                background: Some(Background::Color(color)),
                                border: Border {
                                    radius: 8.0.into(),
                                    width: if selected { 2.0 } else { 1.0 },
                                    color: if selected {
                                        Color::WHITE
                                    } else {
                                        BramPalette::BORDER_SUBTLE
                                    },
                                },
                                ..Default::default()
                            })
                            .on_press(Message::SelectProfileAccent(i)),
                    );
                }

                let editor = panel_card(
                    column![
                        text("Профиль").size(18).font(FONT_BOLD).color(Color::WHITE),
                        text("ОТОБРАЖАЕМОЕ ИМЯ")
                            .size(11)
                            .font(FONT_MONO)
                            .color(BramPalette::TEXT_DIM),
                        styled_input("Имя", &self.profile_name, Message::ProfileNameChanged),
                        text("СТАТУС")
                            .size(11)
                            .font(FONT_MONO)
                            .color(BramPalette::TEXT_DIM),
                        styled_input(
                            "Статус",
                            &self.profile_status,
                            Message::ProfileStatusChanged
                        ),
                        text("ОБО МНЕ")
                            .size(11)
                            .font(FONT_MONO)
                            .color(BramPalette::TEXT_DIM),
                        styled_input(
                            "Коротко о себе…",
                            &self.profile_bio,
                            Message::ProfileBioChanged
                        ),
                        text("ЦВЕТ ПРОФИЛЯ")
                            .size(11)
                            .font(FONT_MONO)
                            .color(BramPalette::TEXT_DIM),
                        swatch_row,
                        Space::new().height(4),
                        primary_button("Сохранить", Message::SaveProfile),
                    ]
                    .spacing(10)
                    .into(),
                );

                let initials: String = self
                    .profile_name
                    .chars()
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                let preview = container(column![
                    container(Space::new().width(Length::Fill).height(76)).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(banner_accent)),
                            ..Default::default()
                        }
                    }),
                    container(
                        column![
                            avatar_badge(initials, banner_accent),
                            text(self.profile_name.as_str())
                                .size(16)
                                .font(FONT_BOLD)
                                .color(Color::WHITE),
                            text(format!("@{}", self.profile_name.to_lowercase()))
                                .size(12)
                                .font(FONT_MONO)
                                .color(BramPalette::TEXT_MUTED),
                            hairline(),
                            text(self.profile_status.as_str())
                                .size(13)
                                .color(BramPalette::TEXT_PRIMARY),
                        ]
                        .spacing(8),
                    )
                    .padding(16),
                ])
                .width(260)
                .clip(true)
                .style(|_| container::Style {
                    background: Some(Background::Color(BramPalette::BG_PANEL)),
                    border: Border {
                        radius: 12.0.into(),
                        width: 1.0,
                        color: BramPalette::BORDER_SUBTLE,
                    },
                    ..Default::default()
                });

                row![editor, preview].spacing(16).into()
            }
            SettingsTab::Appearance => panel_card(
                column![
                    text("Внешний вид")
                        .size(18)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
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
                .spacing(10)
                .into(),
            ),
            SettingsTab::VoiceAndVideo => panel_card(
                column![
                    text("Голос и видео")
                        .size(18)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    ghost_button(
                        if self.ptt_enabled {
                            "Push-to-Talk: ВКЛ"
                        } else {
                            "Push-to-Talk: ВЫКЛ"
                        },
                        self.ptt_enabled,
                        Message::TogglePtt,
                    ),
                    text(format!("Media Engine: {}", self.gpu_adapter_summary))
                        .size(13)
                        .font(FONT_MONO)
                        .color(BramPalette::TEXT_MUTED),
                ]
                .spacing(10)
                .into(),
            ),
            SettingsTab::Security => panel_card(
                column![
                    text("Безопасность и P2P")
                        .size(18)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text(format!(
                        "Fingerprint: {}",
                        self.p2p_fingerprint.as_deref().unwrap_or("не задан")
                    ))
                    .size(12)
                    .font(FONT_MONO)
                    .color(BramPalette::CARD_INK),
                    text(format!("Migration Journal: {:?}", self.migration_state))
                        .size(12)
                        .font(FONT_MONO)
                        .color(BramPalette::TEXT_MUTED),
                    text(format!("TOFU записей: {}", self.tofu_count))
                        .size(12)
                        .font(FONT_MONO)
                        .color(BramPalette::TEXT_MUTED),
                    primary_button(
                        "Сгенерировать тестовую Identity",
                        Message::GenerateP2pIdentity
                    ),
                ]
                .spacing(10)
                .into(),
            ),
            _ => panel_card(
                column![
                    text(format!("{tab:?}"))
                        .size(18)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text("Настройки раздела синхронизируются с вашим профилем.")
                        .size(13)
                        .color(BramPalette::TEXT_MUTED),
                ]
                .spacing(8)
                .into(),
            ),
        };

        let right_area = container(
            column![
                row![
                    Space::new().width(Length::Fill),
                    column![
                        svg_icon_btn(
                            icons::close(16.0, BramPalette::TEXT_PRIMARY),
                            36.0,
                            false,
                            false,
                            true,
                            Message::Navigate(AppRoute::Overview),
                        ),
                        text("ESC")
                            .size(10)
                            .font(FONT_MONO)
                            .color(BramPalette::TEXT_DIM),
                    ]
                    .spacing(4)
                    .align_x(Alignment::Center),
                ],
                container(content).max_width(720),
            ]
            .spacing(16)
            .padding(28),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_APP)),
            ..Default::default()
        });

        row![left_nav, right_area]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_member_list(&self) -> Element<'_, Message> {
        let mut col = column![
            text("УЧАСТНИКИ")
                .size(11)
                .font(FONT_MONO)
                .color(BramPalette::TEXT_DIM)
        ]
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
