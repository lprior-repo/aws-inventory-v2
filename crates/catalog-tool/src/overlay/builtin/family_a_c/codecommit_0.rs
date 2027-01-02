use super::super::empty;
use crate::overlay::ItemSelector;

service_policy! { "codecommit";
    calls plans [
        ("GetBranch", deferred("No safe resource collection plan is approved for this modeled operation. Its output is branch; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns information about a repository branch, including its name and the last commit ID.")),
        ("GetRepository", key_query_cursor("repositoryMetadata", &["repositoryId"], Paginator::None, &["repositoryId"], &key_query_options(None, &Some(("repositoryName", "ListRepositories", "repositoryName"))))?),
        key_listing("ListApprovalRuleTemplates", "approvalRuleTemplateNames", "$", "nextToken")?,
        ("ListBranches", OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("branches")?),
                bind: from_binding("repositoryName", "ListRepositories", "repositoryName")?,
                identity: Some(correlated(&["repositoryName"], &["$"])?),
                ..empty()
            }),
        key_listing("ListRepositories", "repositories", "repositoryId", "nextToken")?,
    ]
    review {
        "ListTagsForResource" => Requires(&["resourceArn"], "Gets information about Amazon Web Servicestags for a specified Amazon Resource Name (ARN) in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide ."),
        "TagResource" => Requires(&["resourceArn", "tags"], "Adds or updates tags for a resource in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide ."),
        "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Removes tags for a resource in CodeCommit. For a list of valid resources in CodeCommit, see CodeCommit Resources and Operations in the CodeCommit User Guide ."),
    }
    model [
        AssociateApprovalRuleTemplateWithRepository, BatchAssociateApprovalRuleTemplateWithRepositories,
        BatchDescribeMergeConflicts, BatchDisassociateApprovalRuleTemplateFromRepositories,
        BatchGetCommits, BatchGetRepositories, CreateApprovalRuleTemplate, CreateBranch, CreateCommit,
        CreatePullRequest, CreatePullRequestApprovalRule, CreateRepository,
        CreateUnreferencedMergeCommit, DeleteApprovalRuleTemplate, DeleteBranch, DeleteCommentContent,
        DeleteFile, DeletePullRequestApprovalRule, DeleteRepository, DescribeMergeConflicts,
        DescribePullRequestEvents, DisassociateApprovalRuleTemplateFromRepository,
        EvaluatePullRequestApprovalRules, GetApprovalRuleTemplate, GetBlob, GetBlobDifferences,
        GetComment, GetCommentReactions, GetCommentsForComparedCommit, GetCommentsForPullRequest,
        GetCommit, GetDifferences, GetFile, GetFolder, GetMergeCommit, GetMergeConflicts,
        GetMergeOptions, GetPullRequest, GetPullRequestApprovalStates, GetPullRequestOverrideState,
        GetRepositoryTriggers, ListAssociatedApprovalRuleTemplatesForRepository, ListFileCommitHistory,
        ListPullRequests, ListRepositoriesForApprovalRuleTemplate, MergeBranchesByFastForward,
        MergeBranchesBySquash, MergeBranchesByThreeWay, MergePullRequestByFastForward,
        MergePullRequestBySquash, MergePullRequestByThreeWay, OverridePullRequestApprovalRules,
        PostCommentForComparedCommit, PostCommentForPullRequest, PostCommentReply, PutCommentReaction,
        PutFile, PutRepositoryTriggers, TestRepositoryTriggers, UpdateApprovalRuleTemplateContent,
        UpdateApprovalRuleTemplateDescription, UpdateApprovalRuleTemplateName, UpdateComment,
        UpdateDefaultBranch, UpdatePullRequestApprovalRuleContent, UpdatePullRequestApprovalState,
        UpdatePullRequestDescription, UpdatePullRequestStatus, UpdatePullRequestTitle,
        UpdateRepositoryDescription, UpdateRepositoryEncryptionKey, UpdateRepositoryName,
    ]
}
