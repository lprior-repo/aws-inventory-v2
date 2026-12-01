use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("eks", "DescribeAccessEntry", "AWS::EKS::AccessEntry"),
    operation("eks", "DescribeAddon", "AWS::EKS::Addon"),
    operation("eks", "DescribeFargateProfile", "AWS::EKS::FargateProfile"),
    operation(
        "eks",
        "DescribeIdentityProviderConfig",
        "AWS::EKS::IdentityProviderConfig",
    ),
    operation("eks", "DescribeNodegroup", "AWS::EKS::Nodegroup"),
    operation(
        "eks",
        "ListAssociatedAccessPolicies",
        "AWS::ApiOnly::EKSAssociatedAccessPolicy",
    ),
    operation(
        "eks",
        "ListCertificateAuthorities",
        "AWS::ApiOnly::EKSClusterCertificateAuthority",
    ),
    operation(
        "elastic-load-balancing-v2",
        "DescribeListenerCertificates",
        "AWS::ElasticLoadBalancingV2::ListenerCertificate",
    ),
    operation(
        "elastic-load-balancing-v2",
        "DescribeTrustStoreAssociations",
        "AWS::ApiOnly::ELBv2TrustStoreAssociation",
    ),
    operation(
        "elastic-load-balancing-v2",
        "DescribeTrustStoreRevocations",
        "AWS::ElasticLoadBalancingV2::TrustStoreRevocation",
    ),
    operation(
        "elementalinference",
        "ListFeeds",
        "AWS::ApiOnly::ElementalInferenceFeed",
    ),
    operation(
        "elementalinference",
        "ListFunctions",
        "AWS::ApiOnly::ElementalInferenceFunction",
    ),
    operation(
        "elementalinference",
        "ListQuestionSets",
        "AWS::ApiOnly::ElementalInferenceQuestionSet",
    ),
    operation(
        "elementalinference",
        "ListQuestionSetVersions",
        "AWS::ApiOnly::ElementalInferenceQuestionSetVersion",
    ),
    operation(
        "elementalinference",
        "ListScheduleActions",
        "AWS::ApiOnly::ElementalInferenceScheduleAction",
    ),
    operation(
        "emr-containers",
        "ListVirtualClusters",
        "AWS::EMRContainers::VirtualCluster",
    ),
    operation(
        "emr-containers",
        "ListSecurityConfigurations",
        "AWS::ApiOnly::EMRContainersSecurityConfiguration",
    ),
    operation(
        "emr-serverless",
        "ListApplications",
        "AWS::EMRServerless::Application",
    ),
    operation("emr", "ListClusters", "AWS::EMR::Cluster"),
    operation(
        "emr",
        "ListSecurityConfigurations",
        "AWS::EMR::SecurityConfiguration",
    ),
    operation("emr", "ListInstanceFleets", "AWS::EMR::InstanceFleetConfig"),
    operation("emr", "ListInstanceGroups", "AWS::EMR::InstanceGroupConfig"),
    operation("emr", "ListInstances", "AWS::EC2::Instance"),
    operation("emr", "ListSteps", "AWS::EMR::Step"),
    operation("emr", "ListStudios", "AWS::EMR::Studio"),
    operation(
        "endusermessaging",
        "ListBrandProfiles",
        "AWS::ApiOnly::EndUserMessagingBrandProfile",
    ),
    operation(
        "endusermessaging",
        "ListBrandProfileAttributes",
        "AWS::ApiOnly::EndUserMessagingBrandProfileAttribute",
    ),
    operation(
        "endusermessaging",
        "ListRegistrationsFromBrandProfile",
        "AWS::ApiOnly::EndUserMessagingRegistration",
    ),
    operation(
        "entityresolution",
        "ListIdMappingWorkflows",
        "AWS::EntityResolution::IdMappingWorkflow",
    ),
    operation(
        "entityresolution",
        "ListIdNamespaces",
        "AWS::EntityResolution::IdNamespace",
    ),
    operation(
        "entityresolution",
        "ListMatchingWorkflows",
        "AWS::EntityResolution::MatchingWorkflow",
    ),
    operation(
        "entityresolution",
        "ListSchemaMappings",
        "AWS::EntityResolution::SchemaMapping",
    ),
    operation(
        "eventbridge",
        "ListApiDestinations",
        "AWS::Events::ApiDestination",
    ),
    operation("eventbridge", "ListArchives", "AWS::Events::Archive"),
    operation("eventbridge", "ListConnections", "AWS::Events::Connection"),
    operation("eventbridge", "ListEndpoints", "AWS::Events::Endpoint"),
    operation("eventbridge", "ListEventBuses", "AWS::Events::EventBus"),
    operation(
        "eventbridge",
        "ListEventSources",
        "AWS::ApiOnly::EventsEventSource",
    ),
    operation("eventbridge", "ListReplays", "AWS::ApiOnly::EventsReplay"),
    operation("eventbridge", "ListRules", "AWS::Events::Rule"),
];
