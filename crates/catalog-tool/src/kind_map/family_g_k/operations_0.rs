use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "gamelift" => {
        "ListAliases" => "AWS::GameLift::Alias",
        "ListBuilds" => "AWS::GameLift::Build",
        "DescribeFleetAttributes" => "AWS::GameLift::Fleet",
        "ListGameServerGroups" => "AWS::GameLift::GameServerGroup",
        "DescribeAlias" => "AWS::GameLift::Alias",
        "DescribeBuild" => "AWS::GameLift::Build",
    },
    "gameliftstreams" => {
        "ListApplications" => "AWS::ApiOnly::GameLiftStreamsApplication",
        "ListStreamGroups" => "AWS::ApiOnly::GameLiftStreamsStreamGroup",
    },
    "glacier" => {
        "ListVaults" => "AWS::ApiOnly::GlacierVault",
    },
    "global-accelerator" => {
        "ListAccelerators" => "AWS::GlobalAccelerator::Accelerator",
        "ListCrossAccountAttachments" => "AWS::GlobalAccelerator::CrossAccountAttachment",
        "ListCustomRoutingAccelerators" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingAccelerator",
        "DescribeAccelerator" => "AWS::GlobalAccelerator::Accelerator",
        "ListListeners" => "AWS::GlobalAccelerator::Listener",
        "ListEndpointGroups" => "AWS::GlobalAccelerator::EndpointGroup",
        "ListCustomRoutingListeners" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener",
        "ListCustomRoutingEndpointGroups" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingEndpointGroup",
    },
    "glue" => {
        "ListCrawlers" => "AWS::Glue::Crawler",
        "ListJobs" => "AWS::Glue::Job",
        "ListRegistries" => "AWS::Glue::Registry",
        "ListSchemas" => "AWS::Glue::Schema",
        "ListWorkflows" => "AWS::Glue::Workflow",
    },
    "greengrass" => {
        "ListGroups" => "AWS::Greengrass::Group",
        "ListCoreDefinitions" => "AWS::Greengrass::CoreDefinition",
    },
];
