use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CopyPackageVersions",
            deferred_missing_binding(
                &[
                    "domain",
                    "sourceRepository",
                    "destinationRepository",
                    "format",
                    "package",
                ],
                "Copies package versions from one repository to another repository in the same domain. You must specify versions or versionRevisions . You cannot specify both.",
            ),
        ),
        (
            "CreatePackageGroup",
            deferred_missing_binding(
                &["domain", "packageGroup"],
                "Creates a package group. For more information about creating package groups, including example CLI commands, see Create a package group in the CodeArtifact User Guide .",
            ),
        ),
        (
            "DeletePackageVersions",
            deferred_missing_binding(
                &["domain", "repository", "format", "package", "versions"],
                "Deletes one or more versions of a package. A deleted package version cannot be restored in your repository. If you want to remove a package version from your repository and be able to restore it later, set its status to Archived…",
            ),
        ),
        (
            "DescribeDomain",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("domain")?,
                        Binding::From {
                            operation: name("ListDomains")?,
                            path: path("name")?,
                        },
                    ),
                    (
                        path("domainOwner")?,
                        Binding::From {
                            operation: name("ListDomains")?,
                            path: path("owner")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "domain",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeRepository",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("domain")?,
                        Binding::From {
                            operation: name("ListRepositories")?,
                            path: path("domainName")?,
                        },
                    ),
                    (
                        path("repository")?,
                        Binding::From {
                            operation: name("ListRepositories")?,
                            path: path("name")?,
                        },
                    ),
                    (
                        path("domainOwner")?,
                        Binding::From {
                            operation: name("ListRepositories")?,
                            path: path("domainOwner")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "repository",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DisposePackageVersions",
            deferred_missing_binding(
                &["domain", "repository", "format", "package", "versions"],
                "Deletes the assets in package versions and sets the package versions' status to Disposed . A disposed package version cannot be restored in your repository because its assets are deleted. To view all disposed package versions in…",
            ),
        ),
        ("GetAuthorizationToken", denied(DenyReason::Secret)),
        (
            "ListAssociatedPackages",
            deferred_missing_binding(
                &["domain", "packageGroup"],
                "Returns a list of packages associated with the requested package group. For information package group association and matching, see Package group definition syntax and matching behavior in the CodeArtifact User Guide .",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDomains",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "domains",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPackageGroups",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("domain")?,
                        Binding::From {
                            operation: name("ListDomains")?,
                            path: path("name")?,
                        },
                    ),
                    (
                        path("domainOwner")?,
                        Binding::From {
                            operation: name("ListDomains")?,
                            path: path("owner")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "packageGroups",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListRepositories",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "repositories",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListSubPackageGroups",
            deferred_missing_binding(
                &["domain", "packageGroup"],
                "Returns a list of direct children of the specified package group. For information package group hierarchy, see Package group definition syntax and matching behavior in the CodeArtifact User Guide .",
            ),
        ),
        (
            "PutDomainPermissionsPolicy",
            deferred_missing_binding(
                &["domain", "policyDocument"],
                "Sets a resource policy on a domain that specifies permissions to access it. When you call PutDomainPermissionsPolicy , the resource policy on the domain is ignored when evaluting permissions. This ensures that the owner of a…",
            ),
        ),
        (
            "PutRepositoryPermissionsPolicy",
            deferred_missing_binding(
                &["domain", "repository", "policyDocument"],
                "Sets the resource policy on a repository that specifies permissions to access it. When you call PutRepositoryPermissionsPolicy , the resource policy on the repository is ignored when evaluting permissions. This ensures that the…",
            ),
        ),
        (
            "UpdatePackageGroup",
            deferred_missing_binding(
                &["domain", "packageGroup"],
                "Updates a package group. This API cannot be used to update a package group's origin configuration or pattern. To update a package group's origin configuration, use UpdatePackageGroupOriginConfiguration .",
            ),
        ),
        (
            "UpdatePackageVersionsStatus",
            deferred_missing_binding(
                &[
                    "domain",
                    "repository",
                    "format",
                    "package",
                    "versions",
                    "targetStatus",
                ],
                "Updates the status of one or more versions of a package. Using UpdatePackageVersionsStatus , you can update the status of package versions to Archived , Published , or Unlisted . To set the status of a package version to Disposed…",
            ),
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateExternalConnection",
    "CreateDomain",
    "CreateRepository",
    "DeleteDomain",
    "DeleteDomainPermissionsPolicy",
    "DeletePackage",
    "DeletePackageGroup",
    "DeleteRepository",
    "DeleteRepositoryPermissionsPolicy",
    "DescribePackage",
    "DescribePackageGroup",
    "DescribePackageVersion",
    "DisassociateExternalConnection",
    "GetAssociatedPackageGroup",
    "GetDomainPermissionsPolicy",
    "GetPackageVersionAsset",
    "GetPackageVersionReadme",
    "GetRepositoryEndpoint",
    "GetRepositoryPermissionsPolicy",
    "ListAllowedRepositoriesForGroup",
    "ListPackageVersionAssets",
    "ListPackageVersionDependencies",
    "ListPackageVersions",
    "ListPackages",
    "ListRepositoriesInDomain",
    "ListTagsForResource",
    "PublishPackageVersion",
    "PutPackageOriginConfiguration",
    "TagResource",
    "UntagResource",
    "UpdatePackageGroupOriginConfiguration",
    "UpdateRepository",
];
