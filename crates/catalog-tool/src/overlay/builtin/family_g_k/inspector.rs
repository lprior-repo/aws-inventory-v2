use super::super::lowering::deferred;
use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

const INSPECTOR_CLASSIC_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Inspector Classic reached full shutdown on May 20, 2026; assessment target and template listings are retired.";

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        ("ListAssessmentTargets", deferred(INSPECTOR_CLASSIC_RETIRED)),
        (
            "ListAssessmentTemplates",
            deferred(INSPECTOR_CLASSIC_RETIRED),
        ),
    ];
    policy::finish(
        "inspector",
        approved,
        DEFERRED,
        "Amazon Inspector Classic reached full shutdown on May 20, 2026. Inventory for current Amazon Inspector is handled by Inspector2.",
        &[(policy::DenyReason::Mutating, MUTATING)],
    )
}

const DEFERRED: &[&str] = &[
    "DescribeAssessmentRuns",
    "DescribeAssessmentTargets",
    "DescribeAssessmentTemplates",
    "DescribeCrossAccountAccessRole",
    "DescribeExclusions",
    "DescribeFindings",
    "DescribeResourceGroups",
    "DescribeRulesPackages",
    "GetAssessmentReport",
    "GetExclusionsPreview",
    "GetTelemetryMetadata",
    "ListAssessmentRunAgents",
    "ListAssessmentRuns",
    "ListEventSubscriptions",
    "ListExclusions",
    "ListFindings",
    "ListRulesPackages",
    "ListTagsForResource",
    "PreviewAgents",
];

const MUTATING: &[&str] = &[
    "AddAttributesToFindings",
    "CreateAssessmentTarget",
    "CreateAssessmentTemplate",
    "CreateExclusionsPreview",
    "CreateResourceGroup",
    "DeleteAssessmentRun",
    "DeleteAssessmentTarget",
    "DeleteAssessmentTemplate",
    "RegisterCrossAccountAccessRole",
    "RemoveAttributesFromFindings",
    "SetTagsForResource",
    "StartAssessmentRun",
    "StopAssessmentRun",
    "SubscribeToEvent",
    "UnsubscribeFromEvent",
    "UpdateAssessmentTarget",
];
