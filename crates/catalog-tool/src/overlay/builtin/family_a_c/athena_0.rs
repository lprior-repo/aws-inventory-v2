use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ImportNotebook",
            deferred_missing_binding(
                &["WorkGroup", "Name", "Type"],
                "Imports a single ipynb file to a Spark enabled workgroup. To import the notebook, the request must specify a value for either Payload or NoteBookS3LocationUri . If neither is specified or both are specified, an…",
            ),
        ),
        (
            "ListApplicationDPUSizes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ApplicationDPUSizes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the supported DPU sizes for the supported application runtimes (for example, Athena notebook version 1 ).",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListCapacityReservations",
            OperationOverlay {
                queryable: vec![path("Name")?],
                ..read(
                    "CapacityReservations",
                    Identity::Key(vec![path("Name")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListDataCatalogs",
            OperationOverlay {
                queryable: vec![path("CatalogName")?],
                ..read(
                    "DataCatalogsSummary",
                    Identity::Key(vec![path("CatalogName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListDatabases",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("CatalogName")?,
                    Binding::From {
                        operation: name("ListDataCatalogs")?,
                        path: path("CatalogName")?,
                    },
                )]
                .into_iter()
                .collect(),
                exclude_response_members: vec![path("DatabaseList.Parameters")?],
                ..read(
                    "DatabaseList",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("CatalogName")?),
                        IdentityField::Selected(path("Name")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEngineVersions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is EngineVersions; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a list of engine versions that are available to choose from, including the Auto option.",
            ),
        ),
        (
            "ListNamedQueries",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("WorkGroup")?,
                    Binding::From {
                        operation: name("ListWorkGroups")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("$")?],
                ..read(
                    "NamedQueryIds",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("WorkGroup")?),
                        IdentityField::Selected(path("$")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListNotebookSessions",
            deferred_missing_binding(
                &["NotebookId"],
                "Lists, in descending order, the sessions that have been created in a notebook that are in an active state like CREATING , CREATED , IDLE or BUSY . Newer sessions are listed first; older sessions are listed later.",
            ),
        ),
        (
            "ListPreparedStatements",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("WorkGroup")?,
                    Binding::From {
                        operation: name("ListWorkGroups")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("StatementName")?],
                ..read(
                    "PreparedStatements",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("WorkGroup")?),
                        IdentityField::Selected(path("StatementName")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListQueryExecutions",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is QueryExecutionIds; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Provides a list of available query execution IDs for the queries in the specified workgroup. Athena keeps a query history for 45 days. If a workgroup is not specified, returns a list of query execution IDs for the primary…",
            ),
        ),
        (
            "ListSessions",
            deferred_missing_binding(
                &["WorkGroup"],
                "Lists the sessions in a workgroup that are in an active state like CREATING , CREATED , IDLE , or BUSY . Newer sessions are listed first; older sessions are listed later.",
            ),
        ),
        (
            "ListSystemTableStatuses",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Items; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the system tables that the account-level configuration activates, along with whether each is currently enabled. Because system tables are enabled at the account level, every entry reflects the same account-wide state.",
            ),
        ),
        (
            "ListWorkGroups",
            OperationOverlay {
                queryable: vec![path("Name")?],
                ..read(
                    "WorkGroups",
                    Identity::Key(vec![path("Name")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "StartQueryExecution",
            deferred_missing_binding(
                &["QueryString"],
                "Runs the SQL query statements contained in the Query . Requires you to have access to the workgroup in which the query ran. Running queries against an external catalog requires GetDataCatalog permission to the catalog. For code…",
            ),
        ),
        (
            "StopCalculationExecution",
            deferred_missing_binding(
                &["CalculationExecutionId"],
                "Requests the cancellation of a calculation. A StopCalculationExecution call on a calculation that is already in a terminal state (for example, STOPPED , FAILED , or COMPLETED ) succeeds but has no effect. Cancelling a calculation…",
            ),
        ),
        (
            "TerminateSession",
            deferred_missing_binding(
                &["SessionId"],
                "Terminates an active session. A TerminateSession call on a session that is already inactive (for example, in a FAILED , TERMINATED or TERMINATING state) succeeds but has no effect. Calculations running in the session when…",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchGetNamedQuery",
    "BatchGetPreparedStatement",
    "BatchGetQueryExecution",
    "CancelCapacityReservation",
    "CreateCapacityReservation",
    "CreateDataCatalog",
    "CreateNamedQuery",
    "CreateNotebook",
    "CreatePreparedStatement",
    "CreatePresignedNotebookUrl",
    "CreateSystemTableConfiguration",
    "CreateWorkGroup",
    "DeleteCapacityReservation",
    "DeleteDataCatalog",
    "DeleteNamedQuery",
    "DeleteNotebook",
    "DeletePreparedStatement",
    "DeleteSystemTableConfiguration",
    "DeleteWorkGroup",
    "ExportNotebook",
    "GetCalculationExecution",
    "GetCalculationExecutionCode",
    "GetCalculationExecutionStatus",
    "GetCapacityAssignmentConfiguration",
    "GetCapacityReservation",
    "GetDataCatalog",
    "GetDatabase",
    "GetNamedQuery",
    "GetNotebookMetadata",
    "GetPreparedStatement",
    "GetQueryExecution",
    "GetQueryResults",
    "GetQueryRuntimeStatistics",
    "GetResourceDashboard",
    "GetSession",
    "GetSessionEndpoint",
    "GetSessionStatus",
    "GetSystemTableConfiguration",
    "GetTableMetadata",
    "GetWorkGroup",
    "ListCalculationExecutions",
    "ListExecutors",
    "ListNotebookMetadata",
    "ListTableMetadata",
    "ListTagsForResource",
    "PutCapacityAssignmentConfiguration",
    "StartCalculationExecution",
    "StartSession",
    "StopQueryExecution",
    "TagResource",
    "UntagResource",
    "UpdateCapacityReservation",
    "UpdateDataCatalog",
    "UpdateNamedQuery",
    "UpdateNotebook",
    "UpdateNotebookMetadata",
    "UpdatePreparedStatement",
    "UpdateSystemTableConfiguration",
    "UpdateWorkGroup",
];
