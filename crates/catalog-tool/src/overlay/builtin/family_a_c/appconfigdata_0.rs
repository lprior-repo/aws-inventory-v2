use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetLatestConfiguration",
            deferred_missing_binding(
                &["ConfigurationToken"],
                "Retrieves the latest deployed configuration. This API may return empty configuration data if the client already has the latest version. For more information about this API action and to view example CLI commands that show how to…",
            ),
        ),
        (
            "StartConfigurationSession",
            deferred_missing_binding(
                &[
                    "ApplicationIdentifier",
                    "EnvironmentIdentifier",
                    "ConfigurationProfileIdentifier",
                ],
                "Starts a configuration session used to retrieve a deployed configuration. For more information about this API action and to view example CLI commands that show how to use it with the GetLatestConfiguration API action, see…",
            ),
        ),
    ])
}
