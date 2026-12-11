use std::borrow::Cow;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION};

use crate::{error::ClientError, YandexMusicClient, DEFAULT_CLIENT_ID};

/// Configuration for creating a YandexMusicClient.
pub struct ClientBuilder<'a> {
    /// OAuth token for authentication
    token: Cow<'a, str>,
    /// Custom client identifier
    client_id: Cow<'a, str>,
    /// Optional proxy configuration
    proxy: Option<reqwest::Proxy>,
    /// Custom reqwest client (overrides other options if provided)
    custom_client: Option<reqwest::Client>,
    /// Default request headers, applied before the auth headers.
    headers: HeaderMap,
    /// User agent override.
    user_agent: Option<String>,
    /// Total request timeout.
    timeout: Option<Duration>,
    /// Connection timeout.
    connect_timeout: Option<Duration>,
    /// Per-read stall timeout.
    read_timeout: Option<Duration>,
}

impl<'a> ClientBuilder<'a> {
    /// Create new client builder with default values.
    pub fn new(token: impl Into<Cow<'a, str>>) -> Self {
        Self {
            token: token.into(),
            client_id: Cow::Borrowed(DEFAULT_CLIENT_ID),
            proxy: None,
            custom_client: None,
            headers: HeaderMap::new(),
            user_agent: None,
            timeout: None,
            connect_timeout: None,
            read_timeout: None,
        }
    }

    /// Set a custom client identifier.
    pub fn client_id(mut self, client_id: impl Into<Cow<'a, str>>) -> Self {
        self.client_id = client_id.into();
        self
    }

    /// Set a proxy for the client.
    pub fn proxy(mut self, proxy: reqwest::Proxy) -> Self {
        self.proxy = Some(proxy);
        self
    }

    /// Add a default header sent with every request.
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.headers.insert(name, value);
        self
    }

    /// Override the user agent.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Total request timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Connection timeout.
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// Per-read stall timeout (reqwest read timeout).
    pub fn read_timeout(mut self, timeout: Duration) -> Self {
        self.read_timeout = Some(timeout);
        self
    }

    /// Use a custom reqwest client instead of building one.
    /// This will override all other options. You will have to provide all the headers yourself.
    pub fn custom_client(mut self, client: reqwest::Client) -> Self {
        self.custom_client = Some(client);
        self
    }

    /// Build the YandexMusicClient.
    pub fn build(self) -> Result<YandexMusicClient, ClientError> {
        if let Some(client) = self.custom_client {
            return Ok(YandexMusicClient::from_client(client));
        }

        let mut headers = self.headers;

        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("OAuth {}", self.token))?,
        );

        headers.insert(
            "X-Yandex-Music-Client",
            HeaderValue::from_str(self.client_id.as_ref())?,
        );

        let mut builder = reqwest::Client::builder().default_headers(headers);

        if let Some(proxy) = self.proxy {
            builder = builder.proxy(proxy);
        }
        if let Some(user_agent) = self.user_agent {
            builder = builder.user_agent(user_agent);
        }
        if let Some(timeout) = self.timeout {
            builder = builder.timeout(timeout);
        }
        if let Some(timeout) = self.connect_timeout {
            builder = builder.connect_timeout(timeout);
        }
        if let Some(timeout) = self.read_timeout {
            builder = builder.read_timeout(timeout);
        }

        let client = builder.build()?;

        Ok(YandexMusicClient::from_client(client))
    }
}
