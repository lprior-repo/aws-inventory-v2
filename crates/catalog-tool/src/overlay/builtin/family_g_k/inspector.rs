use super::super::lowering::deferred;

const INSPECTOR_CLASSIC_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Inspector Classic reached full shutdown on May 20, 2026; assessment target and template listings are retired.";

reviewed_service! {
    "inspector", vec![
        ("ListAssessmentTargets", deferred(INSPECTOR_CLASSIC_RETIRED)),
        (
            "ListAssessmentTemplates",
            deferred(INSPECTOR_CLASSIC_RETIRED),
        ),
    ];
    defer "Amazon Inspector Classic reached full shutdown on May 20, 2026. Inventory for current Amazon Inspector is handled by Inspector2." => [
        DescribeAssessmentRuns DescribeAssessmentTargets DescribeAssessmentTemplates
        DescribeCrossAccountAccessRole DescribeExclusions DescribeFindings DescribeResourceGroups
        DescribeRulesPackages GetAssessmentReport GetExclusionsPreview GetTelemetryMetadata
        ListAssessmentRunAgents ListAssessmentRuns ListEventSubscriptions ListExclusions ListFindings
        ListRulesPackages ListTagsForResource PreviewAgents
    ];
    Mutating => [
        AddAttributesToFindings CreateAssessmentTarget CreateAssessmentTemplate CreateExclusionsPreview
        CreateResourceGroup DeleteAssessmentRun DeleteAssessmentTarget DeleteAssessmentTemplate
        RegisterCrossAccountAccessRole RemoveAttributesFromFindings SetTagsForResource
        StartAssessmentRun StopAssessmentRun SubscribeToEvent UnsubscribeFromEvent
        UpdateAssessmentTarget
    ];
}
