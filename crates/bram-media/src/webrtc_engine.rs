use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bram_core::CoreError;
use futures_util::{SinkExt, StreamExt};
use prost::Message as ProstMessage;
use serde::{Deserialize, Serialize};
use str0m::change::SdpOffer;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::oneshot;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message as WsMessage;

/// Minimal LiveKit RTC signaling protobuf wire definitions (zero `protoc` dependency).
pub mod proto {
    use prost::{Message, Oneof};

    #[derive(Clone, PartialEq, Message)]
    pub struct SignalRequest {
        #[prost(oneof = "signal_request::Message", tags = "1, 2, 3, 8, 14, 16")]
        pub message: Option<signal_request::Message>,
    }

    pub mod signal_request {
        use super::*;

        #[derive(Clone, PartialEq, Oneof)]
        pub enum Message {
            #[prost(message, tag = "1")]
            Offer(SessionDescription),
            #[prost(message, tag = "2")]
            Answer(SessionDescription),
            #[prost(message, tag = "3")]
            Trickle(TrickleRequest),
            #[prost(message, tag = "8")]
            Leave(LeaveRequest),
            #[prost(int64, tag = "14")]
            Ping(i64),
            #[prost(message, tag = "16")]
            PingReq(Ping),
        }
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct SignalResponse {
        #[prost(oneof = "signal_response::Message", tags = "1, 2, 3, 4, 8, 18, 20")]
        pub message: Option<signal_response::Message>,
    }

    pub mod signal_response {
        use super::*;

