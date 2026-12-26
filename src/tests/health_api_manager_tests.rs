#[cfg(test)]
mod tests {
    use crate::authorization::MockIAuthorization;
    use crate::cli_error::CliError;
    use crate::health_api_manager::{sample_time, HealthApiManager, IHealthApiManager};
    use crate::http_request_handler::MockIHttpRequestHandler;
    use crate::tests::utils::test_data::{test_response, test_user_data_body};

    use chrono::{FixedOffset, TimeZone, Utc};
    use reqwest::StatusCode;
    use serde_json::json;

    fn authorized() -> MockIAuthorization {
        let mut mock_authorization = MockIAuthorization::new();
        mock_authorization
            .expect_get_access_token()
            .returning(|| Ok("test_token".to_string()));
        mock_authorization
    }

    fn responding_with(body: String) -> MockIHttpRequestHandler {
        let mut mock_http_request_handler = MockIHttpRequestHandler::new();
        mock_http_request_handler
            .expect_handle_http_request()
            .returning(|_| Ok(test_response(StatusCode::OK, "some data")));
        mock_http_request_handler
            .expect_get_response_body()
            .returning(move |_| Ok(body.clone()));
        mock_http_request_handler
    }

    fn expect_error<T: std::fmt::Debug>(result: Result<T, CliError>, message: &str) {
        match result {
            Err(CliError::Error(ref error)) => assert_eq!(error, message),
            other => panic!("Expected CliError::Error({message:?}), got {other:?}"),
        }
    }

    #[tokio::test]
    async fn get_user_data_reads_age_height_and_weight() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let http = responding_with(test_user_data_body(Some(32), Some("1755"), Some(70200.0)));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        let user_data = sut.get_user_data().await.unwrap();

        assert_eq!(user_data.age, Some(32));
        assert_eq!(user_data.height, Some(175.5));
        assert_eq!(user_data.weight, Some(70.2));
    }

    #[tokio::test]
    async fn get_user_data_missing_values_are_none() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        // Google returns `{}` for an empty list and may omit the age.
        let http = responding_with(String::from("{}"));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        let user_data = sut.get_user_data().await.unwrap();

        assert_eq!(user_data.age, None);
        assert_eq!(user_data.height, None);
        assert_eq!(user_data.weight, None);
    }

    #[tokio::test]
    async fn get_user_data_unreadable_height_skips_only_height() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let http = responding_with(test_user_data_body(Some(32), Some("tall"), Some(70200.0)));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        let user_data = sut.get_user_data().await.unwrap();

        assert_eq!(user_data.height, None);
        assert_eq!(user_data.age, Some(32));
        assert_eq!(user_data.weight, Some(70.2));
    }

    #[tokio::test]
    async fn get_user_data_fails_to_get_access_token_returns_error() {
        let client = reqwest::Client::new();
        let http = MockIHttpRequestHandler::new();
        let mut authorization = MockIAuthorization::new();
        authorization
            .expect_get_access_token()
            .returning(|| Err(CliError::Error(String::from("some error"))));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        expect_error(sut.get_user_data().await, "some error");
    }

    #[tokio::test]
    async fn get_user_data_bad_response_returns_error() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let mut http = MockIHttpRequestHandler::new();
        http.expect_handle_http_request()
            .returning(|_| Err(CliError::Error(String::from("some error"))));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        expect_error(sut.get_user_data().await, "some error");
    }

    #[tokio::test]
    async fn get_user_data_bad_response_body_returns_error() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let mut http = MockIHttpRequestHandler::new();
        http.expect_handle_http_request()
            .returning(|_| Ok(test_response(StatusCode::OK, "some data")));
        http.expect_get_response_body()
            .returning(|_| Err(CliError::Error(String::from("some error"))));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        expect_error(sut.get_user_data().await, "some error");
    }

    #[tokio::test]
    async fn get_user_data_wrong_type_of_data_is_received_returns_error() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let http = responding_with(String::from("random user data"));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        match sut.get_user_data().await {
            Err(CliError::ParseError(ref message)) => {
                assert_eq!(format!("{message}"), "expected value at line 1 column 1")
            }
            other => panic!("Expected CliError::ParseError, got {other:?}"),
        };
    }

    #[tokio::test]
    async fn update_body_fat_success() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let mut http = MockIHttpRequestHandler::new();
        http.expect_handle_http_request()
            .returning(|_| Ok(test_response(StatusCode::OK, "some data")));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        let response = sut.update_body_fat(20.0, Utc::now()).await.unwrap();

        assert_eq!(response.text().await.unwrap(), "some data");
    }

    #[tokio::test]
    async fn update_body_fat_authorization_token_retrieval_fails_returns_error() {
        let client = reqwest::Client::new();
        let http = MockIHttpRequestHandler::new();
        let mut authorization = MockIAuthorization::new();
        authorization
            .expect_get_access_token()
            .returning(|| Err(CliError::Error(String::from("some error"))));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        expect_error(sut.update_body_fat(20.0, Utc::now()).await, "some error");
    }

    #[tokio::test]
    async fn update_body_weight_success() {
        let client = reqwest::Client::new();
        let authorization = authorized();
        let mut http = MockIHttpRequestHandler::new();
        http.expect_handle_http_request()
            .returning(|_| Ok(test_response(StatusCode::OK, "some data")));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        let response = sut.update_body_weight(80.0, Utc::now()).await.unwrap();

        assert_eq!(response.text().await.unwrap(), "some data");
    }

    #[tokio::test]
    async fn update_body_weight_authorization_token_retrieval_fails_returns_error() {
        let client = reqwest::Client::new();
        let http = MockIHttpRequestHandler::new();
        let mut authorization = MockIAuthorization::new();
        authorization
            .expect_get_access_token()
            .returning(|| Err(CliError::Error(String::from("some error"))));

        let sut = HealthApiManager::new(&authorization, &http, &client);

        expect_error(sut.update_body_weight(80.0, Utc::now()).await, "some error");
    }

    #[test]
    fn sample_time_keeps_the_utc_instant_and_adds_the_offset() {
        // The scale's clock runs on UTC: 14:25:34Z is sent as is, labelled UTC+1.
        let datetime = Utc.with_ymd_and_hms(2026, 12, 26, 14, 25, 34).unwrap();
        let offset = FixedOffset::east_opt(3600).unwrap();

        assert_eq!(
            sample_time(datetime, offset),
            json!({"physicalTime": "2026-12-26T14:25:34Z", "utcOffset": "3600s"})
        );
    }

    #[test]
    fn sample_time_negative_offset() {
        let datetime = Utc.with_ymd_and_hms(2026, 7, 2, 3, 0, 0).unwrap();
        let offset = FixedOffset::west_opt(4 * 3600).unwrap();

        assert_eq!(
            sample_time(datetime, offset),
            json!({"physicalTime": "2026-07-02T03:00:00Z", "utcOffset": "-14400s"})
        );
    }
}
