use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [DeleteObject, PutObject],
    deny(DenyReason::Content) => [DescribeObject, GetObject, ListItems],
};

define_overlay!("mediastore-data", GROUPS, &[]);
