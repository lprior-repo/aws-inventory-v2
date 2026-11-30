use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "GetIntelligenceConfiguration",
        OperationOverlay {
            queryable: vec![path("accountId")?],
            ..read(
                "$",
                Identity::Key(vec![path("accountId")?]),
                Scope::Region,
                Paginator::None,
            )?
        },
    )])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAccessGrants",
            OperationOverlay {
                queryable: vec![path("grantArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("grantArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDomainAccessGrantsForOrganization",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is items; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns organization-level domain access grants, with optional filtering by domain, principal, or permission. A grant is returned only when it matches every filter supplied. With no filters, returns the grants for the caller's…",
            ),
        ),
        (
            "ListDomains",
            OperationOverlay {
                queryable: vec![path("domainArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("domainArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListIntegrations",
            OperationOverlay {
                queryable: vec![path("integrationArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("integrationArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListSpaces",
            OperationOverlay {
                queryable: vec![path("spaceArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("spaceArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListSpacesForOrganization",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is items; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the spaces across all member accounts in the organization.",
            ),
        ),
        (
            "ListTelemetryQuerySessions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessions; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists telemetry query sessions. Returns a list of telemetry query sessions owned by the caller.",
            ),
        ),
        (
            "ListViews",
            OperationOverlay {
                queryable: vec![path("name")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("name")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutIntelligenceConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is accountId, kmsKeyArn, updatedAt, createdAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates or updates the intelligence configuration for the calling account. Account is identified via FAS (caller identity).",
            ),
        ),
        (
            "StartTelemetryQuerySession",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessionId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Starts a new telemetry query session. A session provides a logical grouping for one or more telemetry queries. The returned session ID is required when starting queries via StartTelemetryQuery.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchGetOmniSloReport",
            deferred(
                "SLO report batches have no reviewed stable identity or safe summary projection.",
            ),
        ),
        (
            "GetExperiment",
            deferred(
                "Requires an experiment identifier that no reviewed inventory operation produces.",
            ),
        ),
        (
            "GetExperimentRun",
            deferred(
                "Requires an experiment-run identifier that no reviewed inventory operation produces.",
            ),
        ),
        (
            "GetLookup",
            deferred("Requires a lookup identifier that no reviewed inventory operation produces."),
        ),
        (
            "GetLookupData",
            deferred("Returns lookup data without a reviewed bounded metadata projection."),
        ),
        (
            "GetOmniSlo",
            deferred(
                "Requires a spaceId and SLO identifier without a reviewed producer or stable identity.",
            ),
        ),
        (
            "ListAnomalies",
            deferred(
                "Anomaly observations lack a reviewed stable identity and bounded discovery contract.",
            ),
        ),
        (
            "ListExperimentRuns",
            deferred(
                "Experiment runs lack a reviewed stable identity and safe parent enumeration.",
            ),
        ),
        (
            "ListExperiments",
            deferred("Experiment summaries lack a reviewed stable identity and inventory scope."),
        ),
        (
            "ListLookups",
            OperationOverlay {
                queryable: vec![path("name")?],
                ..read(
                    "items",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListObservations",
            deferred(
                "Observations lack a reviewed stable identity and bounded discovery contract.",
            ),
        ),
        (
            "ListOmniSlos",
            deferred(
                "Requires spaceId; no reviewed space-scoped enumeration or stable SLO identity is available.",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateAccessGrant",
    "CreateAccessProfile",
    "CreateAlert",
    "CreateDomain",
    "CreateDomainAccessGrantForOrganization",
    "CreateDomainForOrganization",
    "CreateIntegration",
    "CreateOmniDashboard",
    "CreateOneTimeDeepLinkCode",
    "CreateSpace",
    "CreateView",
    "DeleteAccessGrant",
    "DeleteAccessProfile",
    "DeleteAlert",
    "DeleteDomain",
    "DeleteDomainAccessGrantForOrganization",
    "DeleteDomainForOrganization",
    "DeleteIntegration",
    "DeleteOmniDashboard",
    "DeleteSpace",
    "DeleteView",
    "GetAccessGrant",
    "GetAccessProfile",
    "GetAlert",
    "GetContextGraph",
    "GetDomain",
    "GetDomainAccessGrantForOrganization",
    "GetDomainForOrganization",
    "GetIntegration",
    "GetOmniDashboard",
    "GetSpace",
    "GetSpaceCredentialsForOrganization",
    "GetSpaceDataAccess",
    "GetTelemetryQueryResults",
    "GetView",
    "ListAccessProfiles",
    "ListAlerts",
    "ListOmniDashboards",
    "ListTelemetryFields",
    "SearchPrincipals",
    "StartTelemetryQuery",
    "StopTelemetryQuery",
    "StopTelemetryQuerySession",
    "UpdateAccessProfile",
    "UpdateAlert",
    "UpdateDomain",
    "UpdateDomainForOrganization",
    "UpdateIntegration",
    "UpdateOmniDashboard",
    "UpdateSpace",
    "UpdateView",
];
