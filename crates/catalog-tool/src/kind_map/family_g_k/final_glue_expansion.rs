use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::{CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::Glue::Database"),
    CfnMapping::canonical("AWS::Glue::Integration"),
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "glue" => {
        "GetDatabases" => "AWS::Glue::Database",
        "DescribeIntegrations" => "AWS::Glue::Integration",
    },
    "global-accelerator" => {
        "ListByoipCidrs" => "AWS::ApiOnly::GlobalAcceleratorByoipCidr",
    },
    "greengrass" => {
        "ListBulkDeployments" => "AWS::ApiOnly::GreengrassBulkDeployment",
    },
];
