use super::lowering::{arn, cursor, from_binding, operations, plan};
use super::path;
use crate::overlay::{FixedValue, Paginator};

super::lowering::reviewed_service! {
    "sfn", "2026-11-15", "automated Sol model review";
    plans operations! {
        "ListActivities" => plan!(
            Enumerate Region "activities", arn("activityArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("name")?, path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect()),
        "DescribeActivity" => plan!(Expand Region "$", arn("activityArn")?, Paginator::None,
            queryable: vec![path("name")?, path("creationDate")?, path("encryptionConfiguration.type")?],
            bind: from_binding("activityArn", "ListActivities", "activityArn")?),
        "ListStateMachines" => plan!(
            Enumerate Region "stateMachines", arn("stateMachineArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("name")?, path("type")?, path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect()),
        "ListStateMachineAliases" => plan!(
            Expand Region "stateMachineAliases", arn("stateMachineAliasArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect(),
            bind: from_binding("stateMachineArn", "ListStateMachines", "stateMachineArn")?),
        "DescribeStateMachineAlias" => plan!(Expand Region "$", arn("stateMachineAliasArn")?, Paginator::None,
            queryable: vec![path("name")?, path("creationDate")?, path("updateDate")?],
            bind: from_binding("stateMachineAliasArn", "ListStateMachineAliases", "stateMachineAliasArn")?),
        "ListStateMachineVersions" => plan!(
            Expand Region "stateMachineVersions", arn("stateMachineVersionArn")?, cursor("nextToken", "nextToken")?,
            queryable: vec![path("creationDate")?],
            fixed: [(path("maxResults")?, FixedValue::Integer(1000))].into_iter().collect(),
            bind: from_binding("stateMachineArn", "ListStateMachines", "stateMachineArn")?),
    }?;
    deny {
        Content => [
            DescribeExecution, DescribeStateMachineForExecution, GetExecutionHistory,
            ValidateStateMachineDefinition,
        ],
        Mutating => [
            CreateActivity, CreateStateMachine, CreateStateMachineAlias, DeleteActivity,
            DeleteStateMachine, DeleteStateMachineAlias, DeleteStateMachineVersion, GetActivityTask,
            PublishStateMachineVersion, RedriveExecution, SendTaskFailure, SendTaskHeartbeat,
            SendTaskSuccess, StartExecution, StartSyncExecution, StopExecution, TagResource,
            TestState, UntagResource, UpdateMapRun, UpdateStateMachine, UpdateStateMachineAlias,
        ],
    }
    defer {
        "DescribeMapRun" => "Output is payload-free execution progress/configuration, item/execution counts and redrive metadata. Requires the same V06 runtime-scope decision and an enabled ListMapRuns.mapRunArn source; ListMapRuns is deferred, so no complete safe parent plan exists.",
        "DescribeStateMachine" => "Definition is content by default. includedData=METADATA_ONLY documents definition={}, but does not establish suppression of definition-derived variableReferences (state names and variable references). Requires documented server-side suppression or explicit V06 basis before enabling; hash exclusions are not redaction.",
        "ListExecutions" => "ExecutionListItem is payload-free runtime metadata, not state-machine configuration. V06 architectural-runtime scope needs a reviewed execution-selection policy; unrestricted listing includes completed execution history contrary to V22. STANDARD-only state-machine listing also needs a type predicate; EXPRESS children require mapRunArn instead.",
        "ListMapRuns" => "MapRunListItem contains payload-free execution/map/state-machine ARNs and dates. Requires a V06 architectural-runtime selection policy and an enabled execution parent: executionArn must come from ListExecutions.executionArn, currently deferred; it cannot bind to a state-machine ARN.",
        "ListTagsForResource" => "V31 requires bulk tagging first. Output contains only tags, with no resourceArn for stable parent identity. Requires request-derived identity, union binding from ListStateMachines.stateMachineArn and ListActivities.activityArn, and bulk-coverage fallback gating; tag keys alone are not resource identities.",
    }
}
