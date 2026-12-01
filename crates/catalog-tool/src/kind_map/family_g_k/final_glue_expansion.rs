use crate::kind_map::source::operation;
use crate::kind_map::{CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::Glue::Database"),
    CfnMapping::canonical("AWS::Glue::Integration"),
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation("glue", "GetDatabases", "AWS::Glue::Database"),
    operation("glue", "DescribeIntegrations", "AWS::Glue::Integration"),
    operation(
        "global-accelerator",
        "ListByoipCidrs",
        "AWS::ApiOnly::GlobalAcceleratorByoipCidr",
    ),
    operation(
        "greengrass",
        "ListBulkDeployments",
        "AWS::ApiOnly::GreengrassBulkDeployment",
    ),
];
