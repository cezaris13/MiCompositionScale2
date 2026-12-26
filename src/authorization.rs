use crate::cli_error::CliError;
use crate::data_types::token::{RefreshResponse, Token};
use crate::http_request_handler::IHttpRequestHandler;
use crate::utils::IUtils;
use std::borrow::Cow;

use async_trait::async_trait;
use basic::{BasicErrorResponseType, BasicTokenType};
use log::{error, info, warn};
use mockall::{automock, predicate::*};
use oauth2::basic::BasicClient;
use oauth2::reqwest::async_http_client;
use oauth2::url::Url;
use oauth2::{
    basic, AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken,
    EmptyExtraTokenFields, RedirectUrl, RequestTokenError, RevocationErrorResponseType, Scope,
    StandardErrorResponse, StandardRevocableToken, StandardTokenIntrospectionResponse,
    StandardTokenResponse, TokenResponse, TokenUrl,
};
use reqwest::Client;
use serde_json::from_str;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::net::TcpStream;
use std::time::{SystemTime, UNIX_EPOCH};

type OAuth2Client = oauth2::Client<
    StandardErrorResponse<BasicErrorResponseType>,
    StandardTokenResponse<EmptyExtraTokenFields, BasicTokenType>,
    BasicTokenType,
    StandardTokenIntrospectionResponse<EmptyExtraTokenFields, BasicTokenType>,
    StandardRevocableToken,
    StandardErrorResponse<RevocationErrorResponseType>,
>;

#[cfg(test)]
#[path = "./tests/authorization_tests.rs"]
mod tests;

const TOKEN_FILE: &str = "auth_token.json";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REDIRECT_URL: &str = "http://localhost:8080";
pub const SCOPES: [&str; 3] = [
    "https://www.googleapis.com/auth/googlehealth.health_metrics_and_measurements.readonly",
    "https://www.googleapis.com/auth/googlehealth.health_metrics_and_measurements.writeonly",
    // Age, for the body-fat formula.
    "https://www.googleapis.com/auth/googlehealth.profile.readonly",
];

/// The token has exactly the scopes this version asks for. An extra scope matters too:
/// the Google Health API refuses tokens that also carry, e.g., the People API's gender scope.
pub fn has_required_scopes(token: &Token) -> bool {
    token.scopes.len() == SCOPES.len()
        && SCOPES
            .iter()
            .all(|scope| token.scopes.iter().any(|granted| granted == scope))
}

fn split_scopes(scope: &str) -> Vec<String> {
    scope.split_whitespace().map(String::from).collect()
}
/// Refresh this long before the access token actually expires.
const EXPIRY_MARGIN_SECONDS: u64 = 60;

fn now_seconds() -> Result<u64, CliError> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

const WAITING_MESSAGE: &str = "Waiting for the Google sign-in redirect.";

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    message: &str,
) -> Result<(), CliError> {
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-length: {}\r\n\r\n{message}",
        message.len()
    );
    stream.write_all(response.as_bytes())?;
    Ok(())
}

/// Verify that the state we generated matches the one the server sent us.
fn check_state(
    code: AuthorizationCode,
    state: &CsrfToken,
    expected: &CsrfToken,
) -> Result<AuthorizationCode, CliError> {
    if state.secret() != expected.secret() {
        return Err(CliError::Error(String::from(
            "CSRF state mismatch. Malicious actor?",
        )));
    }
    Ok(code)
}

pub struct Authorization<'a> {
    utils: &'a dyn IUtils,
    http_request_handler: &'a dyn IHttpRequestHandler,
    http_client: &'a Client,
}

impl<'a> Authorization<'a> {
    pub fn new(
        utils: &'a impl IUtils,
        http_request_handler: &'a impl IHttpRequestHandler,
        http_client: &'a Client,
    ) -> Self {
        Self {
            utils,
            http_request_handler,
            http_client,
        }
    }
}

#[automock]
#[async_trait]
pub trait IAuthorization: Sync {
    async fn get_auth_token(&self, client_id: String, secret: String) -> Result<(), CliError>;
    fn write_auth_token(&self, token: Token) -> Result<(), CliError>;
    fn file_exists(&self) -> Result<bool, CliError>;
    fn read_auth_token(&self) -> Result<Token, CliError>;
    async fn get_access_token(&self) -> Result<String, CliError>;
    async fn refresh_access_token(&self) -> Result<String, CliError>;
    fn is_access_token_expired(&self, token: &Token) -> Result<bool, CliError>;
    async fn get_token(&self, client_id: String, client_secret: String) -> Result<Token, CliError>;
    fn get_url_from_stream(&self, stream: &TcpStream) -> Result<Url, CliError>;
    fn get_key_value_from_url(&self, url: &Url, key_parameter: &str) -> Result<String, CliError>;
    fn get_code_from_tcp_listener(
        &self,
        csrf_state: CsrfToken,
    ) -> Result<AuthorizationCode, CliError>;
    async fn exchange_code_with_token(
        &self,
        client: OAuth2Client,
        code: AuthorizationCode,
    ) -> Result<Token, CliError>;
}

