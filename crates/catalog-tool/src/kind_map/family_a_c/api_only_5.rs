use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendMedicalPHIDetectionJob",
        reason: "ComprehendMedical PHIDetectionJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendMedicalRxNormInferenceJob",
        reason: "ComprehendMedical RxNormInferenceJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendMedicalSNOMEDCTInferenceJob",
        reason: "ComprehendMedical SNOMEDCTInferenceJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendPiiEntitiesDetectionJob",
        reason: "Comprehend PiiEntitiesDetectionJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendSentimentDetectionJob",
        reason: "Comprehend SentimentDetectionJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendTargetedSentimentDetectionJob",
        reason: "Comprehend TargetedSentimentDetectionJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComprehendTopicsDetectionJob",
        reason: "Comprehend TopicsDetectionJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComputeOptimizerAutomationAutomationEvent",
        reason: "Compute Optimizer Automation event metadata describes an existing action execution, not its automation rule or the affected AWS resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComputeOptimizerAutomationAutomationRule",
        reason: "Compute Optimizer Automation rule summaries describe optimization action policy, not AutoScaling scaling rules or EventBridge rules; no exact pinned type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ComputeOptimizerRecommendationExportJob",
        reason: "Compute Optimizer export job metadata identifies an existing recommendation-export execution, not an optimization recommendation or EC2 resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ConfigConnector",
        reason: "AWS Config connector summaries identify external configuration integrations, not configuration recorders or delivery channels; no exact pinned connector type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ConfigResourceEvaluation",
        reason: "An AWS Config proactive resource-evaluation ID identifies an existing compliance evaluation, not the evaluated resource or ConfigRule definition.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ConfigRetentionConfiguration",
        reason: "AWS Config retention configuration identified by Name controls recording-data retention and is not a recorder or delivery channel; no matching pinned CFN retention type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ConnectHealthDomain",
        reason: "Connect Health domain summaries identify a health-domain namespace, not Connect Customer instances or Cases domains; no exact pinned health-domain type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ConnectHealthDataset",
        reason: "Connect Health dataset summaries identify a health-domain dataset namespace, not a Connect Customer instance or patient content; no exact pinned CFN dataset type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ContinuumCollector",
        reason: "Continuum collector summaries identify discovery collectors rather than discovered cloud resources; no exact pinned Continuum collector type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ContinuumEnvironment",
        reason: "Continuum environment summaries are discovery environment registrations, not Cloud9/AppStream environments; no exact pinned Continuum environment type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ContinuumIntegration",
        reason: "Continuum integration summaries identify discovery-source integrations, not AppIntegrations resources; no exact pinned Continuum integration type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ControlTowerControlOperation",
        reason: "A Control Tower control-operation identifier describes a retained enable/disable execution, not the EnabledControl resource definition.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ControlTowerLandingZoneOperation",
        reason: "A Control Tower landing-zone operation identifier describes a retained lifecycle execution, not the LandingZone resource definition.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::DiscoveryAgent",
        reason: "Application Discovery installed agent registration and health metadata is not a discovered server or application resource; no pinned agent type.",
    },
];
