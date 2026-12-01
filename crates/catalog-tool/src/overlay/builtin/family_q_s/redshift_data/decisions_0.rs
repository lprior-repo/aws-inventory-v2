use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "DescribeStatement",
        "Required selectors Id are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Id, SecretArn, DbUser, Database, ClusterIdentifier, Duration, Error, Status, CreatedAt, UpdatedAt, RedshiftPid, HasResultSet, QueryString, ResultRows, ResultSize, RedshiftQueryId, RedshiftQueryUuid, QueryParameters, SubStatements, WorkgroupName, ResultFormat, SessionId, ExecutionMode. Pinned purpose: Describes the details about a specific instance when a query was run by the Amazon Redshift Data API. The information includes when the query started, when it finished, the query status, the number of rows returned, and the SQL statement. For more in",
    )],
    denied: &[
        (
            DenyReason::Paid,
            &["BatchExecuteStatement", "ExecuteStatement"],
        ),
        (DenyReason::Mutating, &["CancelStatement"]),
        (
            DenyReason::Content,
            &[
                "DescribeTable",
                "GetStatementResult",
                "GetStatementResultV2",
                "ListDatabases",
                "ListSchemas",
                "ListSessions",
                "ListStatements",
                "ListTables",
            ],
        ),
    ],
};
