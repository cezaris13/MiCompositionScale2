use crate::data_types::gender::Gender;
use crate::data_types::packet_data::PacketData;
use crate::data_types::user::UserData;
use crate::health_api_manager::IHealthApiManager;

use async_trait::async_trait;
use log::{info, warn};
use mockall::automock;

#[cfg(test)]
#[path = "./tests/packet_data_processor_tests.rs"]
mod tests;

pub struct PacketDataProcessor<'a> {
    health_api_manager: &'a dyn IHealthApiManager,
    /// From variables.json.
    gender: Gender,
}

impl<'a> PacketDataProcessor<'a> {
    pub fn new(health_api_manager: &'a impl IHealthApiManager, gender: Gender) -> Self {
        Self {
            health_api_manager,
            gender,
        }
    }
}

#[automock]
#[async_trait]
pub trait IPacketDataProcessor: Sync {
    async fn update_weight_data(&self, packet_data: PacketData);
}

#[async_trait]
impl<'a> IPacketDataProcessor for PacketDataProcessor<'a> {
    async fn update_weight_data(&self, packet_data: PacketData) {
        let datetime = packet_data.datetime;
        info!("Received data {:?}", packet_data);
        let weight_in_kg: f32 = packet_data.unit_to_kg();
        let user_data: UserData = match self.health_api_manager.get_user_data().await {
            Ok(response) => response,
            Err(error) => {
                warn!("Failed to retrieve user data: {error}");
                return;
            }
        };

        // https://www.healthline.com/health/weight-fluctuation
        // If someone finds more reliable source, create an issue.
        match user_data.weight {
            Some(last_weight)
                if weight_in_kg <= last_weight - 3.0 || weight_in_kg >= last_weight + 3.0 =>
            {
                warn!(
                    "weight is not between {} and {}, skip publishing",
                    last_weight - 3.0,
                    last_weight + 3.0
                );
                return;
            }
            Some(_) => {}
            None => info!("No previous weight in Google Health, publishing without range check"),
        }

        if packet_data.has_impedance {
            match (user_data.age, user_data.height) {
                (Some(age), Some(height)) => {
                    let body_fat: f32 = packet_data.get_fat_percentage(self.gender, age, height);
                    match self
                        .health_api_manager
                        .update_body_fat(body_fat, datetime)
                        .await
                    {
                        Ok(_) => info!("Body fat has been updated successfully!"),
                        Err(err) => warn!("Failed to update body fat: {err}"),
                    }
                }
                _ => warn!(
                    "Body fat needs your age and height in Google Health (age: {:?}, height: {:?}), skipping it",
                    user_data.age, user_data.height
                ),
            }
        }

        match self
            .health_api_manager
            .update_body_weight(weight_in_kg, datetime)
            .await
        {
            Ok(_) => info!("Body weight has been updated successfully!"),
            Err(err) => warn!("Failed to update body weight: {err}"),
        }
    }
}
