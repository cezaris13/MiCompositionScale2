use crate::authorization::IAuthorization;
use crate::cli_error::CliError;
use crate::data_types::health_data::{DataPoints, HeightDataPoint, Profile, WeightDataPoint};
use crate::data_types::user::UserData;
use crate::http_request_handler::IHttpRequestHandler;

use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, Local, Offset, SecondsFormat, TimeZone, Utc};
use log::warn;
use mockall::{automock, predicate::*};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Client, Response};
use serde::de::DeserializeOwned;
use serde_json::{from_str, json, Value};
use std::string::String;

#[cfg(test)]
#[path = "./tests/health_api_manager_tests.rs"]
mod tests;

const USER_URL: &str = "https://health.googleapis.com/v4/users/me";

pub struct HealthApiManager<'a> {
    authorization: &'a dyn IAuthorization,
    http_request_handler: &'a dyn IHttpRequestHandler,
    http_client: &'a Client,
}

impl<'a> HealthApiManager<'a> {
    pub fn new(
        authorization: &'a impl IAuthorization,
        http_request_handler: &'a impl IHttpRequestHandler,
        http_client: &'a Client,
    ) -> Self {
        Self {
            authorization,
            http_request_handler,
            http_client,
        }
    }

    async fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T, CliError> {
        let access_token = self.authorization.get_access_token().await?;

        let response = self
            .http_client
            .get(url)
            .header(AUTHORIZATION, format!("Bearer {access_token}"))
            .send()
            .await;

        let response = self
            .http_request_handler
            .handle_http_request(response)
            .await?;
        let response_body: String = self
            .http_request_handler
            .get_response_body(response)
            .await?;
        Ok(from_str(response_body.as_str())?)
    }

    async fn get_age(&self) -> Result<Option<i8>, CliError> {
        let profile: Profile = self.get_json(&format!("{USER_URL}/profile")).await?;
        Ok(profile.age)
    }

    /// Newest height (cm) in Google Health, or None if there is none.
    async fn get_last_height(&self) -> Result<Option<f32>, CliError> {
        let points: DataPoints<HeightDataPoint> = self
            .get_json(&format!(
                "{USER_URL}/dataTypes/height/dataPoints?pageSize=1"
            ))
            .await?;
        match points.data_points.first() {
            None => Ok(None),
            Some(point) => match point.height.height_millimeters.parse::<f32>() {
                Ok(millimeters) => Ok(Some(millimeters / 10.0)),
                Err(error) => Err(CliError::Error(format!(
                    "Unexpected height {:?}: {error}",
                    point.height.height_millimeters
                ))),
            },
        }
    }

    /// Newest weight (kg) in Google Health, or None if there is none.
    async fn get_last_weight(&self) -> Result<Option<f32>, CliError> {
        let points: DataPoints<WeightDataPoint> = self
            .get_json(&format!(
                "{USER_URL}/dataTypes/weight/dataPoints?pageSize=1"
            ))
            .await?;
        Ok(points
            .data_points
            .first()
            .map(|point| point.weight.weight_grams / 1000.0))
    }

    async fn create_data_point(&self, data_type: &str, body: Value) -> Result<Response, CliError> {
        let access_token = self.authorization.get_access_token().await?;

        let response = self
            .http_client
            .post(format!("{USER_URL}/dataTypes/{data_type}/dataPoints"))
            .header(AUTHORIZATION, format!("Bearer {access_token}"))
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await;

        self.http_request_handler
            .handle_http_request(response)
            .await
    }
}

#[automock]
#[async_trait]
pub trait IHealthApiManager: Sync {
    async fn get_user_data(&self) -> Result<UserData, CliError>;

    async fn update_body_fat(
        &self,
        body_fat: f32,
        datetime: DateTime<Utc>,
    ) -> Result<Response, CliError>;

    async fn update_body_weight(
        &self,
        body_weight: f32,
        datetime: DateTime<Utc>,
    ) -> Result<Response, CliError>;
}

#[async_trait]
impl<'a> IHealthApiManager for HealthApiManager<'a> {
    async fn get_user_data(&self) -> Result<UserData, CliError> {
        let (age, height, weight) = tokio::join!(
            self.get_age(),
            self.get_last_height(),
            self.get_last_weight()
        );

        Ok(UserData {
            // The weight is needed for the range check; the rest only for body fat.
            weight: weight?,
            age: or_none(age, "age"),
            height: or_none(height, "height"),
        })
    }

    async fn update_body_fat(
        &self,
        body_fat: f32,
        datetime: DateTime<Utc>,
    ) -> Result<Response, CliError> {
        let body = json!({
            "bodyFat": {
                "sampleTime": local_sample_time(datetime),
                "percentage": body_fat,
            }
        });
        self.create_data_point("body-fat", body).await
    }

    async fn update_body_weight(
        &self,
        body_weight: f32,
        datetime: DateTime<Utc>,
    ) -> Result<Response, CliError> {
        let body = json!({
            "weight": {
                "sampleTime": local_sample_time(datetime),
                "weightGrams": body_weight * 1000.0,
            }
        });
        self.create_data_point("weight", body).await
    }
}

/// A value only body fat needs: a failed read skips body fat, not the weight.
fn or_none<T>(result: Result<Option<T>, CliError>, what: &str) -> Option<T> {
    result.unwrap_or_else(|error| {
        warn!("Could not read your {what}: {error}");
        None
    })
}

/// The scale's clock runs on UTC. Google also wants the local UTC offset, for display.
fn local_sample_time(datetime: DateTime<Utc>) -> Value {
    let offset = Local.offset_from_utc_datetime(&datetime.naive_utc()).fix();
    sample_time(datetime, offset)
}

/// `ObservationSampleTime` of the Google Health API.
pub fn sample_time(datetime: DateTime<Utc>, offset: FixedOffset) -> Value {
    json!({
        "physicalTime": datetime.to_rfc3339_opts(SecondsFormat::Secs, true),
        "utcOffset": format!("{}s", offset.local_minus_utc()),
    })
}
