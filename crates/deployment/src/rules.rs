use crate::Deployment;
use crate::evidence::{AWS_ALIAS_PREFIX, QUICK_SETUP_ROLES};

#[derive(Clone, Copy)]
pub(crate) enum Test {
    In(&'static [&'static str]),
    Prefix(&'static [&'static str]),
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
                let segment = match text.rsplit('/').next() {
                    Some(segment) => segment,
                    None => text,
                };
                segment.starts_with(prefix) && segment.ends_with(suffix)
            }
            Self::Account => text == account,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Engine {
    Rds,
    Neptune,
    DocDb,
}

impl Engine {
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
    Vpc,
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
    Present {
        field: &'static str,
        present: Deployment,
        absent: Deployment,
    },
    OrganizationAccount,
    LambdaAlias,
    LambdaChild,
    LogChild,
    EngineGroup {
        engine: Engine,
        name: &'static str,
    },
    Role,
    RolePolicy,
    KmsKey,
}

const AWS_MANAGED_POLICY_PREFIXES: &[&str] = &[
    "arn:aws:iam::aws:",
    "arn:aws-cn:iam::aws:",
    "arn:aws-us-gov:iam::aws:",
    "arn:aws-iso:iam::aws:",
    "arn:aws-iso-b:iam::aws:",
    "arn:aws-iso-e:iam::aws:",
    "arn:aws-iso-f:iam::aws:",
    "arn:aws-eusc:iam::aws:",
];

const fn aws_default(path: &'static [&'static str], test: &Test) -> Rule {
    Rule::Text {
        path,
        test: *test,
        matched: Deployment::Excluded,
        unmatched: Deployment::Deployed,
    }
}

pub(crate) fn rule(kind: &str) -> Option<Rule> {
    instance_and_vpc_rule(kind)
        .or_else(|| gateway_and_storage_rule(kind))
        .or_else(|| always_excluded_rule(kind))
        .or_else(|| identity_and_management_rule(kind))
        .or_else(|| database_and_service_rule(kind))
        .or_else(|| service_lifecycle_rule(kind))
        .or_else(|| service_default_rule(kind))
        .or_else(|| data_and_monitoring_rule(kind))
        .or_else(|| always_deployed_rule(kind))
}

fn instance_and_vpc_rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded};
    Some(match kind {
        "AWS::EC2::Instance" => Rule::Lifecycle {
            path: &["State", "Name"],
            present: &["pending", "running", "stopping", "stopped", "shutting-down"],
            terminal: &["terminated"],
            owner_path: None,
        },
        "AWS::EC2::VPC" => Rule::Vpc,
        "AWS::EC2::NetworkAcl" => Rule::Flag {
            field: "IsDefault",
            when_true: Excluded,
            when_false: Deployed,
        },
        "AWS::EC2::Subnet" => Rule::Flag {
            field: "DefaultForAz",
            when_true: Excluded,
            when_false: Deployed,
        },
        "AWS::EC2::SecurityGroup" => aws_default(&["GroupName"], &Test::In(&["default"])),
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
        _ => return None,
    })
}

fn gateway_and_storage_rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded};
    Some(match kind {
        "AWS::EC2::NatGateway" => Rule::Lifecycle {
            path: &["State"],
            present: &["pending", "available", "deleting"],
            terminal: &["failed", "deleted"],
            owner_path: None,
        },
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
        "AWS::Kinesis::Stream" => Rule::Lifecycle {
            path: &["StreamStatus"],
            present: &["CREATING", "ACTIVE", "UPDATING", "DELETING"],
            terminal: &[],
            owner_path: None,
        },
        _ => return None,
    })
}

fn always_excluded_rule(kind: &str) -> Option<Rule> {
    Some(match kind {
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
        | "AWS::EC2::VPCBlockPublicAccessOptions"
        | "AWS::ApiOnly::BedrockTrustedAccessProgram"
        | "AWS::ApiOnly::DocDBClusterParameter"
        | "AWS::ApiOnly::ElasticsearchPackage"
        | "AWS::ApiOnly::RdsDBClusterParameter"
        | "AWS::ApiOnly::RdsDBParameter"
        | "AWS::ApiOnly::TimestreamInfluxDBParameterGroup"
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
        | "AWS::ApiOnly::ECRImage"
        | "AWS::ApiOnly::IdentityStore"
        | "AWS::ApiOnly::EventBridgeEventRule"
        | "AWS::ApiOnly::EventBridgeEventBus"
        | "AWS::DocDB::DBSubnetGroup"
        | "AWS::Neptune::DBSubnetGroup" => Rule::Always(Deployment::Excluded),
        _ => return None,
    })
}

