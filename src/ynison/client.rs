use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use futures_util::{stream::SplitSink, SinkExt, StreamExt};
use tokio::sync::{oneshot, watch};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{
        client::IntoClientRequest, http::header::HeaderValue, http::Request, Error as WsError,
        Message,
    },
    MaybeTlsStream, WebSocketStream,
};

use crate::api::utils::url_encode;

use super::{
    messages,
    model::{
        Device, DeviceCapabilities, DeviceType, Playable, PutYnisonStateRequest,
        PutYnisonStateResponse, RedirectResponse,
    },
    utils, ServerError, YnisonError,
};

const BASE_URL: &str = "wss://ynison.music.yandex.ru";
const REDIRECT_SERVICE: &str = "redirector.YnisonRedirectService/GetRedirectToYnison";
const STATE_SERVICE: &str = "ynison_state.YnisonStateService/PutYnisonState";
const ORIGIN: &str = "https://music.yandex.ru";

const REDIRECT_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_BACKOFF_MS: [u64; 4] = [0, 1_000, 5_000, 30_000];
const DEFAULT_PING_SECONDS: u64 = 20;
/// How many of this client's own frame ids are remembered for echo detection.
const HISTORY_LIMIT: usize = 100;

type WsSink = SplitSink<WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>, Message>;
type State = Option<Arc<PutYnisonStateResponse>>;
type Error = Option<Arc<YnisonError>>;
type Connect = oneshot::Sender<Result<(), Arc<YnisonError>>>;

/// Builder for [`YnisonClient`].
pub struct YnisonClientBuilder {
    token: String,
    device_id: Option<String>,
    device_title: String,
    app_name: String,
    device_type: DeviceType,
    capabilities: DeviceCapabilities,
    max_reconnect_attempts: Option<u32>,
}

impl YnisonClientBuilder {
    /// Sets the identifier this client uses in the Ynison session.
    ///
    /// ### Arguments
    /// * `device_id` - The identifier. Defaults to a value derived from the token; two live connections with the same id displace each other.
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder with the new device id.
    pub fn device_id(mut self, device_id: impl Into<String>) -> Self {
        self.device_id = Some(device_id.into());
        self
    }

    /// Sets the title other clients see in the device list.
    ///
    /// ### Arguments
    /// * `title` - The device title.
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder with the new device title.
    pub fn device_title(mut self, title: impl Into<String>) -> Self {
        self.device_title = title.into();
        self
    }

    /// Sets the application name reported together with the device.
    ///
    /// ### Arguments
    /// * `app_name` - The application name.
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder with the new application name.
    pub fn app_name(mut self, app_name: impl Into<String>) -> Self {
        self.app_name = app_name.into();
        self
    }

    /// Sets how many consecutive failed reconnects are tolerated.
    ///
    /// ### Arguments
    /// * `attempts` - The maximum number of consecutive attempts. Unlimited by default.
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder with the new limit.
    pub fn max_reconnect_attempts(mut self, attempts: u32) -> Self {
        self.max_reconnect_attempts = Some(attempts);
        self
    }

    /// Sets the device type reported to the session.
    ///
    /// ### Arguments
    /// * `device_type` - The device type. Defaults to [`DeviceType::Web`].
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder with the new device type.
    pub fn device_type(mut self, device_type: DeviceType) -> Self {
        self.device_type = device_type;
        self
    }

    /// Sets the roles this device takes in the session.
    ///
    /// ### Arguments
    /// * `capabilities` - The capabilities. Defaults to a player that can also
    ///   control other devices.
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder with the new capabilities.
    pub fn capabilities(mut self, capabilities: DeviceCapabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Builds the client.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `YnisonClient` - The client, not connected yet.
    pub fn build(self) -> YnisonClient {
        let device_id = self
            .device_id
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| {
                messages::generate_device_id(&format!("yandex-music-ynison:{}", self.token))
            });

        YnisonClient {
            inner: Arc::new(Inner {
                token: self.token,
                device_id,
                device_title: self.device_title,
                app_name: self.app_name,
                device_type: self.device_type,
                capabilities: self.capabilities,
                max_reconnect_attempts: self.max_reconnect_attempts,
                state: watch::channel(None).0,
                stop: Mutex::new(None),
                sink: tokio::sync::Mutex::new(None),
                errors: watch::channel(None).0,
                backoff_ms: Mutex::new(DEFAULT_BACKOFF_MS.to_vec()),
                raw: Mutex::new(None),
                sent_rids: Mutex::new(VecDeque::new()),
                running: AtomicBool::new(false),
            }),
        }
    }
}

