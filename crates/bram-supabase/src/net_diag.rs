use std::time::{Duration, Instant};

use reqwest::Client;
use tokio::net::lookup_host;
use tokio::time::timeout;
use tokio_tungstenite::connect_async;

use crate::SupabaseConfig;

const PROBE_TIMEOUT: Duration = Duration::from_secs(8);
const INTERNET_PROBE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetDiagReport {
    pub verdict: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
struct ProbeOutcome {
    ok: bool,
    latency_ms: u64,
    status: Option<u16>,
    detail: String,
}

fn extract_host(url: &str) -> String {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let authority = without_scheme.split('/').next().unwrap_or(without_scheme);
    authority.split(':').next().unwrap_or(authority).to_string()
}

fn sanitize_err(err: &str, secret: &str) -> String {
    let cleaned = if !secret.is_empty() {
        err.replace(secret, "[redacted]")
    } else {
        err.to_string()
    };
    cleaned
        .lines()
        .next()
        .unwrap_or("ошибка соединения")
        .chars()
        .take(120)
        .collect()
}

async fn probe_internet(client: &Client) -> ProbeOutcome {
    let started = Instant::now();
    let res = timeout(PROBE_TIMEOUT, client.get(INTERNET_PROBE_URL).send()).await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match res {
        Ok(Ok(resp)) => {
            let code = resp.status().as_u16();
            let ok = code < 400;
            ProbeOutcome {
                ok,
                latency_ms,
                status: Some(code),
                detail: format!("HTTP {code}"),
            }
        }
        Ok(Err(e)) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: sanitize_err(&e.to_string(), ""),
        },
        Err(_) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: "таймаут (8с)".to_string(),
        },
    }
}

async fn probe_dns(host: &str) -> ProbeOutcome {
    let started = Instant::now();
    let target = format!("{host}:443");
    let res = timeout(PROBE_TIMEOUT, lookup_host(target)).await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match res {
        Ok(Ok(addrs)) => {
            let count = addrs.count();
            ProbeOutcome {
                ok: count > 0,
                latency_ms,
                status: None,
                detail: if count > 0 {
                    format!("{count} адрес(ов)")
                } else {
                    "адреса не найдены".to_string()
                },
            }
        }
        Ok(Err(e)) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: sanitize_err(&e.to_string(), ""),
        },
        Err(_) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: "таймаут (8с)".to_string(),
        },
    }
}

async fn probe_supabase_health(client: &Client, config: &SupabaseConfig) -> ProbeOutcome {
    let started = Instant::now();
    let url = config.auth_url("health");
    let res = timeout(
        PROBE_TIMEOUT,
        client.get(url).header("apikey", &config.anon_key).send(),
    )
    .await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match res {
        Ok(Ok(resp)) => {
            let code = resp.status().as_u16();
            let ok = code < 500;
            ProbeOutcome {
                ok,
                latency_ms,
                status: Some(code),
                detail: format!("HTTP {code}"),
            }
        }
        Ok(Err(e)) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: sanitize_err(&e.to_string(), &config.anon_key),
        },
        Err(_) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: "таймаут (8с)".to_string(),
        },
    }
}

async fn probe_realtime_ws(config: &SupabaseConfig) -> ProbeOutcome {
    let started = Instant::now();
    let ws_url = config.realtime_ws_url();
    let res = timeout(PROBE_TIMEOUT, connect_async(ws_url)).await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match res {
        Ok(Ok((mut ws, _))) => {
            let _ = ws.close(None).await;
            ProbeOutcome {
                ok: true,
                latency_ms,
                status: None,
                detail: "подключено".to_string(),
            }
        }
        Ok(Err(e)) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: sanitize_err(&e.to_string(), &config.anon_key),
        },
        Err(_) => ProbeOutcome {
            ok: false,
            latency_ms,
            status: None,
            detail: "таймаут (8с)".to_string(),
        },
    }
}

fn compute_verdict(
    internet: &ProbeOutcome,
    dns: &ProbeOutcome,
    health: &ProbeOutcome,
    ws: &ProbeOutcome,
) -> String {
    if health.ok {
        if !ws.ok {
            return "WebSocket недоступен (возможна блокировка прокси/брандмауэром)".to_string();
        }
        return "Соединение в норме".to_string();
    }

    if let Some(code) = health.status
        && code >= 500
    {
        return format!("Сервер Supabase временно недоступен (HTTP {code})");
    }

    if !internet.ok && !dns.ok {
        return "Нет подключения к интернету".to_string();
    }
    if internet.ok && !dns.ok {
        return "Ошибка DNS — не удаётся разрешить адрес сервера".to_string();
    }
    if !internet.ok {
        return "Нет подключения к интернету".to_string();
    }
    "Доступ к серверу ограничен (проверьте VPN, прокси или TLS)".to_string()
}

fn format_probe_line(label: &str, outcome: &ProbeOutcome) -> String {
    let mark = if outcome.ok { "✓" } else { "✗" };
    format!(
        "{mark} {label} — {} ({} мс)",
        outcome.detail, outcome.latency_ms
    )
}

/// Runs parallel network probes (8s timeout each) against Cloudflare, DNS, Supabase `/auth/v1/health`,
/// and Supabase Realtime WebSocket, returning a Russian verdict and a sanitized copyable summary
/// containing zero API keys or tokens.
pub async fn run_net_diagnostics(config: &SupabaseConfig) -> NetDiagReport {
    let host = extract_host(&config.url);
    let client = Client::builder()
        .timeout(PROBE_TIMEOUT)
        .build()
        .unwrap_or_else(|_| Client::new());

    let (internet, dns, health, ws) = tokio::join!(
        probe_internet(&client),
        probe_dns(&host),
        probe_supabase_health(&client, config),
        probe_realtime_ws(config),
    );

    let verdict = compute_verdict(&internet, &dns, &health, &ws);
    let summary = [
        format!("Диагностика сети Bram Native ({})", std::env::consts::OS),
        format!("Хост: {host}"),
        format!("Вердикт: {verdict}"),
        format_probe_line("Интернет (Cloudflare)", &internet),
        format_probe_line("DNS", &dns),
        format_probe_line("Supabase Auth Health", &health),
        format_probe_line("Realtime WebSocket", &ws),
    ]
    .join("\n");

    NetDiagReport { verdict, summary }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_and_redaction_rules() {
        let ok = ProbeOutcome {
            ok: true,
            latency_ms: 42,
            status: Some(200),
            detail: "HTTP 200".into(),
        };
        let bad = ProbeOutcome {
            ok: false,
            latency_ms: 100,
            status: None,
            detail: "err".into(),
        };
        assert_eq!(compute_verdict(&ok, &ok, &ok, &ok), "Соединение в норме");
        assert!(compute_verdict(&ok, &ok, &ok, &bad).contains("WebSocket"));
        assert!(compute_verdict(&bad, &bad, &bad, &bad).contains("Нет подключения"));
        assert!(compute_verdict(&ok, &bad, &bad, &bad).contains("DNS"));

        let sanitized = sanitize_err("connect wss://x?apikey=secret-123 failed", "secret-123");
        assert!(!sanitized.contains("secret-123"));
        assert!(sanitized.contains("[redacted]"));
    }
}
