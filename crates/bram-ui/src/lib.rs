use std::rc::Rc;
use std::sync::{Arc, Mutex};

use bram_media::{CaptureConfig, EncoderBackend};
use bram_p2p::{HybridIdentity, MigrationJournal, MigrationState};
use bram_storage::SecureStore;
use bram_supabase::{AuthSession, SupabaseAuthClient, SupabaseConfig, SupabaseRestClient};
use slint::{Model, ModelRc, VecModel};

slint::include_modules!();

#[derive(Default)]
struct BackendState {
    session: Option<AuthSession>,
    active_channel_id: Option<String>,
}

pub fn run() -> Result<(), slint::PlatformError> {
    let rt = Arc::new(tokio::runtime::Runtime::new().expect("failed to initialize tokio runtime"));
    let state = Arc::new(Mutex::new(BackendState::default()));

    let ui = BramWindow::new()?;

    // Initialize from env, DPAPI secure store, and Win32 NVENC probe
    let env_cfg = SupabaseConfig::from_env().ok();
    if let Some(cfg) = &env_cfg {
        ui.set_supabase_url(cfg.url.clone().into());
        ui.set_supabase_key(cfg.anon_key.clone().into());
        ui.set_show_server_config(false);
    } else {
        ui.set_show_server_config(true);
    }

    let store = SecureStore::default_native();
    if let Ok(Some(saved)) = SupabaseAuthClient::load_session(&store) {
        ui.set_is_authenticated(true);
        if let Some(uid) = &saved.user_id {
            ui.set_user_name(uid.clone().into());
        }
        state.lock().unwrap().session = Some(saved);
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

    // Dismiss banner
    {
        let weak = ui.as_weak();
        ui.on_dismiss_banner(move || {
            if let Some(w) = weak.upgrade() {
                w.set_status_banner("".into());
            }
        });
    }

    // Generate P2P Identity (Ed25519 + ML-DSA-65)
    {
        let weak = ui.as_weak();
        ui.on_generate_p2p_identity(move || {
            if let Some(w) = weak.upgrade() {
                match HybridIdentity::generate() {
                    Ok(id) => {
                        let fp = id.fingerprint();
                        w.set_p2p_fingerprint(fp.clone().into());
                        w.set_status_banner(format!("Сгенерирована P2P Identity: {fp}").into());
                    }
                    Err(e) => {
                        w.set_status_banner(format!("Ошибка генерации P2P: {e}").into());
                    }
                }
            }
        });
    }

    // Sign Out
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
                w.set_servers(ModelRc::new(VecModel::default()));
                w.set_messages(ModelRc::new(VecModel::default()));
                w.set_route(4);
                w.set_status_banner("Сессия очищена из Windows DPAPI.".into());
            }
        });
    }

    // Submit Auth (async GoTrue sign-in + DPAPI persistence + fetch servers)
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
                    let session = auth.sign_in_with_password(email.trim(), &password).await?;
                    let store = SecureStore::default_native();
                    SupabaseAuthClient::persist_session(&store, &session)?;
                    let rest = SupabaseRestClient::new(cfg)?;
                    let servers = rest
                        .fetch_servers(&session.access_token)
                        .await
                        .unwrap_or_default();
                    Ok::<_, bram_core::CoreError>((session, servers))
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok((session, servers)) => {
                                if let Some(uid) = &session.user_id {
                                    w.set_user_name(uid.clone().into());
                                }
                                state_cb.lock().unwrap().session = Some(session);
                                let ui_servers: Vec<UiServer> = servers
                                    .into_iter()
                                    .map(|s| UiServer {
                                        id: s.id.into(),
                                        name: s.name.into(),
                                        initials: s.initials.into(),
                                    })
                                    .collect();
                                w.set_servers(ModelRc::new(VecModel::from(ui_servers)));
                                w.set_auth_password("".into());
                                w.set_is_authenticated(true);
                                w.set_route(0);
                                w.set_status_banner(
                                    "Вход выполнен, сессия сохранена в DPAPI.".into(),
                                );
                            }
                            Err(e) => {
                                w.set_status_banner(format!("Ошибка входа: {e}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Send Message (async PostgREST)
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
            let (sess, ch_id) = {
                let st = state.lock().unwrap();
                (st.session.clone(), st.active_channel_id.clone())
            };
            let (Some(sess), Some(ch_id)) = (sess, ch_id) else {
                w.set_status_banner(
                    "Отправка невозможна: войдите в аккаунт и выберите сервер.".into(),
                );
                return;
            };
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
                    rest.send_message(&sess.access_token, &ch_id, content.trim())
                        .await
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade() {
                        match res {
                            Ok(m) => {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                let new_msg = UiMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                };
                                let existing = w.get_messages();
                                let mut all: Vec<UiMessage> = (0..existing.row_count())
                                    .filter_map(|i| existing.row_data(i))
                                    .collect();
                                all.push(new_msg);
                                w.set_messages(ModelRc::new(VecModel::from(all)));
                            }
                            Err(e) => {
                                w.set_status_banner(format!("Ошибка отправки: {e}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Select Server -> fetch channels & messages
    {
        let weak = ui.as_weak();
        let rt = Arc::clone(&rt);
        let state = Arc::clone(&state);
        ui.on_select_server(move |srv_id| {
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
                    if let Some(ch) = channels.first() {
                        let msgs = rest.fetch_messages(&sess.access_token, &ch.id, 50).await?;
                        return Ok::<_, bram_core::CoreError>((Some(ch.id.clone()), msgs));
                    }
                    Ok((None, Vec::new()))
                }
                .await;

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = weak_cb.upgrade()
                        && let Ok((ch_id, msgs)) = res
                    {
                        state_cb.lock().unwrap().active_channel_id = ch_id;
                        let ui_msgs: Vec<UiMessage> = msgs
                            .into_iter()
                            .map(|m| {
                                let initials: String =
                                    m.author.chars().take(2).collect::<String>().to_uppercase();
                                UiMessage {
                                    author: m.author.into(),
                                    initials: initials.into(),
                                    timestamp: m.timestamp.into(),
                                    content: m.content.into(),
                                }
                            })
                            .collect();
                        w.set_messages(ModelRc::new(VecModel::from(ui_msgs)));
                        w.set_route(2);
                    }
                });
            });
        });
    }

    let _ = Rc::new(());
    ui.run()
}