fn identity_and_management_rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded, Unclassified};
    Some(match kind {
        "AWS::EC2::NetworkInterface" => Rule::NetworkInterface,
        "AWS::IAM::Role" => Rule::Role,
        "AWS::IAM::InstanceProfile" => {
            aws_default(&["InstanceProfileName"], &Test::In(QUICK_SETUP_ROLES))
        }
        "AWS::SSM::Association" => aws_default(
            &["AssociationName"],
            &Test::Prefix(&["SystemAssociationFor"]),
        ),
        "AWS::IAM::SAMLProvider" => aws_default(
            &["Arn"],
            &Test::Segment {
                prefix: "AWSSSO_",
                suffix: "_DO_NOT_DELETE",
            },
        ),
        "AWS::Logs::LogGroup" => {
            aws_default(&["logGroupName"], &Test::In(&["/aws/apigateway/welcome"]))
        }
        "AWS::IAM::RolePolicy" => Rule::RolePolicy,
        "AWS::IAM::ManagedPolicy" => {
            aws_default(&["Arn"], &Test::Prefix(AWS_MANAGED_POLICY_PREFIXES))
        }
        "AWS::SSM::Document" => Rule::Text {
            path: &["Owner"],
            test: Test::Account,
            matched: Deployed,
            unmatched: Unclassified,
        },
        "AWS::KMS::Key" => Rule::KmsKey,
        "AWS::KMS::Alias" => aws_default(&["AliasName"], &Test::Prefix(&[AWS_ALIAS_PREFIX])),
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
        _ => return None,
    })
}

fn database_and_service_rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded};
    Some(match kind {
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
        "AWS::RDS::DBSubnetGroup" => aws_default(&["DBSubnetGroupName"], &Test::In(&["default"])),
        "AWS::RDS::DBSecurityGroup" => {
            aws_default(&["DBSecurityGroupName"], &Test::In(&["default"]))
        }
        "AWS::RDS::OptionGroup" => aws_default(&["OptionGroupName"], &Test::Prefix(&["default:"])),
        "AWS::RDS::DBSnapshot" => Rule::Text {
            path: &["SnapshotType"],
            test: Test::In(&["manual"]),
            matched: Deployed,
            unmatched: Excluded,
        },
        "AWS::Lambda::Alias" => Rule::LambdaAlias,
        "AWS::Lambda::Version" => Rule::LambdaChild,
        "AWS::Logs::LogStream" => Rule::LogChild,
        "AWS::Logs::ResourcePolicy" => {
            aws_default(&["policyName"], &Test::Prefix(&["AWSLogDeliveryWrite"]))
        }
        "AWS::ApiOnly::BCMDashboardsDashboard" => {
            aws_default(&["type"], &Test::In(&["AWS_MANAGED"]))
        }
        "AWS::Billing::BillingView" => aws_default(&["billingViewType"], &Test::In(&["PRIMARY"])),
        "AWS::ApiOnly::IoTManagedIntegrationsCloudConnector" => {
            aws_default(&["Type"], &Test::In(&["LISTED"]))
        }
        "AWS::S3::StorageLens" => aws_default(&["Id"], &Test::In(&["default-account-dashboard"])),
        _ => return None,
    })
}

fn service_lifecycle_rule(kind: &str) -> Option<Rule> {
    Some(match kind {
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
        _ => return None,
    })
}

