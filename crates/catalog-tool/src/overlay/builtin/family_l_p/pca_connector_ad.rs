use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "pca-connector-ad", &[
    inventory!(Region "ListConnectors", "Connectors", Id::Arn("Arn"), Next,
        &["Arn", "CertificateAuthorityArn", "DirectoryId", "Status"]),
    inventory!(Region "ListDirectoryRegistrations", "DirectoryRegistrations", Id::Arn("Arn"), Next,
        &["Arn", "DirectoryId", "Status"]),
    Resource {
        bindings: &[("ConnectorArn", "ListConnectors", "Arn")],
        ..inventory!(Region "ListTemplates", "Templates", Id::Arn("Arn"), Next,
            &["Arn", "ConnectorArn", "Name", "Status"])
    },
    Resource {
        bindings: &[("TemplateArn", "ListTemplates", "Arn")],
        ..inventory!(Region "ListTemplateGroupAccessControlEntries", "AccessControlEntries", Id::Correlated(&["TemplateArn"], &["GroupSecurityIdentifier"]), Next,
            &["TemplateArn", "GroupSecurityIdentifier", "GroupDisplayName"])
    },
    Resource {
        bindings: &[(
            "DirectoryRegistrationArn",
            "ListDirectoryRegistrations",
            "Arn",
        )],
        ..inventory!(Region "ListServicePrincipalNames", "ServicePrincipalNames", Id::Correlated(&["DirectoryRegistrationArn"], &["ConnectorArn"]), Next,
            &["DirectoryRegistrationArn", "ConnectorArn", "Status"])
    },
];
    deny(DenyReason::Mutating) => [
        CreateConnector, CreateDirectoryRegistration, CreateServicePrincipalName, CreateTemplate,
        CreateTemplateGroupAccessControlEntry, DeleteConnector, DeleteDirectoryRegistration,
        DeleteServicePrincipalName, DeleteTemplate, DeleteTemplateGroupAccessControlEntry,
        TagResource, UntagResource, UpdateTemplate, UpdateTemplateGroupAccessControlEntry,
    ],
    context("ConnectorArn") => [GetConnector],
    context("DirectoryRegistrationArn") => [GetDirectoryRegistration],
    context("DirectoryRegistrationArn, ConnectorArn") => [GetServicePrincipalName],
    context("TemplateArn") => [GetTemplate],
    context("TemplateArn, GroupSecurityIdentifier") => [GetTemplateGroupAccessControlEntry],
    context("ResourceArn") => [ListTagsForResource],
}
