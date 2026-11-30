use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateAccessGrant",
            deferred_missing_binding(
                &["domainId", "spaceId", "name", "principal", "permission"],
                "Creates an AccessGrant that authorizes a principal to perform a set of actions on resources in a space. Optionally narrow the grant with scoped actions that limit it to specific resources and fields. Use ListAccessGrants and…",
            ),
        ),
        (
            "CreateAccessProfile",
            deferred_missing_binding(
                &["spaceId", "name"],
                "Creates an access profile in a space. Use GetAccessProfile and ListAccessProfiles to retrieve profiles, and UpdateAccessProfile to modify one.",
            ),
        ),
        (
            "CreateAlert",
            deferred_missing_binding(
                &["spaceId", "profileId", "name", "rule"],
                "Creates a new alert within a space. Use GetAlert and ListAlerts to retrieve alerts, UpdateAlert to modify one, and DeleteAlert to remove it.",
            ),
        ),
        (
            "CreateDomain",
            deferred_missing_binding(
                &["name", "identityProviders"],
                "Creates a domain with identity provider configuration. Use GetDomain to retrieve the domain, UpdateDomain to change its configuration, and CreateSpace to add spaces within it.",
            ),
        ),
        (
            "CreateDomainAccessGrantForOrganization",
            deferred_missing_binding(
                &["domainId", "name", "principal", "permission"],
                "Creates an AccessGrant that authorizes a principal to administer an organization domain.",
            ),
        ),
        (
            "CreateDomainForOrganization",
            deferred_missing_binding(
                &["name", "identityProviders", "domainAccessRoleArn"],
                "Creates an organization-scoped domain for the caller's AWS Organization. Only the organization's management account can call this operation.",
            ),
        ),
        (
            "CreateIntegration",
            deferred_missing_binding(
                &["integrationType", "name"],
                "Creates an integration with a third-party provider. Returns the integration identifier and its initial status; when the provider requires interactive consent, an authorization URL is returned for the user to complete setup.",
            ),
        ),
        (
            "CreateOmniDashboard",
            deferred_missing_binding(
                &["spaceId", "name", "body"],
                "Creates a new dashboard within a space. Use GetOmniDashboard and ListOmniDashboards to retrieve dashboards, UpdateOmniDashboard to modify one, and DeleteOmniDashboard to remove it.",
            ),
        ),
        (
            "CreateOneTimeDeepLinkCode",
            deferred_missing_binding(
                &["domainId"],
                "Generates a one-time code for deep-link authentication. Direct the user's browser to the returned deepLinkUrl before it expires. The code is exchanged for an authenticated, domain-scoped session and can be used only once.",
            ),
        ),
        (
            "CreateSpace",
            deferred_missing_binding(
                &["name", "domainId", "dataAccessRoleArn"],
                "Creates a space in a domain. Use GetSpace to retrieve the space, ListSpaces to enumerate spaces, UpdateSpace to modify it, and DeleteSpace to remove it.",
            ),
        ),
        (
            "CreateView",
            deferred_missing_binding(
                &["name", "definition"],
                "Creates a new SQL view. A view is a named, reusable SQL query that can be referenced from telemetry queries. View names must be unique within the account and region. Only USER views can be created — MANAGED views are provisioned…",
            ),
        ),
        (
            "DeleteAccessGrant",
            deferred_missing_binding(
                &["grantId"],
                "Removes an existing AccessGrant, revoking the access it granted. A service-managed grant cannot be deleted.",
            ),
        ),
        (
            "DeleteAccessProfile",
            deferred_missing_binding(
                &["spaceId", "profileId"],
                "Removes an access profile. An access profile cannot be deleted while access grants reference it.",
            ),
        ),
        (
            "DeleteAlert",
            deferred_missing_binding(
                &["spaceId", "alertId"],
                "Deletes an alert by its identifier. Idempotent: deleting an alert that has already been removed succeeds without error.",
            ),
        ),
        (
            "DeleteDomain",
            deferred_missing_binding(
                &["domainId"],
                "Removes a domain and all of its resources. Call this operation in the Region where the domain was created. A domain cannot be deleted while it contains spaces.",
            ),
        ),
        (
            "DeleteDomainAccessGrantForOrganization",
            deferred_missing_binding(
                &["grantId"],
                "Removes an existing organization access grant, revoking the access it granted. A service-managed grant cannot be deleted.",
            ),
        ),
        (
            "DeleteDomainForOrganization",
            deferred_missing_binding(
                &["domainId"],
                "Removes an organization domain and all of its resources. Call this operation in the Region where the domain was created. A domain cannot be deleted while it contains spaces.",
            ),
        ),
        (
            "DeleteIntegration",
            deferred_missing_binding(
                &["identifier"],
                "Deletes an integration. Returns the resulting status.",
            ),
        ),
        (
            "DeleteOmniDashboard",
            deferred_missing_binding(
                &["spaceId", "dashboardId"],
                "Removes a dashboard from a space.",
            ),
        ),
        (
            "DeleteSpace",
            deferred_missing_binding(&["spaceId"], "Removes a space and all of its resources."),
        ),
        (
            "DeleteView",
            deferred_missing_binding(
                &["name"],
                "Deletes the specified view. Queries that reference the view fail after it is deleted. Managed views cannot be deleted.",
            ),
        ),
        (
            "GetAccessGrant",
            deferred_missing_binding(
                &["grantId"],
                "Retrieves the full detail of a single AccessGrant by ID.",
            ),
        ),
        (
            "GetAccessProfile",
            deferred_missing_binding(
                &["spaceId", "profileId"],
                "Retrieves an access profile by ID. The response indicates whether the calling principal is currently allowed to assume the profile.",
            ),
        ),
        (
            "GetAlert",
            deferred_missing_binding(
                &["spaceId", "alertId"],
                "Retrieves a single alert by its identifier. Use ListAlerts to enumerate alerts in the space.",
            ),
        ),
        (
            "GetContextGraph",
            deferred_missing_binding(
                &["startTime", "endTime"],
                "Queries the context graph with filtering, traversal, and pagination support. Pagination note: nodes and edges are returned together as a coherent subgraph. Pagination cursors advance over nodes (the primary collection); each page…",
            ),
        ),
        (
            "GetDomain",
            deferred_missing_binding(&["domainId"], "Retrieves the details of a domain by ID."),
        ),
        (
            "GetDomainAccessGrantForOrganization",
            deferred_missing_binding(
                &["grantId"],
                "Retrieves the full detail of a single organization access grant by ID.",
            ),
        ),
        (
            "GetDomainForOrganization",
            deferred_missing_binding(
                &["domainId"],
                "Retrieves the details of an organization domain by ID.",
            ),
        ),
        (
            "GetIntegration",
            deferred_missing_binding(
                &["identifier"],
                "Returns the details of a single integration, identified by its identifier, Amazon Resource Name, or name.",
            ),
        ),
        (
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
        ),
        (
            "GetOmniDashboard",
            deferred_missing_binding(
                &["spaceId", "dashboardId"],
                "Retrieves a dashboard by ID within a space.",
            ),
        ),
        (
            "GetSpace",
            deferred_missing_binding(&["spaceId"], "Retrieves the details of a space by ID."),
        ),
        (
            "GetSpaceCredentialsForOrganization",
            deferred_missing_binding(
                &["context", "credentialType"],
                "Returns temporary credentials for a space in an organization member account. The credentials are valid for one hour. The caller must be the organization's management account or a delegated administrator with access to the target…",
            ),
        ),
        (
            "GetSpaceDataAccess",
            deferred_missing_binding(
                &["spaceId", "targetScopes"],
                "Returns temporary credentials for working with data in a space, limited to the actions you request. The credentials allow only the requested actions that can be granted in the space and that your access grants allow. Requested…",
            ),
        ),
        (
            "GetTelemetryQueryResults",
            deferred_missing_binding(&["queryId"], "Returns the results for the specified query."),
        ),
        (
            "GetView",
            deferred_missing_binding(
                &["name"],
                "Returns the definition and metadata of the specified view.",
            ),
        ),
    ])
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
            "ListAccessProfiles",
            deferred_missing_binding(&["spaceId"], "Returns the access profiles in a space."),
        ),
        (
            "ListAlerts",
            deferred_missing_binding(
                &["spaceId"],
                "Lists alerts within a space, optionally filtered by exact name(s), a single name prefix, or exact alertId(s), with pagination. Use GetAlert to retrieve a single alert's full detail.",
            ),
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
            "ListOmniDashboards",
            deferred_missing_binding(
                &["spaceId"],
                "Returns the dashboards in a space, optionally filtered by name prefix.",
            ),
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
            "ListTelemetryFields",
            deferred_missing_binding(
                &["dataSetName"],
                "Lists fields available for telemetry queries. Returns a list of fields included in the specified dataset, granular to telemetry type. Returned field names reflect the exact stored casing and are case-sensitive when referenced in…",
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
            "SearchPrincipals",
            deferred_missing_binding(
                &["domainId", "searchQuery"],
                "Searches Identity Center for users and groups in a domain. The domain must be configured with Identity Center. To grant access to a result, pass its principalId to CreateAccessGrant with a principalType of IDC_USER for a user or…",
            ),
        ),
        (
            "StartTelemetryQuery",
            deferred_missing_binding(
                &["queryString", "sessionId"],
                "Starts a telemetry query within a session. Submits the provided query string for execution in the specified session. Use GetTelemetryQueryResults to poll for results and check query status.",
            ),
        ),
        (
            "StartTelemetryQuerySession",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is sessionId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Starts a new telemetry query session. A session provides a logical grouping for one or more telemetry queries. The returned session ID is required when starting queries via StartTelemetryQuery.",
            ),
        ),
        (
            "StopTelemetryQuery",
            deferred_missing_binding(&["queryId"], "Stops a running telemetry query."),
        ),
        (
            "StopTelemetryQuerySession",
            deferred_missing_binding(
                &["sessionId"],
                "Stops a telemetry query session. Terminates the specified session. After a session is stopped it cannot be reused.",
            ),
        ),
        (
            "UpdateAccessProfile",
            deferred_missing_binding(
                &["spaceId", "profileId"],
                "Updates the name or description of an access profile. Only the provided fields are changed; omitted fields are left unchanged.",
            ),
        ),
        (
            "UpdateAlert",
            deferred_missing_binding(
                &["spaceId", "alertId"],
                "Updates an existing alert. Only non-null fields overwrite existing values.",
            ),
        ),
        (
            "UpdateDomain",
            deferred_missing_binding(
                &["domainId"],
                "Updates a domain's name or identity provider configuration. Only the provided fields are changed; omitted fields are left unchanged. Renaming a domain also changes the endpoint URLs derived from its name.",
            ),
        ),
        (
            "UpdateDomainForOrganization",
            deferred_missing_binding(
                &["domainId"],
                "Updates an organization domain's name or identity provider configuration. Call this operation in the Region where the domain was created. Only the provided fields are changed; omitted fields are left unchanged. Renaming a domain…",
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
        (
            "UpdateIntegration",
            deferred_missing_binding(
                &["identifier"],
                "Updates an existing integration, identified by its id, ARN, or name. Only the fields you provide are changed.",
            ),
        ),
        (
            "UpdateOmniDashboard",
            deferred_missing_binding(
                &["spaceId", "dashboardId"],
                "Updates an existing dashboard within a space. Only the provided fields are changed; omitted fields are left unchanged.",
            ),
        ),
        (
            "UpdateSpace",
            deferred_missing_binding(
                &["spaceId"],
                "Updates a space. Only the provided fields are changed; omitted fields are left unchanged.",
            ),
        ),
        (
            "UpdateView",
            deferred_missing_binding(
                &["name"],
                "Updates an existing view's definition and/or description. Only the fields you provide are changed. Managed views cannot be updated.",
            ),
        ),
    ])
}
