use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateConfigurationSet",
            "CreateConfigurationSetEventDestination",
            "DeleteConfigurationSet",
            "DeleteConfigurationSetEventDestination",
            "SendVoiceMessage",
            "UpdateConfigurationSetEventDestination",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetConfigurationSetEventDestinations"],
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pinpoint-sms-voice", GROUPS, RESOURCES)
}