/// Client of the Ynison protocol: streams the live player state and sends commands.
///
/// [`connect`](Self::connect) spawns a background task that keeps the connection alive
/// and reconnects after failures. State frames are published through a watch channel
/// (see [`subscribe`](Self::subscribe)); [`now_playing`](Self::now_playing) is the
/// shortcut for "what is playing right now".
///
/// This client can act as a player, a remote controller, or both — see
/// [`capabilities`](YnisonClientBuilder::capabilities) and the module docs.
pub struct YnisonClient {
    inner: Arc<Inner>,
}

struct Inner {
    token: String,
    device_id: String,
    device_title: String,
    app_name: String,
    device_type: DeviceType,
    capabilities: DeviceCapabilities,
    max_reconnect_attempts: Option<u32>,
    state: watch::Sender<State>,
    stop: Mutex<Option<watch::Sender<bool>>>,
    sink: tokio::sync::Mutex<Option<WsSink>>,
    errors: watch::Sender<Error>,
    backoff_ms: Mutex<Vec<u64>>,
    /// Last state frame as received, merged with earlier partial ones: the service
    /// sends either a whole state or only the fields that changed.
    raw: Mutex<Option<serde_json::Value>>,
    /// Ids of the frames this client sent, so their echoes are ignored.
    sent_rids: Mutex<VecDeque<String>>,
    running: AtomicBool,
}

impl YnisonClient {
    /// Creates a client with a device id derived from the token.
    ///
    /// ### Arguments
    /// * `token` - The OAuth token.
    ///
    /// ### Returns
    /// * `YnisonClient` - The client, not connected yet.
    pub fn new(token: impl Into<String>) -> Self {
        Self::builder(token).build()
    }

    /// Creates a client builder.
    ///
    /// ### Arguments
    /// * `token` - The OAuth token.
    ///
    /// ### Returns
    /// * `YnisonClientBuilder` - The builder.
    pub fn builder(token: impl Into<String>) -> YnisonClientBuilder {
        YnisonClientBuilder {
            token: token.into(),
            device_id: None,
            device_title: messages::DEFAULT_DEVICE_TITLE.to_string(),
            app_name: messages::DEFAULT_APP_NAME.to_string(),
            device_type: DeviceType::Web,
            capabilities: DeviceCapabilities {
                can_be_player: Some(true),
                can_be_remote_controller: Some(true),
                volume_granularity: Some(0),
            },
            max_reconnect_attempts: None,
        }
    }

    /// Returns the identifier this client uses in the Ynison session.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `&str` - The device id.
    pub fn device_id(&self) -> &str {
        &self.inner.device_id
    }

    /// Returns the last received state frame.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Option<Arc<PutYnisonStateResponse>>` - The state, or `None` before the first frame arrives.
    pub fn state(&self) -> State {
        self.inner.state.borrow().as_ref().cloned()
    }

    /// Returns a stream of state frames; every reconnect starts with a fresh full state.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `watch::Receiver<Option<Arc<PutYnisonStateResponse>>>` - The state stream.
    pub fn subscribe(&self) -> watch::Receiver<State> {
        self.inner.state.subscribe()
    }

    /// Returns the track the queue is currently on.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Option<Playable>` - The current track, if any.
    pub fn current_playable(&self) -> Option<Playable> {
        utils::current_playable(self.state()?.as_ref()).cloned()
    }

    /// Returns the device that is currently playing.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Option<Device>` - The active device, if any.
    pub fn active_device(&self) -> Option<Device> {
        utils::active_device(self.state()?.as_ref()).cloned()
    }

    /// Returns whether the connection loop is running.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `bool` - `true` while the connection loop is running.
    pub fn is_running(&self) -> bool {
        self.inner.running.load(Ordering::Relaxed)
    }

    /// Returns the last error that broke the connection, cleared once a frame arrives again.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Option<Arc<YnisonError>>` - The error, if any.
    pub fn last_error(&self) -> Option<Arc<YnisonError>> {
        self.inner.errors.borrow().clone()
    }

