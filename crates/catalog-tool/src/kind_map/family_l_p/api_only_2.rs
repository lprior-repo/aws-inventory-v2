use crate::kind_map::{ApiOnlyMapping, source::api_only_rows};

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::PartnerSolution" => "PartnerSolution is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::PinpointRecommenderConfiguration" => "PinpointRecommenderConfiguration is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::PinpointSmsVoiceConfigurationSet" => "PinpointSmsVoiceConfigurationSet is the legacy pinpoint-sms-voice (2018-09-05) name-keyed configuration set; it is absent from the pinned 1881 CloudFormation schemas and must not share the ARN-keyed AWS::SMSVOICE::ConfigurationSet identity domain.",
    "AWS::ApiOnly::PollyLexicon" => "PollyLexicon is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::ProtonComponent" => "ProtonComponent is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::ProtonEnvironment" => "ProtonEnvironment is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::ProtonRepository" => "ProtonRepository is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::ProtonService" => "ProtonService is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::ProtonServiceInstance" => "ProtonServiceInstance is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::UserSubscriptionIdentityProvider" => "UserSubscriptionIdentityProvider is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::UserSubscriptionInstance" => "UserSubscriptionInstance is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::UserSubscriptionLicenseServerEndpoint" => "UserSubscriptionLicenseServerEndpoint is a native metadata resource absent from the pinned 1881 CloudFormation schemas; preserve its own stable identity rather than aliasing an unrelated CFN resource.",
    "AWS::ApiOnly::LambdaFunctionEventInvokeConfig" => "Lambda asynchronous event-invoke behavior is a function-qualifier-scoped configuration record, distinct from the Lambda function and absent as a standalone pinned CloudFormation resource.",
    "AWS::ApiOnly::LambdaProvisionedConcurrencyConfig" => "Lambda provisioned concurrency is a function-qualifier-scoped capacity configuration record, distinct from the Lambda function and absent as a standalone pinned CloudFormation resource.",
];
