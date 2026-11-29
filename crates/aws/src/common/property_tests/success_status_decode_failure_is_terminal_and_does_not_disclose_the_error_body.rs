use super::*;

proptest! {
    #![proptest_config(configuration())]

    #[test]
    fn success_status_decode_failure_is_terminal_and_does_not_disclose_the_error_body(
        status in 200_u16..300,
        suffix in "[a-z0-9]{1,64}",
    ) {
        let secret = format!("response-body-canary-{suffix}");
        let error = classify_sdk_error(modeled(status, None, None, &secret)?);
        match error {
            ApiError::Permanent(message) => {
                prop_assert!(message.contains("response decoding"));
                prop_assert!(!message.contains(&secret));
            }
            other => prop_assert!(false, "success response was misclassified: {other:?}"),
        }
    }

    #[test]
    fn service_diagnostics_are_bounded_by_characters_without_splitting_utf8(message in prop::collection::vec(any::<char>(), 1_010..1_100)) {
        let text: String = message.into_iter().collect();
        let error = classify_sdk_error(modeled(400, Some("FixtureError"), None, &text)?);
        match error {
            ApiError::Permanent(detail) => {
                prop_assert_eq!(detail.chars().count(), 1_024);
                prop_assert!(detail.starts_with("FixtureError: "));
                let expected: String = format!("FixtureError: {text}").chars().take(1_024).collect();
                prop_assert_eq!(detail, expected);
            }
            other => prop_assert!(false, "unexpected classification: {other:?}"),
        }
    }
}
