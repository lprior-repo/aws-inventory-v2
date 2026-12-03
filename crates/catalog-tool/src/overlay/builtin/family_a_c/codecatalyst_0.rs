use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    let entries = [
        (
            "CreateAccessToken",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Creates a personal access token (PAT) for the current user. A personal access token (PAT) is similar to a password. It is associated with your user identity for use across all spaces and projects in Amazon CodeCatalyst. You use…",
        ),
        (
            "CreateDevEnvironment",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Creates a Dev Environment in Amazon CodeCatalyst, a cloud-based development environment that you can use to quickly work on the code stored in the source repositories of your project. When created in the Amazon CodeCatalyst…",
        ),
        (
            "CreateProject",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Creates a project in a specified space.",
        ),
        (
            "CreateSourceRepository",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Creates an empty Git-based source repository in a specified project. The repository is created with an initial empty commit with a default branch named main .",
        ),
        (
            "CreateSourceRepositoryBranch",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Creates a branch in a specified source repository in Amazon CodeCatalyst. This API only creates a branch in a source repository hosted in Amazon CodeCatalyst. You cannot use this API to create a branch in a linked repository.",
        ),
        (
            "DeleteAccessToken",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Deletes a specified personal access token (PAT). A personal access token can only be deleted by the user who created it.",
        ),
        (
            "DeleteDevEnvironment",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Deletes a Dev Environment.",
        ),
        (
            "DeleteProject",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Deletes a project in a space.",
        ),
        (
            "DeleteSourceRepository",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Deletes a source repository in Amazon CodeCatalyst. You cannot use this API to delete a linked repository. It can only be used to delete a Amazon CodeCatalyst source repository.",
        ),
        (
            "DeleteSpace",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Deletes a space. Deleting a space cannot be undone. Additionally, since space names must be unique across Amazon CodeCatalyst, you cannot reuse names of deleted spaces.",
        ),
        (
            "GetDevEnvironment",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about a Dev Environment for a source repository in a project. Dev Environments are specific to the user who creates them.",
        ),
        (
            "GetProject",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about a project.",
        ),
        (
            "GetSourceRepository",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about a source repository.",
        ),
        (
            "GetSourceRepositoryCloneUrls",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about the URLs that can be used with a Git client to clone a source repository.",
        ),
        (
            "GetSpace",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about an space.",
        ),
        (
            "GetSubscription",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about the Amazon Web Services account used for billing purposes and the billing plan for the space.",
        ),
        (
            "GetUserDetails",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about a user.",
        ),
        (
            "GetWorkflow",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about a workflow.",
        ),
        (
            "GetWorkflowRun",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Returns information about a specified run of a workflow.",
        ),
        (
            "ListAccessTokens",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Lists all personal access tokens (PATs) associated with the user who calls the API. You can only list PATs associated with your Amazon Web Services Builder ID.",
        ),
        (
            "ListDevEnvironmentSessions",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of active sessions for a Dev Environment in a project.",
        ),
        (
            "ListDevEnvironments",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of Dev Environments in a project.",
        ),
        (
            "ListEventLogs",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of events that occurred during a specific time in a space. You can use these events to audit user and system activity in a space. For more information, see Monitoring in the Amazon CodeCatalyst User Guide .…",
        ),
        (
            "ListProjects",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of projects.",
        ),
        (
            "ListSourceRepositories",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of source repositories in a project.",
        ),
        (
            "ListSourceRepositoryBranches",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of branches in a specified source repository.",
        ),
        (
            "ListSpaces",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of spaces.",
        ),
        (
            "ListWorkflowRuns",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of workflow runs of a specified workflow.",
        ),
        (
            "ListWorkflows",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Retrieves a list of workflows in a specified project.",
        ),
        (
            "StartDevEnvironment",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Starts a specified Dev Environment and puts it into an active state.",
        ),
        (
            "StartDevEnvironmentSession",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Starts a session for a specified Dev Environment.",
        ),
        (
            "StartWorkflowRun",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Begins a run of a specified workflow.",
        ),
        (
            "StopDevEnvironment",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Pauses a specified Dev Environment and places it in a non-running state. Stopped Dev Environments do not consume compute minutes.",
        ),
        (
            "StopDevEnvironmentSession",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Stops a session for a specified Dev Environment.",
        ),
        (
            "UpdateDevEnvironment",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Changes one or more values for a Dev Environment. Updating certain values of the Dev Environment will cause a restart.",
        ),
        (
            "UpdateProject",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Changes one or more values for a project.",
        ),
        (
            "UpdateSpace",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Changes one or more values for a space.",
        ),
        (
            "VerifySession",
            "CodeCatalyst requires AWS Builder ID bearer authentication and a space/project context; the current SigV4 inventory runtime has no reviewed bearer-auth credential source. Model: Verifies whether the calling user has a valid Amazon CodeCatalyst login and session. If successful, this returns the ID of the user in Amazon CodeCatalyst.",
        ),
    ];
    Ok(entries
        .into_iter()
        .map(|(operation, reason)| (operation, deferred(reason)))
        .collect())
}
