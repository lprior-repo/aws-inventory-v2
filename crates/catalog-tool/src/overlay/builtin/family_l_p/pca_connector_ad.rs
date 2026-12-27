use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateConnector,
            CreateDirectoryRegistration,
            CreateServicePrincipalName,
            CreateTemplate,
            CreateTemplateGroupAccessControlEntry,
            DeleteConnector,
            DeleteDirectoryRegistration,
            DeleteServicePrincipalName,
            DeleteTemplate,
            DeleteTemplateGroupAccessControlEntry,
            TagResource,
            UntagResource,
            UpdateTemplate,
            UpdateTemplateGroupAccessControlEntry
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetConnector], "ConnectorArn"),
    Group::context(ops![GetDirectoryRegistration], "DirectoryRegistrationArn"),
    Group::context(
        ops![GetServicePrincipalName],
        "DirectoryRegistrationArn, ConnectorArn",
    ),
    Group::context(ops![GetTemplate], "TemplateArn"),
    Group::context(
        ops![GetTemplateGroupAccessControlEntry],
        "TemplateArn, GroupSecurityIdentifier",
    ),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("pca-connector-ad", GROUPS, RESOURCES);
