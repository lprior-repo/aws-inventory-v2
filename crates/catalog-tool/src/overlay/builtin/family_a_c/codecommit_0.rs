use super::super::{empty, name, path};
use super::support::*;
use crate::overlay::{IdentityField, ItemSelector};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateApprovalRuleTemplateWithRepository",
            deferred_missing_binding(
                &["approvalRuleTemplateName", "repositoryName"],
                "Creates an association between an approval rule template and a specified repository. Then, the next time a pull request is created in the repository where the destination reference (if specified) matches the destination reference…",
            ),
        ),
        (
            "BatchAssociateApprovalRuleTemplateWithRepositories",
            deferred_missing_binding(
                &["approvalRuleTemplateName", "repositoryNames"],
                "Creates an association between an approval rule template and one or more specified repositories.",
            ),
        ),
        (
            "BatchDescribeMergeConflicts",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "destinationCommitSpecifier",
                    "sourceCommitSpecifier",
                    "mergeOption",
                ],
                "Returns information about one or more merge conflicts in the attempted merge of two commit specifiers using the squash or three-way merge strategy.",
            ),
        ),
        (
            "BatchDisassociateApprovalRuleTemplateFromRepositories",
            deferred_missing_binding(
                &["approvalRuleTemplateName", "repositoryNames"],
                "Removes the association between an approval rule template and one or more specified repositories.",
            ),
        ),
        (
            "BatchGetCommits",
            deferred_missing_binding(
                &["commitIds", "repositoryName"],
                "Returns information about the contents of one or more commits in a repository.",
            ),
        ),
        (
            "BatchGetRepositories",
            deferred_missing_binding(
                &["repositoryNames"],
                "Returns information about one or more repositories. The description field for a repository accepts all HTML characters and all valid Unicode characters. Applications that do not HTML-encode the description and display it in a…",
            ),
        ),
        (
            "CreateApprovalRuleTemplate",
            deferred_missing_binding(
                &["approvalRuleTemplateName", "approvalRuleTemplateContent"],
                "Creates a template for approval rules that can then be associated with one or more repositories in your Amazon Web Services account. When you associate a template with a repository, CodeCommit creates an approval rule that…",
            ),
        ),
        (
            "CreateBranch",
            deferred_missing_binding(
                &["repositoryName", "branchName", "commitId"],
                "Creates a branch in a repository and points the branch to a commit. Calling the create branch operation does not set a repository's default branch. To do this, call the update default branch operation.",
            ),
        ),
        (
            "CreateCommit",
            deferred_missing_binding(
                &["repositoryName", "branchName"],
                "Creates a commit for a repository on the tip of a specified branch.",
            ),
        ),
        (
            "CreatePullRequest",
            deferred_missing_binding(
                &["title", "targets"],
                "Creates a pull request in the specified repository.",
            ),
        ),
        (
            "CreatePullRequestApprovalRule",
            deferred_missing_binding(
                &["pullRequestId", "approvalRuleName", "approvalRuleContent"],
                "Creates an approval rule for a pull request.",
            ),
        ),
        (
            "CreateRepository",
            deferred_missing_binding(&["repositoryName"], "Creates a new, empty repository."),
        ),
        (
            "CreateUnreferencedMergeCommit",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "sourceCommitSpecifier",
                    "destinationCommitSpecifier",
                    "mergeOption",
                ],
                "Creates an unreferenced commit that represents the result of merging two branches using a specified merge strategy. This can help you determine the outcome of a potential merge. This API cannot be used with the fast-forward merge…",
            ),
        ),
        (
            "DeleteApprovalRuleTemplate",
            deferred_missing_binding(
                &["approvalRuleTemplateName"],
                "Deletes a specified approval rule template. Deleting a template does not remove approval rules on pull requests already created with the template.",
            ),
        ),
        (
            "DeleteBranch",
            deferred_missing_binding(
                &["repositoryName", "branchName"],
                "Deletes a branch from a repository, unless that branch is the default branch for the repository.",
            ),
        ),
        (
            "DeleteCommentContent",
            deferred_missing_binding(
                &["commentId"],
                "Deletes the content of a comment made on a change, file, or commit in a repository.",
            ),
        ),
        (
            "DeleteFile",
            deferred_missing_binding(
                &["repositoryName", "branchName", "filePath", "parentCommitId"],
                "Deletes a specified file from a specified branch. A commit is created on the branch that contains the revision. The file still exists in the commits earlier to the commit that contains the deletion.",
            ),
        ),
        (
            "DeletePullRequestApprovalRule",
            deferred_missing_binding(
                &["pullRequestId", "approvalRuleName"],
                "Deletes an approval rule from a specified pull request. Approval rules can be deleted from a pull request only if the pull request is open, and if the approval rule was created specifically for a pull request and not generated…",
            ),
        ),
        (
            "DeleteRepository",
            deferred_missing_binding(
                &["repositoryName"],
                "Deletes a repository. If a specified repository was already deleted, a null repository ID is returned. Deleting a repository also deletes all associated objects and metadata. After a repository is deleted, all future push calls…",
            ),
        ),
        (
            "DescribeMergeConflicts",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "destinationCommitSpecifier",
                    "sourceCommitSpecifier",
                    "mergeOption",
                    "filePath",
                ],
                "Returns information about one or more merge conflicts in the attempted merge of two commit specifiers using the squash or three-way merge strategy. If the merge option for the attempted merge is specified as FAST_FORWARD_MERGE,…",
            ),
        ),
        (
            "DescribePullRequestEvents",
            deferred_missing_binding(
                &["pullRequestId"],
                "Returns information about one or more pull request events.",
            ),
        ),
        (
            "DisassociateApprovalRuleTemplateFromRepository",
            deferred_missing_binding(
                &["approvalRuleTemplateName", "repositoryName"],
                "Removes the association between a template and a repository so that approval rules based on the template are not automatically created when pull requests are created in the specified repository. This does not delete any approval…",
            ),
        ),
        (
            "EvaluatePullRequestApprovalRules",
            deferred_missing_binding(
                &["pullRequestId", "revisionId"],
                "Evaluates whether a pull request has met all the conditions specified in its associated approval rules.",
            ),
        ),
        (
            "GetApprovalRuleTemplate",
            deferred_missing_binding(
                &["approvalRuleTemplateName"],
                "Returns information about a specified approval rule template.",
            ),
        ),
        (
            "GetBlob",
            deferred_missing_binding(
                &["repositoryName", "blobId"],
                "Returns the base-64 encoded content of an individual blob in a repository.",
            ),
        ),
        (
            "GetBlobDifferences",
            deferred_missing_binding(
                &["repositoryName", "afterBlobId"],
                "Returns a structured, line-level diff between two blob versions in a repository. The diff is returned as an ordered list of hunks, where each hunk represents a contiguous run of changed lines together with any surrounding…",
            ),
        ),
        (
            "GetBranch",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is branch; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns information about a repository branch, including its name and the last commit ID.",
            ),
        ),
        (
            "GetComment",
            deferred_missing_binding(
                &["commentId"],
                "Returns the content of a comment made on a change, file, or commit in a repository. Reaction counts might include numbers from user identities who were deleted after the reaction was made. For a count of reactions from active…",
            ),
        ),
        (
            "GetCommentReactions",
            deferred_missing_binding(
                &["commentId"],
                "Returns information about reactions to a specified comment ID. Reactions from users who have been deleted will not be included in the count.",
            ),
        ),
        (
            "GetCommentsForComparedCommit",
            deferred_missing_binding(
                &["repositoryName", "afterCommitId"],
                "Returns information about comments made on the comparison between two commits. Reaction counts might include numbers from user identities who were deleted after the reaction was made. For a count of reactions from active…",
            ),
        ),
        (
            "GetCommentsForPullRequest",
            deferred_missing_binding(
                &["pullRequestId"],
                "Returns comments made on a pull request. Reaction counts might include numbers from user identities who were deleted after the reaction was made. For a count of reactions from active identities, use GetCommentReactions.",
            ),
        ),
        (
            "GetCommit",
            deferred_missing_binding(
                &["repositoryName", "commitId"],
                "Returns information about a commit, including commit message and committer information.",
            ),
        ),
        (
            "GetDifferences",
            deferred_missing_binding(
                &["repositoryName", "afterCommitSpecifier"],
                "Returns information about the differences in a valid commit specifier (such as a branch, tag, HEAD, commit ID, or other fully qualified reference). Results can be limited to a specified path. For line-level diff details, pass the…",
            ),
        ),
        (
            "GetFile",
            deferred_missing_binding(
                &["repositoryName", "filePath"],
                "Returns the base-64 encoded contents of a specified file and its metadata.",
            ),
        ),
        (
            "GetFolder",
            deferred_missing_binding(
                &["repositoryName", "folderPath"],
                "Returns the contents of a specified folder in a repository.",
            ),
        ),
        (
            "GetMergeCommit",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "sourceCommitSpecifier",
                    "destinationCommitSpecifier",
                ],
                "Returns information about a specified merge commit.",
            ),
        ),
        (
            "GetMergeConflicts",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "destinationCommitSpecifier",
                    "sourceCommitSpecifier",
                    "mergeOption",
                ],
                "Returns information about merge conflicts between the before and after commit IDs for a pull request in a repository.",
            ),
        ),
        (
            "GetMergeOptions",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "sourceCommitSpecifier",
                    "destinationCommitSpecifier",
                ],
                "Returns information about the merge options available for merging two specified branches. For details about why a merge option is not available, use GetMergeConflicts or DescribeMergeConflicts.",
            ),
        ),
        (
            "GetPullRequest",
            deferred_missing_binding(
                &["pullRequestId"],
                "Gets information about a pull request in a specified repository.",
            ),
        ),
        (
            "GetPullRequestApprovalStates",
            deferred_missing_binding(
                &["pullRequestId", "revisionId"],
                "Gets information about the approval states for a specified pull request. Approval states only apply to pull requests that have one or more approval rules applied to them.",
            ),
        ),
        (
            "GetPullRequestOverrideState",
            deferred_missing_binding(
                &["pullRequestId", "revisionId"],
                "Returns information about whether approval rules have been set aside (overridden) for a pull request, and if so, the Amazon Resource Name (ARN) of the user or identity that overrode the rules and their requirements for the pull…",
            ),
        ),
    ])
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
            "GetRepositoryTriggers",
            deferred_missing_binding(
                &["repositoryName"],
                "Gets information about triggers configured for a repository.",
            ),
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
            "ListAssociatedApprovalRuleTemplatesForRepository",
            deferred_missing_binding(
                &["repositoryName"],
                "Lists all approval rule templates that are associated with a specified repository.",
            ),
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
            "ListFileCommitHistory",
            deferred_missing_binding(
                &["repositoryName", "filePath"],
                "Retrieves a list of commits and changes to a specified file.",
            ),
        ),
        (
            "ListPullRequests",
            deferred_missing_binding(
                &["repositoryName"],
                "Returns a list of pull requests for a specified repository. The return list can be refined by pull request status or pull request author ARN.",
            ),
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
            "ListRepositoriesForApprovalRuleTemplate",
            deferred_missing_binding(
                &["approvalRuleTemplateName"],
                "Lists all repositories associated with the specified approval rule template.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Gets information about Amazon Web Servicestags for a specified Amazon Resource Name (ARN) in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide .",
            ),
        ),
        (
            "MergeBranchesByFastForward",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "sourceCommitSpecifier",
                    "destinationCommitSpecifier",
                ],
                "Merges two branches using the fast-forward merge strategy.",
            ),
        ),
        (
            "MergeBranchesBySquash",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "sourceCommitSpecifier",
                    "destinationCommitSpecifier",
                ],
                "Merges two branches using the squash merge strategy.",
            ),
        ),
        (
            "MergeBranchesByThreeWay",
            deferred_missing_binding(
                &[
                    "repositoryName",
                    "sourceCommitSpecifier",
                    "destinationCommitSpecifier",
                ],
                "Merges two specified branches using the three-way merge strategy.",
            ),
        ),
        (
            "MergePullRequestByFastForward",
            deferred_missing_binding(
                &["pullRequestId", "repositoryName"],
                "Attempts to merge the source commit of a pull request into the specified destination branch for that pull request at the specified commit using the fast-forward merge strategy. If the merge is successful, it closes the pull…",
            ),
        ),
        (
            "MergePullRequestBySquash",
            deferred_missing_binding(
                &["pullRequestId", "repositoryName"],
                "Attempts to merge the source commit of a pull request into the specified destination branch for that pull request at the specified commit using the squash merge strategy. If the merge is successful, it closes the pull request.",
            ),
        ),
        (
            "MergePullRequestByThreeWay",
            deferred_missing_binding(
                &["pullRequestId", "repositoryName"],
                "Attempts to merge the source commit of a pull request into the specified destination branch for that pull request at the specified commit using the three-way merge strategy. If the merge is successful, it closes the pull request.",
            ),
        ),
        (
            "OverridePullRequestApprovalRules",
            deferred_missing_binding(
                &["pullRequestId", "revisionId", "overrideStatus"],
                "Sets aside (overrides) all approval rule requirements for a specified pull request.",
            ),
        ),
        (
            "PostCommentForComparedCommit",
            deferred_missing_binding(
                &["repositoryName", "afterCommitId", "content"],
                "Posts a comment on the comparison between two commits.",
            ),
        ),
        (
            "PostCommentForPullRequest",
            deferred_missing_binding(
                &[
                    "pullRequestId",
                    "repositoryName",
                    "beforeCommitId",
                    "afterCommitId",
                    "content",
                ],
                "Posts a comment on a pull request.",
            ),
        ),
        (
            "PostCommentReply",
            deferred_missing_binding(
                &["inReplyTo", "content"],
                "Posts a comment in reply to an existing comment on a comparison between commits or a pull request.",
            ),
        ),
        (
            "PutCommentReaction",
            deferred_missing_binding(
                &["commentId", "reactionValue"],
                "Adds or updates a reaction to a specified comment for the user whose identity is used to make the request. You can only add or update a reaction for yourself. You cannot add, modify, or delete a reaction for another user.",
            ),
        ),
        (
            "PutFile",
            deferred_missing_binding(
                &["repositoryName", "branchName", "fileContent", "filePath"],
                "Adds or updates a file in a branch in an CodeCommit repository, and generates a commit for the addition in the specified branch.",
            ),
        ),
        (
            "PutRepositoryTriggers",
            deferred_missing_binding(
                &["repositoryName", "triggers"],
                "Replaces all triggers for a repository. Used to create or delete triggers.",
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
            "TestRepositoryTriggers",
            deferred_missing_binding(
                &["repositoryName", "triggers"],
                "Tests the functionality of repository triggers by sending information to the trigger target. If real data is available in the repository, the test sends data from the last commit. If no data is available, sample data is generated.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes tags for a resource in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide .",
            ),
        ),
        (
            "UpdateApprovalRuleTemplateContent",
            deferred_missing_binding(
                &["approvalRuleTemplateName", "newRuleContent"],
                "Updates the content of an approval rule template. You can change the number of required approvals, the membership of the approval rule, and whether an approval pool is defined.",
            ),
        ),
        (
            "UpdateApprovalRuleTemplateDescription",
            deferred_missing_binding(
                &[
                    "approvalRuleTemplateName",
                    "approvalRuleTemplateDescription",
                ],
                "Updates the description for a specified approval rule template.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateApprovalRuleTemplateName",
            deferred_missing_binding(
                &["oldApprovalRuleTemplateName", "newApprovalRuleTemplateName"],
                "Updates the name of a specified approval rule template.",
            ),
        ),
        (
            "UpdateComment",
            deferred_missing_binding(
                &["commentId", "content"],
                "Replaces the contents of a comment.",
            ),
        ),
        (
            "UpdateDefaultBranch",
            deferred_missing_binding(
                &["repositoryName", "defaultBranchName"],
                "Sets or changes the default branch name for the specified repository. If you use this operation to change the default branch name to the current default branch name, a success message is returned even though the default branch…",
            ),
        ),
        (
            "UpdatePullRequestApprovalRuleContent",
            deferred_missing_binding(
                &["pullRequestId", "approvalRuleName", "newRuleContent"],
                "Updates the structure of an approval rule created specifically for a pull request. For example, you can change the number of required approvers and the approval pool for approvers.",
            ),
        ),
        (
            "UpdatePullRequestApprovalState",
            deferred_missing_binding(
                &["pullRequestId", "revisionId", "approvalState"],
                "Updates the state of a user's approval on a pull request. The user is derived from the signed-in account when the request is made.",
            ),
        ),
        (
            "UpdatePullRequestDescription",
            deferred_missing_binding(
                &["pullRequestId", "description"],
                "Replaces the contents of the description of a pull request.",
            ),
        ),
        (
            "UpdatePullRequestStatus",
            deferred_missing_binding(
                &["pullRequestId", "pullRequestStatus"],
                "Updates the status of a pull request.",
            ),
        ),
        (
            "UpdatePullRequestTitle",
            deferred_missing_binding(
                &["pullRequestId", "title"],
                "Replaces the title of a pull request.",
            ),
        ),
        (
            "UpdateRepositoryDescription",
            deferred_missing_binding(
                &["repositoryName"],
                "Sets or changes the comment or description for a repository. The description field for a repository accepts all HTML characters and all valid Unicode characters. Applications that do not HTML-encode the description and display it…",
            ),
        ),
        (
            "UpdateRepositoryEncryptionKey",
            deferred_missing_binding(
                &["repositoryName", "kmsKeyId"],
                "Updates the Key Management Service encryption key used to encrypt and decrypt a CodeCommit repository.",
            ),
        ),
        (
            "UpdateRepositoryName",
            deferred_missing_binding(
                &["oldName", "newName"],
                "Renames a repository. The repository name must be unique across the calling Amazon Web Services account. Repository names are limited to 100 alphanumeric, dash, and underscore characters, and cannot include certain characters.…",
            ),
        ),
    ])
}
