use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::{CfnMapping, OperationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    Glue => [Database, Integration],
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "glue" => {
        Glue::Database => [GetDatabases],
        Glue::Integration => [DescribeIntegrations],
    },
    "global-accelerator" => { ApiOnly::GlobalAcceleratorByoipCidr => [ListByoipCidrs] },
    "greengrass" => { ApiOnly::GreengrassBulkDeployment => [ListBulkDeployments] },
];
