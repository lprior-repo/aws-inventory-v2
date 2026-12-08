//! The deployment rule table: which resource kinds are deployed outright,
//! excluded outright, or decided from fields of their stored record.

use crate::Deployment;
use crate::evidence::{AWS_ALIAS_PREFIX, QUICK_SETUP_ROLES};

#[derive(Clone, Copy)]
pub(crate) enum Test {
    In(&'static [&'static str]),
    Prefix(&'static [&'static str]),
    /// The last `/`-separated segment starts with `prefix` and ends with `suffix`.
    Segment {
        prefix: &'static str,
        suffix: &'static str,
    },
    Account,
}

impl Test {
    pub(crate) fn matches(self, text: &str, account: &str) -> bool {
        match self {
            Self::In(values) => values.contains(&text),
            Self::Prefix(prefixes) => prefixes.iter().any(|prefix| text.starts_with(prefix)),
            Self::Segment { prefix, suffix } => {
                let segment = text.rsplit('/').next().unwrap_or(text);
                segment.starts_with(prefix) && segment.ends_with(suffix)
            }
            Self::Account => text == account,
        }
    }
}

/// The engine whose kind owns a group the shared RDS API lists for every engine.
#[derive(Clone, Copy)]
pub(crate) enum Engine {
    Rds,
    Neptune,
    DocDb,
}

impl Engine {
    /// Whether a group of parameter group `family` belongs to this engine's kind.
    pub(crate) fn owns(self, family: &str) -> bool {
        let neptune = family.starts_with("neptune");
        let docdb = family.starts_with("docdb");
        match self {
            Self::Rds => !neptune && !docdb,
            Self::Neptune => neptune,
            Self::DocDb => docdb,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Rule {
    Always(Deployment),
    NetworkInterface,
    /// A boolean field decides; a missing field leaves the record unclassified.
    Flag {
        field: &'static str,
        when_true: Deployment,
        when_false: Deployment,
    },
    InternetGateway,
    RouteTable,
    SecurityGroupPermission,
    Text {
        path: &'static [&'static str],
        test: Test,
        matched: Deployment,
        unmatched: Deployment,
    },
    Lifecycle {
        path: &'static [&'static str],
        present: &'static [&'static str],
        terminal: &'static [&'static str],
        owner_path: Option<&'static [&'static str]>,
    },
    DhcpOptions,
    /// Whether a field is present decides: AWS services stamp `ManagedBy` or
    /// `CreatedBy` on the rules they create.
    Present {
        field: &'static str,
        present: Deployment,
        absent: Deployment,
    },
    /// A member account of the caller's organization: deployed while open,
    /// excluded once closed and for the caller's own account.
    OrganizationAccount,
    /// A parameter group the shared RDS API lists under every engine's kind:
    /// excluded under another engine's kind and when AWS created it
    /// (`default.` names); deployed otherwise.
    EngineGroup {
        engine: Engine,
        name: &'static str,
    },
    /// An IAM role: excluded when AWS created it (reserved paths, Quick Setup).
    Role,
    RolePolicy,
    KmsKey,
}

const fn aws_default(path: &'static [&'static str], test: Test) -> Rule {
    Rule::Text {
        path,
        test,
        matched: Deployment::Excluded,
        unmatched: Deployment::Deployed,
    }
}

