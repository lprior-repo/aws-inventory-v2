use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        key_listing(
            "ListCapacityReservations",
            "CapacityReservations",
            "Name",
            "NextToken",
        )?,
        key_listing(
            "ListDataCatalogs",
            "DataCatalogsSummary",
            "CatalogName",
            "NextToken",
        )?,
        (
            "ListDatabases",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("CatalogName", "ListDataCatalogs", "CatalogName")?,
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
            "ListNamedQueries",
            list_work_group_items("$", "NamedQueryIds")?,
        ),
        (
            "ListPreparedStatements",
            list_work_group_items("StatementName", "PreparedStatements")?,
        ),
        key_listing("ListWorkGroups", "WorkGroups", "Name", "NextToken")?,
    ])
}

fn list_work_group_items(key: &str, items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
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
        queryable: vec![path(key)?],
        ..read(
            items,
            Identity::CorrelatedKey(vec![
                IdentityField::Request(path("WorkGroup")?),
                IdentityField::Selected(path(key)?),
            ]),
            Scope::Region,
            token("NextToken", "NextToken")?,
        )?
    })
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

reviewed_deferrals! {
    "ImportNotebook" => Requires(&["WorkGroup", "Name", "Type"], "Imports a single ipynb file to a Spark enabled workgroup. To import the notebook, the request must specify a value for either Payload or NoteBookS3LocationUri . If neither is specified or both are specified, an…"),
    "ListApplicationDPUSizes" => Output("ApplicationDPUSizes", "Returns the supported DPU sizes for the supported application runtimes (for example, Athena notebook version 1 )."),
    "ListEngineVersions" => Output("EngineVersions", "Returns a list of engine versions that are available to choose from, including the Auto option."),
    "ListNotebookSessions" => Requires(&["NotebookId"], "Lists, in descending order, the sessions that have been created in a notebook that are in an active state like CREATING , CREATED , IDLE or BUSY . Newer sessions are listed first; older sessions are listed later."),
    "ListQueryExecutions" => Output("QueryExecutionIds", "Provides a list of available query execution IDs for the queries in the specified workgroup. Athena keeps a query history for 45 days. If a workgroup is not specified, returns a list of query execution IDs for the primary…"),
    "ListSessions" => Requires(&["WorkGroup"], "Lists the sessions in a workgroup that are in an active state like CREATING , CREATED , IDLE , or BUSY . Newer sessions are listed first; older sessions are listed later."),
    "ListSystemTableStatuses" => Output("Items", "Lists the system tables that the account-level configuration activates, along with whether each is currently enabled. Because system tables are enabled at the account level, every entry reflects the same account-wide state."),
    "StartQueryExecution" => Requires(&["QueryString"], "Runs the SQL query statements contained in the Query . Requires you to have access to the workgroup in which the query ran. Running queries against an external catalog requires GetDataCatalog permission to the catalog. For code…"),
    "StopCalculationExecution" => Requires(&["CalculationExecutionId"], "Requests the cancellation of a calculation. A StopCalculationExecution call on a calculation that is already in a terminal state (for example, STOPPED , FAILED , or COMPLETED ) succeeds but has no effect. Cancelling a calculation…"),
    "TerminateSession" => Requires(&["SessionId"], "Terminates an active session. A TerminateSession call on a session that is already inactive (for example, in a FAILED , TERMINATED or TERMINATING state) succeeds but has no effect. Calculations running in the session when…"),
}
