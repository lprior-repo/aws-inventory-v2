use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

const PINPOINT_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Pinpoint reached full shutdown on October 30, 2026; recommender configuration listing and retrieval are retired.";

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateApp, CreateCampaign, CreateEmailTemplate, CreateExportJob, CreateImportJob,
        CreateInAppTemplate, CreateJourney, CreatePushTemplate, CreateRecommenderConfiguration,
        CreateSegment, CreateSmsTemplate, CreateVoiceTemplate, DeleteAdmChannel, DeleteApnsChannel,
        DeleteApnsSandboxChannel, DeleteApnsVoipChannel, DeleteApnsVoipSandboxChannel, DeleteApp,
        DeleteBaiduChannel, DeleteCampaign, DeleteEmailChannel, DeleteEmailTemplate, DeleteEndpoint,
        DeleteEventStream, DeleteGcmChannel, DeleteInAppTemplate, DeleteJourney, DeletePushTemplate,
        DeleteRecommenderConfiguration, DeleteSegment, DeleteSmsChannel, DeleteSmsTemplate,
        DeleteUserEndpoints, DeleteVoiceChannel, DeleteVoiceTemplate, PutEventStream, PutEvents,
        RemoveAttributes, SendMessages, SendOTPMessage, SendUsersMessages, TagResource,
        UntagResource, UpdateAdmChannel, UpdateApnsChannel, UpdateApnsSandboxChannel,
        UpdateApnsVoipChannel, UpdateApnsVoipSandboxChannel, UpdateApplicationSettings,
        UpdateBaiduChannel, UpdateCampaign, UpdateEmailChannel, UpdateEmailTemplate, UpdateEndpoint,
        UpdateEndpointsBatch, UpdateGcmChannel, UpdateInAppTemplate, UpdateJourney,
        UpdateJourneyState, UpdatePushTemplate, UpdateRecommenderConfiguration, UpdateSegment,
        UpdateSmsChannel, UpdateSmsTemplate, UpdateTemplateActiveVersion, UpdateVoiceChannel,
        UpdateVoiceTemplate,
    ],
    deny(DenyReason::Secret) => [
        GetAdmChannel, GetApnsChannel, GetApnsSandboxChannel, GetApnsVoipChannel,
        GetApnsVoipSandboxChannel, GetBaiduChannel, GetGcmChannel,
    ],
    context("ApplicationId") => [
        GetApplicationSettings, GetCampaigns, GetChannels, GetEmailChannel, GetEventStream,
        GetExportJobs, GetImportJobs, GetSegments, GetSmsChannel, GetVoiceChannel, ListJourneys,
    ],
    context("ApplicationId, KpiName") => [GetApplicationDateRangeKpi],
    context("ApplicationId, CampaignId") => [GetCampaign, GetCampaignActivities, GetCampaignVersions],
    context("ApplicationId, CampaignId, KpiName") => [GetCampaignDateRangeKpi],
    context("ApplicationId, CampaignId, Version") => [GetCampaignVersion],
    deny(DenyReason::Content) => [
        GetEmailTemplate, GetEndpoint, GetInAppMessages, GetInAppTemplate, GetPushTemplate,
        GetSmsTemplate, GetUserEndpoints, GetVoiceTemplate, ListTemplates,
    ],
    context("ApplicationId, JobId") => [GetExportJob, GetImportJob],
    context("ApplicationId, JourneyId") => [GetJourney, GetJourneyExecutionMetrics, GetJourneyRuns],
    context("ApplicationId, JourneyId, KpiName") => [GetJourneyDateRangeKpi],
    context("ApplicationId, JourneyActivityId, JourneyId") => [GetJourneyExecutionActivityMetrics],
    context("ApplicationId, JourneyActivityId, JourneyId, RunId") => [
        GetJourneyRunExecutionActivityMetrics,
    ],
    context("ApplicationId, JourneyId, RunId") => [GetJourneyRunExecutionMetrics],
    context("ApplicationId, SegmentId") => [
        GetSegment, GetSegmentExportJobs, GetSegmentImportJobs, GetSegmentVersions,
    ],
    context("ApplicationId, SegmentId, Version") => [GetSegmentVersion],
    context("ResourceArn") => [ListTagsForResource],
    context("TemplateName, TemplateType") => [ListTemplateVersions],
    context("NumberValidateRequest") => [PhoneNumberValidate],
    context("ApplicationId, VerifyOTPMessageRequestParameters") => [VerifyOTPMessage],
    defer(PINPOINT_RETIRED) => [GetRecommenderConfiguration, GetRecommenderConfigurations],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "GetApps", "ApplicationsResponse.Item", Id::Arn("Arn"), ("Token", "ApplicationsResponse.NextToken"),
        &["Arn", "Id", "Name"], tags: "tags"),
    Resource {
        bindings: &[("ApplicationId", "GetApps", "Id")],
        ..inventory!(Region "GetApp", "ApplicationResponse", Id::Arn("Arn"), None,
            &["Arn", "Id", "Name"], tags: "tags")
    },
];

define_overlay!("pinpoint", GROUPS, RESOURCES);
