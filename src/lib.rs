use std::borrow::Cow;

use error::ClientError;

use crate::client::builder::ClientBuilder;

pub mod api;
pub mod client;
pub mod error;
pub mod model;
#[cfg(feature = "ynison")]
pub mod ynison;

pub const API_PATH: &str = "https://api.music.yandex.net:443/";
/// Legacy API host. `API_PATH` points at the `.net` host, but a few endpoints
/// (history, plays, likes lists) only exist on `.ru`.
pub const API_RU_PATH: &str = "https://api.music.yandex.ru/";
pub const DEFAULT_CLIENT_ID: &str = "YandexMusicAndroid/24023621";

/// A client to interact with the Yandex Music API.
pub struct YandexMusicClient {
    /// Internal reqwest client.
    pub inner: reqwest::Client,
}

impl YandexMusicClient {
    /// Create a client builder.
    pub fn builder<'a>(token: impl Into<Cow<'a, str>>) -> ClientBuilder<'a> {
        ClientBuilder::new(token)
    }

    /// Create a client from a reqwest client.
    /// This will override all other options. You will have to provide all the headers yourself.
    pub fn from_client(client: reqwest::Client) -> Self {
        Self { inner: client }
    }
}