#[async_trait]
impl<'a> IAuthorization for Authorization<'a> {
    async fn get_auth_token(&self, id: String, secret: String) -> Result<(), CliError> {
        let token: Token = self.get_token(id, secret).await?;
        self.write_auth_token(token)?;
        info!("Success! OAuth2 token recorded to {}.", TOKEN_FILE);
        Ok(())
    }

    fn write_auth_token(&self, token: Token) -> Result<(), CliError> {
        let json_token = serde_json::to_string(&token)?;
        let token_file: String = self.utils.get_current_project_directory()? + "/" + TOKEN_FILE;
        let mut file: File = File::create(token_file)?;
        file.write_all(json_token.as_bytes())?;

        Ok(())
    }

    fn file_exists(&self) -> Result<bool, CliError> {
        let token_file: String = self.utils.get_current_project_directory()? + "/" + TOKEN_FILE;
        Ok(fs::metadata(token_file).is_ok())
    }

    fn read_auth_token(&self) -> Result<Token, CliError> {
        let token_file: String = self.utils.get_current_project_directory()? + "/" + TOKEN_FILE;
        match fs::read_to_string(token_file) {
            Ok(token) => Ok(from_str(&token)?),
            Err(error) => {
                log::error!(
                    "Failed to read the auth token ({})\nHave you run the `auth` command?",
                    error
                );
                Err(CliError::Error(String::from(
                    "Failed to read the auth token.\nHave you run the `auth` command?",
                )))
            }
        }
    }

    async fn get_access_token(&self) -> Result<String, CliError> {
        let token = self.read_auth_token()?;

        if self.is_access_token_expired(&token)? {
            return self.refresh_access_token().await;
        }

        Ok(token.access_token)
    }

    async fn refresh_access_token(&self) -> Result<String, CliError> {
        let old_token = self.read_auth_token()?;
        let config = self.utils.read_configuration_file()?;

        let params = [
            ("client_id", config.client_id),
            ("client_secret", config.client_secret),
            ("refresh_token", old_token.refresh_token.clone()),
            ("grant_type", String::from("refresh_token")),
        ];

        let response = self.http_client.post(TOKEN_URL).form(&params).send().await;

        let response = self
            .http_request_handler
            .handle_http_request(response)
            .await?;

        let response_body: String = self
            .http_request_handler
            .get_response_body(response)
            .await?;
        let refreshed: RefreshResponse = from_str(response_body.as_str())?;
        let token = Token {
            access_token: refreshed.access_token,
            refresh_token: refreshed.refresh_token.unwrap_or(old_token.refresh_token),
            expires_at: now_seconds()? + refreshed.expires_in,
            scopes: refreshed
                .scope
                .as_deref()
                .map_or(old_token.scopes, split_scopes),
        };
        self.write_auth_token(token.clone())?;

        Ok(token.access_token)
    }

    fn is_access_token_expired(&self, token: &Token) -> Result<bool, CliError> {
        Ok(now_seconds()? + EXPIRY_MARGIN_SECONDS >= token.expires_at)
    }

    /// Get a token via the OAuth 2.0 authorization code flow, with a loopback redirect.
    async fn get_token(&self, client_id: String, client_secret: String) -> Result<Token, CliError> {
        let client = BasicClient::new(
            ClientId::new(client_id),
            Some(ClientSecret::new(client_secret)),
            AuthUrl::new(AUTH_URL.to_string())?,
            Some(TokenUrl::new(TOKEN_URL.to_string())?),
        )
        .set_auth_type(AuthType::RequestBody)
        .set_redirect_uri(RedirectUrl::new(REDIRECT_URL.to_string())?);

        // Generate the authorization URL to which we'll redirect the user.
        // access_type=offline and prompt=consent make Google return a refresh token.
        let (authorize_url, csrf_state) = client
            .authorize_url(CsrfToken::new_random)
            .add_scopes(SCOPES.map(|scope| Scope::new(scope.to_string())))
            .add_extra_param("access_type", "offline")
            .add_extra_param("prompt", "consent")
            .url();

        println!("Sign in with Google: {authorize_url}");
        if let Err(error) = opener::open(authorize_url.to_string()) {
            warn!("Could not open a browser ({error}); open the URL above yourself.");
        }

        let code = self.get_code_from_tcp_listener(csrf_state)?;

        self.exchange_code_with_token(client, code).await
    }

