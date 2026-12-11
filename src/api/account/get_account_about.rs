use std::borrow::Cow;

use reqwest::Method;

use crate::{
    api::Endpoint, client::request::RequestOptions, error::ClientError,
    model::account::about::AccountAbout, YandexMusicClient,
};

/// Request for the account profile (`account/about`).
#[derive(Default)]
pub struct GetAccountAboutOptions;

impl Endpoint for GetAccountAboutOptions {
    type Options = ();
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        "account/about".into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Account profile, used for the avatar currently not present in
    /// `account/status`.
    pub async fn get_account_about(&self) -> Result<AccountAbout, ClientError> {
        self.request(&GetAccountAboutOptions).await
    }
}
