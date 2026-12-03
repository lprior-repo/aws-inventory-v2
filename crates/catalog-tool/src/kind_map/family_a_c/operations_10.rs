use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "bedrock" => {
        "ListModelCopyJobs" => "AWS::ApiOnly::BedrockModelCopyJob",
        "ListModelCustomizationJobs" => "AWS::ApiOnly::BedrockModelCustomizationJob",
        "ListModelImportJobs" => "AWS::ApiOnly::BedrockModelImportJob",
        "ListModelInvocationJobs" => "AWS::ApiOnly::BedrockModelInvocationJob",
        "ListProvisionedModelThroughputs" => "AWS::ApiOnly::BedrockProvisionedModelThroughput",
    },
    "billing" => {
        "ListBillingViews" => "AWS::Billing::BillingView",
    },
    "billingconductor" => {
        "ListBillingGroups" => "AWS::BillingConductor::BillingGroup",
        "ListCustomLineItems" => "AWS::BillingConductor::CustomLineItem",
        "ListPricingPlans" => "AWS::BillingConductor::PricingPlan",
        "ListPricingRules" => "AWS::BillingConductor::PricingRule",
    },
    "budgets" => {
        "DescribeBudgets" => "AWS::Budgets::Budget",
    },
    "chatbot" => {
        "DescribeChimeWebhookConfigurations" => "AWS::ApiOnly::ChatbotChimeWebhookConfiguration",
        "DescribeSlackChannelConfigurations" => "AWS::Chatbot::SlackChannelConfiguration",
        "ListCustomActions" => "AWS::Chatbot::CustomAction",
        "ListMicrosoftTeamsChannelConfigurations" => "AWS::Chatbot::MicrosoftTeamsChannelConfiguration",
    },
    "chime-sdk-media-pipelines" => {
        "ListMediaInsightsPipelineConfigurations" => "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaInsightsPipelineConfiguration",
        "ListMediaPipelineKinesisVideoStreamPools" => "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaPipelineKinesisVideoStreamPool",
        "ListMediaPipelines" => "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaPipeline",
    },
    "chime-sdk-voice" => {
        "GetSipMediaApplication" => "AWS::Chime::SipMediaApplication",
        "GetSipRule" => "AWS::ApiOnly::ChimeSipRule",
    },
];
