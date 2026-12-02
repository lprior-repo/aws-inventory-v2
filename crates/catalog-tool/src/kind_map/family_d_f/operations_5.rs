use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "eks" => {
        "DescribeAccessEntry" => "AWS::EKS::AccessEntry",
        "DescribeAddon" => "AWS::EKS::Addon",
        "DescribeFargateProfile" => "AWS::EKS::FargateProfile",
        "DescribeIdentityProviderConfig" => "AWS::EKS::IdentityProviderConfig",
        "DescribeNodegroup" => "AWS::EKS::Nodegroup",
        "ListAssociatedAccessPolicies" => "AWS::ApiOnly::EKSAssociatedAccessPolicy",
        "ListCertificateAuthorities" => "AWS::ApiOnly::EKSClusterCertificateAuthority",
    },
    "elastic-load-balancing-v2" => {
        "DescribeListenerCertificates" => "AWS::ElasticLoadBalancingV2::ListenerCertificate",
        "DescribeTrustStoreAssociations" => "AWS::ApiOnly::ELBv2TrustStoreAssociation",
        "DescribeTrustStoreRevocations" => "AWS::ElasticLoadBalancingV2::TrustStoreRevocation",
    },
    "elementalinference" => {
        "ListFeeds" => "AWS::ApiOnly::ElementalInferenceFeed",
        "ListFunctions" => "AWS::ApiOnly::ElementalInferenceFunction",
        "ListQuestionSets" => "AWS::ApiOnly::ElementalInferenceQuestionSet",
        "ListQuestionSetVersions" => "AWS::ApiOnly::ElementalInferenceQuestionSetVersion",
        "ListScheduleActions" => "AWS::ApiOnly::ElementalInferenceScheduleAction",
    },
    "emr-containers" => {
        "ListVirtualClusters" => "AWS::EMRContainers::VirtualCluster",
        "ListSecurityConfigurations" => "AWS::ApiOnly::EMRContainersSecurityConfiguration",
    },
    "emr-serverless" => {
        "ListApplications" => "AWS::EMRServerless::Application",
    },
    "emr" => {
        "ListClusters" => "AWS::EMR::Cluster",
        "ListSecurityConfigurations" => "AWS::EMR::SecurityConfiguration",
        "ListInstanceFleets" => "AWS::EMR::InstanceFleetConfig",
        "ListInstanceGroups" => "AWS::EMR::InstanceGroupConfig",
        "ListInstances" => "AWS::EC2::Instance",
        "ListSteps" => "AWS::EMR::Step",
        "ListStudios" => "AWS::EMR::Studio",
    },
    "endusermessaging" => {
        "ListBrandProfiles" => "AWS::ApiOnly::EndUserMessagingBrandProfile",
        "ListBrandProfileAttributes" => "AWS::ApiOnly::EndUserMessagingBrandProfileAttribute",
        "ListRegistrationsFromBrandProfile" => "AWS::ApiOnly::EndUserMessagingRegistration",
    },
    "entityresolution" => {
        "ListIdMappingWorkflows" => "AWS::EntityResolution::IdMappingWorkflow",
        "ListIdNamespaces" => "AWS::EntityResolution::IdNamespace",
        "ListMatchingWorkflows" => "AWS::EntityResolution::MatchingWorkflow",
        "ListSchemaMappings" => "AWS::EntityResolution::SchemaMapping",
    },
    "eventbridge" => {
        "ListApiDestinations" => "AWS::Events::ApiDestination",
        "ListArchives" => "AWS::Events::Archive",
        "ListConnections" => "AWS::Events::Connection",
        "ListEndpoints" => "AWS::Events::Endpoint",
        "ListEventBuses" => "AWS::Events::EventBus",
        "ListEventSources" => "AWS::ApiOnly::EventsEventSource",
        "ListReplays" => "AWS::ApiOnly::EventsReplay",
        "ListRules" => "AWS::Events::Rule",
    },
];
