use serde::Deserialize;

/// The `account/about` payload. Only the avatar is modelled; the endpoint
/// returns more fields that callers can ignore.
#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountAbout {
    pub avatar_id: Option<String>,
}

impl AccountAbout {
    /// URL of the account avatar at `size`, e.g. `"islands-200"`.
    pub fn avatar_url(&self, size: &str) -> Option<String> {
        self.avatar_id
            .as_deref()
            .map(|id| format!("https://avatars.mds.yandex.net/get-yapic/{id}/{size}"))
    }
}
