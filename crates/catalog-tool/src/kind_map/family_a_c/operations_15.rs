use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "codebuild" => {
        "ListProjects" => "AWS::CodeBuild::Project",
        "ListReportGroups" => "AWS::CodeBuild::ReportGroup",
        "ListReports" => "AWS::ApiOnly::CodeBuildReport",
        "ListSandboxes" => "AWS::ApiOnly::CodeBuildSandbox",
    },
    "codecommit" => {
        "GetRepository" => "AWS::CodeCommit::Repository",
        "ListApprovalRuleTemplates" => "AWS::ApiOnly::CodeCommitApprovalRuleTemplate",
        "ListRepositories" => "AWS::CodeCommit::Repository",
        "ListBranches" => "AWS::ApiOnly::CodeCommitBranch",
    },
    "codeconnections" => {
        "GetConnection" => "AWS::CodeStarConnections::Connection",
        "GetRepositoryLink" => "AWS::CodeStarConnections::RepositoryLink",
        "ListConnections" => "AWS::CodeStarConnections::Connection",
        "ListHosts" => "AWS::ApiOnly::CodeStarConnectionsHost",
        "ListRepositoryLinks" => "AWS::CodeStarConnections::RepositoryLink",
    },
    "codedeploy" => {
        "GetApplication" => "AWS::CodeDeploy::Application",
        "GetDeploymentConfig" => "AWS::CodeDeploy::DeploymentConfig",
        "ListApplications" => "AWS::CodeDeploy::Application",
        "ListDeploymentConfigs" => "AWS::CodeDeploy::DeploymentConfig",
        "ListDeployments" => "AWS::ApiOnly::CodeDeployDeployment",
        "ListOnPremisesInstances" => "AWS::ApiOnly::CodeDeployOnPremisesInstance",
    },
    "codeguru-reviewer" => {
        "DescribeRepositoryAssociation" => "AWS::CodeGuruReviewer::RepositoryAssociation",
        "ListRepositoryAssociations" => "AWS::CodeGuruReviewer::RepositoryAssociation",
    },
];
