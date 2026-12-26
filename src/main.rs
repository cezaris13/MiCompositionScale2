mod authorization;
mod bluetooth_scanner;
mod cli_error;
mod data_types;
mod health_api_manager;
mod http_request_handler;
mod packet_data_processor;
#[cfg(test)]
mod tests;
mod utils;

use authorization::{has_required_scopes, Authorization, IAuthorization};
use bluetooth_scanner::{BluetoothScanner, IBluetoothScanner};
use data_types::config::Config;
use health_api_manager::HealthApiManager;
use http_request_handler::HttpRequestHandler;
use packet_data_processor::PacketDataProcessor;
use reqwest::Client;
use std::error::Error;
use utils::{IUtils, Utils};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();
    let utils = Utils::new();
    let http_request_handler = HttpRequestHandler::new();
    let http_client: Client = Client::new();

    let authorization = Authorization::new(&utils, &http_request_handler, &http_client);

    let health_api_manager =
        HealthApiManager::new(&authorization, &http_request_handler, &http_client);

    let config: Config = utils.read_configuration_file()?;
    let packet_data_processor = PacketDataProcessor::new(&health_api_manager, config.gender);
    let bluetooth_scanner = BluetoothScanner::new(&packet_data_processor, &utils);
    for (field, value) in [
        ("client_id", &config.client_id),
        ("client_secret", &config.client_secret),
    ] {
        if value.trim().is_empty() {
            return Err(format!(
                "{field} is empty in variables.json: copy it from your Google Cloud OAuth client (see README)"
            )
            .into());
        }
    }

    // Sign in again if there is no token, it is unreadable (e.g. from the Fitbit version),
    // or its scopes differ from what this version asks for.
    let needs_sign_in = !authorization.file_exists()?
        || match authorization.read_auth_token() {
            Ok(token) => !has_required_scopes(&token),
            Err(_) => true,
        };
    if needs_sign_in {
        let client_id: String = config.client_id;
        let client_secret: String = config.client_secret;
        authorization
            .get_auth_token(client_id, client_secret)
            .await?;
    }

    bluetooth_scanner.start_bluetooth_scanning().await?;

    Ok(())
}
