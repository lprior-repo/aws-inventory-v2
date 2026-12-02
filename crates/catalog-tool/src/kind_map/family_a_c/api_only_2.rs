use crate::kind_map::{ApiOnlyMapping, source::api_only_rows};

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::BedrockAsyncInvocation" => "A retained asynchronous Bedrock inference invocation is an execution record, not a model or provisioned-throughput resource; inference is never invoked.",
    "AWS::ApiOnly::BedrockCustomModel" => "Trained Bedrock custom model metadata keyed by modelArn is not a customization job or deployment; no pinned CFN CustomModel resource.",
    "AWS::ApiOnly::BedrockCustomModelDeployment" => "Bedrock custom-model deployment metadata is a serving allocation distinct from the trained model and an Agent; no exact pinned deployment type.",
    "AWS::ApiOnly::BedrockEvaluationJob" => "Bedrock EvaluationJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    "AWS::ApiOnly::BedrockImportedModel" => "Bedrock imported model metadata identifies imported model artifacts, not an import job or a custom model training definition.",
    "AWS::ApiOnly::BedrockMarketplaceModelEndpoint" => "Bedrock Marketplace endpoint registration is distinct from a SageMaker endpoint definition and cannot be relabeled as one.",
    "AWS::ApiOnly::BedrockModelCopyJob" => "Bedrock ModelCopyJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    "AWS::ApiOnly::BedrockModelCustomizationJob" => "Bedrock ModelCustomizationJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    "AWS::ApiOnly::BedrockModelImportJob" => "Bedrock ModelImportJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    "AWS::ApiOnly::BedrockModelInvocationJob" => "Bedrock ModelInvocationJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
    "AWS::ApiOnly::BedrockProvisionedModelThroughput" => "Provisioned Bedrock throughput allocation keyed by provisionedModelArn is distinct from the base model; no matching provisioned-throughput type in the pinned CFN set.",
    "AWS::ApiOnly::BedrockRetrievalInstruction" => "Bedrock retrieval-instruction summaries describe independently identified retrieval configurations, not a KnowledgeBase or Prompt; no matching pinned type.",
    "AWS::ApiOnly::ChatbotChimeWebhookConfiguration" => "Amazon Chime chat webhook configuration metadata keyed by ChatConfigurationArn is not a Slack or Teams channel; no matching Chime webhook type in the pinned CFN set.",
    "AWS::ApiOnly::ChimeAccount" => "An Amazon Chime communications account is not an AWS Organizations account, meeting, or VoiceConnector; no matching pinned Chime account type.",
    "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaInsightsPipelineConfiguration" => "Chime media insights pipeline configuration metadata is an independently identified configuration rather than an executing pipeline; no exact pinned CFN type.",
    "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaPipeline" => "Running Chime media pipeline metadata keyed by MediaPipelineArn is an execution instance, not its configuration; no exact pinned CFN type.",
    "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaPipelineKinesisVideoStreamPool" => "Chime media-pipeline Kinesis video stream pool metadata keyed by PoolArn is a pool allocation, not a Kinesis stream definition; no exact pinned CFN type.",
    "AWS::ApiOnly::ChimeSipRule" => "Chime SDK SIP routing rule metadata keyed by SipRuleId is distinct from a SIP media application; no SIP rule type in the pinned CFN set.",
    "AWS::ApiOnly::ChimeVoiceConnectorGroup" => "Chime SDK Voice Connector group metadata has its own group ARN and is distinct from an individual VoiceConnector; no matching pinned CFN group type.",
    "AWS::ApiOnly::CleanRoomsMLAudienceGenerationJob" => "CleanRoomsML AudienceGenerationJob metadata identifies an already-created asynchronous execution, not a declarative service configuration or underlying data; no job input/output contents are read and no job is started.",
];
