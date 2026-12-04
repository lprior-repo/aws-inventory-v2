use crate::kind_map::{ApiOnlyMapping, source::api_only_rows};

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::ApiGatewayV2Portal" => "API Gateway V2 portal has its own PortalArn; the pinned CFN registry contains PortalProduct, not the distinct portal resource.",
    "AWS::ApiOnly::DiscoveryContinuousExport" => "Application Discovery continuous export metadata identifies an existing export configuration, not an application or server; no pinned continuous-export type.",
    "AWS::ApiOnly::EventsEventSource" => "EventBridge partner event-source metadata keyed by Arn is a source registration rather than an EventBus; no exact pinned CFN event-source type.",
    "AWS::ApiOnly::EventsReplay" => "Retained EventBridge archive replay execution metadata keyed by ReplayName is not an archive or event bus definition; no pinned CFN type.",
    "AWS::ApiOnly::LogsExportTask" => "CloudWatch Logs export-task metadata is a retained export execution, not log events or a log-group definition.",
    "AWS::ApiOnly::LogsImportTask" => "CloudWatch Logs import-task metadata is a retained ingestion execution, not log events or a log-group definition.",
    "AWS::ApiOnly::LogsLookupTable" => "CloudWatch Logs lookup-table metadata keyed by lookupTableArn is not log event content or a log-group resource; no matching pinned CFN lookup-table type.",
    "AWS::ApiOnly::BatchServiceJob" => "AWS Batch service-job summaries describe service-managed job executions with their own serviceJobId, not batch job definitions or the regular Batch job executions in BatchJob; no exact pinned CFN type.",
    "AWS::ApiOnly::ChimeSDKVoicePhoneNumber" => "Chime SDK Voice phone-number metadata keyed by PhoneNumberArn is a voice-service inventory view, not the Chime or SMS voice PhoneNumber resource; no pinned chime-sdk-voice CFN type.",
    "AWS::ApiOnly::ChimeSDKVoiceProfileDomain" => "Chime SDK Voice profile-domain summaries keyed by VoiceProfileDomainArn are not a pinned CFN resource type; no matching chime-sdk-voice CFN type.",
    "AWS::ApiOnly::CloudFormationRegistryType" => "CloudFormation registry type summaries cover resource, module and hook extensions keyed by TypeArn; no single pinned CFN type represents every registry extension kind.",
    "AWS::ApiOnly::CloudFormationRegistryTypeVersion" => "CloudFormation registry type-version summaries cover resource, module and hook extension versions keyed by Arn; the pinned AWS::CloudFormation::ResourceVersion covers resources only.",
    "AWS::ApiOnly::PersonalizeSolutionVersion" => "Personalize solution-version summaries are trained model versions keyed by solutionVersionArn, not the Solution definition; no pinned CFN solution-version type.",
    "AWS::ApiOnly::ConfigRuleEvaluationStatus" => "AWS Config rule evaluation status is runtime evaluation state keyed by ConfigRuleArn, not the ConfigRule definition; no pinned CFN type for evaluation status.",
    "AWS::ApiOnly::ConfigurationRecorderStatus" => "AWS Config configuration-recorder status is recording state keyed by recorder ARN, not the ConfigurationRecorder definition; no pinned CFN type for recorder status.",
    "AWS::ApiOnly::ConformancePackStatus" => "AWS Config conformance-pack status is compliance-run state keyed by ConformancePackArn, not the ConformancePack definition; no pinned CFN type for pack status.",
];
