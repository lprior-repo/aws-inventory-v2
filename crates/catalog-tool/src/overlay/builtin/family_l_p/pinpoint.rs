use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

const PINPOINT_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Pinpoint reached full shutdown on October 30, 2026; recommender configuration listing and retrieval are retired.";

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateApp,
            CreateCampaign,
            CreateEmailTemplate,
            CreateExportJob,
            CreateImportJob,
            CreateInAppTemplate,
            CreateJourney,
            CreatePushTemplate,
            CreateRecommenderConfiguration,
            CreateSegment,
            CreateSmsTemplate,
            CreateVoiceTemplate,
            DeleteAdmChannel,
            DeleteApnsChannel,
            DeleteApnsSandboxChannel,
            DeleteApnsVoipChannel,
            DeleteApnsVoipSandboxChannel,
            DeleteApp,
            DeleteBaiduChannel,
            DeleteCampaign,
            DeleteEmailChannel,
            DeleteEmailTemplate,
            DeleteEndpoint,
            DeleteEventStream,
            DeleteGcmChannel,
            DeleteInAppTemplate,
            DeleteJourney,
            DeletePushTemplate,
            DeleteRecommenderConfiguration,
            DeleteSegment,
            DeleteSmsChannel,
            DeleteSmsTemplate,
            DeleteUserEndpoints,
            DeleteVoiceChannel,
            DeleteVoiceTemplate,
            PutEventStream,
            PutEvents,
            RemoveAttributes,
            SendMessages,
            SendOTPMessage,
            SendUsersMessages,
            TagResource,
            UntagResource,
            UpdateAdmChannel,
            UpdateApnsChannel,
            UpdateApnsSandboxChannel,
            UpdateApnsVoipChannel,
            UpdateApnsVoipSandboxChannel,
            UpdateApplicationSettings,
            UpdateBaiduChannel,
            UpdateCampaign,
            UpdateEmailChannel,
            UpdateEmailTemplate,
            UpdateEndpoint,
            UpdateEndpointsBatch,
            UpdateGcmChannel,
            UpdateInAppTemplate,
            UpdateJourney,
            UpdateJourneyState,
            UpdatePushTemplate,
            UpdateRecommenderConfiguration,
            UpdateSegment,
            UpdateSmsChannel,
            UpdateSmsTemplate,
            UpdateTemplateActiveVersion,
            UpdateVoiceChannel,
            UpdateVoiceTemplate
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        ops![
            GetAdmChannel,
            GetApnsChannel,
            GetApnsSandboxChannel,
            GetApnsVoipChannel,
            GetApnsVoipSandboxChannel,
            GetBaiduChannel,
            GetGcmChannel
        ],
        DenyReason::Secret,
    ),
    Group::context(
        ops![
            GetApplicationSettings,
            GetCampaigns,
            GetChannels,
            GetEmailChannel,
            GetEventStream,
            GetExportJobs,
            GetImportJobs,
            GetSegments,
            GetSmsChannel,
            GetVoiceChannel,
            ListJourneys
        ],
        "ApplicationId",
    ),
    Group::context(ops![GetApplicationDateRangeKpi], "ApplicationId, KpiName"),
    Group::context(
        ops![GetCampaign, GetCampaignActivities, GetCampaignVersions],
        "ApplicationId, CampaignId",
    ),
    Group::context(
        ops![GetCampaignDateRangeKpi],
        "ApplicationId, CampaignId, KpiName",
    ),
    Group::context(
        ops![GetCampaignVersion],
        "ApplicationId, CampaignId, Version",
    ),
    Group::deny(
        ops![
            GetEmailTemplate,
            GetEndpoint,
            GetInAppMessages,
            GetInAppTemplate,
            GetPushTemplate,
            GetSmsTemplate,
            GetUserEndpoints,
            GetVoiceTemplate,
            ListTemplates
        ],
        DenyReason::Content,
    ),
    Group::context(ops![GetExportJob, GetImportJob], "ApplicationId, JobId"),
    Group::context(
        ops![GetJourney, GetJourneyExecutionMetrics, GetJourneyRuns],
        "ApplicationId, JourneyId",
    ),
    Group::context(
        ops![GetJourneyDateRangeKpi],
        "ApplicationId, JourneyId, KpiName",
    ),
    Group::context(
        ops![GetJourneyExecutionActivityMetrics],
        "ApplicationId, JourneyActivityId, JourneyId",
    ),
    Group::context(
        ops![GetJourneyRunExecutionActivityMetrics],
        "ApplicationId, JourneyActivityId, JourneyId, RunId",
    ),
    Group::context(
        ops![GetJourneyRunExecutionMetrics],
        "ApplicationId, JourneyId, RunId",
    ),
    Group::context(
        ops![
            GetSegment,
            GetSegmentExportJobs,
            GetSegmentImportJobs,
            GetSegmentVersions
        ],
        "ApplicationId, SegmentId",
    ),
    Group::context(ops![GetSegmentVersion], "ApplicationId, SegmentId, Version"),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
    Group::context(ops![ListTemplateVersions], "TemplateName, TemplateType"),
    Group::context(ops![PhoneNumberValidate], "NumberValidateRequest"),
    Group::context(
        ops![VerifyOTPMessage],
        "ApplicationId, VerifyOTPMessageRequestParameters",
    ),
    Group::defer(
        ops![GetRecommenderConfiguration, GetRecommenderConfigurations],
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
        bindings: &[("ApplicationId", "GetApps", "Id")],
        ..Resource::regional_inventory(
            "GetApp",
            "ApplicationResponse",
            Id::Arn("Arn"),
            None,
            &["Arn", "Id", "Name"],
            Some("tags"),
        )
    },
];

define_overlay!("pinpoint", GROUPS, RESOURCES);