fn service_default_rule(kind: &str) -> Option<Rule> {
    Some(match kind {
        "AWS::ElastiCache::ParameterGroup" => {
            aws_default(&["CacheParameterGroupName"], &Test::Prefix(&["default."]))
        }
        "AWS::ElastiCache::User" => {
            aws_default(&["UserName"], &Test::In(&["default", "default.iam-user"]))
        }
        "AWS::ElastiCache::UserGroup" => {
            aws_default(&["UserGroupId"], &Test::In(&["default.iam-user-group"]))
        }
        "AWS::MemoryDB::ParameterGroup" => aws_default(&["Name"], &Test::Prefix(&["default."])),
        "AWS::MemoryDB::ACL" => aws_default(&["Name"], &Test::In(&["open-access"])),
        "AWS::MemoryDB::User" => aws_default(&["Name"], &Test::In(&["default"])),
        "AWS::DAX::ParameterGroup" => {
            aws_default(&["ParameterGroupName"], &Test::Prefix(&["default."]))
        }
        "AWS::CodeDeploy::DeploymentConfig" => aws_default(
            &["deploymentConfigName"],
            &Test::Prefix(&["CodeDeployDefault."]),
        ),
        "AWS::AppConfig::DeploymentStrategy" => {
            aws_default(&["Id"], &Test::Prefix(&["AppConfig."]))
        }
        "AWS::MediaLive::CloudWatchAlarmTemplate" => {
            aws_default(&["Name"], &Test::Prefix(&["AWS-"]))
        }
        "AWS::MediaLive::CloudWatchAlarmTemplateGroup" => {
            aws_default(&["Id"], &Test::Prefix(&["aws-"]))
        }
        "AWS::MediaConvert::Queue" => aws_default(&["Type"], &Test::In(&["SYSTEM"])),
        "AWS::AppRunner::AutoScalingConfiguration" => aws_default(
            &["AutoScalingConfigurationName"],
            &Test::In(&["DefaultConfiguration"]),
        ),
        "AWS::AppRunner::ObservabilityConfiguration" => aws_default(
            &["ObservabilityConfigurationName"],
            &Test::In(&["DefaultConfiguration"]),
        ),
        "AWS::SMSVOICE::OptOutList" => aws_default(&["OptOutListName"], &Test::In(&["Default"])),
        "AWS::IoT::DomainConfiguration" => {
            aws_default(&["domainConfigurationName"], &Test::Prefix(&["iot:"]))
        }
        "AWS::Athena::DataCatalog" => aws_default(&["CatalogName"], &Test::In(&["AwsDataCatalog"])),
        "AWS::Athena::WorkGroup" => aws_default(&["Name"], &Test::In(&["primary"])),
        "AWS::Events::EventBus" => aws_default(&["Name"], &Test::In(&["default"])),
        "AWS::Scheduler::ScheduleGroup" => aws_default(&["Name"], &Test::In(&["default"])),
        "AWS::XRay::SamplingRule" => {
            aws_default(&["SamplingRule", "RuleName"], &Test::In(&["Default"]))
        }
        "AWS::CloudTrail::Channel" => {
            aws_default(&["Name"], &Test::Prefix(&["aws-service-channel/"]))
        }
        "AWS::Route53Resolver::ResolverRule" => {
            aws_default(&["OwnerId"], &Test::In(&["Route 53 Resolver"]))
        }
        "AWS::Route53Resolver::ResolverRuleAssociation" => {
            aws_default(&["Name"], &Test::In(&["System Rule Association"]))
        }
        _ => return None,
    })
}

fn data_and_monitoring_rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded, Unclassified};
    Some(match kind {
        "AWS::Cassandra::Keyspace" | "AWS::Cassandra::Table" => aws_default(
            &["keyspaceName"],
            &Test::In(&[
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
        "AWS::XRay::Group" => aws_default(&["GroupName"], &Test::In(&["Default"])),
        "AWS::ApiOnly::XRayIndexingRule" => aws_default(&["Name"], &Test::In(&["Default"])),
        "AWS::ApiOnly::BedrockProject" => aws_default(&["name"], &Test::In(&["default"])),
        "AWS::ApiOnly::BedrockAgentCoreControlAgentInsightStore" => Rule::Text {
            path: &["enablementStatus"],
            test: Test::In(&["ENABLED"]),
            matched: Deployed,
            unmatched: Excluded,
        },
        "AWS::ApiOnly::CloudWatchOmniView" => aws_default(&["type"], &Test::In(&["MANAGED"])),
        "AWS::ApiOnly::CloudWatchDataset" => aws_default(&["DatasetId"], &Test::In(&["default"])),
        "AWS::ApiOnly::SageMakerResourceCatalog" => aws_default(
            &["ResourceCatalogName"],
            &Test::In(&["DefaultFeatureGroupCatalog"]),
        ),
        _ => return None,
    })
}

fn always_deployed_rule(kind: &str) -> Option<Rule> {
    Some(match kind {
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
        | "AWS::WAFv2::WebACL" => Rule::Always(Deployment::Deployed),
        _ => return None,
    })
}
