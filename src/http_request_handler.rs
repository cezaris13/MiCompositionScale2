use crate::cli_error::CliError;

use async_trait::async_trait;
use mockall::{automock, predicate::*};
use reqwest::{Error, Response};

#[cfg(test)]
#[path = "./tests/http_request_handler_tests.rs"]
mod tests;

pub struct HttpRequestHandler;

impl HttpRequestHandler {
    pub fn new() -> Self {
        Self {}
    }
}

#[automock]
#[async_trait]
pub trait IHttpRequestHandler: Sync {
    async fn handle_http_request(
        &self,
        response: Result<Response, Error>,
    ) -> Result<Response, CliError>;
    async fn get_response_body(&self, response: Response) -> Result<String, CliError>;
}

#[async_trait]
impl IHttpRequestHandler for HttpRequestHandler {
    async fn handle_http_request(
        &self,
        response: Result<Response, Error>,
    ) -> Result<Response, CliError> {
        match response {
            Ok(resp) if resp.status().is_success() => Ok(resp),
            Ok(resp) => {
                let status_code = resp.status();
                // Google explains the failure in the body, e.g. "The account is not linked".
                let body = resp.text().await.unwrap_or_default();
                let mut message =
                    format!("Failed to get data from the request: status code {status_code}");
                if !body.trim().is_empty() {
                    message += &format!(": {}", body.trim());
                }
                Err(CliError::Error(message))
            }
            Err(err) => Err(CliError::Error(err.to_string())),
        }
    }

    async fn get_response_body(&self, response: Response) -> Result<String, CliError> {
        match response.text().await {
            Ok(text) => Ok(text),
            Err(_) => Err(CliError::Error(String::from(
                "Failed to retrieve response body",
            ))),
        }
    }
}
