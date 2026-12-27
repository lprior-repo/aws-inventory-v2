mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "sfn",
        "2026-11-15",
        "automated Sol model review",
        &[part_0::operations],
        &[
            (
                DenyReason::Content,
                &[
                    "DescribeExecution",
                    "DescribeStateMachineForExecution",
                    "GetExecutionHistory",
                    "ValidateStateMachineDefinition",
                ],
            ),
            (
                DenyReason::Mutating,
                &[
                    "CreateActivity",
                    "CreateStateMachine",
                    "CreateStateMachineAlias",
                    "DeleteActivity",
                    "DeleteStateMachine",
                    "DeleteStateMachineAlias",
                    "DeleteStateMachineVersion",
                    "GetActivityTask",
                    "PublishStateMachineVersion",
                    "RedriveExecution",
                    "SendTaskFailure",
                    "SendTaskHeartbeat",
                    "SendTaskSuccess",
                    "StartExecution",
                    "StartSyncExecution",
                    "StopExecution",
                    "TagResource",
                    "TestState",
                    "UntagResource",
                    "UpdateMapRun",
                    "UpdateStateMachine",
                    "UpdateStateMachineAlias",
                ],
            ),
        ],
        deferrals! {
            "DescribeMapRun" => "Output is payload-free execution progress/configuration, item/execution counts and redrive metadata. Requires the same V06 runtime-scope decision and an enabled ListMapRuns.mapRunArn source; ListMapRuns is deferred, so no complete safe parent plan exists.",
            "DescribeStateMachine" => "Definition is content by default. includedData=METADATA_ONLY documents definition={}, but does not establish suppression of definition-derived variableReferences (state names and variable references). Requires documented server-side suppression or explicit V06 basis before enabling; hash exclusions are not redaction.",
            "ListExecutions" => "ExecutionListItem is payload-free runtime metadata, not state-machine configuration. V06 architectural-runtime scope needs a reviewed execution-selection policy; unrestricted listing includes completed execution history contrary to V22. STANDARD-only state-machine listing also needs a type predicate; EXPRESS children require mapRunArn instead.",
            "ListMapRuns" => "MapRunListItem contains payload-free execution/map/state-machine ARNs and dates. Requires a V06 architectural-runtime selection policy and an enabled execution parent: executionArn must come from ListExecutions.executionArn, currently deferred; it cannot bind to a state-machine ARN.",
            "ListTagsForResource" => "V31 requires bulk tagging first. Output contains only tags, with no resourceArn for stable parent identity. Requires request-derived identity, union binding from ListStateMachines.stateMachineArn and ListActivities.activityArn, and bulk-coverage fallback gating; tag keys alone are not resource identities.",
        },
    )
}
