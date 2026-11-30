use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "elementalinference",
        "ListFeeds",
        "AWS::ApiOnly::ElementalInferenceFeed",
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
    operation("emr", "ListStudios", "AWS::EMR::Studio"),
    operation(
        "endusermessaging",
        "ListBrandProfiles",
        "AWS::ApiOnly::EndUserMessagingBrandProfile",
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
