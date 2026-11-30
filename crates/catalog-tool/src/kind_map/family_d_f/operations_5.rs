use crate::kind_map::OperationMapping;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    OperationMapping {
        service: "eks",
        operation: "DescribeAccessEntry",
        kind: "AWS::EKS::AccessEntry",
    },
    OperationMapping {
        service: "eks",
        operation: "DescribeAddon",
        kind: "AWS::EKS::Addon",
    },
    OperationMapping {
        service: "eks",
        operation: "DescribeFargateProfile",
        kind: "AWS::EKS::FargateProfile",
    },
    OperationMapping {
        service: "eks",
        operation: "DescribeIdentityProviderConfig",
        kind: "AWS::EKS::IdentityProviderConfig",
    },
    OperationMapping {
        service: "eks",
        operation: "DescribeNodegroup",
        kind: "AWS::EKS::Nodegroup",
    },
    OperationMapping {
        service: "eks",
        operation: "ListAssociatedAccessPolicies",
        kind: "AWS::ApiOnly::EKSAssociatedAccessPolicy",
    },
    OperationMapping {
        service: "eks",
        operation: "ListCertificateAuthorities",
        kind: "AWS::ApiOnly::EKSClusterCertificateAuthority",
    },
    OperationMapping {
        service: "elastic-load-balancing-v2",
        operation: "DescribeListenerCertificates",
        kind: "AWS::ElasticLoadBalancingV2::ListenerCertificate",
    },
    OperationMapping {
        service: "elastic-load-balancing-v2",
        operation: "DescribeTrustStoreAssociations",
        kind: "AWS::ApiOnly::ELBv2TrustStoreAssociation",
    },
    OperationMapping {
        service: "elastic-load-balancing-v2",
        operation: "DescribeTrustStoreRevocations",
        kind: "AWS::ElasticLoadBalancingV2::TrustStoreRevocation",
    },
    OperationMapping {
        service: "elb-proxy",
        operation: "ListCertificateAssociations",
        kind: "AWS::ApiOnly::ELBProxyCertificateAssociation",
    },
    OperationMapping {
        service: "elementalinference",
        operation: "ListFeeds",
        kind: "AWS::ApiOnly::ElementalInferenceFeed",
    },
    OperationMapping {
        service: "elementalinference",
        operation: "ListFunctions",
        kind: "AWS::ApiOnly::ElementalInferenceFunction",
    },
    OperationMapping {
        service: "elementalinference",
        operation: "ListQuestionSets",
        kind: "AWS::ApiOnly::ElementalInferenceQuestionSet",
    },
    OperationMapping {
        service: "elementalinference",
        operation: "ListQuestionSetVersions",
        kind: "AWS::ApiOnly::ElementalInferenceQuestionSetVersion",
    },
    OperationMapping {
        service: "elementalinference",
        operation: "ListScheduleActions",
        kind: "AWS::ApiOnly::ElementalInferenceScheduleAction",
    },
    OperationMapping {
        service: "emr-containers",
        operation: "ListVirtualClusters",
        kind: "AWS::EMRContainers::VirtualCluster",
    },
    OperationMapping {
        service: "emr-containers",
        operation: "ListSecurityConfigurations",
        kind: "AWS::ApiOnly::EMRContainersSecurityConfiguration",
    },
    OperationMapping {
        service: "emr-serverless",
        operation: "ListApplications",
        kind: "AWS::EMRServerless::Application",
    },
    OperationMapping {
        service: "emr-serverless",
        operation: "ListJobRunAttempts",
        kind: "AWS::ApiOnly::EMRServerlessJobRunAttempt",
    },
    OperationMapping {
        service: "emr",
        operation: "ListClusters",
        kind: "AWS::EMR::Cluster",
    },
    OperationMapping {
        service: "emr",
        operation: "ListSecurityConfigurations",
        kind: "AWS::EMR::SecurityConfiguration",
    },
    OperationMapping {
        service: "emr",
        operation: "ListInstanceFleets",
        kind: "AWS::EMR::InstanceFleetConfig",
    },
    OperationMapping {
        service: "emr",
        operation: "ListInstanceGroups",
        kind: "AWS::EMR::InstanceGroupConfig",
    },
    OperationMapping {
        service: "emr",
        operation: "ListInstances",
        kind: "AWS::EC2::Instance",
    },
    OperationMapping {
        service: "emr",
        operation: "ListSteps",
        kind: "AWS::EMR::Step",
    },
    OperationMapping {
        service: "emr",
        operation: "ListStudios",
        kind: "AWS::EMR::Studio",
    },
    OperationMapping {
        service: "endusermessaging",
        operation: "ListBrandProfiles",
        kind: "AWS::ApiOnly::EndUserMessagingBrandProfile",
    },
    OperationMapping {
        service: "endusermessaging",
        operation: "ListBrandProfileAttributes",
        kind: "AWS::ApiOnly::EndUserMessagingBrandProfileAttribute",
    },
    OperationMapping {
        service: "endusermessaging",
        operation: "ListRegistrationsFromBrandProfile",
        kind: "AWS::ApiOnly::EndUserMessagingRegistration",
    },
    OperationMapping {
        service: "entityresolution",
        operation: "ListIdMappingWorkflows",
        kind: "AWS::EntityResolution::IdMappingWorkflow",
    },
    OperationMapping {
        service: "entityresolution",
        operation: "ListIdNamespaces",
        kind: "AWS::EntityResolution::IdNamespace",
    },
    OperationMapping {
        service: "entityresolution",
        operation: "ListMatchingWorkflows",
        kind: "AWS::EntityResolution::MatchingWorkflow",
    },
    OperationMapping {
        service: "entityresolution",
        operation: "ListSchemaMappings",
        kind: "AWS::EntityResolution::SchemaMapping",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListApiDestinations",
        kind: "AWS::Events::ApiDestination",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListArchives",
        kind: "AWS::Events::Archive",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListConnections",
        kind: "AWS::Events::Connection",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListEndpoints",
        kind: "AWS::Events::Endpoint",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListEventBuses",
        kind: "AWS::Events::EventBus",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListEventSources",
        kind: "AWS::ApiOnly::EventsEventSource",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListReplays",
        kind: "AWS::ApiOnly::EventsReplay",
    },
    OperationMapping {
        service: "eventbridge",
        operation: "ListRules",
        kind: "AWS::Events::Rule",
    },
];
