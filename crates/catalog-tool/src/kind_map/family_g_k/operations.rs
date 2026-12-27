use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "iam" => { IAM::Role => [ListRoles, GetRole], IAM::Group => [GetGroup] },
];