    /// Returns a stream of connection errors, so a UI does not have to poll [`last_error`](Self::last_error).
    ///
    /// Every error that breaks the connection and every terminal failure is published
    /// once; the value goes back to `None` when frames start arriving again.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `watch::Receiver<Option<Arc<YnisonError>>>` - The error stream.
    pub fn subscribe_errors(&self) -> watch::Receiver<Option<Arc<YnisonError>>> {
        self.inner.errors.subscribe()
    }

    /// Connects and waits for the first state frame.
    ///
    /// The connection loop keeps running in a spawned task after this returns, so this
    /// must be called from inside a tokio runtime. Dropping the client (or calling
    /// [`disconnect`](Self::disconnect)) stops it.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the connection fails.
    pub async fn connect(&self) -> Result<(), YnisonError> {
        self.connect_with_timeout(CONNECT_TIMEOUT).await
    }

    /// Connects with an explicit timeout for the first state frame.
    ///
    /// ### Arguments
    /// * `timeout` - How long to wait for the first state frame.
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the connection fails.
    pub async fn connect_with_timeout(&self, timeout: Duration) -> Result<(), YnisonError> {
        if self.inner.running.swap(true, Ordering::SeqCst) {
            return Err(YnisonError::AlreadyConnected);
        }

        let (connected, waiting) = oneshot::channel();
        let (stop, stop_rx) = watch::channel(false);
        *self.inner.stop.lock().unwrap() = Some(stop);
        tokio::spawn(Arc::clone(&self.inner).run(stop_rx, Some(connected)));

        match tokio::time::timeout(timeout, waiting).await {
            Ok(Ok(Ok(()))) => Ok(()),
            Ok(Ok(Err(error))) => Err((*error).clone()),
            Ok(Err(_)) => Err(YnisonError::NotConnected),
            Err(_) => {
                // The background loop may be stuck in a 10s redirect/connect call;
                // bound the cleanup so the caller's timeout is actually honored.
                let _ = tokio::time::timeout(timeout, self.disconnect()).await;
                Err(YnisonError::Timeout)
            }
        }
    }

    /// Stops the connection loop and closes the socket.
    ///
    /// Waits (bounded by [`CONNECT_TIMEOUT`]) until the loop has actually stopped,
    /// so a following [`connect`](Self::connect) is not rejected as already connected.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    pub async fn disconnect(&self) {
        if let Some(stop) = self.inner.stop.lock().unwrap().take() {
            let _ = stop.send(true);
        }
        *self.inner.sink.lock().await = None;
        let _ = tokio::time::timeout(CONNECT_TIMEOUT, async {
            while self.inner.running.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
    }

    /// Sends a request built with [`messages`].
    ///
    /// ### Arguments
    /// * `request` - The request to send.
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn send(&self, request: &PutYnisonStateRequest) -> Result<(), YnisonError> {
        let payload = serde_json::to_string(request)?;
        let mut sink = self.inner.sink.lock().await;
        let sink = sink.as_mut().ok_or(YnisonError::NotConnected)?;
        sink.send(Message::text(payload)).await.map_err(transport)?;
        if let Some(rid) = request.rid.clone() {
            let mut rids = self.inner.sent_rids.lock().unwrap();
            rids.push_back(rid);
            if rids.len() > HISTORY_LIMIT {
                rids.pop_front();
            }
        }
        Ok(())
    }

    /// Pauses playback on the active device.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn pause(&self) -> Result<(), YnisonError> {
        self.set_paused(true).await
    }

