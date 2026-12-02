use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "lakeformation" => {
        "ListResources" => "AWS::LakeFormation::Resource",
        "ListLFTags" => "AWS::LakeFormation::Tag",
        "ListLFTagExpressions" => "AWS::ApiOnly::LakeFormationTagExpression",
    },
    "lambda-core" => {
        "ListNetworkConnectors" => "AWS::Lambda::NetworkConnector",
    },
    "lambda-microvms" => {
        "ListMicrovms" => "AWS::ApiOnly::LambdaMicrovm",
        "ListMicrovmImages" => "AWS::Lambda::MicrovmImage",
    },
    "lambda-web" => {
        "ListWebFunctions" => "AWS::Lambda::WebFunction",
    },
    "launch-wizard" => {
        "ListDeployments" => "AWS::LaunchWizard::Deployment",
    },
    "lex-model-building-service" => {
        "GetBots" => "AWS::ApiOnly::LexV1Bot",
    },
    "lex-models-v2" => {
        "ListBots" => "AWS::Lex::Bot",
    },
    "license-manager-linux-subscriptions" => {
        "ListLinuxSubscriptionInstances" => "AWS::ApiOnly::LinuxSubscriptionInstance",
        "ListLinuxSubscriptions" => "AWS::ApiOnly::LinuxSubscription",
        "ListRegisteredSubscriptionProviders" => "AWS::ApiOnly::LinuxSubscriptionProvider",
    },
    "license-manager-user-subscriptions" => {
        "ListIdentityProviders" => "AWS::ApiOnly::UserSubscriptionIdentityProvider",
        "ListInstances" => "AWS::ApiOnly::UserSubscriptionInstance",
        "ListLicenseServerEndpoints" => "AWS::ApiOnly::UserSubscriptionLicenseServerEndpoint",
    },
    "license-manager" => {
        "ListLicenseConfigurations" => "AWS::LicenseManager::LicenseConfiguration",
        "ListLicenses" => "AWS::LicenseManager::License",
        "ListLicenseManagerReportGenerators" => "AWS::LicenseManager::ReportGenerator",
        "ListLicenseAssetGroups" => "AWS::LicenseManager::LicenseAssetGroup",
    },
];
