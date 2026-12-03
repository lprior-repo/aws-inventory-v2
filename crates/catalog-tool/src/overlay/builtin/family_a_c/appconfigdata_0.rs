use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "GetLatestConfiguration",
            &["ConfigurationToken"],
            "Retrieves the latest deployed configuration. This API may return empty configuration data if the client already has the latest version. For more information about this API action and to view example CLI commands that show how to…",
        ),
        reviewed_missing_binding(
            "StartConfigurationSession",
            &[
                "ApplicationIdentifier",
                "EnvironmentIdentifier",
                "ConfigurationProfileIdentifier",
            ],
            "Starts a configuration session used to retrieve a deployed configuration. For more information about this API action and to view example CLI commands that show how to use it with the GetLatestConfiguration API action, see…",
        ),
    ])
}
