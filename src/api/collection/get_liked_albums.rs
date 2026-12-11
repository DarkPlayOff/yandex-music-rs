use std::borrow::Cow;

use reqwest::Method;
use serde_json::Value;

use crate::{
    api::{collection::extract_liked, Endpoint},
    client::request::RequestOptions,
    error::ClientError,
    model::album::Album,
    YandexMusicClient,
};

/// Request for the user's liked albums as full models.
pub struct GetLikedAlbumsOptions {
    pub user_id: u64,
}

impl GetLikedAlbumsOptions {
    pub fn new(user_id: u64) -> Self {
        Self { user_id }
    }
}

impl Endpoint for GetLikedAlbumsOptions {
    type Options = ();
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        format!("users/{}/likes/albums?rich=true", self.user_id).into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Liked albums, in the order the server returns them.
    pub async fn get_liked_albums(
        &self,
        options: &GetLikedAlbumsOptions,
    ) -> Result<Vec<Album>, ClientError> {
        let url = format!("{}{}", crate::API_RU_PATH, options.path());
        let body: Value =
            crate::client::retry::with_retry(|| self.request_direct_with_url(url.clone(), options))
                .await?;
        Ok(extract_liked(&body, "albums", "album"))
    }
}
