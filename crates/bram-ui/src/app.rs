use bram_core::models::{
    AppRoute, ChannelKind, ChannelSummary, ChatMessage, ConnectionStatus, FriendTab, MemberSummary,
    ServerSummary, SettingsTab,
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
    FONT_BOLD, FONT_MONO, FONT_SEMIBOLD, avatar_badge, composer_input, danger_button, ghost_button,
    hairline, panel_card, primary_button, secondary_button, status_pill, styled_input,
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
            size: iced::Size::new(1320.0, 820.0),
            min_size: Some(iced::Size::new(980.0, 640.0)),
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
            profile_status: "В арене Bram".to_string(),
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
                self.route = AppRoute::Overview;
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
                self.active_channel_id = Some(id.clone());
                if let (Ok(cfg), Some(sess)) = (self.current_config(), self.session.clone()) {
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

    fn island<'a>(content: Element<'a, Message>) -> container::Container<'a, Message> {
        container(content).clip(true).style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_SIDEBAR)),
            border: Border {
                radius: 16.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
                offset: Vector::new(0.0, 10.0),
                blur_radius: 28.0,
            },
            snap: false,
            text_color: None,
        })
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut root = column![self.view_hud_bar()].spacing(12).padding(12);

        if let Some(banner) = &self.status_banner {
            root = root.push(
                Self::island(
                    row![
                        text(banner.as_str()).size(13).color(BramPalette::CARD_INK),
                        Space::new().width(Length::Fill),
                        secondary_button("Скрыть", Message::DismissBanner),
                    ]
                    .align_y(Alignment::Center)
                    .into(),
                )
                .padding([8, 16])
                .width(Length::Fill),
            );
        }

        let body: Element<'_, Message> = match self.route {
            AppRoute::Overview | AppRoute::Channel | AppRoute::Voice => self.view_arena_split(),
            AppRoute::Friends(tab) => self.view_squad_island(tab),
            AppRoute::Auth => self.view_auth_island(),
            AppRoute::Mfa => self.view_mfa_island(),
            AppRoute::Settings(tab) => self.view_settings_islands(tab),
        };

        root = root.push(body);

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.025, 0.028, 0.036))),
                ..Default::default()
            })
            .into()
    }

    fn hud_tab<'a>(&self, label: &'a str, active: bool, target: AppRoute) -> Element<'a, Message> {
        button(
            text(label)
                .size(12)
                .font(if active { FONT_BOLD } else { FONT_SEMIBOLD }),
        )
        .padding([7, 14])
        .style(move |_, status| {
            let bg = if active {
                BramPalette::ACCENT_PRIMARY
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
                    BramPalette::TEXT_MUTED
                },
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .on_press(Message::Navigate(target))
        .into()
    }

    fn view_hud_bar(&self) -> Element<'_, Message> {
        let nav_pill = container(
            row![
                self.hud_tab(
                    "ARENA",
                    matches!(
                        self.route,
                        AppRoute::Overview | AppRoute::Channel | AppRoute::Voice
                    ),
                    AppRoute::Overview
                ),
                self.hud_tab(
                    "SQUAD",
                    matches!(self.route, AppRoute::Friends(_)),
                    AppRoute::Friends(FriendTab::Online)
                ),
                self.hud_tab(
                    "VAULT",
                    matches!(self.route, AppRoute::Settings(SettingsTab::Security)),
                    AppRoute::Settings(SettingsTab::Security)
                ),
                self.hud_tab(
                    "SETTINGS",
                    matches!(self.route, AppRoute::Settings(t) if t != SettingsTab::Security),
                    AppRoute::Settings(SettingsTab::Account)
                ),
            ]
            .spacing(4),
        )
        .padding(4)
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_VOID)),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        });

        let auth_btn: Element<'_, Message> = if self.session.is_some() {
            status_pill("● ONLINE", BramPalette::STATUS_ONLINE)
        } else {
            primary_button("Войти", Message::Navigate(AppRoute::Auth))
        };

        Self::island(
            row![
                row![
                    image(image::Handle::from_bytes(LOGO_PNG))
                        .width(26)
                        .height(26)
                        .content_fit(ContentFit::Contain),
                    text("BRAM").size(15).font(FONT_BOLD).color(Color::WHITE),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                Space::new().width(8),
                nav_pill,
                Space::new().width(Length::Fill),
                container(styled_input(
                    "⌘K  Поиск каналов, друзей или инвайт…",
                    &self.search_query,
                    Message::SearchChanged
                ))
                .width(260),
                Space::new().width(8),
                svg_icon_btn(
                    if self.muted {
                        icons::mic_off(16.0, Color::WHITE)
                    } else {
                        icons::mic(16.0, BramPalette::TEXT_PRIMARY)
                    },
                    34.0,
                    false,
                    self.muted,
                    true,
                    Message::ToggleMute,
                ),
                svg_icon_btn(
                    icons::headphones(16.0, Color::WHITE),
                    34.0,
                    false,
                    self.deafened,
                    true,
                    Message::ToggleDeafen,
                ),
                auth_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        )
        .height(58)
        .padding([0, 16])
        .width(Length::Fill)
        .into()
    }

    /// Revolutionary Simultaneous Split-View Arena:
    /// Left Island (62%): Live Voice/Stream Stage + Squad Tiles + Floating Media Dock
    /// Right Island (38%): Always-On Comms Feed + Quick-Join + Pill Composer
    fn view_arena_split(&self) -> Element<'_, Message> {
        let hero_banner = container(stack![
            image(image::Handle::from_bytes(HERO_WEBP))
                .width(Length::Fill)
                .height(188)
                .content_fit(ContentFit::Cover),
            container(
                column![
                    row![
                        status_pill("ARENA // LIVE", BramPalette::ACCENT_PRIMARY),
                        status_pill(self.gpu_adapter_summary.clone(), BramPalette::STATUS_ONLINE),
                    ]
                    .spacing(8),
                    text("Командный центр Bram")
                        .size(26)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text("Голос, стрим экрана 1080p60 и чат команды на одном экране без переключений.")
                        .size(13)
                        .color(BramPalette::TEXT_PRIMARY),
                ]
                .spacing(8)
                .padding(24),
            )
            .width(Length::Fill)
            .height(188)
            .style(|_| {
                let grad = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, Color::from_rgba(0.04, 0.05, 0.06, 0.94))
                    .add_stop(0.6, Color::from_rgba(0.04, 0.05, 0.06, 0.68))
                    .add_stop(1.0, Color::from_rgba(0.04, 0.05, 0.06, 0.14));
                container::Style {
                    background: Some(Background::Gradient(grad.into())),
                    ..Default::default()
                }
            }),
        ])
        .width(Length::Fill)
        .height(188)
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        });

        let squad_tiles = row![
            panel_card(
                column![
                    row![
                        avatar_badge("BR", BramPalette::ACCENT_PRIMARY),
                        column![
                            text(self.profile_name.as_str())
                                .size(14)
                                .font(FONT_BOLD)
                                .color(Color::WHITE),
                            text(self.profile_status.as_str())
                                .size(11)
                                .color(BramPalette::TEXT_MUTED),
                        ]
                        .spacing(2),
                        Space::new().width(Length::Fill),
                        status_pill(
                            if self.muted { "MUTED" } else { "LIVE" },
                            if self.muted {
                                BramPalette::STATUS_DANGER
                            } else {
                                BramPalette::STATUS_ONLINE
                            }
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                ]
                .into(),
            ),
            panel_card(
                column![
                    row![
                        svg_icon_btn(
                            icons::monitor(18.0, Color::WHITE),
                            36.0,
                            self.screen_sharing,
                            false,
                            false,
                            Message::ToggleScreenShare,
                        ),
                        column![
                            text("Стрим экрана")
                                .size(14)
                                .font(FONT_BOLD)
                                .color(Color::WHITE),
                            text(if self.screen_sharing {
                                "Активен • 1080p60"
                            } else {
                                "Готов к запуску"
                            })
                            .size(11)
                            .color(BramPalette::TEXT_MUTED),
                        ]
                        .spacing(2),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                ]
                .into(),
            ),
        ]
        .spacing(12);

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
        .padding([10, 18])
        .style(|_| container::Style {
            background: Some(Background::Color(BramPalette::BG_VOID)),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        });

        let left_island = Self::island(
            column![
                hero_banner,
                squad_tiles,
                Space::new().height(Length::Fill),
                container(dock).width(Length::Fill).center_x(Length::Fill),
            ]
            .spacing(14)
            .padding(16)
            .height(Length::Fill)
            .into(),
        )
        .width(Length::FillPortion(62))
        .height(Length::Fill);

        // Right Island: Always-On Live Comms
        let mut msg_col = column![].spacing(10).padding(14);
        if self.messages.is_empty() {
            msg_col = msg_col.push(
                column![
                    text("Добро пожаловать в #общий")
                        .size(16)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text("Войдите в аккаунт или вставьте инвайт-код, чтобы загрузить живой чат.")
                        .size(12)
                        .color(BramPalette::TEXT_MUTED),
                    Space::new().height(6),
                    row![
                        styled_input(
                            "bram://invite/...",
                            &self.invite_code,
                            Message::InviteCodeChanged
                        ),
                        primary_button("Войти", Message::Navigate(AppRoute::Auth)),
                    ]
                    .spacing(8),
                ]
                .spacing(6),
            );
        } else {
            for m in &self.messages {
                let initials: String = m.author.chars().take(2).collect::<String>().to_uppercase();
                msg_col = msg_col.push(
                    row![
                        avatar_badge(initials, BramPalette::BG_ELEVATED),
                        column![
                            row![
                                text(m.author.as_str())
                                    .size(13)
                                    .font(FONT_BOLD)
                                    .color(Color::WHITE),
                                text(m.timestamp.as_str())
                                    .size(10)
                                    .font(FONT_MONO)
                                    .color(BramPalette::TEXT_DIM),
                            ]
                            .spacing(6),
                            text(m.content.as_str())
                                .size(13)
                                .color(BramPalette::TEXT_PRIMARY),
                        ]
                        .spacing(2),
                    ]
                    .spacing(8),
                );
            }
        }

        let composer = container(
            row![
                composer_input(
                    "Написать в #общий…",
                    &self.composer_text,
                    Message::ComposerChanged
                ),
                svg_icon_btn(
                    icons::send(15.0, Color::WHITE),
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
            background: Some(Background::Color(BramPalette::BG_VOID)),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: BramPalette::BORDER_SUBTLE,
            },
            ..Default::default()
        });

        let right_island = Self::island(
            column![
                row![
                    icons::hash(16.0, BramPalette::ACCENT_PRIMARY),
                    text("общий").size(15).font(FONT_BOLD).color(Color::WHITE),
                    Space::new().width(Length::Fill),
                    status_pill("E2EE", BramPalette::STATUS_ONLINE),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                hairline(),
                scrollable(msg_col).height(Length::Fill),
                composer,
            ]
            .spacing(10)
            .padding(16)
            .height(Length::Fill)
            .into(),
        )
        .width(Length::FillPortion(38))
        .height(Length::Fill);

        row![left_island, right_island]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_squad_island(&self, tab: FriendTab) -> Element<'_, Message> {
        Self::island(
            column![
                row![
                    text("SQUAD & СЕРВЕРЫ")
                        .size(18)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    Space::new().width(12),
                    secondary_button(
                        "В сети",
                        Message::Navigate(AppRoute::Friends(FriendTab::Online))
                    ),
                    secondary_button("Все", Message::Navigate(AppRoute::Friends(FriendTab::All))),
                    secondary_button(
                        "Ожидающие",
                        Message::Navigate(AppRoute::Friends(FriendTab::Pending))
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                hairline(),
                text(format!(
                    "Активный фильтр: {tab:?}. Серверов загружено: {}.",
                    self.servers.len()
                ))
                .size(13)
                .color(BramPalette::TEXT_MUTED),
            ]
            .spacing(14)
            .padding(24)
            .height(Length::Fill)
            .into(),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_auth_island(&self) -> Element<'_, Message> {
        let left_art = container(stack![
            image(image::Handle::from_bytes(HERO_WEBP))
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover),
            container(
                column![
                    text("Твоя команда.\nБез задержек.")
                        .size(32)
                        .font(FONT_BOLD)
                        .color(Color::WHITE),
                    text("Нативный Rust-клиент: голос, стрим 1080p60 и P2P E2EE.")
                        .size(14)
                        .color(BramPalette::TEXT_PRIMARY),
                ]
                .spacing(10)
                .padding(32),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.04, 0.05, 0.06, 0.72))),
                ..Default::default()
            }),
        ])
        .width(Length::FillPortion(5))
        .height(Length::Fill)
        .clip(true);

        let mut form = column![
            text("Вход в Bram")
                .size(22)
                .font(FONT_BOLD)
                .color(Color::WHITE),
            styled_input("Email", &self.auth_email, Message::AuthEmailChanged),
            styled_input("Пароль", &self.auth_password, Message::AuthPasswordChanged),
            row![
                primary_button("Войти", Message::SubmitAuth),
                secondary_button("Код MFA", Message::Navigate(AppRoute::Mfa)),
            ]
            .spacing(10),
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
                "Supabase URL",
                &self.supabase_url,
                Message::SupabaseUrlChanged,
            ));
            form = form.push(styled_input(
                "Supabase Anon Key",
                &self.supabase_anon_key,
                Message::SupabaseKeyChanged,
            ));
        }

        let right = container(container(panel_card(form.into())).max_width(420))
            .width(Length::FillPortion(4))
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(24);

        Self::island(row![left_art, right].height(Length::Fill).into())
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_mfa_island(&self) -> Element<'_, Message> {
        Self::island(
            container(
                container(panel_card(
                    column![
                        text("MFA TOTP")
                            .size(20)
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
                .max_width(420),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into(),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_settings_islands(&self, tab: SettingsTab) -> Element<'_, Message> {
        let nav = Self::island(
            column![
                text("НАСТРОЙКИ")
                    .size(11)
                    .font(FONT_MONO)
                    .color(BramPalette::TEXT_DIM),
                ghost_button(
                    "Профиль",
                    tab == SettingsTab::Account,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Account))
                ),
                ghost_button(
                    "Безопасность и P2P",
                    tab == SettingsTab::Security,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Security))
                ),
                ghost_button(
                    "Голос и видео",
                    tab == SettingsTab::VoiceAndVideo,
                    Message::Navigate(AppRoute::Settings(SettingsTab::VoiceAndVideo))
                ),
                ghost_button(
                    "Внешний вид",
                    tab == SettingsTab::Appearance,
                    Message::Navigate(AppRoute::Settings(SettingsTab::Appearance))
                ),
                Space::new().height(Length::Fill),
                danger_button("Выйти", Message::SignOut),
            ]
            .spacing(6)
            .padding(16)
            .height(Length::Fill)
            .into(),
        )
        .width(240)
        .height(Length::Fill);

        let body: Element<'_, Message> = match tab {
            SettingsTab::Security => panel_card(
                column![
                    text("Безопасность и P2P (Ed25519 + ML-DSA-65)")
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
                    primary_button(
                        "Сгенерировать тестовую Identity",
                        Message::GenerateP2pIdentity
                    ),
                ]
                .spacing(10)
                .into(),
            ),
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
                let accent = accents[self.profile_accent_idx % accents.len()];
                panel_card(
                    column![
                        text("Профиль").size(18).font(FONT_BOLD).color(Color::WHITE),
                        styled_input("Имя", &self.profile_name, Message::ProfileNameChanged),
                        styled_input(
                            "Статус",
                            &self.profile_status,
                            Message::ProfileStatusChanged
                        ),
                        row![
                            avatar_badge(
                                self.profile_name
                                    .chars()
                                    .take(2)
                                    .collect::<String>()
                                    .to_uppercase(),
                                accent
                            ),
                            text(self.profile_name.as_str())
                                .size(15)
                                .font(FONT_BOLD)
                                .color(Color::WHITE),
                            Space::new().width(Length::Fill),
                            primary_button("Сохранить", Message::SaveProfile),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(12)
                    .into(),
                )
            }
            _ => panel_card(
                column![
                    text(format!("{tab:?}"))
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
                    ghost_button(
                        if self.reduce_motion {
                            "Уменьшение анимаций: ВКЛ"
                        } else {
                            "Уменьшение анимаций: ВЫКЛ"
                        },
                        self.reduce_motion,
                        Message::ToggleReduceMotion,
                    ),
                ]
                .spacing(10)
                .into(),
            ),
        };

        let content = Self::island(
            column![
                row![
                    Space::new().width(Length::Fill),
                    svg_icon_btn(
                        icons::close(16.0, BramPalette::TEXT_PRIMARY),
                        34.0,
                        false,
                        false,
                        true,
                        Message::Navigate(AppRoute::Overview),
                    ),
                ],
                body,
            ]
            .spacing(14)
            .padding(20)
            .height(Length::Fill)
            .into(),
        )
        .width(Length::Fill)
        .height(Length::Fill);

        row![nav, content]
            .spacing(12)
            .width(Length::Fill)
            .height(Length::Fill)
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
