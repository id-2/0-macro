use super::LabelManagementRollout;
use rox_user_id::user_id::RoxUserIdStr;

#[tokio::test]
async fn label_management_is_off_when_posthog_cannot_answer() {
    let user = RoxUserIdStr::parse_from_str("macro|person@example.com").unwrap();
    let unreachable = feature_flags_outbound::FeatureFlagsClient::from_reader(
        feature_flags_outbound::Reader::PostHog(
            feature_flags_outbound::posthog::PostHogFeatureFlags::new(
                "http://127.0.0.1:9",
                "placeholder".to_owned(),
                std::time::Duration::from_secs(3),
                rox_env::Environment::Develop,
            )
            .unwrap(),
        ),
        rox_env::Environment::Develop,
    );

    assert!(
        !LabelManagementRollout::new(unreachable)
            .enabled(&user)
            .await
    );
}
