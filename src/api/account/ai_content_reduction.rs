use std::borrow::Cow;

use reqwest::Method;
use serde_json::Value;

use crate::{
    api::Endpoint,
    client::request::RequestOptions,
    error::{ClientError, YandexMusicError},
    YandexMusicClient,
};

/// Toggles "Меньше ИИ-музыки": asks the rotor for fewer AI-generated tracks.
///
/// The official clients express this as the `X-Yandex-Music-AI-Content-Rate`
/// header on rotor session requests (see
/// [`CreateSessionOptions::ai_content_reduction`](crate::api::rotor::create_session::CreateSessionOptions::ai_content_reduction)),
/// and mirror the preference to the account through this endpoint so other
/// clients see the same value.
pub struct SetAiContentReductionOptions {
    pub enabled: bool,
}

impl SetAiContentReductionOptions {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }
}

impl Endpoint for SetAiContentReductionOptions {
    type Options = ();
    const METHOD: Method = Method::POST;

    fn path(&self) -> Cow<'static, str> {
        format!(
            "account/settings?aiContentReductionEnabled={}",
            self.enabled
        )
        .into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default().with_json_data(serde_json::json!({}))
    }
}

/// Request for reading "Меньше ИИ-музыки" from the account settings.
#[derive(Default)]
pub struct GetAiContentReductionOptions;

impl Endpoint for GetAiContentReductionOptions {
    type Options = ();
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        "account/settings".into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Writes the preference to the account.
    pub async fn set_ai_content_reduction(
        &self,
        options: &SetAiContentReductionOptions,
    ) -> Result<(), ClientError> {
        self.request_direct::<Value, _>(options).await?;
        Ok(())
    }

    /// Reads the preference from the account settings. A missing field is an
    /// error, not `false`: treating it as off would silently drop the setting.
    pub async fn get_ai_content_reduction(&self) -> Result<bool, ClientError> {
        let settings: Value = self.request(&GetAiContentReductionOptions).await?;
        settings["aiContentReductionEnabled"]
            .as_bool()
            .ok_or_else(|| ClientError::YandexMusicError {
                error: YandexMusicError {
                    name: "MissingSetting".to_string(),
                    message: Some("account settings has no aiContentReductionEnabled".to_string()),
                    status: None,
                },
            })
    }
}