    /// Resumes playback on the active device.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn resume(&self) -> Result<(), YnisonError> {
        self.set_paused(false).await
    }

    /// Switches to the next track in playback order.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn next_track(&self) -> Result<(), YnisonError> {
        self.change_track(1).await
    }

    /// Switches to the previous track in playback order.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn previous_track(&self) -> Result<(), YnisonError> {
        self.change_track(-1).await
    }

    /// Sets the volume of the active device.
    ///
    /// ### Arguments
    /// * `volume` - The volume, clamped to `[0.0, 1.0]`.
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn set_volume(&self, volume: f64) -> Result<(), YnisonError> {
        let state = self.state().ok_or(YnisonError::NoState)?;
        let device_id = utils::active_device(&state)
            .and_then(|device| device.info.as_ref())
            .and_then(|info| info.device_id.clone())
            .ok_or(YnisonError::NoActiveDevice)?;
        self.send_volume(&device_id, volume).await
    }

    /// Sets the volume of a specific device.
    ///
    /// ### Arguments
    /// * `device_id` - The device to control.
    /// * `volume` - The volume, clamped to `[0.0, 1.0]`.
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn set_volume_on(&self, device_id: &str, volume: f64) -> Result<(), YnisonError> {
        self.send_volume(device_id, volume).await
    }

    /// Switches playback to another device of the session.
    ///
    /// ### Arguments
    /// * `device_id` - The device that should play; `None` releases the activity.
    ///
    /// ### Returns
    /// * `Result<(), YnisonError>` - Nothing, or an error if the request fails.
    pub async fn set_active_device(&self, device_id: Option<&str>) -> Result<(), YnisonError> {
        let request = messages::set_active_device_request(device_id);
        self.send(&request).await
    }

    async fn send_volume(&self, device_id: &str, volume: f64) -> Result<(), YnisonError> {
        if device_id.is_empty() || device_id == self.inner.device_id {
            return Err(YnisonError::NoActiveDevice);
        }

        let request = messages::set_volume_request(&self.inner.device_id, device_id, volume);
        self.send(&request).await
    }

    async fn set_paused(&self, paused: bool) -> Result<(), YnisonError> {
        let state = self.state().ok_or(YnisonError::NoState)?;
        if utils::active_device(&state).is_none() {
            return Err(YnisonError::NoActiveDevice);
        }
        let status = state
            .player_state
            .as_ref()
            .and_then(|state| state.status.as_ref())
            .ok_or(YnisonError::NoState)?;

        let request = messages::set_paused_request(&self.inner.device_id, status, paused);
        self.send(&request).await
    }

    async fn change_track(&self, delta: i32) -> Result<(), YnisonError> {
        let state = self.state().ok_or(YnisonError::NoState)?;
        let player_state = state.player_state.as_ref().ok_or(YnisonError::NoState)?;
        let request = messages::change_track_request(&self.inner.device_id, player_state, delta)?;
        self.send(&request).await
    }
}

impl Drop for YnisonClient {
    fn drop(&mut self) {
        if let Some(stop) = self.inner.stop.lock().unwrap().take() {
            let _ = stop.send(true);
        }
    }
}

impl Inner {
    /// Connection loop: serve until stopped, reconnecting with backoff in between.
    async fn run(self: Arc<Self>, mut stop: watch::Receiver<bool>, mut connected: Option<Connect>) {
        let mut attempt = 0u32;

        loop {
            if *stop.borrow() {
                break;
            }

            match self.serve(&mut stop, &mut connected, &mut attempt).await {
                Ok(()) => break,
                Err(error) => {
                    self.remember(error.clone());
                    if error.is_terminal() {
                        break;
                    }
                    attempt += 1;
                    if self.max_reconnect_attempts.is_some_and(|max| attempt > max) {
                        break;
                    }
                    tokio::select! {
                        _ = stop.changed() => break,
                        _ = tokio::time::sleep(self.reconnect_delay(attempt)) => {}
                    }
                }
            }
        }

        self.running.store(false, Ordering::SeqCst);
        *self.sink.lock().await = None;
        if let Some(connect) = connected {
            let _ = connect.send(Err(Arc::new(self.last_error_or_not_connected())));
        }
    }

