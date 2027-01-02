use crate::Deployment;
use crate::rules::{Rule, Test, rule};

const API_ONLY: &str = "read-only API projection of another resource or of account configuration, not a separately deployed resource";
const AWS_MANAGED: &str = "AWS default, quota, parameter list, engine version or catalog entry, not a customer-deployed resource";
const DEFAULT_FLAG: &str = "AWS default for the VPC or subnet, created automatically by AWS";
const MANAGED_BY: &str = "created and managed by an AWS service, not by the customer";
const FOREIGN_OWNER: &str = "owned by AWS or another account rather than by this account";
const CONDITIONAL: &str = "excluded only when its recorded state marks it as an AWS default, terminal or service-managed resource";

#[must_use]
pub fn exclusion_reason(kind: &str) -> Option<&'static str> {
    let rule = rule(kind)?;
    match rule {
        Rule::Always(Deployment::Excluded) => Some(if kind.starts_with("AWS::ApiOnly::") {
            API_ONLY
        } else {
            AWS_MANAGED
        }),
        Rule::Text {
            test,
            matched,
            unmatched,
            ..
        } => match (matched, unmatched, test) {
            (Deployment::Excluded, _, Test::Prefix(_)) => Some(match kind {
                "AWS::KMS::Alias" => "alias/aws/ prefix: an AWS-managed KMS alias",
                "AWS::IAM::ManagedPolicy" => "arn:...:iam::aws: policy: an AWS-managed policy",
                "AWS::SSM::Association" => {
                    "SystemAssociationFor prefix: an AWS service association"
                }
                "AWS::Logs::ResourcePolicy" => "AWSLogDeliveryWrite prefix: an AWS delivery policy",
                "AWS::RDS::OptionGroup" => "default: prefix: an AWS default option group",
                _ => AWS_MANAGED,
            }),
            (Deployment::Excluded, _, Test::In(_)) => Some(match kind {
                "AWS::EC2::SecurityGroup" => {
                    "default security group: created automatically per VPC"
                }
                "AWS::IAM::InstanceProfile" => {
                    "QuickSetup instance profile: managed by AWS QuickSetup"
                }
                "AWS::Logs::LogGroup" => "AWS console welcome log group: created by AWS",
                "AWS::RDS::DBSubnetGroup" | "AWS::RDS::DBSecurityGroup" => {
                    "default group: created automatically by AWS"
                }
                "AWS::Billing::BillingView" => "PRIMARY billing view: the AWS account default",
                _ => AWS_MANAGED,
            }),
            (Deployment::Excluded, _, Test::Segment { .. }) => {
                Some("AWSSSO_..._DO_NOT_DELETE: an AWS SSO provider managed by AWS")
            }
            (_, Deployment::Excluded, Test::Account) => Some(FOREIGN_OWNER),
            (_, Deployment::Excluded, Test::In(_)) => Some(match kind {
                "AWS::RDS::DBSnapshot" => {
                    "automated snapshot: created by AWS backup, not by the customer"
                }
                _ => AWS_MANAGED,
            }),
            _ => None,
        },
        Rule::Flag {
            when_true: Deployment::Excluded,
            ..
        }
        | Rule::Present {
            present: Deployment::Excluded,
            ..
        } => Some(match rule {
            Rule::Present { .. } => MANAGED_BY,
            _ => DEFAULT_FLAG,
        }),
        Rule::Vpc
        | Rule::NetworkInterface
        | Rule::InternetGateway
        | Rule::RouteTable
        | Rule::SecurityGroupPermission
        | Rule::DhcpOptions
        | Rule::Lifecycle { .. }
        | Rule::OrganizationAccount
        | Rule::EngineGroup { .. }
        | Rule::RolePolicy
        | Rule::KmsKey => Some(CONDITIONAL),
        Rule::Always(Deployment::Deployed | Deployment::Unclassified)
        | Rule::Flag {
            when_true: Deployment::Deployed | Deployment::Unclassified,
            ..
        }
        | Rule::Present {
            present: Deployment::Deployed | Deployment::Unclassified,
            ..
        }
        | Rule::LambdaAlias
        | Rule::LambdaChild
        | Rule::LogChild
        | Rule::Role => None,
    }
}
