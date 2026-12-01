use super::super::{empty, name, path};
use super::support::*;
use crate::overlay::{IdentityField, ItemSelector};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "GetBranch",
        deferred(
            "No safe resource collection plan is approved for this modeled operation. Its output is branch; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns information about a repository branch, including its name and the last commit ID.",
        ),
    )])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetRepository",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("repositoryName")?,
                    Binding::From {
                        operation: name("ListRepositories")?,
                        path: path("repositoryName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("repositoryId")?],
                ..read(
                    "repositoryMetadata",
                    Identity::Key(vec![path("repositoryId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListApprovalRuleTemplates",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "approvalRuleTemplateNames",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListBranches",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("branches")?),
                bind: [(
                    path("repositoryName")?,
                    Binding::From {
                        operation: name("ListRepositories")?,
                        path: path("repositoryName")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("repositoryName")?),
                    IdentityField::Selected(path("$")?),
                ])),
                ..empty()
            },
        ),
        (
            "ListRepositories",
            OperationOverlay {
                queryable: vec![path("repositoryId")?],
                ..read(
                    "repositories",
                    Identity::Key(vec![path("repositoryId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Gets information about Amazon Web Servicestags for a specified Amazon Resource Name (ARN) in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide .",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds or updates tags for a resource in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide .",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes tags for a resource in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide .",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateApprovalRuleTemplateWithRepository",
    "BatchAssociateApprovalRuleTemplateWithRepositories",
    "BatchDescribeMergeConflicts",
    "BatchDisassociateApprovalRuleTemplateFromRepositories",
    "BatchGetCommits",
    "BatchGetRepositories",
    "CreateApprovalRuleTemplate",
    "CreateBranch",
    "CreateCommit",
    "CreatePullRequest",
    "CreatePullRequestApprovalRule",
    "CreateRepository",
    "CreateUnreferencedMergeCommit",
    "DeleteApprovalRuleTemplate",
    "DeleteBranch",
    "DeleteCommentContent",
    "DeleteFile",
    "DeletePullRequestApprovalRule",
    "DeleteRepository",
    "DescribeMergeConflicts",
    "DescribePullRequestEvents",
    "DisassociateApprovalRuleTemplateFromRepository",
    "EvaluatePullRequestApprovalRules",
    "GetApprovalRuleTemplate",
    "GetBlob",
    "GetBlobDifferences",
    "GetComment",
    "GetCommentReactions",
    "GetCommentsForComparedCommit",
    "GetCommentsForPullRequest",
    "GetCommit",
    "GetDifferences",
    "GetFile",
    "GetFolder",
    "GetMergeCommit",
    "GetMergeConflicts",
    "GetMergeOptions",
    "GetPullRequest",
    "GetPullRequestApprovalStates",
    "GetPullRequestOverrideState",
    "GetRepositoryTriggers",
    "ListAssociatedApprovalRuleTemplatesForRepository",
    "ListFileCommitHistory",
    "ListPullRequests",
    "ListRepositoriesForApprovalRuleTemplate",
    "MergeBranchesByFastForward",
    "MergeBranchesBySquash",
    "MergeBranchesByThreeWay",
    "MergePullRequestByFastForward",
    "MergePullRequestBySquash",
    "MergePullRequestByThreeWay",
    "OverridePullRequestApprovalRules",
    "PostCommentForComparedCommit",
    "PostCommentForPullRequest",
    "PostCommentReply",
    "PutCommentReaction",
    "PutFile",
    "PutRepositoryTriggers",
    "TestRepositoryTriggers",
    "UpdateApprovalRuleTemplateContent",
    "UpdateApprovalRuleTemplateDescription",
    "UpdateApprovalRuleTemplateName",
    "UpdateComment",
    "UpdateDefaultBranch",
    "UpdatePullRequestApprovalRuleContent",
    "UpdatePullRequestApprovalState",
    "UpdatePullRequestDescription",
    "UpdatePullRequestStatus",
    "UpdatePullRequestTitle",
    "UpdateRepositoryDescription",
    "UpdateRepositoryEncryptionKey",
    "UpdateRepositoryName",
];
