use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "xray" => {
        "GetIndexingRules" => "AWS::ApiOnly::XRayIndexingRule",
        "ListResourcePolicies" => "AWS::XRay::ResourcePolicy",
    },
    "transfer" => {
        "ListUsers" => "AWS::Transfer::User",
        "ListAgreements" => "AWS::Transfer::Agreement",
    },
    "vpc-lattice" => {
        "ListListeners" => "AWS::VpcLattice::Listener",
        "ListServiceNetworkServiceAssociations" => "AWS::VpcLattice::ServiceNetworkServiceAssociation",
        "ListServiceNetworkVpcAssociations" => "AWS::VpcLattice::ServiceNetworkVpcAssociation",
    },
    "verifiedpermissions" => {
        "ListIdentitySources" => "AWS::VerifiedPermissions::IdentitySource",
        "ListPolicyTemplates" => "AWS::VerifiedPermissions::PolicyTemplate",
    },
    "wisdom" => {
        "ListAssistantAssociations" => "AWS::Wisdom::AssistantAssociation",
    },
    "transfer" => {
        "ListHostKeys" => "AWS::Transfer::HostKey",
    },
    "transcribe" => {
        "ListLanguageModels" => "AWS::ApiOnly::TranscribeLanguageModel",
        "ListCallAnalyticsCategories" => "AWS::Transcribe::CallAnalyticsCategory",
    },
    "verifiedpermissions" => {
        "ListPolicies" => "AWS::VerifiedPermissions::Policy",
    },
    "vpc-lattice" => {
        "ListResourceEndpointAssociations" => "AWS::ApiOnly::VpcLatticeResourceEndpointAssociation",
        "ListServiceNetworkVpcEndpointAssociations" => "AWS::ApiOnly::VpcLatticeServiceNetworkVpcEndpointAssociation",
    },
    "workspaces-web" => {
        "ListIdentityProviders" => "AWS::WorkSpacesWeb::IdentityProvider",
    },
    "textract" => {
        "GetAdapter" => "AWS::Textract::Adapter",
        "GetAdapterVersion" => "AWS::ApiOnly::TextractAdapterVersion",
    },
    "timestream-influxdb" => {
        "GetDbBackup" => "AWS::Timestream::InfluxDBBackup",
    },
];
