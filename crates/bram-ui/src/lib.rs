use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use bram_media::{AudioEngine, CaptureConfig, EncoderBackend, LiveKitSignalHandle};
use bram_p2p::{HybridIdentity, MigrationJournal, MigrationState};
use bram_storage::SecureStore;
use bram_supabase::{AuthSession, SupabaseAuthClient, SupabaseConfig, SupabaseRestClient};
use slint::{Model, ModelRc, VecModel};

slint::include_modules!();

const APP_VERSION: &str = "0.4.0";

#[derive(Default)]
struct BackendState {
    session: Option<AuthSession>,
    my_user_id: Option<String>,
    active_channel_id: Option<String>,
    active_dm_id: Option<String>,
    update_download_url: Option<String>,
    all_threads: Vec<(String, String, String)>, // (id, name, preview)
    voice_handle: Option<LiveKitSignalHandle>,
    audio_engine: Option<AudioEngine>,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v');
    let mut parts = clean.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn run() -> Result<(), slint::PlatformError> {
    let rt = Arc::new(tokio::runtime::Runtime::new().expect("failed to initialize tokio runtime"));
    let state = Arc::new(Mutex::new(BackendState::default()));

    let ui = BramWindow::new()?;

    if let Ok(cfg) = SupabaseConfig::from_env()
        && cfg.url.starts_with("https://")
    {
        ui.set_supabase_url(cfg.url.into());
        ui.set_supabase_key(cfg.anon_key.into());
    } else if let (Some(url), Some(key)) = (
        option_env!("BRAM_EMBED_SUPABASE_URL"),
        option_env!("BRAM_EMBED_SUPABASE_KEY"),
    ) {
        ui.set_supabase_url(url.into());
        ui.set_supabase_key(key.into());
    }

    let store = SecureStore::default_native();
    if let Ok(Some(saved)) = SupabaseAuthClient::load_session(&store) {
        ui.set_is_authenticated(true);
        if let Some(uid) = &saved.user_id {
            ui.set_user_name(uid.clone().into());
        }
        state.lock().unwrap().session = Some(saved.clone());

        // Automatically bootstrap servers, channels, and messages for the restored DPAPI session
        let weak_boot = ui.as_weak();
        let state_boot = Arc::clone(&state);
        let url_boot = ui.get_supabase_url().to_string();
        let key_boot = ui.get_supabase_key().to_string();
        rt.spawn(async move {
            let Ok(cfg) = SupabaseConfig::new(url_boot, key_boot) else {
                return;
            };
            let Ok(rest) = SupabaseRestClient::new(cfg) else {
                return;
            };
            let servers = rest
                .fetch_servers(&saved.access_token)
                .await
                .unwrap_or_default();
            let me_info = rest.fetch_me(&saved.access_token).await.ok();
            let me_id = me_info
                .as_ref()
                .map(|(id, _)| id.clone())
                .or_else(|| saved.user_id.clone())
                .unwrap_or_default();
            let me_name = me_info.map(|(_, n)| n);
            let friends = if !me_id.is_empty() {
                rest.fetch_friends(&saved.access_token, &me_id)
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let dms = if !me_id.is_empty() {
                rest.fetch_dms(&saved.access_token, &me_id)
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let mut first_ch_id: Option<String> = None;
            let mut first_ch_name = "общий".to_string();
            let mut channels_ui: Vec<InboxThread> = Vec::new();
            let mut msgs = Vec::new();
            if let Some(first_srv) = servers.first()
                && let Ok(channels) = rest
                    .fetch_channels(&saved.access_token, &first_srv.id)
                    .await
            {
                channels_ui = channels
                    .iter()
                    .map(|c| InboxThread {
                        id: c.id.clone().into(),
                        name: c.name.clone().into(),
                        initials: "#".into(),
                        preview: first_srv.name.clone().into(),
                        time: "сейчас".into(),
                        online: true,
                    })
                    .collect();
                if let Some(ch) = channels.first() {
                    first_ch_id = Some(ch.id.clone());
                    first_ch_name = ch.name.clone();
                    msgs = rest
                        .fetch_messages(&saved.access_token, &ch.id, 50)
                        .await
                        .unwrap_or_default();
                }
            }
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = weak_boot.upgrade() {
                    if !me_id.is_empty() {
                        state_boot.lock().unwrap().my_user_id = Some(me_id);
                    }
                    if let Some(name) = me_name {
                        w.set_user_name(name.into());
                    }
                    let ui_friends: Vec<MonolithFriendItem> = friends
                        .into_iter()
                        .map(|f| {
                            let ini: String = f
                                .display_name
                                .chars()
                                .take(2)
                                .collect::<String>()
                                .to_uppercase();
                            MonolithFriendItem {
                                friendship_id: f.friendship_id.into(),
                                peer_id: f.peer_id.into(),
                                name: f.display_name.into(),
                                initials: ini.into(),
                                status: f.status.into(),
                            }
                        })
                        .collect();
                    w.set_friends(ModelRc::new(VecModel::from(ui_friends)));
                    let ui_dms: Vec<InboxThread> = dms
                        .into_iter()
                        .map(|d| {
                            let ini: String = d
                                .display_name
                                .chars()
                                .take(2)
                                .collect::<String>()
                                .to_uppercase();
                            InboxThread {
                                id: d.dm_id.into(),
                                name: d.display_name.into(),
                                initials: ini.into(),
                                preview: "Личный чат".into(),
                                time: "DM".into(),
                                online: true,
                            }
                        })
                        .collect();
                    w.set_dm_threads(ModelRc::new(VecModel::from(ui_dms)));
                    let ui_spaces: Vec<MonolithSpaceItem> = servers
                        .into_iter()
                        .map(|s| MonolithSpaceItem {
                            id: s.id.into(),
                            name: s.name.into(),
                            initials: s.initials.into(),
                        })
                        .collect();
                    w.set_spaces(ModelRc::new(VecModel::from(ui_spaces)));
                    if !channels_ui.is_empty() {
                        state_boot.lock().unwrap().all_threads = channels_ui
                            .iter()
                            .map(|c| (c.id.to_string(), c.name.to_string(), c.preview.to_string()))
                            .collect();
                        w.set_threads(ModelRc::new(VecModel::from(channels_ui)));
                    }
                    state_boot.lock().unwrap().active_channel_id = first_ch_id;
                    w.set_active_chat_title(first_ch_name.into());
                    let ui_msgs: Vec<MonolithMessage> = msgs
                        .into_iter()
                        .map(|m| {
                            let initials: String =
                                m.author.chars().take(2).collect::<String>().to_uppercase();
                            MonolithMessage {
                                author: m.author.into(),
                                initials: initials.into(),
                                timestamp: m.timestamp.into(),
                                content: m.content.into(),
                                outgoing: false,
                            }
                        })
                        .collect();
                    w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                }
            });
        });
    }

    let mig_state = MigrationJournal::load(&store)
        .map(|j| j.state)
        .unwrap_or(MigrationState::Idle);
    ui.set_migration_state(format!("{mig_state:?}").into());

    let cap = CaptureConfig::default_1080p60();
    let backend_label = match cap.backend {
        EncoderBackend::NvencHardware => {
            format!("NVENC {}x{}@{}fps", cap.width, cap.height, cap.target_fps)
        }
        EncoderBackend::SoftwareFallback => {
            format!("SW {}x{}@{}fps", cap.width, cap.height, cap.target_fps)
        }
    };
    ui.set_media_backend(backend_label.into());

    {
        let weak = ui.as_weak();
        ui.on_dismiss_banner(move || {
            if let Some(w) = weak.upgrade() {
                w.set_status_banner("".into());
            }
        });
    }

    {
        let weak = ui.as_weak();
        ui.on_generate_p2p_identity(move || {
            if let Some(w) = weak.upgrade() {
                match HybridIdentity::generate() {
                    Ok(id) => {
                        let fp = id.fingerprint();
                        w.set_p2p_fingerprint(fp.clone().into());
                        w.set_status_banner(format!("P2P Identity: {fp}").into());
                    }
                    Err(e) => w.set_status_banner(format!("Ошибка P2P: {e}").into()),
                }
            }
        });
    }

    {
        let weak = ui.as_weak();
        let state = Arc::clone(&state);
        ui.on_sign_out(move || {
            let store = SecureStore::default_native();
            let _ = SupabaseAuthClient::clear_session(&store);
            let mut st = state.lock().unwrap();
            st.session = None;
            st.active_channel_id = None;
            if let Some(w) = weak.upgrade() {
                w.set_is_authenticated(false);
                w.set_spaces(ModelRc::new(VecModel::default()));
                w.set_messages(ModelRc::new(VecModel::default()));
                w.set_status_banner("Сессия очищена из Windows DPAPI.".into());
            }
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_submit_auth(move || {
            let Some(w) = weak.upgrade() else { return };
            let url = w.get_supabase_url().to_string();
            let key = w.get_supabase_key().to_string();
            let email = w.get_auth_email().to_string();
            let password = w.get_auth_password().to_string();
            let auth_mode = w.get_auth_mode();

            if email.trim().is_empty() || password.is_empty() {
                w.set_status_banner("Введите email и пароль.".into());
                return;
            }
            let cfg = match SupabaseConfig::new(url, key) {
                Ok(c) => c,
                Err(e) => {
                    w.set_status_banner(format!("Ошибка конфигурации Supabase: {e}").into());
                    return;
                }
            };

            let weak_cb = weak.clone();
            let state_cb = Arc::clone(&state);
            rt.spawn(async move {
                let res = async {
                    let auth = SupabaseAuthClient::new(cfg.clone())?;
                    let session = if auth_mode == 1 {
                        match auth.sign_up_with_password(email.trim(), &password).await? {
                            Some(s) => s,
                            None => {
                                return Ok::<_, bram_core::CoreError>(None);
                            }
                        }
                    } else {
                        auth.sign_in_with_password(email.trim(), &password).await?
                    };
                    let store = SecureStore::default_native();
                    SupabaseAuthClient::persist_session(&store, &session)?;
                    let rest = SupabaseRestClient::new(cfg)?;
                    let servers = rest
                        .fetch_servers(&session.access_token)
                        .await
                        .unwrap_or_default();
                    Ok::<_, bram_core::CoreError>(Some((session, servers)))
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(Some((session, servers))) => {
                                if let Some(uid) = &session.user_id {
                                    w.set_user_name(uid.clone().into());
                                }
                                state_cb.lock().unwrap().session = Some(session);
                                let ui_spaces: Vec<MonolithSpaceItem> = servers
                                    .into_iter()
                                    .map(|s| MonolithSpaceItem {
                                        id: s.id.into(),
                                        name: s.name.into(),
                                        initials: s.initials.into(),
                                    })
                                    .collect();
                                w.set_spaces(ModelRc::new(VecModel::from(ui_spaces)));
                                w.set_auth_password("".into());
                                w.set_is_authenticated(true);
                                w.set_route(0);
                                w.set_status_banner(
                                    "Вход выполнен, сессия сохранена в DPAPI.".into(),
                                );
                            }
                            Ok(None) => {
                                w.set_auth_password("".into());
                                w.set_auth_mode(0);
                                w.set_status_banner(
                                    "Аккаунт создан! Подтвердите email и войдите.".into(),
                                );
                            }
                            Err(e) => w.set_status_banner(format!("Ошибка входа: {e}").into()),
                        }
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_send_message(move || {
            let Some(w) = weak.upgrade() else { return };
            let content = w.get_composer_text().to_string();
            if content.trim().is_empty() {
                return;
            }
            let (sess, ch_id, dm_id) = {
                let st = state.lock().unwrap();
                (
                    st.session.clone(),
                    st.active_channel_id.clone(),
                    st.active_dm_id.clone(),
                )
            };
            let Some(sess) = sess else {
                w.set_status_banner("Сначала войдите в аккаунт.".into());
                return;
            };
            if ch_id.is_none() && dm_id.is_none() {
                w.set_status_banner("Выберите канал или личный чат для отправки сообщения.".into());
                return;
            }
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                w.set_status_banner("Не настроен Supabase URL/Key.".into());
                return;
            };
            w.set_composer_text("".into());

            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    if let Some(dm) = dm_id {
                        rest.send_dm_message(&sess.access_token, &dm, content.trim())
                            .await
                    } else if let Some(ch) = ch_id {
                        rest.send_message(&sess.access_token, &ch, content.trim())
                            .await
                    } else {
                        Err(bram_core::CoreError::InvalidInput("No target"))
                    }
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(m) => {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                let new_msg = MonolithMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                    outgoing: true,
                                };
                                let existing = w.get_messages();
                                let mut all: Vec<MonolithMessage> = (0..existing.row_count())
                                    .filter_map(|i| existing.row_data(i))
                                    .collect();
                                all.push(new_msg);
                                w.set_messages(ModelRc::new(VecModel::from(all)));
                            }
                            Err(e) => w.set_status_banner(format!("Ошибка отправки: {e}").into()),
                        }
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_select_space(move |srv_id| {
            let Some(w) = weak.upgrade() else { return };
            let Some(sess) = state.lock().unwrap().session.clone() else {
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            let srv_id = srv_id.to_string();
            let weak_cb = weak.clone();
            let state_cb = Arc::clone(&state);
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    let channels = rest.fetch_channels(&sess.access_token, &srv_id).await?;
                    let channels_ui: Vec<InboxThread> = channels
                        .iter()
                        .map(|c| InboxThread {
                            id: c.id.clone().into(),
                            name: c.name.clone().into(),
                            initials: "#".into(),
                            preview: "Канал Space".into(),
                            time: "сейчас".into(),
                            online: true,
                        })
                        .collect();
                    if let Some(ch) = channels.first() {
                        let msgs = rest.fetch_messages(&sess.access_token, &ch.id, 50).await?;
                        return Ok::<_, bram_core::CoreError>((
                            Some(ch.id.clone()),
                            ch.name.clone(),
                            channels_ui,
                            msgs,
                        ));
                    }
                    Ok((None, "общий".into(), channels_ui, Vec::new()))
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok((ch_id, ch_name, channels_ui, msgs)) = res
                    {
                        state_cb.lock().unwrap().active_channel_id = ch_id;
                        w.set_active_chat_title(ch_name.into());
                        if !channels_ui.is_empty() {
                            w.set_threads(ModelRc::new(VecModel::from(channels_ui)));
                        }
                        let ui_msgs: Vec<MonolithMessage> = msgs
                            .into_iter()
                            .map(|m| {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                MonolithMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                    outgoing: false,
                                }
                            })
                            .collect();
                        w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                        w.set_route(0);
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_select_thread(move |thread_id| {
            let Some(w) = weak.upgrade() else { return };
            let tid = thread_id.to_string();
            let threads = w.get_threads();
            for i in 0..threads.row_count() {
                if let Some(t) = threads.row_data(i)
                    && t.id.as_str() == tid
                {
                    w.set_active_chat_title(t.name);
                    break;
                }
            }
            let Some(sess) = state.lock().unwrap().session.clone() else {
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            {
                let mut st = state.lock().unwrap();
                st.active_dm_id = None;
                st.active_channel_id = Some(tid.clone());
            }
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    rest.fetch_messages(&sess.access_token, &tid, 50).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok(msgs) = res
                    {
                        let ui_msgs: Vec<MonolithMessage> = msgs
                            .into_iter()
                            .map(|m| {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                MonolithMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                    outgoing: false,
                                }
                            })
                            .collect();
                        w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_auth_telegram(move || {
            let Some(w) = weak.upgrade() else { return };
            let url = w.get_supabase_url().to_string();
            let key = w.get_supabase_key().to_string();
            let trimmed = url.trim().trim_end_matches('/').to_string();
            if trimmed.is_empty() || !trimmed.starts_with("https://") {
                w.set_status_banner("Ошибка конфигурации Supabase.".into());
                return;
            }
            let Ok(cfg) = SupabaseConfig::new(trimmed.clone(), key) else {
                w.set_status_banner("Ошибка конфигурации Supabase.".into());
                return;
            };
            let auth_url = format!("{trimmed}/auth/v1/authorize?provider=custom:telegram");
            let _ = std::process::Command::new("rundll32")
                .args(["url.dll,FileProtocolHandler", &auth_url])
                .spawn();
            w.set_status_banner("Подтвердите вход через Telegram в браузере…".into());

            let weak_cb = weak.clone();
            let state_cb = Arc::clone(&state);
            rt.spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:3000").await else {
                    return;
                };
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
                while std::time::Instant::now() < deadline {
                    let Ok(Ok((mut sock, _))) = tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        listener.accept(),
                    )
                    .await
                    else {
                        continue;
                    };
                    let mut buf = vec![0u8; 8192];
                    let Ok(n) = sock.read(&mut buf).await else { continue };
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                    if let Some(query) = path.strip_prefix("/token?") {
                        let mut access_token = String::new();
                        let mut refresh_token = String::new();
                        let mut expires_in: u64 = 3600;
                        for pair in query.split('&') {
                            if let Some((k, v)) = pair.split_once('=') {
                                match k {
                                    "access_token" => access_token = v.to_string(),
                                    "refresh_token" => refresh_token = v.to_string(),
                                    "expires_in" => {
                                        expires_in = v.parse().unwrap_or(3600);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        let _ = sock
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK")
                            .await;
                        if !access_token.is_empty() {
                            let session = AuthSession {
                                access_token: access_token.clone(),
                                refresh_token,
                                expires_in,
                                token_type: "bearer".into(),
                                user_id: None,
                            };
                            let store = SecureStore::default_native();
                            let _ = SupabaseAuthClient::persist_session(&store, &session);
                            let servers = match SupabaseRestClient::new(cfg) {
                                Ok(rest) => rest
                                    .fetch_servers(&session.access_token)
                                    .await
                                    .unwrap_or_default(),
                                Err(_) => Vec::new(),
                            };
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(w) = weak_cb.upgrade() {
                                    state_cb.lock().unwrap().session = Some(session);
                                    let ui_spaces: Vec<MonolithSpaceItem> = servers
                                        .into_iter()
                                        .map(|s| MonolithSpaceItem {
                                            id: s.id.into(),
                                            name: s.name.into(),
                                            initials: s.initials.into(),
                                        })
                                        .collect();
                                    w.set_spaces(ModelRc::new(VecModel::from(ui_spaces)));
                                    w.set_is_authenticated(true);
                                    w.set_route(0);
                                    w.set_status_banner("Вход через Telegram выполнен!".into());
                                }
                            });
                            return;
                        }
                    } else {
                        let html = "<!doctype html><html><body style='background:#0B0A10;color:#F2EFF8;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0'><div><h2>Bram — вход через Telegram</h2><p id='s'>Завершаем вход...</p></div><script>if(location.hash.length>1){fetch('/token?'+location.hash.slice(1)).then(()=>{document.getElementById('s').textContent='Готово! Можно закрыть эту вкладку и вернуться в Bram.';});}</script></body></html>";
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                            html.len(),
                            html
                        );
                        let _ = sock.write_all(resp.as_bytes()).await;
                    }
                }
            });
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_auth_steam(move || {
            let Some(w) = weak.upgrade() else { return };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                w.set_status_banner("Ошибка конфигурации Supabase.".into());
                return;
            };
            w.set_status_banner("Открываем вход через Steam…".into());
            let weak_cb = weak.clone();
            let state_cb = Arc::clone(&state);
            rt.spawn(async move {
                let auth = match SupabaseAuthClient::new(cfg.clone()) {
                    Ok(a) => a,
                    Err(e) => {
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = weak_cb.upgrade() {
                                w.set_status_banner(format!("Ошибка Steam: {e}").into());
                            }
                        });
                        return;
                    }
                };
                let (id, verifier, steam_url) = match auth.start_steam_login().await {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = weak_cb.upgrade() {
                                w.set_status_banner(format!("Ошибка Steam: {e}").into());
                            }
                        });
                        return;
                    }
                };
                let _ = std::process::Command::new("rundll32")
                    .args(["url.dll,FileProtocolHandler", &steam_url])
                    .spawn();
                let weak_notice = weak_cb.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_notice.upgrade() {
                        w.set_status_banner(
                            "Подтвердите вход в Steam в браузере — вход завершится автоматически."
                                .into(),
                        );
                    }
                });

                for _ in 0..60 {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    if let Ok(Some(session)) = auth.poll_steam_login(&id, &verifier).await {
                        let store = SecureStore::default_native();
                        let _ = SupabaseAuthClient::persist_session(&store, &session);
                        let servers = match SupabaseRestClient::new(cfg) {
                            Ok(rest) => rest
                                .fetch_servers(&session.access_token)
                                .await
                                .unwrap_or_default(),
                            Err(_) => Vec::new(),
                        };
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = weak_cb.upgrade() {
                                if let Some(uid) = &session.user_id {
                                    w.set_user_name(uid.clone().into());
                                }
                                state_cb.lock().unwrap().session = Some(session);
                                let ui_spaces: Vec<MonolithSpaceItem> = servers
                                    .into_iter()
                                    .map(|s| MonolithSpaceItem {
                                        id: s.id.into(),
                                        name: s.name.into(),
                                        initials: s.initials.into(),
                                    })
                                    .collect();
                                w.set_spaces(ModelRc::new(VecModel::from(ui_spaces)));
                                w.set_is_authenticated(true);
                                w.set_route(0);
                                w.set_status_banner("Вход через Steam выполнен!".into());
                            }
                        });
                        return;
                    }
                }
            });
        });
    }

    // Background startup update check against ramkelauner1337-creator/bram-releases
    {
        let weak = ui.as_weak();
        let state = Arc::clone(&state);
        rt.spawn(async move {
            let Ok(client) = reqwest::Client::builder()
                .user_agent(format!("Bram-Native/{APP_VERSION}"))
                .build()
            else {
                return;
            };
            let Ok(resp) = client
                .get("https://api.github.com/repos/ramkelauner1337-creator/bram-releases/releases/latest")
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
            else {
                return;
            };
            let Ok(json) = resp.json::<serde_json::Value>().await else {
                return;
            };
            let Some(tag) = json.get("tag_name").and_then(|v| v.as_str()) else {
                return;
            };
            if parse_semver(tag) <= parse_semver(APP_VERSION) {
                return;
            }
            let download_url = json
                .get("assets")
                .and_then(|a| a.as_array())
                .and_then(|arr| {
                    arr.iter().find(|item| {
                        item.get("name").and_then(|n| n.as_str()) == Some("Bram-Setup.exe")
                    })
                })
                .and_then(|item| item.get("browser_download_url").and_then(|u| u.as_str()))
                .map(str::to_string);

            if let Some(url) = download_url {
                state.lock().unwrap().update_download_url = Some(url);
                let version_label = tag.trim_start_matches('v').to_string();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak.upgrade() {
                        w.set_update_available_version(version_label.into());
                    }
                });
            }
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_install_update(move || {
            let Some(w) = weak.upgrade() else { return };
            let Some(url) = state.lock().unwrap().update_download_url.clone() else {
                return;
            };
            w.set_update_downloading(true);
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let client = reqwest::Client::builder()
                        .user_agent(format!("Bram-Native/{APP_VERSION}"))
                        .build()
                        .map_err(|e| e.to_string())?;
                    let bytes = client
                        .get(&url)
                        .send()
                        .await
                        .map_err(|e| e.to_string())?
                        .bytes()
                        .await
                        .map_err(|e| e.to_string())?;
                    let dest = std::env::temp_dir().join("Bram-Setup.exe");
                    std::fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
                    std::process::Command::new(&dest)
                        .spawn()
                        .map_err(|e| e.to_string())?;
                    Ok::<_, String>(())
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(()) => std::process::exit(0),
                            Err(e) => {
                                w.set_update_downloading(false);
                                w.set_status_banner(format!("Ошибка обновления: {e}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Create Space (real Supabase RPC create_server)
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_create_space(move || {
            let Some(w) = weak.upgrade() else { return };
            let name = w.get_new_space_name().to_string();
            if name.trim().is_empty() {
                w.set_status_banner("Введите название нового Space.".into());
                return;
            }
            let Some(sess) = state.lock().unwrap().session.clone() else {
                w.set_status_banner("Сначала войдите в аккаунт.".into());
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            w.set_new_space_name("".into());
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    let _new_id = rest.create_server(&sess.access_token, name.trim()).await?;
                    rest.fetch_servers(&sess.access_token).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(servers) => {
                                let ui_spaces: Vec<MonolithSpaceItem> = servers
                                    .into_iter()
                                    .map(|s| MonolithSpaceItem {
                                        id: s.id.into(),
                                        name: s.name.into(),
                                        initials: s.initials.into(),
                                    })
                                    .collect();
                                w.set_spaces(ModelRc::new(VecModel::from(ui_spaces)));
                                w.set_status_banner("Новый Space создан!".into());
                            }
                            Err(e) => {
                                w.set_status_banner(format!("Ошибка создания Space: {e}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Join Space by invite code (real Supabase RPC join_server)
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_join_space(move || {
            let Some(w) = weak.upgrade() else { return };
            let raw = w.get_invite_code().to_string();
            let code = raw.trim().trim_start_matches("bram://invite/").to_string();
            if code.is_empty() {
                w.set_status_banner("Введите код приглашения.".into());
                return;
            }
            let Some(sess) = state.lock().unwrap().session.clone() else {
                w.set_status_banner("Сначала войдите в аккаунт.".into());
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            w.set_invite_code("".into());
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    let _srv_id = rest.join_server(&sess.access_token, &code).await?;
                    rest.fetch_servers(&sess.access_token).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(servers) => {
                                let ui_spaces: Vec<MonolithSpaceItem> = servers
                                    .into_iter()
                                    .map(|s| MonolithSpaceItem {
                                        id: s.id.into(),
                                        name: s.name.into(),
                                        initials: s.initials.into(),
                                    })
                                    .collect();
                                w.set_spaces(ModelRc::new(VecModel::from(ui_spaces)));
                                w.set_status_banner("Вы присоединились к Space!".into());
                            }
                            Err(e) => {
                                w.set_status_banner(
                                    format!("Не удалось войти по коду: {e}").into(),
                                );
                            }
                        }
                    }
                });
            });
        });
    }

    // Save Profile display name (real Supabase profiles PATCH)
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_save_profile(move || {
            let Some(w) = weak.upgrade() else { return };
            let display_name = w.get_user_name().to_string();
            if display_name.trim().is_empty() {
                return;
            }
            let Some(sess) = state.lock().unwrap().session.clone() else {
                w.set_status_banner("Войдите в аккаунт, чтобы сохранить профиль.".into());
                return;
            };
            let Some(uid) = sess.user_id.clone() else {
                w.set_status_banner("Профиль обновлён локально.".into());
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    rest.update_profile_display_name(&sess.access_token, &uid, &display_name)
                        .await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(()) => w.set_status_banner("Профиль сохранён в Supabase.".into()),
                            Err(e) => w.set_status_banner(
                                format!("Ошибка сохранения профиля: {e}").into(),
                            ),
                        }
                    }
                });
            });
        });
    }

    // Live 4-second message refresher for active channel
    {
        let weak = ui.as_weak();
        let state = Arc::clone(&state);
        let url_poll = ui.get_supabase_url().to_string();
        let key_poll = ui.get_supabase_key().to_string();
        rt.spawn(async move {
            let Ok(cfg) = SupabaseConfig::new(url_poll, key_poll) else {
                return;
            };
            let Ok(rest) = SupabaseRestClient::new(cfg) else {
                return;
            };
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                let (sess, ch_id) = {
                    let st = state.lock().unwrap();
                    (st.session.clone(), st.active_channel_id.clone())
                };
                let (Some(sess), Some(ch_id)) = (sess, ch_id) else {
                    continue;
                };
                if let Ok(msgs) = rest.fetch_messages(&sess.access_token, &ch_id, 50).await {
                    let weak_cb = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(w) = weak_cb.upgrade() {
                            let ui_msgs: Vec<MonolithMessage> = msgs
                                .into_iter()
                                .map(|m| {
                                    let initials: String =
                                        m.author.chars().take(2).collect::<String>().to_uppercase();
                                    MonolithMessage {
                                        author: m.author.into(),
                                        initials: initials.into(),
                                        timestamp: m.timestamp.into(),
                                        content: m.content.into(),
                                        outgoing: false,
                                    }
                                })
                                .collect();
                            w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                        }
                    });
                }
            }
        });
    }

    // Live Inbox search filter
    {
        let weak = ui.as_weak();
        let state = Arc::clone(&state);
        ui.on_search_changed(move |query| {
            let Some(w) = weak.upgrade() else { return };
            let q = query.to_string().trim().to_lowercase();
            let all = state.lock().unwrap().all_threads.clone();
            if all.is_empty() {
                return;
            }
            let filtered: Vec<InboxThread> = all
                .into_iter()
                .filter(|(_, name, preview)| {
                    q.is_empty()
                        || name.to_lowercase().contains(&q)
                        || preview.to_lowercase().contains(&q)
                })
                .map(|(id, name, preview)| InboxThread {
                    id: id.into(),
                    name: name.into(),
                    initials: "#".into(),
                    preview: preview.into(),
                    time: "сейчас".into(),
                    online: true,
                })
                .collect();
            w.set_threads(ModelRc::new(VecModel::from(filtered)));
        });
    }

    // Native Windows File Picker on '+' attachment button
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        ui.on_attach_file(move || {
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let out = tokio::task::spawn_blocking(|| {
                    use std::os::windows::process::CommandExt;
                    let ps = r#"Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; if ($d.ShowDialog() -eq 'OK') { $d.FileName }"#;
                    std::process::Command::new("powershell")
                        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps])
                        .creation_flags(0x0800_0000)
                        .output()
                })
                .await;
                if let Ok(Ok(res)) = out {
                    let path = String::from_utf8_lossy(&res.stdout).trim().to_string();
                    if !path.is_empty() {
                        let fname = std::path::Path::new(&path)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.clone());
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = weak_cb.upgrade() {
                                let cur = w.get_composer_text().to_string();
                                let next = if cur.is_empty() {
                                    format!("[файл: {fname}] ")
                                } else {
                                    format!("{cur} [файл: {fname}] ")
                                };
                                w.set_composer_text(next.into());
                                w.set_status_banner(format!("Выбран файл: {fname}").into());
                            }
                        });
                    }
                }
            });
        });
    }

    // Pure-Rust LiveKit voice signaling join/leave
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_join_voice(move || {
            let Some(w) = weak.upgrade() else { return };
            let (sess, ch_id) = {
                let st = state.lock().unwrap();
                (st.session.clone(), st.active_channel_id.clone())
            };
            let (Some(sess), Some(ch_id)) = (sess, ch_id) else {
                w.set_status_banner("Выберите канал в Space, чтобы подключиться к голосу.".into());
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            w.set_status_banner("Подключение к LiveKit (Pure-Rust WSS)…".into());
            let weak_cb = weak.clone();
            let state_cb = Arc::clone(&state);
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    let grant = rest
                        .request_livekit_grant(&sess.access_token, &ch_id)
                        .await?;
                    let handle = LiveKitSignalHandle::connect(&grant.url, &grant.token).await?;
                    Ok::<_, bram_core::CoreError>(handle)
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(handle) => {
                                let muted = Arc::new(AtomicBool::new(w.get_muted()));
                                let deafened = Arc::new(AtomicBool::new(w.get_deafened()));
                                let audio_summary = match AudioEngine::start(muted, deafened) {
                                    Ok(engine) => {
                                        let s = engine.summary();
                                        state_cb.lock().unwrap().audio_engine = Some(engine);
                                        s
                                    }
                                    Err(e) => format!("Audio init: {e}"),
                                };
                                state_cb.lock().unwrap().voice_handle = Some(handle);
                                w.set_status_banner(
                                    format!("LiveKit WSS • {audio_summary}").into(),
                                );
                            }
                            Err(e) => {
                                w.set_status_banner(format!("Ошибка LiveKit: {e}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let state = Arc::clone(&state);
        ui.on_leave_voice(move || {
            let mut st = state.lock().unwrap();
            if let Some(mut handle) = st.voice_handle.take() {
                handle.disconnect();
            }
            st.audio_engine = None;
            drop(st);
            if let Some(w) = weak.upgrade() {
                let _ = Ordering::Relaxed;
                w.set_status_banner("Голосовое соединение и WASAPI-поток закрыты.".into());
            }
        });
    }

    // Select DM conversation
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_select_dm(move |dm_id| {
            let Some(w) = weak.upgrade() else { return };
            let did = dm_id.to_string();
            let dms = w.get_dm_threads();
            for i in 0..dms.row_count() {
                if let Some(d) = dms.row_data(i)
                    && d.id.as_str() == did
                {
                    w.set_active_chat_title(d.name);
                    break;
                }
            }
            let Some(sess) = state.lock().unwrap().session.clone() else {
                return;
            };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            {
                let mut st = state.lock().unwrap();
                st.active_channel_id = None;
                st.active_dm_id = Some(did.clone());
            }
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    rest.fetch_dm_messages(&sess.access_token, &did, 50).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok(msgs) = res
                    {
                        let ui_msgs: Vec<MonolithMessage> = msgs
                            .into_iter()
                            .map(|m| {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                MonolithMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                    outgoing: false,
                                }
                            })
                            .collect();
                        w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                    }
                });
            });
        });
    }

    // Send Friend Request
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_send_friend_request(move || {
            let Some(w) = weak.upgrade() else { return };
            let uname = w.get_friend_username().to_string();
            if uname.trim().is_empty() {
                return;
            }
            let (sess, me_id) = {
                let st = state.lock().unwrap();
                (
                    st.session.clone(),
                    st.my_user_id.clone().unwrap_or_default(),
                )
            };
            let Some(sess) = sess else { return };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            w.set_friend_username("".into());
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    rest.send_friend_request(&sess.access_token, &uname).await?;
                    rest.fetch_friends(&sess.access_token, &me_id).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(friends) => {
                                let ui_friends: Vec<MonolithFriendItem> = friends
                                    .into_iter()
                                    .map(|f| {
                                        let ini: String = f
                                            .display_name
                                            .chars()
                                            .take(2)
                                            .collect::<String>()
                                            .to_uppercase();
                                        MonolithFriendItem {
                                            friendship_id: f.friendship_id.into(),
                                            peer_id: f.peer_id.into(),
                                            name: f.display_name.into(),
                                            initials: ini.into(),
                                            status: f.status.into(),
                                        }
                                    })
                                    .collect();
                                w.set_friends(ModelRc::new(VecModel::from(ui_friends)));
                                w.set_status_banner("Заявка в друзья отправлена!".into());
                            }
                            Err(e) => w.set_status_banner(format!("Ошибка заявки: {e}").into()),
                        }
                    }
                });
            });
        });
    }

    // Accept / Decline Friend Request
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_accept_friend(move |fid| {
            let Some(w) = weak.upgrade() else { return };
            let (sess, me_id) = {
                let st = state.lock().unwrap();
                (
                    st.session.clone(),
                    st.my_user_id.clone().unwrap_or_default(),
                )
            };
            let Some(sess) = sess else { return };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            let fid = fid.to_string();
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    rest.respond_friend_request(&sess.access_token, &fid, true)
                        .await?;
                    rest.fetch_friends(&sess.access_token, &me_id).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok(friends) = res
                    {
                        let ui_friends: Vec<MonolithFriendItem> = friends
                            .into_iter()
                            .map(|f| {
                                let ini: String = f
                                    .display_name
                                    .chars()
                                    .take(2)
                                    .collect::<String>()
                                    .to_uppercase();
                                MonolithFriendItem {
                                    friendship_id: f.friendship_id.into(),
                                    peer_id: f.peer_id.into(),
                                    name: f.display_name.into(),
                                    initials: ini.into(),
                                    status: f.status.into(),
                                }
                            })
                            .collect();
                        w.set_friends(ModelRc::new(VecModel::from(ui_friends)));
                        w.set_status_banner("Заявка принята!".into());
                    }
                });
            });
        });
    }

    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_decline_friend(move |fid| {
            let Some(w) = weak.upgrade() else { return };
            let (sess, me_id) = {
                let st = state.lock().unwrap();
                (
                    st.session.clone(),
                    st.my_user_id.clone().unwrap_or_default(),
                )
            };
            let Some(sess) = sess else { return };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            let fid = fid.to_string();
            let weak_cb = weak.clone();
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    rest.respond_friend_request(&sess.access_token, &fid, false)
                        .await?;
                    rest.fetch_friends(&sess.access_token, &me_id).await
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok(friends) = res
                    {
                        let ui_friends: Vec<MonolithFriendItem> = friends
                            .into_iter()
                            .map(|f| {
                                let ini: String = f
                                    .display_name
                                    .chars()
                                    .take(2)
                                    .collect::<String>()
                                    .to_uppercase();
                                MonolithFriendItem {
                                    friendship_id: f.friendship_id.into(),
                                    peer_id: f.peer_id.into(),
                                    name: f.display_name.into(),
                                    initials: ini.into(),
                                    status: f.status.into(),
                                }
                            })
                            .collect();
                        w.set_friends(ModelRc::new(VecModel::from(ui_friends)));
                    }
                });
            });
        });
    }

    // Open DM with a friend
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_open_friend_dm(move |peer_id| {
            let Some(w) = weak.upgrade() else { return };
            let (sess, me_id) = {
                let st = state.lock().unwrap();
                (
                    st.session.clone(),
                    st.my_user_id.clone().unwrap_or_default(),
                )
            };
            let Some(sess) = sess else { return };
            let Ok(cfg) = SupabaseConfig::new(
                w.get_supabase_url().to_string(),
                w.get_supabase_key().to_string(),
            ) else {
                return;
            };
            let pid = peer_id.to_string();
            let weak_cb = weak.clone();
            let state_cb = Arc::clone(&state);
            rt.spawn(async move {
                let res = async {
                    let rest = SupabaseRestClient::new(cfg)?;
                    let dm_id = rest.open_dm(&sess.access_token, &pid).await?;
                    let dms = rest.fetch_dms(&sess.access_token, &me_id).await?;
                    let msgs = rest
                        .fetch_dm_messages(&sess.access_token, &dm_id, 50)
                        .await?;
                    Ok::<_, bram_core::CoreError>((dm_id, dms, msgs))
                }
                .await;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok((dm_id, dms, msgs)) = res
                    {
                        {
                            let mut st = state_cb.lock().unwrap();
                            st.active_channel_id = None;
                            st.active_dm_id = Some(dm_id.clone());
                        }
                        let mut title = "Личный чат".to_string();
                        let ui_dms: Vec<InboxThread> = dms
                            .into_iter()
                            .map(|d| {
                                if d.dm_id == dm_id {
                                    title = d.display_name.clone();
                                }
                                let ini: String = d
                                    .display_name
                                    .chars()
                                    .take(2)
                                    .collect::<String>()
                                    .to_uppercase();
                                InboxThread {
                                    id: d.dm_id.into(),
                                    name: d.display_name.into(),
                                    initials: ini.into(),
                                    preview: "Личный чат".into(),
                                    time: "DM".into(),
                                    online: true,
                                }
                            })
                            .collect();
                        w.set_dm_threads(ModelRc::new(VecModel::from(ui_dms)));
                        w.set_active_chat_title(title.into());
                        w.set_inbox_tab(1);
                        let ui_msgs: Vec<MonolithMessage> = msgs
                            .into_iter()
                            .map(|m| {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                MonolithMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                    outgoing: false,
                                }
                            })
                            .collect();
                        w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                    }
                });
            });
        });
    }

    ui.run()
}