        #[derive(Clone, PartialEq, Oneof)]
        pub enum Message {
            #[prost(message, tag = "1")]
            Join(JoinResponse),
            #[prost(message, tag = "2")]
            Answer(SessionDescription),
            #[prost(message, tag = "3")]
            Offer(SessionDescription),
            #[prost(message, tag = "4")]
            Trickle(TrickleRequest),
            #[prost(message, tag = "8")]
            Leave(LeaveRequest),
            #[prost(int64, tag = "18")]
            Pong(i64),
            #[prost(message, tag = "20")]
            PongResp(Pong),
        }
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct SessionDescription {
        #[prost(string, tag = "1")]
        pub r#type: String,
        #[prost(string, tag = "2")]
        pub sdp: String,
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct TrickleRequest {
        #[prost(string, tag = "1")]
        pub candidate_init: String,
        /// `0` = PUBLISHER, `1` = SUBSCRIBER.
        #[prost(int32, tag = "2")]
        pub target: i32,
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct LeaveRequest {
        #[prost(bool, tag = "1")]
        pub can_reconnect: bool,
        #[prost(int32, tag = "2")]
        pub reason: i32,
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct JoinResponse {
        #[prost(string, tag = "4")]
        pub server_version: String,
        #[prost(bool, tag = "6")]
        pub subscriber_primary: bool,
        #[prost(string, tag = "9")]
        pub server_region: String,
        #[prost(int32, tag = "10")]
        pub ping_timeout: i32,
        #[prost(int32, tag = "11")]
        pub ping_interval: i32,
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct Ping {
        #[prost(int64, tag = "1")]
        pub timestamp: i64,
        #[prost(int64, tag = "2")]
        pub rtt: i64,
    }

    #[derive(Clone, PartialEq, Message)]
    pub struct Pong {
        #[prost(int64, tag = "1")]
        pub last_ping_timestamp: i64,
        #[prost(int64, tag = "2")]
        pub timestamp: i64,
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct IceCandidateInit {
    candidate: String,
    #[serde(rename = "sdpMid", default)]
    sdp_mid: Option<String>,
    #[serde(rename = "sdpMLineIndex", default)]
    sdp_mline_index: Option<u16>,
}

/// Pure-Rust WebRTC session backed by `str0m` + `tokio::net::UdpSocket` + LiveKit WSS protobuf signaling.
pub struct WebRtcSession {
    shutdown_tx: Option<oneshot::Sender<()>>,
    connected: Arc<AtomicBool>,
    local_addr: SocketAddr,
}

impl WebRtcSession {
    /// Connects to LiveKit RTC signaling over WSS, binds a local UDP socket, and drives `str0m::Rtc`
    /// until `disconnect()` or `Drop`.
    pub async fn connect(wss_url: &str, token: &str) -> Result<Self, CoreError> {
        let base = wss_url.trim_end_matches('/');
        let full_url = format!(
            "{base}/rtc?access_token={token}&auto_subscribe=1&sdk=rust&version=0.6.0&protocol=12"
        );

        let (ws_stream, _resp) = connect_async(&full_url)
            .await
            .map_err(|e| CoreError::Network(format!("LiveKit WSS connect failed: {e}")))?;

        let socket = UdpSocket::bind("0.0.0.0:0")
            .await
            .map_err(|e| CoreError::Network(format!("WebRTC UDP bind failed: {e}")))?;

        let bound_port = socket
            .local_addr()
            .map_err(|e| CoreError::Network(format!("WebRTC local_addr failed: {e}")))?
            .port();
        let local_ip = detect_local_ipv4().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let local_addr = SocketAddr::new(local_ip, bound_port);

        let connected = Arc::new(AtomicBool::new(false));
        let connected_bg = Arc::clone(&connected);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        tokio::spawn(async move {
            run_session_loop(ws_stream, socket, local_addr, connected_bg, shutdown_rx).await;
        });

        Ok(Self {
            shutdown_tx: Some(shutdown_tx),
            connected,
            local_addr,
        })
    }

    /// Returns `true` once the `str0m` ICE + DTLS connection is established.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// Returns the local UDP candidate address bound for this WebRTC session.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Cleanly terminates the signaling WebSocket and `str0m` UDP event loop.
    pub fn disconnect(&mut self) {
        self.connected.store(false, Ordering::Relaxed);
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for WebRtcSession {
    fn drop(&mut self) {
        self.disconnect();
    }
}

async fn run_session_loop<S>(
    ws_stream: tokio_tungstenite::WebSocketStream<S>,
    socket: UdpSocket,
    local_addr: SocketAddr,
    connected: Arc<AtomicBool>,
    mut shutdown_rx: oneshot::Receiver<()>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (mut ws_write, mut ws_read) = ws_stream.split();
    let mut rtc = Rtc::new(Instant::now());

    let local_candidate = Candidate::host(local_addr, "udp").ok();
    if let Some(cand) = local_candidate.clone() {
        rtc.add_local_candidate(cand);
    }

    let mut udp_buf = vec![0u8; 2048];
    let mut ping_interval = tokio::time::interval(Duration::from_secs(10));
    ping_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Consume the immediate first tick so pings start after the interval.
    ping_interval.tick().await;

    loop {
        // Step 1: Drain `str0m::Rtc::poll_output()` until `Output::Timeout`.
        let next_timeout = match drain_rtc_outputs(&mut rtc, &socket, &connected).await {
            Some(t) => t,
            None => break,
        };

        let sleep_dur = next_timeout
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1));
        let timer = tokio::time::sleep(sleep_dur);
        tokio::pin!(timer);

        // Step 2: Wait for ONE event (shutdown, timeout, ping tick, UDP packet, or LiveKit WS frame).
        tokio::select! {
            _ = &mut shutdown_rx => {
                let leave = proto::SignalRequest {
                    message: Some(proto::signal_request::Message::Leave(proto::LeaveRequest {
                        can_reconnect: false,
                        reason: 1,
                    })),
                };
                let _ = ws_write.send(WsMessage::Binary(leave.encode_to_vec().into())).await;
                let _ = ws_write.close().await;
                break;
            }
            _ = &mut timer => {
                if rtc.handle_input(Input::Timeout(Instant::now())).is_err() {
                    break;
                }
            }
            _ = ping_interval.tick() => {
                let ts = unix_millis();
                let ping = proto::SignalRequest {
                    message: Some(proto::signal_request::Message::PingReq(proto::Ping {
                        timestamp: ts,
                        rtt: 0,
                    })),
                };
                if ws_write
                    .send(WsMessage::Binary(ping.encode_to_vec().into()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            recv = socket.recv_from(&mut udp_buf) => {
                match recv {
                    Ok((n, source)) => {
                        if let Ok(contents) = (&udp_buf[..n]).try_into() {
                            let input = Input::Receive(
                                Instant::now(),
                                Receive {
                                    proto: Protocol::Udp,
                                    source,
                                    destination: local_addr,
                                    contents,
                                },
                            );
                            if rtc.handle_input(input).is_err() {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            ws_msg = ws_read.next() => {
                match ws_msg {
                    Some(Ok(WsMessage::Binary(bytes))) => {
                        if let Ok(resp) = proto::SignalResponse::decode(bytes.as_ref()) {
                            match resp.message {
                                Some(proto::signal_response::Message::Join(join)) => {
                                    if join.ping_interval > 0 {
                                        let secs = (join.ping_interval as u64).clamp(2, 60);
                                        ping_interval =
                                            tokio::time::interval(Duration::from_secs(secs));
                                        ping_interval.set_missed_tick_behavior(
                                            tokio::time::MissedTickBehavior::Delay,
                                        );
                                        ping_interval.tick().await;
                                    }
                                }
                                Some(proto::signal_response::Message::Offer(desc)) => {
                                    if let Ok(offer) = SdpOffer::from_sdp_string(&desc.sdp)
                                        && let Ok(answer) = rtc.sdp_api().accept_offer(offer)
                                    {
                                        let answer_req = proto::SignalRequest {
                                            message: Some(
                                                proto::signal_request::Message::Answer(
                                                    proto::SessionDescription {
                                                        r#type: "answer".into(),
                                                        sdp: answer.to_sdp_string(),
                                                    },
                                                ),
                                            ),
                                        };
                                        if ws_write
                                            .send(WsMessage::Binary(
                                                answer_req.encode_to_vec().into(),
                                            ))
                                            .await
                                            .is_err()
                                        {
                                            break;
                                        }

                                        if let Some(ref cand) = local_candidate
                                            && let Ok(init_json) =
                                                serde_json::to_string(&IceCandidateInit {
                                                    candidate: cand.to_sdp_string(),
                                                    sdp_mid: Some("0".into()),
                                                    sdp_mline_index: Some(0),
                                                })
                                        {
                                            let trickle_req = proto::SignalRequest {
                                                message: Some(
                                                    proto::signal_request::Message::Trickle(
                                                        proto::TrickleRequest {
                                                            candidate_init: init_json,
                                                            target: 1, // SUBSCRIBER
                                                        },
                                                    ),
                                                ),
                                            };
                                            let _ = ws_write
                                                .send(WsMessage::Binary(
                                                    trickle_req.encode_to_vec().into(),
                                                ))
                                                .await;
                                        }
                                    }
                                }
                                Some(proto::signal_response::Message::Trickle(trickle)) => {
                                    if let Ok(init) =
                                        serde_json::from_str::<IceCandidateInit>(&trickle.candidate_init)
                                    {
                                        let trimmed = init.candidate.trim();
                                        let cand_str = trimmed.strip_prefix("a=").unwrap_or(trimmed);
                                        if !cand_str.is_empty()
                                            && let Ok(cand) = Candidate::from_sdp_string(cand_str)
                                        {
                                            rtc.add_remote_candidate(cand);
                                        }
                                    }
                                }
                                Some(proto::signal_response::Message::Leave(_)) => break,
                                Some(proto::signal_response::Message::Answer(_))
                                | Some(proto::signal_response::Message::Pong(_))
                                | Some(proto::signal_response::Message::PongResp(_))
                                | None => {}
                            }
                        }
                    }
                    Some(Ok(WsMessage::Ping(payload))) => {
                        let _ = ws_write.send(WsMessage::Pong(payload)).await;
                    }
                    Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }

    connected.store(false, Ordering::Relaxed);
}

async fn drain_rtc_outputs(
    rtc: &mut Rtc,
    socket: &UdpSocket,
    connected: &Arc<AtomicBool>,
) -> Option<Instant> {
    loop {
        match rtc.poll_output() {
            Ok(Output::Timeout(t)) => return Some(t),
            Ok(Output::Transmit(transmit)) => {
                let _ = socket
                    .send_to(&transmit.contents, transmit.destination)
                    .await;
            }
            Ok(Output::Event(event)) => match event {
                Event::Connected => {
                    connected.store(true, Ordering::Relaxed);
                }
                Event::IceConnectionStateChange(state) => match state {
                    IceConnectionState::Connected | IceConnectionState::Completed => {
                        connected.store(true, Ordering::Relaxed);
                    }
                    IceConnectionState::Disconnected => {
                        connected.store(false, Ordering::Relaxed);
                    }
                    _ => {}
                },
                _ => {}
            },
            Err(_) => return None,
        }
    }
}

fn detect_local_ipv4() -> Option<IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    let addr = sock.local_addr().ok()?;
    match addr.ip() {
        IpAddr::V4(v4) if !v4.is_unspecified() => Some(IpAddr::V4(v4)),
        _ => None,
    }
}

fn unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
