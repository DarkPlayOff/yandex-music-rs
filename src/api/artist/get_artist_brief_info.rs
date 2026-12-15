use std::borrow::Cow;

use reqwest::Method;

use crate::{
    api::Endpoint, client::request::RequestOptions, model::artist::BriefInfo, YandexMusicClient,
};

pub struct GetArtistBriefInfoOptions {
    pub artist_id: String,
}

impl GetArtistBriefInfoOptions {
    pub fn new(artist_id: impl Into<String>) -> Self {
        Self {
            artist_id: artist_id.into(),
        }
    }
}

impl Endpoint for GetArtistBriefInfoOptions {
    type Options = ();
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        format!("artists/{}/brief-info", self.artist_id).into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Get brief artist info, including monthly listener stats.
    pub async fn get_artist_brief_info(
        &self,
        options: &GetArtistBriefInfoOptions,
    ) -> Result<BriefInfo, crate::ClientError> {
        self.request(options).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_info_stats_deserialize() {
        let json = r#"{"stats":{"lastMonthListeners":123456,"lastMonthListenersDelta":7}}"#;
        let info: BriefInfo = serde_json::from_str(json).unwrap();
        let stats = info.stats.unwrap();
        assert_eq!(stats.last_month_listeners, 123456);
        assert_eq!(stats.last_month_listeners_delta, Some(7));
    }
}
