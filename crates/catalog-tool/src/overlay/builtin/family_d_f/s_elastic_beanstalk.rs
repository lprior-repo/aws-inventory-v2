use super::support::{Review, inventory_rows, karn, next_token, page};

service_policy! {
    "elastic-beanstalk", inventory_rows! {
        "DescribeApplications" => listed("Applications", karn("ApplicationArn"), page(),
            &["ApplicationArn", "ApplicationName"]),
        "DescribeApplicationVersions" => listed("ApplicationVersions", karn("ApplicationVersionArn"),
            next_token(), &["ApplicationVersionArn", "ApplicationName", "Status"]),
        "DescribeEnvironments" => listed("Environments", karn("EnvironmentArn"),
            next_token(),
            &["EnvironmentArn", "OperationsRole", "EnvironmentName", "EnvironmentId", "ApplicationName", "SolutionStackName", "TemplateName", "CNAME", "Status", "HealthStatus"]),
    }?;
    defer {
        AbortEnvironmentUpdate => Review::Summary("Cancels in-progress environment configuration update or application version deployment."),
        ComposeEnvironments => Review::Summary("Create or update a group of environments that each run a separate component of a single application."),
        CreateStorageLocation => Review::Summary("Creates a bucket in Amazon S3 to store application versions, logs, and other files used by Elastic Beanstalk environments."),
        DeletePlatformVersion => Review::Summary("Deletes the specified version of a custom platform."),
        DescribeAccountAttributes => Review::Summary("Returns attributes related to Elastic Beanstalk that are associated with the calling Amazon Web Services account."),
        DescribeConfigurationOptions => Review::Summary("Describes the configuration options that are used in a particular configuration template or environment, or that a specified solution stack defines."),
        DescribeEnvironmentHealth => Review::Summary("Returns information about the overall health of the specified environment."),
        DescribeEnvironmentManagedActionHistory => Review::Summary("Lists an environment's completed and failed managed actions."),
        DescribeEnvironmentManagedActions => Review::Summary("Lists an environment's upcoming and in-progress managed actions."),
        DescribeEnvironmentResources => Review::Summary("Returns Amazon Web Services resources for this environment."),
        DescribeEvents => Review::Summary("Returns list of event descriptions matching criteria up to the last 6 weeks."),
        DescribeInstancesHealth => Review::Summary("Retrieves detailed information about the health of instances in your Elastic Beanstalk environments."),
        DescribePlatformVersion => Review::Summary("Describes a platform version."),
        ListAvailableSolutionStacks => Review::Summary("Returns a list of the available solution stack names, with the public version first and then in reverse chronological order."),
        ListPlatformBranches => Review::Summary("Lists the platform branches available for your account in an Amazon Web Services Region."),
        ListPlatformVersions => Review::Summary("Lists the platform versions available for your account in an Amazon Web Services Region."),
        RebuildEnvironment => Review::Summary("Deletes and recreates all of the Amazon Web Services resources (for example: the Auto Scaling group, load balancer, etc.) for a specified environment and forces a restart."),
        RestartAppServer => Review::Summary("Causes the environment to restart the application container server running on each Amazon EC2 instance."),
        SwapEnvironmentCNAMEs => Review::Summary("Swaps the CNAMEs of two environments."),
        TerminateEnvironment => Review::Summary("Terminates the specified environment."),
        UpdateEnvironment => Review::Summary("Updates the environment description, deploys a new application version, updates the configuration settings to an entirely new configuration template, or updates select configuration option values in t"),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    ApplyEnvironmentManagedAction, AssociateEnvironmentOperationsRole, CheckDNSAvailability,
    CreateApplication, CreateApplicationVersion, CreateConfigurationTemplate, CreateEnvironment,
    CreatePlatformVersion, DeleteApplication, DeleteApplicationVersion, DeleteConfigurationTemplate,
    DeleteEnvironmentConfiguration, DescribeConfigurationSettings,
    DisassociateEnvironmentOperationsRole, ListTagsForResource, RequestEnvironmentInfo,
    RetrieveEnvironmentInfo, UpdateApplication, UpdateApplicationResourceLifecycle,
    UpdateApplicationVersion, UpdateConfigurationTemplate, UpdateTagsForResource,
    ValidateConfigurationSettings,
}
