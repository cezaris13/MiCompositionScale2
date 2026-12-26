use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UserData {
    /// From the Google Health profile, if set.
    pub age: Option<i8>,
    /// Newest height in Google Health (cm), if any.
    pub height: Option<f32>,
    /// Newest weight in Google Health (kg), if any.
    pub weight: Option<f32>,
}
