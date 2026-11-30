use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CloneBackend",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "TargetEnvironmentName"],
                "This operation clones an existing backend.",
            ),
        ),
        (
            "CreateBackend",
            deferred_missing_binding(
                &["AppId", "AppName", "BackendEnvironmentName"],
                "This operation creates a backend for an Amplify app. Backends are automatically created at the time of app creation.",
            ),
        ),
        (
            "CreateBackendAPI",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "ResourceConfig",
                    "ResourceName",
                ],
                "Creates a new backend API resource.",
            ),
        ),
        (
            "CreateBackendAuth",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "ResourceConfig",
                    "ResourceName",
                ],
                "Creates a new backend authentication resource.",
            ),
        ),
        (
            "CreateBackendConfig",
            deferred_missing_binding(&["AppId"], "Creates a config object for a backend."),
        ),
        (
            "CreateBackendStorage",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "ResourceConfig",
                    "ResourceName",
                ],
                "Creates a backend storage resource.",
            ),
        ),
        (
            "CreateToken",
            deferred_missing_binding(
                &["AppId"],
                "Generates a one-time challenge code to authenticate a user into your Amplify Admin UI.",
            ),
        ),
        (
            "DeleteBackend",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName"],
                "Removes an existing environment from your Amplify project.",
            ),
        ),
        (
            "DeleteBackendAPI",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Deletes an existing backend API resource.",
            ),
        ),
        (
            "DeleteBackendAuth",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Deletes an existing backend authentication resource.",
            ),
        ),
        (
            "DeleteBackendStorage",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "ResourceName",
                    "ServiceName",
                ],
                "Removes the specified backend storage resource.",
            ),
        ),
        (
            "DeleteToken",
            deferred_missing_binding(
                &["AppId", "SessionId"],
                "Deletes the challenge token based on the given appId and sessionId.",
            ),
        ),
        (
            "GenerateBackendAPIModels",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Generates a model schema for an existing backend API resource.",
            ),
        ),
        (
            "GetBackend",
            deferred_missing_binding(
                &["AppId"],
                "Provides project-level details for your Amplify UI project.",
            ),
        ),
        (
            "GetBackendAPI",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Gets the details for a backend API.",
            ),
        ),
        (
            "GetBackendAPIModels",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Gets a model introspection schema for an existing backend API resource.",
            ),
        ),
        (
            "GetBackendAuth",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Gets a backend auth details.",
            ),
        ),
        (
            "GetBackendJob",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "JobId"],
                "Returns information about a specific job.",
            ),
        ),
        (
            "GetBackendStorage",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Gets details for a backend storage resource.",
            ),
        ),
        (
            "GetToken",
            deferred_missing_binding(
                &["AppId", "SessionId"],
                "Gets the challenge token based on the given appId and sessionId.",
            ),
        ),
        (
            "ImportBackendAuth",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "NativeClientId",
                    "UserPoolId",
                    "WebClientId",
                ],
                "Imports an existing backend authentication resource.",
            ),
        ),
        (
            "ImportBackendStorage",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ServiceName"],
                "Imports an existing backend storage resource.",
            ),
        ),
        (
            "ListBackendJobs",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName"],
                "Lists the jobs for the backend of an Amplify app.",
            ),
        ),
        (
            "ListS3Buckets",
            OperationOverlay {
                queryable: vec![path("Name")?],
                ..read(
                    "Buckets",
                    Identity::Template("arn:{partition}:s3:::{Name}".to_owned()),
                    Scope::Account,
                    Paginator::Token(crate::overlay::TokenPair {
                        input: path("NextToken")?,
                        output: path("NextToken")?,
                        optional: false,
                    }),
                )?
            },
        ),
        (
            "RemoveAllBackends",
            deferred_missing_binding(
                &["AppId"],
                "Removes all backend environments from your Amplify project.",
            ),
        ),
        (
            "RemoveBackendConfig",
            deferred_missing_binding(
                &["AppId"],
                "Removes the AWS resources required to access the Amplify Admin UI.",
            ),
        ),
        (
            "UpdateBackendAPI",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "ResourceName"],
                "Updates an existing backend API resource.",
            ),
        ),
        (
            "UpdateBackendAuth",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "ResourceConfig",
                    "ResourceName",
                ],
                "Updates an existing backend authentication resource.",
            ),
        ),
        (
            "UpdateBackendConfig",
            deferred_missing_binding(
                &["AppId"],
                "Updates the AWS resources required to access the Amplify Admin UI.",
            ),
        ),
        (
            "UpdateBackendJob",
            deferred_missing_binding(
                &["AppId", "BackendEnvironmentName", "JobId"],
                "Updates a specific job.",
            ),
        ),
        (
            "UpdateBackendStorage",
            deferred_missing_binding(
                &[
                    "AppId",
                    "BackendEnvironmentName",
                    "ResourceConfig",
                    "ResourceName",
                ],
                "Updates an existing backend storage resource.",
            ),
        ),
    ])
}
