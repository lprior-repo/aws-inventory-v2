use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("gamelift", "ListAliases", "AWS::GameLift::Alias"),
    operation("gamelift", "ListBuilds", "AWS::GameLift::Build"),
    operation(
        "gamelift",
        "DescribeFleetAttributes",
        "AWS::GameLift::Fleet",
    ),
    operation(
        "gamelift",
        "ListGameServerGroups",
        "AWS::GameLift::GameServerGroup",
    ),
    operation("gamelift", "DescribeAlias", "AWS::GameLift::Alias"),
    operation("gamelift", "DescribeBuild", "AWS::GameLift::Build"),
    operation(
        "gameliftstreams",
        "ListApplications",
        "AWS::ApiOnly::GameLiftStreamsApplication",
    ),
    operation(
        "gameliftstreams",
        "ListStreamGroups",
        "AWS::ApiOnly::GameLiftStreamsStreamGroup",
    ),
    operation("glacier", "ListVaults", "AWS::ApiOnly::GlacierVault"),
    operation(
        "global-accelerator",
        "ListAccelerators",
        "AWS::GlobalAccelerator::Accelerator",
    ),
    operation(
        "global-accelerator",
        "ListCrossAccountAttachments",
        "AWS::GlobalAccelerator::CrossAccountAttachment",
    ),
    operation(
        "global-accelerator",
        "ListCustomRoutingAccelerators",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingAccelerator",
    ),
    operation(
        "global-accelerator",
        "DescribeAccelerator",
        "AWS::GlobalAccelerator::Accelerator",
    ),
    operation(
        "global-accelerator",
        "ListListeners",
        "AWS::GlobalAccelerator::Listener",
    ),
    operation(
        "global-accelerator",
        "ListEndpointGroups",
        "AWS::GlobalAccelerator::EndpointGroup",
    ),
    operation(
        "global-accelerator",
        "ListCustomRoutingListeners",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener",
    ),
    operation(
        "global-accelerator",
        "ListCustomRoutingEndpointGroups",
        "AWS::ApiOnly::GlobalAcceleratorCustomRoutingEndpointGroup",
    ),
    operation("glue", "ListCrawlers", "AWS::Glue::Crawler"),
    operation("glue", "ListJobs", "AWS::Glue::Job"),
    operation("glue", "ListRegistries", "AWS::Glue::Registry"),
    operation("glue", "ListSchemas", "AWS::Glue::Schema"),
    operation("glue", "ListWorkflows", "AWS::Glue::Workflow"),
    operation("greengrass", "ListGroups", "AWS::Greengrass::Group"),
    operation(
        "greengrass",
        "ListCoreDefinitions",
        "AWS::Greengrass::CoreDefinition",
    ),
];
