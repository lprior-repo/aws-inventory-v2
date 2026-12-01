use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchGetNamedQuery",
            deferred_missing_binding(
                &["NamedQueryIds"],
                "Returns the details of a single named query or a list of up to 50 queries, which you provide as an array of query ID strings. Requires you to have access to the workgroup in which the queries were saved. Use ListNamedQueriesInput…",
            ),
        ),
        (
            "BatchGetPreparedStatement",
            deferred_missing_binding(
                &["PreparedStatementNames", "WorkGroup"],
                "Returns the details of a single prepared statement or a list of up to 256 prepared statements for the array of prepared statement names that you provide. Requires you to have access to the workgroup to which the prepared…",
            ),
        ),
        (
            "BatchGetQueryExecution",
            deferred_missing_binding(
                &["QueryExecutionIds"],
                "Returns the details of a single query execution or a list of up to 50 query executions, which you provide as an array of query execution ID strings. Requires you to have access to the workgroup in which the queries ran. To get a…",
            ),
        ),
        (
            "CancelCapacityReservation",
            deferred_missing_binding(
                &["Name"],
                "Cancels the capacity reservation with the specified name. Cancelled reservations remain in your account and will be deleted 45 days after cancellation. During the 45 days, you cannot re-purpose or reuse a reservation that has…",
            ),
        ),
        (
            "CreateCapacityReservation",
            deferred_missing_binding(
                &["TargetDpus", "Name"],
                "Creates a capacity reservation with the specified name and number of requested data processing units.",
            ),
        ),
        (
            "CreateDataCatalog",
            deferred_missing_binding(
                &["Name", "Type"],
                "Creates (registers) a data catalog with the specified name and properties. Catalogs created are visible to all users of the same Amazon Web Services account. For a FEDERATED catalog, this API operation creates the following…",
            ),
        ),
        (
            "CreateNamedQuery",
            deferred_missing_binding(
                &["Name", "Database", "QueryString"],
                "Creates a named query in the specified workgroup. Requires that you have access to the workgroup.",
            ),
        ),
        (
            "CreateNotebook",
            deferred_missing_binding(
                &["WorkGroup", "Name"],
                "Creates an empty ipynb file in the specified Apache Spark enabled workgroup. Throws an error if a file in the workgroup with the same name already exists.",
            ),
        ),
        (
            "CreatePreparedStatement",
            deferred_missing_binding(
                &["StatementName", "WorkGroup", "QueryStatement"],
                "Creates a prepared statement for use with SQL queries in Athena.",
            ),
        ),
        (
            "CreatePresignedNotebookUrl",
            deferred_missing_binding(
                &["SessionId"],
                "Gets an authentication token and the URL at which the notebook can be accessed. During programmatic access, CreatePresignedNotebookUrl must be called every 10 minutes to refresh the authentication token. For information about…",
            ),
        ),
        (
            "CreateSystemTableConfiguration",
            deferred_missing_binding(
                &["TableName"],
                "Enables system tables for the current account. System tables are enabled or disabled for the entire account: creating this configuration enables them. If a configuration already exists, use UpdateSystemTableConfiguration to…",
            ),
        ),
        (
            "CreateWorkGroup",
            deferred_missing_binding(
                &["Name"],
                "Creates a workgroup with the specified name. A workgroup can be an Apache Spark enabled workgroup or an Athena SQL workgroup.",
            ),
        ),
        (
            "DeleteCapacityReservation",
            deferred_missing_binding(
                &["Name"],
                "Deletes a cancelled capacity reservation. A reservation must be cancelled before it can be deleted. A deleted reservation is immediately removed from your account and can no longer be referenced, including by its ARN. A deleted…",
            ),
        ),
        (
            "DeleteDataCatalog",
            deferred_missing_binding(&["Name"], "Deletes a data catalog."),
        ),
        (
            "DeleteNamedQuery",
            deferred_missing_binding(
                &["NamedQueryId"],
                "Deletes the named query if you have access to the workgroup in which the query was saved.",
            ),
        ),
        (
            "DeleteNotebook",
            deferred_missing_binding(&["NotebookId"], "Deletes the specified notebook."),
        ),
        (
            "DeletePreparedStatement",
            deferred_missing_binding(
                &["StatementName", "WorkGroup"],
                "Deletes the prepared statement with the specified name from the specified workgroup.",
            ),
        ),
        (
            "DeleteSystemTableConfiguration",
            deferred_missing_binding(
                &["TableName"],
                "Disables system tables for the current account by deleting the account-level configuration. If the configuration doesn't exist, the operation succeeds without making any changes. The system table and previously published data are…",
            ),
        ),
        (
            "DeleteWorkGroup",
            deferred_missing_binding(
                &["WorkGroup"],
                "Deletes the workgroup with the specified name. The primary workgroup cannot be deleted.",
            ),
        ),
        (
            "ExportNotebook",
            deferred_missing_binding(
                &["NotebookId"],
                "Exports the specified notebook and its metadata.",
            ),
        ),
        (
            "GetCalculationExecution",
            deferred_missing_binding(
                &["CalculationExecutionId"],
                "Describes a previously submitted calculation execution.",
            ),
        ),
        (
            "GetCalculationExecutionCode",
            deferred_missing_binding(
                &["CalculationExecutionId"],
                "Retrieves the unencrypted code that was executed for the calculation.",
            ),
        ),
        (
            "GetCalculationExecutionStatus",
            deferred_missing_binding(
                &["CalculationExecutionId"],
                "Gets the status of a current calculation.",
            ),
        ),
        (
            "GetCapacityAssignmentConfiguration",
            deferred_missing_binding(
                &["CapacityReservationName"],
                "Gets the capacity assignment configuration for a capacity reservation, if one exists.",
            ),
        ),
        (
            "GetCapacityReservation",
            deferred_missing_binding(
                &["Name"],
                "Returns information about the capacity reservation with the specified name.",
            ),
        ),
        (
            "GetDataCatalog",
            deferred_missing_binding(&["Name"], "Returns the specified data catalog."),
        ),
        (
            "GetDatabase",
            deferred_missing_binding(
                &["CatalogName", "DatabaseName"],
                "Returns a database object for the specified database and data catalog.",
            ),
        ),
        (
            "GetNamedQuery",
            deferred_missing_binding(
                &["NamedQueryId"],
                "Returns information about a single query. Requires that you have access to the workgroup in which the query was saved.",
            ),
        ),
        (
            "GetNotebookMetadata",
            deferred_missing_binding(
                &["NotebookId"],
                "Retrieves notebook metadata for the specified notebook ID.",
            ),
        ),
        (
            "GetPreparedStatement",
            deferred_missing_binding(
                &["StatementName", "WorkGroup"],
                "Retrieves the prepared statement with the specified name from the specified workgroup.",
            ),
        ),
        (
            "GetQueryExecution",
            deferred_missing_binding(
                &["QueryExecutionId"],
                "Returns information about a single execution of a query if you have access to the workgroup in which the query ran. Each time a query executes, information about the query execution is saved with a unique ID.",
            ),
        ),
        (
            "GetQueryResults",
            deferred_missing_binding(
                &["QueryExecutionId"],
                "Streams the results of a single query execution specified by QueryExecutionId from the Athena query results location in Amazon S3. For more information, see Working with query results, recent queries, and output files in the…",
            ),
        ),
        (
            "GetQueryRuntimeStatistics",
            deferred_missing_binding(
                &["QueryExecutionId"],
                "Returns query execution runtime statistics related to a single execution of a query if you have access to the workgroup in which the query ran. Statistics from the Timeline section of the response object are available as soon as…",
            ),
        ),
        (
            "GetResourceDashboard",
            deferred_missing_binding(
                &["ResourceARN"],
                "Gets the Live UI/Persistence UI for a session.",
            ),
        ),
        (
            "GetSession",
            deferred_missing_binding(
                &["SessionId"],
                "Gets the full details of a previously created session, including the session status and configuration.",
            ),
        ),
        (
            "GetSessionEndpoint",
            deferred_missing_binding(
                &["SessionId"],
                "Gets a connection endpoint and authentication token for a given session Id.",
            ),
        ),
        (
            "GetSessionStatus",
            deferred_missing_binding(&["SessionId"], "Gets the current status of a session."),
        ),
        (
            "GetSystemTableConfiguration",
            deferred_missing_binding(
                &["TableName"],
                "Returns the account-level system tables configuration. Fails with a ResourceNotFoundException if system tables are not enabled for the account.",
            ),
        ),
        (
            "GetTableMetadata",
            deferred_missing_binding(
                &["CatalogName", "DatabaseName", "TableName"],
                "Returns table metadata for the specified catalog, database, and table.",
            ),
        ),
        (
            "GetWorkGroup",
            deferred_missing_binding(
                &["WorkGroup"],
                "Returns information about the workgroup with the specified name.",
            ),
        ),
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
            "ListCalculationExecutions",
            deferred_missing_binding(
                &["SessionId"],
                "Lists the calculations that have been submitted to a session in descending order. Newer calculations are listed first; older calculations are listed later.",
            ),
        ),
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
            "ListExecutors",
            deferred_missing_binding(
                &["SessionId"],
                "Lists, in descending order, the executors that joined a session. Newer executors are listed first; older executors are listed later. The result can be optionally filtered by state.",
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
            "ListNotebookMetadata",
            deferred_missing_binding(
                &["WorkGroup"],
                "ListNotebookMetadata is valid only for Spark-enabled workgroups, but ListWorkGroups also returns non-Spark workgroups and no plan can safely select the applicable parents.",
            ),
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
            "ListTableMetadata",
            deferred(
                "The catalog list includes GLUE, FEDERATED, HIVE, and LAMBDA catalogs, and this operation cannot filter to customer-owned table metadata.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Lists the tags associated with an Athena resource.",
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
            "PutCapacityAssignmentConfiguration",
            deferred_missing_binding(
                &["CapacityReservationName", "CapacityAssignments"],
                "Puts a new capacity assignment configuration for a specified capacity reservation. If a capacity assignment configuration already exists for the capacity reservation, replaces the existing capacity assignment configuration.",
            ),
        ),
        (
            "StartCalculationExecution",
            deferred_missing_binding(
                &["SessionId"],
                "Submits calculations for execution within a session. You can supply the code to run as an inline code block within the request. The request syntax requires the StartCalculationExecutionRequest$CodeBlock parameter or the…",
            ),
        ),
        (
            "StartQueryExecution",
            deferred_missing_binding(
                &["QueryString"],
                "Runs the SQL query statements contained in the Query . Requires you to have access to the workgroup in which the query ran. Running queries against an external catalog requires GetDataCatalog permission to the catalog. For code…",
            ),
        ),
        (
            "StartSession",
            deferred_missing_binding(
                &["WorkGroup", "EngineConfiguration"],
                "Creates a session for running calculations within a workgroup. The session is ready when it reaches an IDLE state.",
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
            "StopQueryExecution",
            deferred_missing_binding(
                &["QueryExecutionId"],
                "Stops a query execution. Requires you to have access to the workgroup in which the query ran.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "Adds one or more tags to an Athena resource. A tag is a label that you assign to a resource. Each tag consists of a key and an optional value, both of which you define. For example, you can use tags to categorize Athena…",
            ),
        ),
        (
            "TerminateSession",
            deferred_missing_binding(
                &["SessionId"],
                "Terminates an active session. A TerminateSession call on a session that is already inactive (for example, in a FAILED , TERMINATED or TERMINATING state) succeeds but has no effect. Calculations running in the session when…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "TagKeys"],
                "Removes one or more tags from an Athena resource.",
            ),
        ),
        (
            "UpdateCapacityReservation",
            deferred_missing_binding(
                &["TargetDpus", "Name"],
                "Updates the number of requested data processing units for the capacity reservation with the specified name.",
            ),
        ),
        (
            "UpdateDataCatalog",
            deferred_missing_binding(
                &["Name", "Type"],
                "Updates the data catalog that has the specified name.",
            ),
        ),
        (
            "UpdateNamedQuery",
            deferred_missing_binding(
                &["NamedQueryId", "Name", "QueryString"],
                "Updates a NamedQuery object. The database or workgroup cannot be updated.",
            ),
        ),
        (
            "UpdateNotebook",
            deferred_missing_binding(
                &["NotebookId", "Payload", "Type"],
                "Updates the contents of a Spark notebook.",
            ),
        ),
        (
            "UpdateNotebookMetadata",
            deferred_missing_binding(
                &["NotebookId", "Name"],
                "Updates the metadata for a notebook.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdatePreparedStatement",
            deferred_missing_binding(
                &["StatementName", "WorkGroup", "QueryStatement"],
                "Updates a prepared statement.",
            ),
        ),
        (
            "UpdateSystemTableConfiguration",
            deferred_missing_binding(
                &["TableName"],
                "Updates the account-level system tables configuration. If no configuration exists, use CreateSystemTableConfiguration to create one. Fields that you omit retain their current values.",
            ),
        ),
        (
            "UpdateWorkGroup",
            deferred_missing_binding(
                &["WorkGroup"],
                "Updates the workgroup with the specified name. The workgroup's name cannot be changed. Only ConfigurationUpdates can be specified.",
            ),
        ),
    ])
}
