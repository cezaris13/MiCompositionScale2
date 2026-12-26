use serde::{Deserialize, Serialize};

/// Response of `GET .../dataTypes/{type}/dataPoints`, newest first.
/// Each point carries one field named after its data type, e.g. `weight`.
#[derive(Debug, Deserialize, Serialize)]
pub struct DataPoints<T> {
    #[serde(default = "Vec::new", rename = "dataPoints")]
    pub data_points: Vec<T>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct WeightDataPoint {
    pub weight: Weight,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Weight {
    #[serde(rename = "weightGrams")]
    pub weight_grams: f32,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct HeightDataPoint {
    pub height: Height,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Height {
    /// int64, which JSON carries as a string.
    #[serde(rename = "heightMillimeters")]
    pub height_millimeters: String,
}

/// Response of `GET .../users/me/profile`.
#[derive(Debug, Deserialize, Serialize)]
pub struct Profile {
    pub age: Option<i8>,
}