    /// One connection attempt: redirect, handshake, then receive frames.
    async fn serve(
        &self,
        stop: &mut watch::Receiver<bool>,
        connected: &mut Option<Connect>,
        attempt: &mut u32,
    ) -> Result<(), YnisonError> {
        let redirect = self.fetch_redirect().await?;
        let url = format!(
            "wss://{}/{STATE_SERVICE}",
            redirect.host.as_deref().unwrap_or_default()
        );
        let (socket, _) = tokio::time::timeout(
            CONNECT_TIMEOUT,
            connect_async(self.request(&url, Some(&redirect))?),
        )
        .await
        .map_err(|_| YnisonError::Timeout)?
        .map_err(transport)?;
        let (mut sink, mut stream) = socket.split();

        // A new connection starts from a full state of its own.
        *self.raw.lock().unwrap() = None;

        let full_state = messages::full_state_request(
            &self.device_id,
            &self.device_title,
            &self.app_name,
            self.device_type,
            &self.capabilities,
        );
        sink.send(Message::text(serde_json::to_string(&full_state)?))
            .await
            .map_err(transport)?;
        *self.sink.lock().await = Some(sink);

        let mut ping = tokio::time::interval(ping_interval(&redirect));
        ping.tick().await;

        // The server tells how long a silent socket may live; without this a
        // dropped network leaves the state frozen until TCP gives up.
        let read_timeout = read_timeout(&redirect);
        let deadline = tokio::time::sleep(read_timeout);
        tokio::pin!(deadline);

        let result = loop {
            tokio::select! {
                _ = stop.changed() => break Ok(()),
                _ = &mut deadline => {
                    break Err(YnisonError::Transport {
                        error: format!("no frames for {}s", read_timeout.as_secs()),
                    });
                }
                _ = ping.tick() => {
                    let mut sink = self.sink.lock().await;
                    if let Some(sink) = sink.as_mut() {
                        if let Err(error) = sink.send(Message::Ping(Default::default())).await {
                            break Err(transport(error));
                        }
                    }
                }
                message = stream.next() => {
                    deadline.as_mut().reset(tokio::time::Instant::now() + read_timeout);
                    match message {
                        Some(Ok(Message::Text(text))) => match self.dispatch(&text, connected, attempt) {
                            Ok(()) => {}
                            Err(error) => break Err(error),
                        },
                        Some(Ok(Message::Close(_))) | None => {
                            break Err(YnisonError::Transport {
                                error: "connection closed by server".into(),
                            });
                        }
                        Some(Ok(_)) => {}
                        Some(Err(error)) => break Err(transport(error)),
                    }
                }
            }
        };

        *self.sink.lock().await = None;
        result
    }