pub(crate) fn rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded, Unclassified};
    Some(match kind {
        "AWS::EC2::Instance" => Rule::Lifecycle {
            path: &["State", "Name"],
            present: &["pending", "running", "stopping", "stopped", "shutting-down"],
            terminal: &["terminated"],
            owner_path: None,
        },
        // AWS creates a default VPC per Region, with a default subnet per zone,
        // and a default network ACL and security group in every VPC.
        "AWS::EC2::VPC" | "AWS::EC2::NetworkAcl" => Rule::Flag {
            field: "IsDefault",
            when_true: Excluded,
            when_false: Deployed,
        },
        "AWS::EC2::Subnet" => Rule::Flag {
            field: "DefaultForAz",
            when_true: Excluded,
            when_false: Deployed,
        },
        "AWS::EC2::SecurityGroup" => aws_default(&["GroupName"], Test::In(&["default"])),
        "AWS::ApiOnly::Ec2SecurityGroupRule" => Rule::SecurityGroupPermission,
        "AWS::EC2::InstanceConnectEndpoint" => Rule::Lifecycle {
            path: &["State"],
            present: &[
                "create-in-progress",
                "create-complete",
                "delete-in-progress",
                "update-in-progress",
                "update-complete",
                "update-failed",
            ],
            terminal: &["create-failed", "delete-complete"],
            owner_path: None,
        },
        "AWS::EC2::VPCEndpoint" => Rule::Lifecycle {
            path: &["State"],
            present: &[
                "pendingAcceptance",
                "pending",
                "available",
                "deleting",
                "partial",
            ],
            terminal: &["deleted", "rejected", "failed", "expired"],
            owner_path: None,
        },
        "AWS::EC2::VPCPeeringConnection" => Rule::Lifecycle {
            path: &["Status", "Code"],
            present: &[
                "initiating-request",
                "pending-acceptance",
                "provisioning",
                "active",
                "deleting",
            ],
            terminal: &["deleted", "rejected", "failed", "expired"],
            owner_path: None,
        },
        "AWS::EC2::NatGateway" => Rule::Lifecycle {
            path: &["State"],
            present: &["pending", "available", "deleting"],
            terminal: &["failed", "deleted"],
            owner_path: None,
        },
        // DescribeTransitGateways also returns gateways shared through AWS RAM.
        "AWS::EC2::TransitGateway" => Rule::Lifecycle {
            path: &["State"],
            present: &["pending", "available", "modifying", "deleting"],
            terminal: &["deleted"],
            owner_path: Some(&["OwnerId"]),
        },
        "AWS::EFS::FileSystem" => Rule::Lifecycle {
            path: &["LifeCycleState"],
            present: &["creating", "available", "updating", "deleting"],
            terminal: &["deleted"],
            owner_path: Some(&["OwnerId"]),
        },
        // Recycle Bin entries have already been deleted.
        "AWS::EC2::Snapshot" => Rule::Lifecycle {
            path: &["State"],
            present: &["pending", "completed", "recovering"],
            terminal: &["error", "recoverable"],
            owner_path: Some(&["OwnerId"]),
        },
        "AWS::EC2::InternetGateway" => Rule::InternetGateway,
        "AWS::EC2::RouteTable" => Rule::RouteTable,
        "AWS::EC2::DHCPOptions" => Rule::DhcpOptions,
        "AWS::EC2::PrefixList" => Rule::Text {
            path: &["OwnerId"],
            test: Test::Account,
            matched: Deployed,
            unmatched: Excluded,
        },
        // A deleting stream still exists while Kinesis includes it in ListStreams.
        "AWS::Kinesis::Stream" => Rule::Lifecycle {
            path: &["StreamStatus"],
            present: &["CREATING", "ACTIVE", "UPDATING", "DELETING"],
            terminal: &[],
            owner_path: None,
        },
        "AWS::ApiOnly::AccountAccountInformation"
        | "AWS::ApiOnly::AccountRegion"
        | "AWS::ApiOnly::BedrockGetProjectResponse"
        | "AWS::ApiOnly::BedrockGetTrustedAccessProgramResponse"
        | "AWS::ApiOnly::BedrockAgentCoreControlGetAgentInsightStoreResponse"
        | "AWS::ApiOnly::DynamoDBGlobalTableSettings"
        | "AWS::ApiOnly::Ec2AccountAttribute"
        | "AWS::ApiOnly::Ec2AddressAttribute"
        | "AWS::ApiOnly::Ec2ClassicLinkDnsSupport"
        | "AWS::ApiOnly::Ec2IdFormat"
        | "AWS::ApiOnly::Ec2IamInstanceProfileAssociation"
        | "AWS::ApiOnly::Ec2InstanceStatus"
        | "AWS::ApiOnly::Ec2PrincipalIdFormat"
        | "AWS::ApiOnly::Ec2SecurityGroupForVpc"
        | "AWS::ApiOnly::Ec2TagDescription"
        | "AWS::ApiOnly::Ec2VolumeStatus"
        | "AWS::ApiOnly::Ec2VpcClassicLink"
        | "AWS::ApiOnly::Ec2VpcEncryptionNonCompliantResource"
        | "AWS::ApiOnly::EcsAccountSetting"
        | "AWS::ApiOnly::EcsAttribute"
        | "AWS::ApiOnly::EcsTaskDefinitionFamily"
        | "AWS::ApiOnly::ElasticLoadBalancingV2AccountLimit"
        | "AWS::ApiOnly::IAMAccountAlias"
        | "AWS::ApiOnly::IAMPolicyVersion"
        | "AWS::ApiOnly::KMSKeyPolicy"
        | "AWS::ApiOnly::RdsAccountQuota"
        | "AWS::ApiOnly::Route53FirewallConfig"
        | "AWS::ApiOnly::Route53ResolverConfig"
        | "AWS::ApiOnly::SSMAssociationVersion"
        | "AWS::ApiOnly::SecurityHubAccountFreeTrialStatus"
        | "AWS::ApiOnly::ServiceQuotaChangeRequest"
        | "AWS::ApiGateway::Account"
        // CloudWatch Logs creates streams as services write; their group is the deployed resource.
        | "AWS::Logs::LogStream"
        | "AWS::EC2::VPCBlockPublicAccessOptions"
        // Catalogs and per-parameter rows of AWS-published offerings.
        | "AWS::ApiOnly::BedrockTrustedAccessProgram"
        | "AWS::ApiOnly::DocDBClusterParameter"
        | "AWS::ApiOnly::ElasticsearchPackage"
        | "AWS::ApiOnly::RdsDBClusterParameter"
        | "AWS::ApiOnly::RdsDBParameter"
        | "AWS::ApiOnly::TimestreamInfluxDBParameterGroup"
        // Observations, history and settings of something else.
        | "AWS::ApiOnly::CloudWatchOmniIntelligenceConfiguration"
        | "AWS::ApiOnly::ConfigRuleEvaluationStatus"
        | "AWS::ApiOnly::DynamoDBKinesisStreamingDestination"
        | "AWS::ApiOnly::ECRPublicRegistry"
        | "AWS::ApiOnly::KmsGrant"
        | "AWS::ApiOnly::ManagedNotificationChannelAssociation"
        | "AWS::ApiOnly::ManagedNotificationConfiguration"
        | "AWS::ApiOnly::OrganizationsCreateAccountRequest"
        | "AWS::ApiOnly::OrganizationsDelegatedAdministrator"
        | "AWS::ApiOnly::OrganizationsDelegatedService"
        | "AWS::ApiOnly::OrganizationsEnabledServicePrincipal"
        | "AWS::ApiOnly::OrganizationsRoot"
        | "AWS::ApiOnly::PaymentsPaymentInstrument"
        | "AWS::ApiOnly::SecurityHubOrganizationAdministrator"
        | "AWS::ApiOnly::SSOProvisionedAccount"
        | "AWS::CloudWatch::OTelEnrichment"
        | "AWS::Organizations::Organization"
        | "AWS::SecurityHub::ProductSubscription"
        | "AWS::SecurityHub::Standard"
        // The contents of a deployed repository, as log streams are of a log group.
        | "AWS::ApiOnly::ECRImage"
        // IAM Identity Center creates its identity store with the instance.
        | "AWS::ApiOnly::IdentityStore"
        // Second listings of resources another kind already holds: the same
        // EventBridge rules and buses, and the subnet groups every RDS engine
        // API returns.
        | "AWS::ApiOnly::EventBridgeEventRule"
        | "AWS::ApiOnly::EventBridgeEventBus"
        | "AWS::DocDB::DBSubnetGroup"
        | "AWS::Neptune::DBSubnetGroup" => Rule::Always(Excluded),
        "AWS::EC2::NetworkInterface" => Rule::NetworkInterface,
        "AWS::IAM::Role" => Rule::Role,
        // Systems Manager Quick Setup provisions these on the owner's behalf.
        "AWS::IAM::InstanceProfile" => {
            aws_default(&["InstanceProfileName"], Test::In(QUICK_SETUP_ROLES))
        }
        "AWS::SSM::Association" => {
            aws_default(&["AssociationName"], Test::Prefix(&["SystemAssociationFor"]))
        }
        // IAM Identity Center creates its SAML provider in every member account.
        "AWS::IAM::SAMLProvider" => aws_default(
            &["Arn"],
            Test::Segment {
                prefix: "AWSSSO_",
                suffix: "_DO_NOT_DELETE",
            },
        ),
        // API Gateway's console creates this group on first use.
        "AWS::Logs::LogGroup" => {
            aws_default(&["logGroupName"], Test::In(&["/aws/apigateway/welcome"]))
        }
        "AWS::IAM::RolePolicy" => Rule::RolePolicy,
        "AWS::IAM::ManagedPolicy" => aws_default(&["Arn"], Test::Prefix(&["arn:aws:iam::aws:"])),
        "AWS::SSM::Document" => Rule::Text {
            path: &["Owner"],
            test: Test::Account,
            matched: Deployed,
            unmatched: Unclassified,
        },
        "AWS::KMS::Key" => Rule::KmsKey,
        "AWS::KMS::Alias" => aws_default(&["AliasName"], Test::Prefix(&[AWS_ALIAS_PREFIX])),
        "AWS::Events::Rule" => Rule::Present {
            field: "ManagedBy",
            present: Excluded,
            absent: Deployed,
        },
        "AWS::Config::ConfigRule" => Rule::Present {
            field: "CreatedBy",
            present: Excluded,
            absent: Deployed,
        },
        "AWS::Organizations::Account" => Rule::OrganizationAccount,
        "AWS::RDS::DBParameterGroup" => Rule::EngineGroup {
            engine: Engine::Rds,
            name: "DBParameterGroupName",
        },
        "AWS::Neptune::DBParameterGroup" => Rule::EngineGroup {
            engine: Engine::Neptune,
            name: "DBParameterGroupName",
        },
        "AWS::RDS::DBClusterParameterGroup" => Rule::EngineGroup {
            engine: Engine::Rds,
            name: "DBClusterParameterGroupName",
        },
        "AWS::Neptune::DBClusterParameterGroup" => Rule::EngineGroup {
            engine: Engine::Neptune,
            name: "DBClusterParameterGroupName",
        },
        "AWS::DocDB::DBClusterParameterGroup" => Rule::EngineGroup {
            engine: Engine::DocDb,
            name: "DBClusterParameterGroupName",
        },
        "AWS::RDS::DBSubnetGroup" => aws_default(&["DBSubnetGroupName"], Test::In(&["default"])),
        // A Region's EC2-Classic default DB security group, created by AWS.
        "AWS::RDS::DBSecurityGroup" => {
            aws_default(&["DBSecurityGroupName"], Test::In(&["default"]))
        }
        "AWS::RDS::OptionGroup" => aws_default(&["OptionGroupName"], Test::Prefix(&["default:"])),
        // Automated snapshots belong to their instance's backups; shared and
        // public ones to another account.
        "AWS::RDS::DBSnapshot" => Rule::Text {
            path: &["SnapshotType"],
            test: Test::In(&["manual"]),
            matched: Deployed,
            unmatched: Excluded,
        },
        // `$LATEST` is the function itself; published numbered versions are deployed.
        "AWS::Lambda::Version" => aws_default(&["Version"], Test::In(&["$LATEST"])),
        // CloudWatch Logs adds this policy itself when a service first delivers logs.
        "AWS::Logs::ResourcePolicy" => aws_default(
            &["policyName"],
            Test::Prefix(&["AWSLogDeliveryWrite"]),
        ),
        "AWS::ApiOnly::BCMDashboardsDashboard" => aws_default(&["type"], Test::In(&["AWS_MANAGED"])),
        "AWS::Billing::BillingView" => aws_default(&["billingViewType"], Test::In(&["PRIMARY"])),
        // `LISTED` connectors are the public catalog every account sees.
        "AWS::ApiOnly::IoTManagedIntegrationsCloudConnector" => {
            aws_default(&["Type"], Test::In(&["LISTED"]))
        }
        "AWS::S3::StorageLens" => aws_default(&["Id"], Test::In(&["default-account-dashboard"])),
        "AWS::AccessAnalyzer::Analyzer" => Rule::Lifecycle {
            path: &["status"],
            present: &["ACTIVE", "CREATING"],
            terminal: &["DISABLED", "FAILED"],
            owner_path: None,
        },
        "AWS::ResourceExplorer2::Index" => Rule::Lifecycle {
            path: &["State"],
            present: &["CREATING", "ACTIVE", "UPDATING"],
            terminal: &["DELETING", "DELETED", "FAILED"],
            owner_path: None,
        },
        // The stack object exists while its child resources change; listing
        // APIs also return deleted stacks and unexecuted change sets.
        "AWS::CloudFormation::Stack" | "AWS::ApiOnly::CloudFormationStack" => Rule::Lifecycle {
            path: &["StackStatus"],
            present: &[
                "CREATE_IN_PROGRESS",
                "CREATE_FAILED",
                "CREATE_COMPLETE",
                "ROLLBACK_IN_PROGRESS",
                "ROLLBACK_FAILED",
                "ROLLBACK_COMPLETE",
                "DELETE_IN_PROGRESS",
                "DELETE_FAILED",
                "UPDATE_IN_PROGRESS",
                "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS",
                "UPDATE_COMPLETE",
                "UPDATE_FAILED",
                "UPDATE_ROLLBACK_IN_PROGRESS",
                "UPDATE_ROLLBACK_FAILED",
                "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS",
                "UPDATE_ROLLBACK_COMPLETE",
                "IMPORT_IN_PROGRESS",
                "IMPORT_COMPLETE",
                "IMPORT_ROLLBACK_IN_PROGRESS",
                "IMPORT_ROLLBACK_FAILED",
                "IMPORT_ROLLBACK_COMPLETE",
            ],
            terminal: &["DELETE_COMPLETE", "REVIEW_IN_PROGRESS"],
            owner_path: None,
        },
        "AWS::ElastiCache::ParameterGroup" => {
            aws_default(&["CacheParameterGroupName"], Test::Prefix(&["default."]))
        }
        "AWS::ElastiCache::User" => {
            aws_default(&["UserName"], Test::In(&["default", "default.iam-user"]))
        }
        "AWS::ElastiCache::UserGroup" => {
            aws_default(&["UserGroupId"], Test::In(&["default.iam-user-group"]))
        }
        "AWS::MemoryDB::ParameterGroup" => aws_default(&["Name"], Test::Prefix(&["default."])),
        "AWS::MemoryDB::ACL" => aws_default(&["Name"], Test::In(&["open-access"])),
        "AWS::MemoryDB::User" => aws_default(&["Name"], Test::In(&["default"])),
        "AWS::DAX::ParameterGroup" => {
            aws_default(&["ParameterGroupName"], Test::Prefix(&["default."]))
        }
        "AWS::CodeDeploy::DeploymentConfig" => aws_default(
            &["deploymentConfigName"],
            Test::Prefix(&["CodeDeployDefault."]),
        ),
        "AWS::AppConfig::DeploymentStrategy" => aws_default(&["Id"], Test::Prefix(&["AppConfig."])),
        "AWS::MediaLive::CloudWatchAlarmTemplate" => {
            aws_default(&["Name"], Test::Prefix(&["AWS-"]))
        }
        "AWS::MediaLive::CloudWatchAlarmTemplateGroup" => {
            aws_default(&["Id"], Test::Prefix(&["aws-"]))
        }
        "AWS::MediaConvert::Queue" => aws_default(&["Type"], Test::In(&["SYSTEM"])),
        "AWS::AppRunner::AutoScalingConfiguration" => aws_default(
            &["AutoScalingConfigurationName"],
            Test::In(&["DefaultConfiguration"]),
        ),
        "AWS::AppRunner::ObservabilityConfiguration" => aws_default(
            &["ObservabilityConfigurationName"],
            Test::In(&["DefaultConfiguration"]),
        ),
        "AWS::SMSVOICE::OptOutList" => aws_default(&["OptOutListName"], Test::In(&["Default"])),
        "AWS::IoT::DomainConfiguration" => {
            aws_default(&["domainConfigurationName"], Test::Prefix(&["iot:"]))
        }
        "AWS::Athena::DataCatalog" => aws_default(&["CatalogName"], Test::In(&["AwsDataCatalog"])),
        "AWS::Athena::WorkGroup" => aws_default(&["Name"], Test::In(&["primary"])),
        "AWS::Events::EventBus" => {
            aws_default(&["Name"], Test::In(&["default"]))
        }
        "AWS::Scheduler::ScheduleGroup" => aws_default(&["Name"], Test::In(&["default"])),
        "AWS::XRay::SamplingRule" => {
            aws_default(&["SamplingRule", "RuleName"], Test::In(&["Default"]))
        }
        "AWS::CloudTrail::Channel" => {
            aws_default(&["Name"], Test::Prefix(&["aws-service-channel/"]))
        }
        "AWS::Route53Resolver::ResolverRule" => {
            aws_default(&["OwnerId"], Test::In(&["Route 53 Resolver"]))
        }
        "AWS::Route53Resolver::ResolverRuleAssociation" => {
            aws_default(&["Name"], Test::In(&["System Rule Association"]))
        }
        "AWS::Cassandra::Keyspace" | "AWS::Cassandra::Table" => aws_default(
            &["keyspaceName"],
            Test::In(&[
                "system",
                "system_multiregion_info",
                "system_schema",
                "system_schema_mcs",
            ]),
        ),
        "AWS::AppFlow::Connector" => Rule::Text {
            path: &["connectorOwner"],
            test: Test::In(&["AWS"]),
            matched: Excluded,
            unmatched: Unclassified,
        },
        "AWS::XRay::Group" => aws_default(&["GroupName"], Test::In(&["Default"])),
        "AWS::ApiOnly::XRayIndexingRule" => aws_default(&["Name"], Test::In(&["Default"])),
        "AWS::ApiOnly::BedrockProject" => aws_default(&["name"], Test::In(&["default"])),
        "AWS::ApiOnly::BedrockAgentCoreControlAgentInsightStore" => Rule::Text {
            path: &["enablementStatus"],
            test: Test::In(&["ENABLED"]),
            matched: Deployed,
            unmatched: Excluded,
        },
        "AWS::ApiOnly::CloudWatchOmniView" => aws_default(&["type"], Test::In(&["MANAGED"])),
        "AWS::ApiOnly::CloudWatchDataset" => aws_default(&["DatasetId"], Test::In(&["default"])),
        "AWS::ApiOnly::SageMakerResourceCatalog" => aws_default(
            &["ResourceCatalogName"],
            Test::In(&["DefaultFeatureGroupCatalog"]),
        ),
        "AWS::ApiGatewayV2::Api"
        | "AWS::ApiGateway::ApiKey"
        | "AWS::ApiGatewayV2::Route"
        | "AWS::Bedrock::ApplicationInferenceProfile"
        | "AWS::Budgets::Budget"
        | "AWS::BCMDataExports::Export"
        | "AWS::Bedrock::Guardrail"
        | "AWS::CertificateManager::Certificate"
        | "AWS::CloudFormation::StackSet"
        | "AWS::CloudFront::CloudFrontOriginAccessIdentity"
        | "AWS::CloudFront::Distribution"
        | "AWS::CloudFront::Function"
        | "AWS::CloudFront::OriginAccessControl"
        | "AWS::CloudWatch::Alarm"
        | "AWS::CloudWatch::CompositeAlarm"
        | "AWS::CloudWatch::LogAlarm"
        | "AWS::Cognito::UserPool"
        | "AWS::Cognito::UserPoolClient"
        | "AWS::Cognito::UserPoolGroup"
        | "AWS::DynamoDB::Table"
        | "AWS::EC2::EIP"
        | "AWS::EC2::FlowLog"
        | "AWS::ECR::Repository"
        | "AWS::EC2::Volume"
        | "AWS::ECS::Cluster"
        | "AWS::ECS::TaskDefinition"
        | "AWS::ECS::Service"
        | "AWS::ElasticLoadBalancingV2::Listener"
        | "AWS::ElasticLoadBalancingV2::LoadBalancer"
        | "AWS::ElasticLoadBalancingV2::TargetGroup"
        | "AWS::IAM::Group"
        | "AWS::GuardDuty::Detector"
        | "AWS::IAM::AccessKey"
        | "AWS::IAM::VirtualMFADevice"
        | "AWS::IAM::OIDCProvider"
        | "AWS::IAM::User"
        | "AWS::Logs::DeliverySource"
        | "AWS::Lambda::Function"
        | "AWS::RDS::DBInstance"
        | "AWS::RDS::DBCluster"
        | "AWS::Route53::HostedZone"
        | "AWS::ResourceExplorer2::View"
        | "AWS::S3::Bucket"
        | "AWS::S3Express::DirectoryBucket"
        | "AWS::Scheduler::Schedule"
        | "AWS::SecretsManager::Secret"
        | "AWS::SecurityHub::Hub"
        | "AWS::SSO::Instance"
        | "AWS::SSO::PermissionSet"
        | "AWS::ApiOnly::SSOAccountAssignment"
        | "AWS::SSM::Parameter"
        | "AWS::SNS::Topic"
        | "AWS::SNS::Subscription"
        | "AWS::SQS::Queue"
        | "AWS::StepFunctions::StateMachine"
        | "AWS::StepFunctions::Activity"
        | "AWS::WAFv2::WebACL" => Rule::Always(Deployed),
        _ => return None,
    })
}
