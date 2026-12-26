#[cfg(test)]
mod tests {
    use crate::cli_error::CliError;
    use crate::data_types::gender::Gender;
    use crate::health_api_manager::MockIHealthApiManager;
    use crate::packet_data_processor::IPacketDataProcessor;
    use crate::tests::utils::test_data::{test_packet_data, test_user_data};
    use crate::tests::utils::vector_logger::LOGGER;
    use crate::PacketDataProcessor;

    use reqwest::Response;
    use serial_test::serial;

    #[tokio::test]
    #[serial]
    async fn update_body_data() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let user_data = test_user_data(None);
        let packet_data = test_packet_data(None);

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));

        mock_health_api_manager
            .expect_update_body_fat()
            .times(1)
            .returning(move |_, _| {
                return Ok(Response::from(http::Response::new("body text")));
            });

        mock_health_api_manager
            .expect_update_body_weight()
            .times(1)
            .returning(move |_, _| {
                return Ok(Response::from(http::Response::new("body text")));
            });

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        // Check logs
        let logs = logger_ref.get_logs();

        assert_eq!(logs.len(), 3);
        assert!(logs[0].contains("Received data"));
        assert_eq!(logs[1], "[INFO] Body fat has been updated successfully!");
        assert_eq!(logs[2], "[INFO] Body weight has been updated successfully!");
    }

    #[tokio::test]
    #[serial]
    async fn no_impedance_does_not_update_body_fat() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let user_data = test_user_data(None);
        let packet_data = test_packet_data(Some(false));

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));

        mock_health_api_manager
            .expect_update_body_weight()
            .times(1)
            .returning(move |_, _| {
                return Ok(Response::from(http::Response::new("body text")));
            });

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        // Check logs
        let logs = logger_ref.get_logs();

        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("Received data"));
        assert_eq!(logs[1], "[INFO] Body weight has been updated successfully!");
    }

    #[tokio::test]
    #[serial]
    async fn weight_is_bigger_than_3_kg_does_not_update() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let test_weight = 100.0;
        let user_data = test_user_data(Some(test_weight));
        let packet_data = test_packet_data(None);

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        // Check logs
        let logs = logger_ref.get_logs();

        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("Received data"));
        assert_eq!(
            logs[1],
            format!(
                "[WARN] weight is not between {} and {}, skip publishing",
                test_weight - 3.0,
                test_weight + 3.0
            )
        );
    }

    #[tokio::test]
    #[serial]
    async fn weight_is_smaller_than_3_kg_does_not_update() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let test_weight = 50.0;
        let user_data = test_user_data(Some(test_weight));
        let packet_data = test_packet_data(None);

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        // Check logs
        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("Received data"));
        assert_eq!(
            logs[1],
            format!(
                "[WARN] weight is not between {} and {}, skip publishing",
                test_weight - 3.0,
                test_weight + 3.0
            )
        );
    }

    #[tokio::test]
    #[serial]
    async fn api_manager_fails_to_get_user_data_returns_warnings() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let packet_data = test_packet_data(None);

        let error = "Some error";

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Err(CliError::Error(String::from(error))));

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        // Check logs
        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("Received data"));
        assert_eq!(
            logs[1],
            format!("[WARN] Failed to retrieve user data: Error in program: {error}")
        );
    }

    #[tokio::test]
    #[serial]
    async fn api_manager_fails_update_body_data_returns_warnings() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let packet_data = test_packet_data(None);
        let user_data = test_user_data(None);

        let error = "Some error";

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));

        mock_health_api_manager
            .expect_update_body_fat()
            .times(1)
            .returning(move |_, _| {
                return Err(CliError::Error(String::from(error)));
            });

        mock_health_api_manager
            .expect_update_body_weight()
            .times(1)
            .returning(move |_, _| {
                return Err(CliError::Error(String::from(error)));
            });

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        // Check logs
        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 3);
        assert!(logs[0].contains("Received data"));
        assert_eq!(
            logs[1],
            format!("[WARN] Failed to update body fat: Error in program: {error}")
        );
        assert_eq!(
            logs[2],
            format!("[WARN] Failed to update body weight: Error in program: {error}")
        );
    }

    #[tokio::test]
    #[serial]
    async fn no_previous_weight_publishes_without_range_check() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let mut user_data = test_user_data(None);
        user_data.weight = None;
        let packet_data = test_packet_data(Some(false));

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));

        mock_health_api_manager
            .expect_update_body_weight()
            .times(1)
            .returning(move |_, _| Ok(Response::from(http::Response::new("body text"))));

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        let logs = logger_ref.get_logs();

        assert_eq!(logs.len(), 3);
        assert!(logs[0].contains("Received data"));
        assert_eq!(
            logs[1],
            "[INFO] No previous weight in Google Health, publishing without range check"
        );
        assert_eq!(logs[2], "[INFO] Body weight has been updated successfully!");
    }

    #[tokio::test]
    #[serial]
    async fn missing_age_or_height_skips_body_fat_but_uploads_weight() {
        LOGGER.clear_logs();
        let logger_ref = LOGGER.clone();

        let mut user_data = test_user_data(None);
        user_data.age = None;
        let packet_data = test_packet_data(Some(true));

        let mut mock_health_api_manager = MockIHealthApiManager::new();
        mock_health_api_manager
            .expect_get_user_data()
            .times(1)
            .returning(move || Ok(user_data.clone()));
        mock_health_api_manager.expect_update_body_fat().never();
        mock_health_api_manager
            .expect_update_body_weight()
            .times(1)
            .returning(|_, _| Ok(Response::from(http::Response::new("body text"))));

        let sut = PacketDataProcessor::new(&mock_health_api_manager, Gender::Male);

        sut.update_weight_data(packet_data).await;

        let logs = logger_ref.get_logs();
        assert_eq!(logs.len(), 3);
        assert!(logs[1].starts_with("[WARN] Body fat needs your age and height in Google Health"));
        assert_eq!(logs[2], "[INFO] Body weight has been updated successfully!");
    }
}
