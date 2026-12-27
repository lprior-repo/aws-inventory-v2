use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(ops![DeleteSession, PutSession], DenyReason::Mutating),
    Group::deny(ops![GetSession, PostContent, PostText], DenyReason::Content),
];

define_overlay!("lex-runtime-service", GROUPS, &[]);
