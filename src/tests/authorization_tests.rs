#[cfg(test)]
mod tests {
    use crate::authorization::Authorization;
    use crate::authorization::IAuthorization;
    use crate::authorization::{has_required_scopes, SCOPES, TOKEN_FILE};
    use crate::cli_error::CliError;
    use crate::data_types::token::Token;
    use crate::http_request_handler::MockIHttpRequestHandler;
    use crate::tests::utils::test_data::{
        test_config, test_response, test_stream, test_tcp_client_get_data, test_token,
    };
    use crate::tests::utils::vector_logger::LOGGER;
    use crate::utils::MockIUtils;
    use crate::utils::{IUtils, Utils};

    use oauth2::url::Url;
    use oauth2::{AuthorizationCode, CsrfToken};
    use reqwest::StatusCode;
    use serial_test::serial;
    use std::fs;
    use std::sync::mpsc::{channel, Sender};
    use std::thread;
    use std::time::Duration;
    use std::time::{SystemTime, UNIX_EPOCH};
    use thread::{sleep, spawn};

    #[test]
    #[serial]
    fn write_auth_token_invalid_dir_returns_error() {
        let token = test_token(None);

        let mut mock_utils = MockIUtils::new();
        mock_utils
            .expect_get_current_project_directory()
            .returning(|| Ok(String::from("/mock/directory")));

        let sut = Authorization {
            utils: &mock_utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.write_auth_token(token);

        match result {
            Err(CliError::IOError(ref error)) => assert_eq!(
                format!("{:?}", error),
                String::from(
                    "Os { code: 2, kind: NotFound, message: \"No such file or directory\" }"
                )
            ),
            _ => assert!(
                false,
                "Expected error: CliError::IOError(\"some error\"), but got a different result"
            ),
        }
    }

    #[test]
    #[serial]
    fn write_auth_token_writes_token_to_file() {
        let token = test_token(None);

        let utils = Utils::new();

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };
        let result = sut.write_auth_token(token);

        let _ = fs::remove_file(utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE);
        assert!(result.is_ok());
    }

    #[test]
    #[serial]
    fn write_auth_token_current_dir_error_returns_error() {
        let error_message = "some error";
        let token = test_token(None);

        let mut mock_utils = MockIUtils::new();
        mock_utils
            .expect_get_current_project_directory()
            .returning(move || Err(CliError::Error(String::from(error_message))));

        let sut = Authorization {
            utils: &mock_utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };
        let result = sut.write_auth_token(token);

        match result {
            Err(CliError::Error(ref error)) => assert_eq!(error, error_message),
            _ => assert!(
                false,
                "Expected error: CliError::Error(\"some error\"), but got a different result"
            ),
        }
    }

    #[test]
    #[serial]
    fn file_exists_random_dir_returns_false() {
        let mut mock_utils = MockIUtils::new();
        mock_utils
            .expect_get_current_project_directory()
            .returning(|| Ok(String::from("/mock/directory")));

        let sut = Authorization {
            utils: &mock_utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.file_exists();

        assert!(result.is_ok());
        assert!(!result.unwrap());
    }

    #[test]
    #[serial]
    fn file_exists_get_current_dir_fails_returns_error() {
        let error_message = "some error";

        let mut mock_utils = MockIUtils::new();
        mock_utils
            .expect_get_current_project_directory()
            .returning(move || Err(CliError::Error(String::from(error_message))));

        let sut = Authorization {
            utils: &mock_utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.file_exists();

        assert!(result.is_err());

        match result {
            Err(CliError::Error(ref error)) => assert_eq!(error, error_message),
            _ => assert!(
                false,
                "Expected error: CliError::Error(\"some error\"), but got a different result"
            ),
        }
    }

    #[test]
    #[serial]
    fn read_auth_token_success() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let token_str =
            "{\"access_token\":\"mocked_access_token\",\"refresh_token\":\"mocked_refresh_token\",\"expires_at\":0}";

        let utils = Utils::new();
        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;

        let _ = fs::write(token_file_path.clone(), token_str);

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.read_auth_token();

        let _ = fs::remove_file(token_file_path);

        assert!(result.is_ok());
        assert_eq!(result.as_ref().unwrap().access_token, "mocked_access_token");
        assert_eq!(result.unwrap().refresh_token, "mocked_refresh_token");

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    #[test]
    #[serial]
    fn read_auth_token_file_not_found() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let mut mock_utils = MockIUtils::new();
        mock_utils
            .expect_get_current_project_directory()
            .returning(|| Ok(String::from("/mock/directory")));

        let sut = Authorization {
            utils: &mock_utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.read_auth_token();

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            "Error in program: Failed to read the auth token.\nHave you run the `auth` command?"
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0], "[ERROR] Failed to read the auth token (No such file or directory (os error 2))\nHave you run the `auth` command?");
    }

