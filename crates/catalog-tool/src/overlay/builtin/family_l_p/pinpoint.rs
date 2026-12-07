use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const PINPOINT_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Pinpoint reached full shutdown on October 30, 2026; recommender configuration listing and retrieval are retired.";

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateApp",
            "CreateCampaign",
            "CreateEmailTemplate",
            "CreateExportJob",
            "CreateImportJob",
            "CreateInAppTemplate",
            "CreateJourney",
            "CreatePushTemplate",
            "CreateRecommenderConfiguration",
            "CreateSegment",
            "CreateSmsTemplate",
            "CreateVoiceTemplate",
            "DeleteAdmChannel",
            "DeleteApnsChannel",
            "DeleteApnsSandboxChannel",
            "DeleteApnsVoipChannel",
            "DeleteApnsVoipSandboxChannel",
            "DeleteApp",
            "DeleteBaiduChannel",
            "DeleteCampaign",
            "DeleteEmailChannel",
            "DeleteEmailTemplate",
            "DeleteEndpoint",
            "DeleteEventStream",
            "DeleteGcmChannel",
            "DeleteInAppTemplate",
            "DeleteJourney",
            "DeletePushTemplate",
            "DeleteRecommenderConfiguration",
            "DeleteSegment",
            "DeleteSmsChannel",
            "DeleteSmsTemplate",
            "DeleteUserEndpoints",
            "DeleteVoiceChannel",
            "DeleteVoiceTemplate",
            "PutEventStream",
            "PutEvents",
            "RemoveAttributes",
            "SendMessages",
            "SendOTPMessage",
            "SendUsersMessages",
            "TagResource",
            "UntagResource",
            "UpdateAdmChannel",
            "UpdateApnsChannel",
            "UpdateApnsSandboxChannel",
            "UpdateApnsVoipChannel",
            "UpdateApnsVoipSandboxChannel",
            "UpdateApplicationSettings",
            "UpdateBaiduChannel",
            "UpdateCampaign",
            "UpdateEmailChannel",
            "UpdateEmailTemplate",
            "UpdateEndpoint",
            "UpdateEndpointsBatch",
            "UpdateGcmChannel",
            "UpdateInAppTemplate",
            "UpdateJourney",
            "UpdateJourneyState",
            "UpdatePushTemplate",
            "UpdateRecommenderConfiguration",
            "UpdateSegment",
            "UpdateSmsChannel",
            "UpdateSmsTemplate",
            "UpdateTemplateActiveVersion",
            "UpdateVoiceChannel",
            "UpdateVoiceTemplate",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        &[
            "GetAdmChannel",
            "GetApnsChannel",
            "GetApnsSandboxChannel",
            "GetApnsVoipChannel",
            "GetApnsVoipSandboxChannel",
            "GetBaiduChannel",
            "GetGcmChannel",
        ],
        DenyReason::Secret,
    ),
    Group::defer(
        &[
            "GetApplicationSettings",
            "GetCampaigns",
            "GetChannels",
            "GetEmailChannel",
            "GetEventStream",
            "GetExportJobs",
            "GetImportJobs",
            "GetSegments",
            "GetSmsChannel",
            "GetVoiceChannel",
            "ListJourneys",
        ],
        "Expansion requires request context (ApplicationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetApplicationDateRangeKpi"],
        "Expansion requires request context (ApplicationId, KpiName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetCampaign",
            "GetCampaignActivities",
            "GetCampaignVersions",
        ],
        "Expansion requires request context (ApplicationId, CampaignId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetCampaignDateRangeKpi"],
        "Expansion requires request context (ApplicationId, CampaignId, KpiName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetCampaignVersion"],
        "Expansion requires request context (ApplicationId, CampaignId, Version); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(
        &[
            "GetEmailTemplate",
            "GetEndpoint",
            "GetInAppMessages",
            "GetInAppTemplate",
            "GetPushTemplate",
            "GetSmsTemplate",
            "GetUserEndpoints",
            "GetVoiceTemplate",
            "ListTemplates",
        ],
        DenyReason::Content,
    ),
    Group::defer(
        &["GetExportJob", "GetImportJob"],
        "Expansion requires request context (ApplicationId, JobId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetJourney", "GetJourneyExecutionMetrics", "GetJourneyRuns"],
        "Expansion requires request context (ApplicationId, JourneyId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetJourneyDateRangeKpi"],
        "Expansion requires request context (ApplicationId, JourneyId, KpiName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetJourneyExecutionActivityMetrics"],
        "Expansion requires request context (ApplicationId, JourneyActivityId, JourneyId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetJourneyRunExecutionActivityMetrics"],
        "Expansion requires request context (ApplicationId, JourneyActivityId, JourneyId, RunId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetJourneyRunExecutionMetrics"],
        "Expansion requires request context (ApplicationId, JourneyId, RunId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetSegment",
            "GetSegmentExportJobs",
            "GetSegmentImportJobs",
            "GetSegmentVersions",
        ],
        "Expansion requires request context (ApplicationId, SegmentId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetSegmentVersion"],
        "Expansion requires request context (ApplicationId, SegmentId, Version); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTemplateVersions"],
        "Expansion requires request context (TemplateName, TemplateType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["PhoneNumberValidate"],
        "Expansion requires request context (NumberValidateRequest); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["VerifyOTPMessage"],
        "Expansion requires request context (ApplicationId, VerifyOTPMessageRequestParameters); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetRecommenderConfiguration",
            "GetRecommenderConfigurations",
        ],
        PINPOINT_RETIRED,
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "GetApps",
        "ApplicationsResponse.Item",
        Id::Arn("Arn"),
        Some(("Token", "ApplicationsResponse.NextToken")),
        &["Arn", "Id", "Name"],
        Some("tags"),
    ),
    Resource {
        operation: "GetApp",
        items: "ApplicationResponse",
        id: Id::Arn("Arn"),
        scope: Scope::Region,
        tokens: None,
        query: &["Arn", "Id", "Name"],
        tags: Some("tags"),
        bindings: &[("ApplicationId", "GetApps", "Id")],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pinpoint", GROUPS, RESOURCES)
}
