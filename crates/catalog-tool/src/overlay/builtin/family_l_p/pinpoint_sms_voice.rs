use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateConfigurationSet,
            CreateConfigurationSetEventDestination,
            DeleteConfigurationSet,
            DeleteConfigurationSetEventDestination,
            SendVoiceMessage,
            UpdateConfigurationSetEventDestination
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetConfigurationSetEventDestinations],
        "ConfigurationSetName",
    ),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListConfigurationSets",
    "ConfigurationSets",
    Id::Key(&["$"]),
    Some(("NextToken", "NextToken")),
    &["$"],
    None,
)];

define_overlay!("pinpoint-sms-voice", GROUPS, RESOURCES);
