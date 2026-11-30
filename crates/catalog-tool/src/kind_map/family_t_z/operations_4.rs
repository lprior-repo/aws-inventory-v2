use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("xray", "GetIndexingRules", "AWS::ApiOnly::XRayIndexingRule"),
    operation("xray", "ListResourcePolicies", "AWS::XRay::ResourcePolicy"),
    operation("transfer", "ListUsers", "AWS::Transfer::User"),
    operation("transfer", "ListAgreements", "AWS::Transfer::Agreement"),
    operation("vpc-lattice", "ListListeners", "AWS::VpcLattice::Listener"),
    operation(
        "vpc-lattice",
        "ListServiceNetworkServiceAssociations",
        "AWS::VpcLattice::ServiceNetworkServiceAssociation",
    ),
    operation(
        "vpc-lattice",
        "ListServiceNetworkVpcAssociations",
        "AWS::VpcLattice::ServiceNetworkVpcAssociation",
    ),
    operation(
        "verifiedpermissions",
        "ListIdentitySources",
        "AWS::VerifiedPermissions::IdentitySource",
    ),
    operation(
        "verifiedpermissions",
        "ListPolicyTemplates",
        "AWS::VerifiedPermissions::PolicyTemplate",
    ),
    operation(
        "wisdom",
        "ListAssistantAssociations",
        "AWS::Wisdom::AssistantAssociation",
    ),
    operation("transfer", "ListHostKeys", "AWS::Transfer::HostKey"),
    operation(
        "transcribe",
        "ListLanguageModels",
        "AWS::ApiOnly::TranscribeLanguageModel",
    ),
    operation(
        "transcribe",
        "ListCallAnalyticsCategories",
        "AWS::Transcribe::CallAnalyticsCategory",
    ),
    operation(
        "verifiedpermissions",
        "ListPolicies",
        "AWS::VerifiedPermissions::Policy",
    ),
    operation(
        "vpc-lattice",
        "ListResourceEndpointAssociations",
        "AWS::ApiOnly::VpcLatticeResourceEndpointAssociation",
    ),
    operation(
        "vpc-lattice",
        "ListServiceNetworkVpcEndpointAssociations",
        "AWS::ApiOnly::VpcLatticeServiceNetworkVpcEndpointAssociation",
    ),
    operation(
        "workspaces-web",
        "ListIdentityProviders",
        "AWS::WorkSpacesWeb::IdentityProvider",
    ),
    operation("textract", "GetAdapter", "AWS::Textract::Adapter"),
    operation(
        "textract",
        "GetAdapterVersion",
        "AWS::ApiOnly::TextractAdapterVersion",
    ),
    operation(
        "timestream-influxdb",
        "GetDbBackup",
        "AWS::Timestream::InfluxDBBackup",
    ),
];
