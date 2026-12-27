use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(ops![DeleteObject, PutObject], DenyReason::Mutating),
    Group::deny(
        ops![DescribeObject, GetObject, ListItems],
        DenyReason::Content,
    ),
];

define_overlay!("mediastore-data", GROUPS, &[]);