    fn get_url_from_stream(&self, stream: &TcpStream) -> Result<Url, CliError> {
        let mut reader: BufReader<&TcpStream> = BufReader::new(&stream);

        let mut request_line: String = String::new();
        reader.read_line(&mut request_line)?;

        let redirect_url = match request_line.split_whitespace().nth(1) {
            Some(element) => element,
            None => {
                return Err(CliError::Error(String::from(
                    "No element has been provided",
                )))
            }
        };

        Ok(Url::parse(
            &("http://localhost".to_string() + redirect_url),
        )?)
    }

    fn get_key_value_from_url(&self, url: &Url, key_parameter: &str) -> Result<String, CliError> {
        let pair = url
            .query_pairs()
            .find(|pair: &(Cow<'_, str>, Cow<'_, str>)| {
                let &(ref key, _) = pair;
                key == key_parameter
            });

        match pair {
            Some((_, value)) => Ok(value.into_owned()),
            None => Err(CliError::Error(format!(
                "Value for key {key_parameter} was not found"
            ))),
        }
    }

    fn get_code_from_tcp_listener(
        &self,
        csrf_state: CsrfToken,
    ) -> Result<AuthorizationCode, CliError> {
        let listener = match TcpListener::bind("127.0.0.1:8080") {
            Ok(listener) => listener,
            Err(error) if error.kind() == ErrorKind::AddrInUse => {
                return Err(CliError::Error(String::from(
                    "Port 8080 is in use by another program; stop it and run again.",
                )))
            }
            Err(error) => return Err(error.into()),
        };

        for stream in listener.incoming() {
            let mut stream = stream?;
            // Port-forwarding probes and browser preconnects send nothing: keep waiting.
            let Ok(url) = self.get_url_from_stream(&stream) else {
                continue;
            };

            if let Ok(error) = self.get_key_value_from_url(&url, "error") {
                write_http_response(
                    &mut stream,
                    "200 OK",
                    "Sign-in failed. You may close the tab.",
                )?;
                return Err(CliError::Error(format!("Google sign-in failed: {error}")));
            }

            // Not the redirect (e.g. /favicon.ico): keep waiting.
            let Ok(code) = self.get_key_value_from_url(&url, "code") else {
                write_http_response(&mut stream, "404 Not Found", WAITING_MESSAGE)?;
                continue;
            };
            let code = AuthorizationCode::new(code);
            let state = CsrfToken::new(self.get_key_value_from_url(&url, "state")?);

            write_http_response(
                &mut stream,
                "200 OK",
                "Token has been retrieved. You may close the tab.",
            )?;

            return check_state(code, &state, &csrf_state);
        }
        unreachable!("TcpListener::incoming never ends")
    }

    async fn exchange_code_with_token(
        &self,
        client: OAuth2Client,
        code: AuthorizationCode,
    ) -> Result<Token, CliError> {
        let token = match client
            .exchange_code(code)
            .request_async(async_http_client)
            .await
        {
            Ok(t) => t,
            Err(e) => {
                // The Display text hides Google's reason; spell it out.
                let message = match &e {
                    RequestTokenError::ServerResponse(response) => format!(
                        "token endpoint refused the code: {}{}",
                        response.error(),
                        response
                            .error_description()
                            .map(|description| format!(" ({description})"))
                            .unwrap_or_default()
                    ),
                    RequestTokenError::Parse(error, body) => format!(
                        "could not parse token response: {error}; body: {}",
                        String::from_utf8_lossy(body)
                    ),
                    other => other.to_string(),
                };
                error!("OAuth2: {message}");
                return Err(CliError::Error(message));
            }
        };

        let refresh_token = match token.refresh_token() {
            Some(token) => token.secret(),
            None => "",
        };

        let expires_in = token.expires_in().map_or(0, |duration| duration.as_secs());
        let scopes = match token.scopes() {
            Some(scopes) => scopes.iter().map(|scope| scope.to_string()).collect(),
            None => SCOPES.map(String::from).to_vec(), // omitted means "as requested"
        };

        Ok(Token {
            access_token: token.access_token().secret().to_string(),
            refresh_token: refresh_token.to_string(),
            expires_at: now_seconds()? + expires_in,
            scopes,
        })
    }
}
