use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateConnector",
            "CreateDirectoryRegistration",
            "CreateServicePrincipalName",
            "CreateTemplate",
            "CreateTemplateGroupAccessControlEntry",
            "DeleteConnector",
            "DeleteDirectoryRegistration",
            "DeleteServicePrincipalName",
            "DeleteTemplate",
            "DeleteTemplateGroupAccessControlEntry",
            "TagResource",
            "UntagResource",
            "UpdateTemplate",
            "UpdateTemplateGroupAccessControlEntry",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetConnector"], "ConnectorArn"),
    Group::context(&["GetDirectoryRegistration"], "DirectoryRegistrationArn"),
    Group::context(
        &["GetServicePrincipalName"],
        "DirectoryRegistrationArn, ConnectorArn",
    ),
    Group::context(&["GetTemplate"], "TemplateArn"),
    Group::context(
        &["GetTemplateGroupAccessControlEntry"],
        "TemplateArn, GroupSecurityIdentifier",
    ),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListConnectors",
        "Connectors",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "CertificateAuthorityArn", "DirectoryId", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "ListDirectoryRegistrations",
        "DirectoryRegistrations",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "DirectoryId", "Status"],
        None,
    ),
    Resource {
        bindings: &[("ConnectorArn", "ListConnectors", "Arn")],
        ..Resource::regional_inventory(
            "ListTemplates",
            "Templates",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "ConnectorArn", "Name", "Status"],
            None,
        )
    },
    Resource {
        bindings: &[("TemplateArn", "ListTemplates", "Arn")],
        ..Resource::regional_inventory(
            "ListTemplateGroupAccessControlEntries",
            "AccessControlEntries",
            Id::Correlated(&["TemplateArn"], &["GroupSecurityIdentifier"]),
            Some(("NextToken", "NextToken")),
            &["TemplateArn", "GroupSecurityIdentifier", "GroupDisplayName"],
            None,
        )
    },
    Resource {
        bindings: &[(
            "DirectoryRegistrationArn",
            "ListDirectoryRegistrations",
            "Arn",
        )],
        ..Resource::regional_inventory(
            "ListServicePrincipalNames",
            "ServicePrincipalNames",
            Id::Correlated(&["DirectoryRegistrationArn"], &["ConnectorArn"]),
            Some(("NextToken", "NextToken")),
            &["DirectoryRegistrationArn", "ConnectorArn", "Status"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pca-connector-ad", GROUPS, RESOURCES)
}
