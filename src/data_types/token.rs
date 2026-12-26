use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Token {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix time (seconds) at which the access token expires.
    pub expires_at: u64,
    /// Scopes granted at sign-in; a token missing one of SCOPES needs a new sign-in.
    #[serde(default)]
    pub scopes: Vec<String>,
}

/// Body of a refresh response from Google's token endpoint.
#[derive(Debug, Deserialize, Serialize)]
pub struct RefreshResponse {
    pub access_token: String,
    pub expires_in: u64,
    /// Google usually omits it: the old refresh token stays valid.
    pub refresh_token: Option<String>,
    /// Space-separated granted scopes.
    pub scope: Option<String>,
}