    /// Asks the redirect service for the state host and a ticket.
    async fn fetch_redirect(&self) -> Result<RedirectResponse, YnisonError> {
        let url = format!("{BASE_URL}/{REDIRECT_SERVICE}");
        let (mut socket, _) =
            tokio::time::timeout(REDIRECT_TIMEOUT, connect_async(self.request(&url, None)?))
                .await
                .map_err(|_| YnisonError::Timeout)?
                .map_err(transport)?;

        let message = tokio::time::timeout(REDIRECT_TIMEOUT, socket.next())
            .await
            .map_err(|_| YnisonError::Timeout)?
            .ok_or_else(|| YnisonError::Protocol {
                error: "redirect service closed without a response".into(),
            })?
            .map_err(transport)?;
        drop(socket);

        let Message::Text(text) = message else {
            return Err(YnisonError::Protocol {
                error: "redirect service sent a binary frame".into(),
            });
        };
        let redirect: RedirectResponse = serde_json::from_str(&text)?;
        if redirect.host.as_deref().unwrap_or_default().is_empty()
            || redirect
                .redirect_ticket
                .as_deref()
                .unwrap_or_default()
                .is_empty()
            || redirect.session_id.unwrap_or_default() == 0
        {
            // The redirector reports a bad token as an `error` frame, same shape as the state service.
            if let Some(error) = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|value| value.get("error").cloned())
            {
                return Err(ServerError::from_json(&error).into_error());
            }
            return Err(YnisonError::Protocol {
                error: format!("incomplete redirect response: {text}"),
            });
        }
        Ok(redirect)
    }

    /// Handshake request carrying the device info subprotocol and the OAuth token.
    fn request(
        &self,
        url: &str,
        redirect: Option<&RedirectResponse>,
    ) -> Result<Request<()>, YnisonError> {
        let mut request = url
            .into_client_request()
            .map_err(|error| YnisonError::Transport {
                error: error.to_string(),
            })?;
        let headers = request.headers_mut();

        let header = |text: String| {
            HeaderValue::from_str(&text).map_err(|error| YnisonError::Protocol {
                error: format!("invalid header value: {error}"),
            })
        };
        headers.insert("Origin", header(ORIGIN.to_string())?);
        headers.insert("Authorization", header(format!("OAuth {}", self.token))?);
        // The device identity and the redirector ticket travel as the third
        // subprotocol value, JSON-encoded, as in the official desktop client.
        headers.insert(
            "Sec-WebSocket-Protocol",
            header(format!(
                "Bearer, v2, {}",
                url_encode(self.device_info(redirect))
            ))?,
        );
        Ok(request)
    }

    /// Identity of this client as the hub expects it in the subprotocol.
    fn device_info(&self, redirect: Option<&RedirectResponse>) -> String {
        let mut info = serde_json::Map::new();
        info.insert("Ynison-Device-Id".into(), self.device_id.clone().into());
        info.insert(
            "Ynison-Device-Info".into(),
            serde_json::json!({
                "app_name": self.app_name,
                "type": self.device_type.as_u32().to_string(),
            })
            .to_string()
            .into(),
        );
        if let Some(redirect) = redirect {
            info.insert(
                "Ynison-Redirect-Ticket".into(),
                redirect.redirect_ticket.clone().unwrap_or_default().into(),
            );
            info.insert(
                "Ynison-Session-Id".into(),
                redirect.session_id.unwrap_or_default().to_string().into(),
            );
        }
        serde_json::Value::Object(info).to_string()
    }

    /// Publishes a state frame, or turns an error frame into an error.
    fn dispatch(
        &self,
        text: &str,
        connected: &mut Option<Connect>,
        attempt: &mut u32,
    ) -> Result<(), YnisonError> {
        let frame: serde_json::Value = serde_json::from_str(text)?;
        if let Some(error) = frame.get("error").filter(|error| error.is_object()) {
            return Err(ServerError::from_json(error).into_error());
        }
        // The hub echoes back every frame this client sent; a late echo would
        // overwrite newer state from another device.
        if let Some(rid) = frame.get("rid").and_then(|rid| rid.as_str()) {
            if self
                .sent_rids
                .lock()
                .unwrap()
                .iter()
                .any(|sent| sent == rid)
            {
                return Ok(());
            }
        }

        let merged = {
            let mut raw = self.raw.lock().unwrap();
            match raw.as_mut() {
                Some(state) => {
                    merge(state, frame);
                    state.clone()
                }
                None => {
                    *raw = Some(frame.clone());
                    frame
                }
            }
        };
        let state: PutYnisonStateResponse = serde_json::from_value(merged)?;
        self.state.send_replace(Some(Arc::new(state)));
        self.errors.send_replace(None);
        // A live state frame means the connection is healthy: the next failure
        // starts the backoff ladder from the beginning.
        *attempt = 0;
        if let Some(connect) = connected.take() {
            let _ = connect.send(Ok(()));
        }
        Ok(())
    }

    fn remember(&self, error: YnisonError) {
        if let YnisonError::Server { error: server } = &error {
            if !server.backoff_ms.is_empty() {
                *self.backoff_ms.lock().unwrap() = server.backoff_ms.clone();
            }
        }
        self.errors.send_replace(Some(Arc::new(error)));
    }

    fn last_error_or_not_connected(&self) -> YnisonError {
        self.errors
            .borrow()
            .as_ref()
            .map(|error| (**error).clone())
            .unwrap_or(YnisonError::NotConnected)
    }

    fn reconnect_delay(&self, attempt: u32) -> Duration {
        let backoff = self.backoff_ms.lock().unwrap().clone();
        let schedule = if backoff.is_empty() {
            &DEFAULT_BACKOFF_MS[..]
        } else {
            &backoff[..]
        };
        let base = schedule[(attempt as usize - 1).min(schedule.len() - 1)];
        let jitter = messages::timestamp_ms().unsigned_abs() % 250;
        Duration::from_millis(base + jitter)
    }
}

fn ping_interval(redirect: &RedirectResponse) -> Duration {
    let seconds = redirect
        .keep_alive_params
        .as_ref()
        .and_then(|params| params.keep_alive_time_seconds)
        .filter(|seconds| *seconds > 0)
        .map(|seconds| seconds as u64)
        .unwrap_or(DEFAULT_PING_SECONDS);
    Duration::from_secs(seconds)
}

/// How long to wait for any frame (pong included) before treating the socket as
/// dead. Must outlast the ping interval, otherwise an idle socket is dropped
/// before the ping that would keep it alive.
fn read_timeout(redirect: &RedirectResponse) -> Duration {
    let wait_for_pong = redirect
        .keep_alive_params
        .as_ref()
        .and_then(|params| params.keep_alive_timeout_seconds)
        .filter(|seconds| *seconds > 0)
        .map(|seconds| Duration::from_secs(seconds as u64))
        .unwrap_or_else(|| ping_interval(redirect) * 3);
    ping_interval(redirect) + wait_for_pong
}

