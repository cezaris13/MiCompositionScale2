use crate::data_types::gender::Gender;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub mac_address: String,
    pub client_id: String,
    pub client_secret: String,
    /// For the body-fat formula; the Google Health API doesn't expose sex.
    pub gender: Gender,
}