    #[test]
    #[serial]
    fn read_auth_token_invalid_json() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let invalid_token_str = "invalid_token_content";

        let utils = Utils::new();

        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), invalid_token_str);

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.read_auth_token();

        let _ = fs::remove_file(token_file_path);

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            "Parse error: expected value at line 1 column 1"
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn get_access_token_read_auth_token_error() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let error_message = "Failed to read auth token";

        let mut mock_utils = MockIUtils::new();
        mock_utils
            .expect_get_current_project_directory()
            .returning(|| Err(CliError::Error(error_message.to_string())));

        let sut = Authorization {
            utils: &mock_utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.get_access_token().await;

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            format!("Error in program: {error_message}")
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn get_access_token_token_is_not_expired_returns_token() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();
        let utils = Utils::new();

        let valid_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 3600; // Set expiration time 1 hour in the future

        let mock_token = String::from("mocked_access_token");

        let token_str = format!(
            "{{\"access_token\":\"{mock_token}\", \"refresh_token\":\"mocked_refresh_token\", \"expires_at\":{valid_time}}}"
        );

        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.get_access_token().await;

        let _ = fs::remove_file(token_file_path);

        assert!(result.is_ok());
        assert_eq!(result.ok().unwrap(), mock_token);

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn get_access_token_token_is_expired_invokes_refresh_token_function() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let utils = Utils::new();

        let valid_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            - 3600; // Set expiration time 1 hour in the past

        let mock_token = String::from("mocked_access_token");

        let token_str = format!(
            "{{\"access_token\":\"{mock_token}\", \"refresh_token\":\"mocked_refresh_token\", \"expires_at\":{valid_time}}}"
        );

        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.get_access_token().await;

        let _ = fs::remove_file(token_file_path);

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            "Error in program: No such file or directory (os error 2)"
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(
            logs[0],
            "[ERROR] Failed to read the config file No such file or directory (os error 2)"
        );
    }

    #[tokio::test]
    #[serial]
    async fn refresh_access_token() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let client = reqwest::Client::new();
        let utils = Utils::new();
        let new_access_token = "new access token";

        let mut mock_http_handler = MockIHttpRequestHandler::new();
        mock_http_handler
            .expect_handle_http_request()
            .times(1)
            .returning(|_| Ok(test_response(StatusCode::OK, "Some body")));

        mock_http_handler
            .expect_get_response_body()
            .times(1)
            .returning(move |_| {
                Ok(format!(
                    "{{\"access_token\":\"{new_access_token}\",\"expires_in\":3599,\"scope\":\"x\",\"token_type\":\"Bearer\"}}"
                ))
            });

        let token_str =
            "{\"access_token\":\"mocked_access_token\",\"refresh_token\":\"mocked_refresh_token\",\"expires_at\":0}";
        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let config_file_path = utils.get_current_project_directory().unwrap() + "/variables.json";
        let _ = fs::write(
            config_file_path.clone(),
            serde_json::to_string(&test_config()).unwrap(),
        );

        let sut = Authorization::new(&utils, &mock_http_handler, &client);

        let result = sut.refresh_access_token().await;
        let saved_token = sut.read_auth_token();

        let _ = fs::remove_file(token_file_path);
        let _ = fs::remove_file(config_file_path);

        assert!(result.is_ok());
        assert_eq!(result.ok().unwrap(), new_access_token);

        // Google omits the refresh token on refresh: the old one must be kept.
        let saved_token = saved_token.unwrap();
        assert_eq!(saved_token.access_token, new_access_token);
        assert_eq!(saved_token.refresh_token, "mocked_refresh_token");
        // Google reports the granted scopes on refresh: keep them for the sign-in check.
        assert_eq!(saved_token.scopes, vec![String::from("x")]);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(saved_token.expires_at > now + 3500 && saved_token.expires_at <= now + 3599);

        let logs = logger_ref.get_logs();

        assert_eq!(logs.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn refresh_access_token_fails_to_read_auth_token_returns_error() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let sut = Authorization {
            utils: &Utils::new(),
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.refresh_access_token().await;

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            "Error in program: Failed to read the auth token.\nHave you run the `auth` command?"
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0], "[ERROR] Failed to read the auth token (No such file or directory (os error 2))\nHave you run the `auth` command?");
    }

    #[tokio::test]
    #[serial]
    async fn refresh_access_token_fails_to_read_config_file_returns_error() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let token_str =
            "{\"access_token\":\"mocked_access_token\",\"refresh_token\":\"mocked_refresh_token\",\"expires_at\":0}";

        let utils = Utils::new();
        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.refresh_access_token().await;

        let _ = fs::remove_file(token_file_path);

        assert_eq!(
            result.err().unwrap().to_string(),
            "Error in program: No such file or directory (os error 2)"
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(
            logs[0],
            "[ERROR] Failed to read the config file No such file or directory (os error 2)"
        );
    }

    #[tokio::test]
    #[serial]
    async fn refresh_access_token_fails_to_handle_response_returns_error() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let error_message = "some error message";

        let token_str =
            "{\"access_token\":\"mocked_access_token\",\"refresh_token\":\"mocked_refresh_token\",\"expires_at\":0}";

        let mut mock_http_handler = MockIHttpRequestHandler::new();
        mock_http_handler
            .expect_handle_http_request()
            .times(1)
            .returning(move |_| Err(CliError::Error(String::from(error_message))));

        let utils = Utils::new();

        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let config_file_path = utils.get_current_project_directory().unwrap() + "/variables.json";
        let _ = fs::write(
            config_file_path.clone(),
            serde_json::to_string(&test_config()).unwrap(),
        );

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &mock_http_handler,
            http_client: &reqwest::Client::new(),
        };

        let result = sut.refresh_access_token().await;

        let _ = fs::remove_file(token_file_path);
        let _ = fs::remove_file(config_file_path);

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            format!("Error in program: {error_message}")
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn refresh_access_token_fails_to_get_response_body_returns_error() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let error_message = "some error message";

        let mut mock_http_handler = MockIHttpRequestHandler::new();
        mock_http_handler
            .expect_handle_http_request()
            .times(1)
            .returning(|_| Ok(test_response(StatusCode::OK, "Some body")));

        mock_http_handler
            .expect_get_response_body()
            .times(1)
            .returning(move |_| Err(CliError::Error(String::from(error_message))));

        let utils = Utils::new();
        let token_str =
            "{\"access_token\":\"mocked_access_token\",\"refresh_token\":\"mocked_refresh_token\",\"expires_at\":0}";
        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let config_file_path = utils.get_current_project_directory().unwrap() + "/variables.json";
        let _ = fs::write(
            config_file_path.clone(),
            serde_json::to_string(&test_config()).unwrap(),
        );

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &mock_http_handler,
            http_client: &reqwest::Client::new(),
        };

        let result = sut.refresh_access_token().await;

        let _ = fs::remove_file(token_file_path);
        let _ = fs::remove_file(config_file_path);

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            format!("Error in program: {error_message}")
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn refresh_access_token_deserialization_fails_returns_error() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let mut mock_http_handler = MockIHttpRequestHandler::new();
        mock_http_handler
            .expect_handle_http_request()
            .times(1)
            .returning(|_| Ok(test_response(StatusCode::OK, "Some body")));

        mock_http_handler
            .expect_get_response_body()
            .times(1)
            .returning(move |_| Ok(String::from("hello world")));

        let utils = Utils::new();
        let token_str =
            "{\"access_token\":\"mocked_access_token\",\"refresh_token\":\"mocked_refresh_token\",\"expires_at\":0}";
        let token_file_path = utils.get_current_project_directory().unwrap() + "/" + TOKEN_FILE;
        let _ = fs::write(token_file_path.clone(), token_str);

        let config_file_path = utils.get_current_project_directory().unwrap() + "/variables.json";
        let _ = fs::write(
            config_file_path.clone(),
            serde_json::to_string(&test_config()).unwrap(),
        );

        let sut = Authorization {
            utils: &utils,
            http_request_handler: &mock_http_handler,
            http_client: &reqwest::Client::new(),
        };

        let result = sut.refresh_access_token().await;

        let _ = fs::remove_file(token_file_path);
        let _ = fs::remove_file(config_file_path);

        assert!(result.is_err());
        assert_eq!(
            result.err().unwrap().to_string(),
            "Parse error: expected value at line 1 column 1"
        );

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 0);
    }

    fn is_access_token_expired_for(expires_at: u64) -> bool {
        let token = Token {
            access_token: String::from("some access token"),
            refresh_token: String::from("some refresh token"),
            expires_at,
            scopes: vec![],
        };
        let sut = Authorization {
            utils: &MockIUtils::new(),
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };
        sut.is_access_token_expired(&token).unwrap()
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[test]
    fn is_access_token_expired_expired_token() {
        assert!(is_access_token_expired_for(now() - 100));
    }

    #[test]
    fn is_access_token_expired_valid_token() {
        assert!(!is_access_token_expired_for(now() + 3600));
    }

    #[test]
    fn is_access_token_expired_within_margin_counts_as_expired() {
        // Refresh a little early rather than send a token that dies in flight.
        assert!(is_access_token_expired_for(now() + 30));
    }

    #[test]
    fn is_access_token_expired_token_from_fitbit_version_is_expired() {
        assert!(is_access_token_expired_for(0));
    }

    #[test]
    fn has_required_scopes_needs_exactly_these_scopes() {
        let mut token = test_token(None);
        assert!(!has_required_scopes(&token));

        token.scopes = SCOPES[..2].iter().map(|scope| scope.to_string()).collect();
        assert!(!has_required_scopes(&token), "profile scope is missing");

        token.scopes = SCOPES.iter().map(|scope| scope.to_string()).collect();
        assert!(has_required_scopes(&token));

        token.scopes.push(String::from(
            "https://www.googleapis.com/auth/user.gender.read",
        ));
        assert!(
            !has_required_scopes(&token),
            "Google Health refuses tokens with the People API scope"
        );
    }

    #[test]
    fn get_url_from_stream_success() {
        let request_line = "GET /callback?code=123&state=abc HTTP/1.1\r\n".to_string();
        let mock_stream = test_stream(request_line);

        let authorization = Authorization {
            utils: &MockIUtils::new(),
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = authorization.get_url_from_stream(&mock_stream);

        assert!(result.is_ok());
        let url = result.unwrap();
        assert_eq!(url.as_str(), "http://localhost/callback?code=123&state=abc");
    }

    #[test]
    fn get_url_from_stream_empty_request_line() {
        let request_line = "\r\n".to_string();
        let mock_stream = test_stream(request_line);

        let authorization = Authorization {
            utils: &MockIUtils::new(),
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = authorization.get_url_from_stream(&mock_stream);

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Error in program: No element has been provided"
        );
    }

    #[test]
    fn get_key_value_from_url_returns_the_value() {
        let url = Url::parse("http://localhost/callback?code=123&state=abc").unwrap();

        let sut = Authorization {
            utils: &MockIUtils::new(),
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.get_key_value_from_url(&url, "code");

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "123");
    }

    #[test]
    fn get_key_value_from_url_value_does_not_exist_returns_error() {
        let url = Url::parse("http://localhost/callback?code=123&state=abc").unwrap();
        let nonexistent_value = "nonexistent";

        let sut = Authorization {
            utils: &MockIUtils::new(),
            http_request_handler: &MockIHttpRequestHandler::new(),
            http_client: &reqwest::Client::new(),
        };

        let result = sut.get_key_value_from_url(&url, nonexistent_value);

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("Error in program: Value for key {nonexistent_value} was not found")
        );
    }

    #[test]
    #[serial]
    fn get_code_from_tcp_listener_returns_token_and_clients_gets_ok_message() {
        let mock_code = "mock_code";
        let mock_state = "test_csrf_state";

        let csrf_state = CsrfToken::new(mock_state.to_string());
        let (tx, rx) = channel();

        start_tcp_server_thread(tx, csrf_state);

        sleep(Duration::from_millis(100));

        let message = format!(
            "GET /path?code={mock_code}&state={mock_state} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
        );

        let data = test_tcp_client_get_data(message);
        assert_eq!(data, "HTTP/1.1 200 OK\r\ncontent-length: 48\r\n\r\nToken has been retrieved. You may close the tab.");

        match rx.recv() {
            Ok(Ok(result)) => assert_eq!(result.secret(), mock_code),
            _ => assert!(false, "Failed to receive the result"),
        };
    }

    #[test]
    #[serial]
    fn get_code_from_tcp_listener_state_does_not_exist_returns_error() {
        let mock_code = "mock_code";

        let csrf_state = CsrfToken::new(String::from("some state"));
        let (tx, rx) = channel();

        start_tcp_server_thread(tx, csrf_state);

        sleep(Duration::from_millis(100));

        let message = format!("GET /path?code={mock_code} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");

        let data = test_tcp_client_get_data(message);
        assert_eq!(data, "");

        match rx.recv() {
            Ok(Err(CliError::Error(message))) => {
                assert_eq!(message, "Value for key state was not found")
            }
            _ => assert!(false, "Failed to receive the result"),
        };
    }

    const OK_MESSAGE: &str =
        "HTTP/1.1 200 OK\r\ncontent-length: 48\r\n\r\nToken has been retrieved. You may close the tab.";

    fn valid_redirect(code: &str, state: &str) -> String {
        format!("GET /?code={code}&state={state} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
    }

    #[test]
    #[serial]
    fn get_code_from_tcp_listener_request_without_code_is_ignored() {
        let (tx, rx) = channel();
        start_tcp_server_thread(tx, CsrfToken::new(String::from("some_state")));
        sleep(Duration::from_millis(100));

        let data = test_tcp_client_get_data(String::from(
            "GET /favicon.ico HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
        ));
        let waiting = "Waiting for the Google sign-in redirect.";
        assert_eq!(
            data,
            format!(
                "HTTP/1.1 404 Not Found\r\ncontent-length: {}\r\n\r\n{waiting}",
                waiting.len()
            )
        );

        let data = test_tcp_client_get_data(valid_redirect("mock_code", "some_state"));
        assert_eq!(data, OK_MESSAGE);

        match rx.recv() {
            Ok(Ok(code)) => assert_eq!(code.secret(), "mock_code"),
            other => panic!(
                "Expected the code, got {:?}",
                other.map(|r| r.map(|c| c.secret().clone()))
            ),
        };
    }

    #[test]
    #[serial]
    fn get_code_from_tcp_listener_empty_connection_is_ignored() {
        let (tx, rx) = channel();
        start_tcp_server_thread(tx, CsrfToken::new(String::from("some_state")));
        sleep(Duration::from_millis(100));

        // Connect and close without sending anything, like a port-forwarding probe.
        drop(std::net::TcpStream::connect("127.0.0.1:8080").unwrap());
        sleep(Duration::from_millis(200));

        let data = test_tcp_client_get_data(valid_redirect("mock_code", "some_state"));
        assert_eq!(data, OK_MESSAGE);

        match rx.recv() {
            Ok(Ok(code)) => assert_eq!(code.secret(), "mock_code"),
            other => panic!(
                "Expected the code, got {:?}",
                other.map(|r| r.map(|c| c.secret().clone()))
            ),
        };
    }

    #[test]
    #[serial]
    fn get_code_from_tcp_listener_google_error_returns_error() {
        let (tx, rx) = channel();
        start_tcp_server_thread(tx, CsrfToken::new(String::from("some state")));
        sleep(Duration::from_millis(100));

        let data = test_tcp_client_get_data(String::from(
            "GET /?error=access_denied&state=some%20state HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
        ));
        assert!(data.ends_with("Sign-in failed. You may close the tab."));

        match rx.recv() {
            Ok(Err(CliError::Error(message))) => {
                assert_eq!(message, "Google sign-in failed: access_denied")
            }
            other => panic!(
                "Expected an error, got {:?}",
                other.map(|r| r.map(|c| c.secret().clone()))
            ),
        };
    }

    #[test]
    #[serial]
    fn get_code_from_tcp_listener_csrf_does_not_match_returns_error() {
        let mock_code = "mock_code";
        let mock_state = "test_csrf_state";

        let csrf_state = CsrfToken::new(String::from("some other state"));
        let (tx, rx) = channel();

        start_tcp_server_thread(tx, csrf_state);

        sleep(Duration::from_millis(100));

        let message = format!(
            "GET /path?code={mock_code}&state={mock_state} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
        );

        let data = test_tcp_client_get_data(message);
        assert_eq!(data, "HTTP/1.1 200 OK\r\ncontent-length: 48\r\n\r\nToken has been retrieved. You may close the tab.");

        match rx.recv() {
            Ok(Err(CliError::Error(message))) => {
                assert_eq!(message, "CSRF state mismatch. Malicious actor?")
            }
            _ => assert!(false, "Failed to receive the result"),
        };
    }

    fn start_tcp_server_thread(
        tx: Sender<Result<AuthorizationCode, CliError>>,
        csrf_state: CsrfToken,
    ) {
        spawn(move || {
            let sut = Authorization {
                utils: &MockIUtils::new(),
                http_request_handler: &MockIHttpRequestHandler::new(),
                http_client: &reqwest::Client::new(),
            };

            let result = sut.get_code_from_tcp_listener(csrf_state);
            if tx.send(result).is_err() {
                eprintln!("Failed to send the result to the main thread");
            }
        });
    }
}