fn transport(error: WsError) -> YnisonError {
    match error {
        WsError::Http(response) if matches!(response.status().as_u16(), 401 | 403) => {
            YnisonError::Unauthorized
        }
        WsError::Http(response) => YnisonError::Transport {
            error: format!("handshake failed with {}", response.status()),
        },
        error => YnisonError::Transport {
            error: error.to_string(),
        },
    }
}

/// Applies a frame on top of the accumulated state: objects merge field by field,
/// everything else (arrays, scalars) replaces. The service sends a whole state on
/// connect and only the changed parts afterwards.
fn merge(state: &mut serde_json::Value, frame: serde_json::Value) {
    match (state, frame) {
        (serde_json::Value::Object(target), serde_json::Value::Object(frame)) => {
            for (key, value) in frame {
                match target.get_mut(&key) {
                    Some(existing) if existing.is_object() && value.is_object() => {
                        merge(existing, value);
                    }
                    _ => {
                        target.insert(key, value);
                    }
                }
            }
        }
        (state, frame) => *state = frame,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{merge, ping_interval, read_timeout};

    fn frame(json: &str) -> serde_json::Value {
        serde_json::from_str(json).unwrap()
    }

    /// A silent socket must survive at least until the next ping and its pong.
    #[test]
    fn read_deadline_outlasts_ping_interval() {
        let redirect: crate::ynison::model::RedirectResponse =
            serde_json::from_str(include_str!("../../tests/fixtures/ynison_redirect.json"))
                .unwrap();

        assert!(read_timeout(&redirect) > ping_interval(&redirect));
        assert_eq!(read_timeout(&redirect), Duration::from_secs(90));
    }

    /// The hub answers a device connecting with a frame carrying only `devices`;
    /// player state must survive it.
    #[test]
    fn devices_only_frame_keeps_player_state() {
        let mut state = frame(include_str!("../../tests/fixtures/ynison_state_full.json"));
        let partial = frame(include_str!(
            "../../tests/fixtures/ynison_state_devices.json"
        ));
        let partial_rid = partial["rid"].clone();

        merge(&mut state, partial);

        assert_eq!(state["devices"].as_array().unwrap().len(), 5);
        assert!(state["player_state"]["status"]["paused"].is_boolean());
        assert_eq!(
            state["player_state"]["player_queue"]["entity_id"],
            "user:onyourwave"
        );
        assert_eq!(state["rid"], partial_rid);
    }

    /// A partial status update must not wipe the queue around it.
    #[test]
    fn nested_partial_update_merges_field_by_field() {
        let mut state = frame(include_str!("../../tests/fixtures/ynison_state_full.json"));

        merge(
            &mut state,
            frame(r#"{"player_state": {"status": {"paused": false, "progress_ms": "1500"}}}"#),
        );

        let status = &state["player_state"]["status"];
        assert_eq!(status["paused"], false);
        assert_eq!(status["progress_ms"], "1500");
        assert_eq!(status["duration_ms"], "0");
        assert_eq!(
            state["player_state"]["player_queue"]["entity_type"],
            "RADIO"
        );
    }

    /// Arrays replace instead of merging by index.
    #[test]
    fn arrays_replace() {
        let mut state =
            frame(r#"{"devices": [{"info": {"device_id": "a"}}, {"info": {"device_id": "b"}}]}"#);

        merge(
            &mut state,
            frame(r#"{"devices": [{"info": {"device_id": "c"}}]}"#),
        );

        let devices = state["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0]["info"]["device_id"], "c");
    }

    /// The echo of a frame this client sent must not touch the state.
    #[test]
    fn own_frame_echo_is_ignored() {
        let client = super::YnisonClient::new("token");
        client
            .inner
            .sent_rids
            .lock()
            .unwrap()
            .push_back("rid-1".into());
        let frames = client.inner.state.subscribe();
        let mut attempt = 5;

        client
            .inner
            .dispatch(
                r#"{"rid": "rid-1", "devices": []}"#,
                &mut None,
                &mut attempt,
            )
            .unwrap();
        assert!(!frames.has_changed().unwrap());
        assert_eq!(attempt, 5, "an echo does not count as a live frame");

        client
            .inner
            .dispatch(
                r#"{"rid": "rid-2", "devices": []}"#,
                &mut None,
                &mut attempt,
            )
            .unwrap();
        assert!(frames.has_changed().unwrap());
        assert_eq!(attempt, 0, "a live frame resets the reconnect counter");
    }
}
