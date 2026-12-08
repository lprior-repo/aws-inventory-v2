use anyhow::{Context, Result, anyhow, ensure};
use inventory_core::{
    catalog::Catalog,
    inventory::AccountId,
    record::{KeyRef, MapRef, ValueRef},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Read, Seek, Write},
    path::Path,
};

const MAX_LINE: u64 = 67_108_864;

#[derive(Deserialize)]
struct Header<'a> {
    artifact: &'a str,
    version: u8,
    projection: &'a str,
    catalog_digest: &'a str,
}

#[derive(Deserialize)]
struct Row<'a> {
    account: &'a str,
    kind: &'a str,
    record_cbor_hex: &'a str,
}

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Counts {
    deployed: u64,
    excluded: u64,
    unclassified: u64,
    unclassified_kinds: BTreeMap<String, u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deployment {
    Deployed,
    Excluded,
    Unclassified,
}

#[derive(Clone, Copy)]
enum Test {
    In(&'static [&'static str]),
    Prefix(&'static [&'static str]),
    Account,
}

impl Test {
    fn matches(self, text: &str, account: &str) -> bool {
        match self {
            Self::In(values) => values.contains(&text),
            Self::Prefix(prefixes) => prefixes.iter().any(|prefix| text.starts_with(prefix)),
            Self::Account => text == account,
        }
    }
}

#[derive(Clone, Copy)]
enum Rule {
    Always(Deployment),
    NetworkInterface,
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
}

const fn aws_default(path: &'static [&'static str], test: Test) -> Rule {
    Rule::Text {
        path,
        test,
        matched: Deployment::Excluded,
        unmatched: Deployment::Deployed,
    }
}

pub(super) fn run(input: &Path, catalog_path: &Path) -> Result<Counts> {
    let bytes = crate::catalog::read_catalog(catalog_path)?;
    let digest = base16ct::lower::encode_string(&Sha256::digest(&bytes));
    let catalog = Catalog::borrow(&bytes)?;
    write_verified_export(open_export(input)?, io::stdout().lock(), catalog, &digest)
}

fn open_export(input: &Path) -> Result<BufReader<File>> {
    let file = File::open(input).with_context(|| format!("opening {}", input.display()))?;
    Ok(BufReader::new(file))
}

// A fatal input or classification error must not leave a plausible prefix on
// stdout. Stage only selected rows in a private, automatically removed file;
// byte-for-byte publication can still fail partway if the output sink fails.
// EOF at a record boundary does not attest input completeness.
fn write_verified_export(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    digest: &str,
) -> Result<Counts> {
    let mut spool = tempfile::tempfile().context("opening deployed export staging file")?;
    let mut staged = BufWriter::new(&mut spool);
    let counts = select(input, &mut staged, catalog, digest)?;
    staged.flush()?;
    drop(staged);
    spool.rewind()?;
    io::copy(&mut spool, &mut output)?;
    output.flush()?;
    Ok(counts)
}

fn select(
    input: impl BufRead,
    mut output: impl Write,
    catalog: Catalog<'_>,
    digest: &str,
) -> Result<Counts> {
    let mut counts = Counts::default();
    for_each_row(input, digest, |row, line| {
        let kind = row.kind;
        let deployment = classify(row, catalog)?;
        if deployment == Deployment::Deployed {
            output.write_all(line)?;
        }
        counts.record(kind, deployment)
    })?;
    Ok(counts)
}

impl Counts {
    fn record(&mut self, kind: &str, deployment: Deployment) -> Result<()> {
        let total = match deployment {
            Deployment::Deployed => &mut self.deployed,
            Deployment::Excluded => &mut self.excluded,
            Deployment::Unclassified => {
                if let Some(count) = self.unclassified_kinds.get_mut(kind) {
                    bump(count)?;
                } else {
                    self.unclassified_kinds.insert(kind.to_owned(), 1);
                }
                &mut self.unclassified
            }
        };
        bump(total)
    }
}

fn bump(count: &mut u64) -> Result<()> {
    *count = count
        .checked_add(1)
        .context("inventory row count overflow")?;
    Ok(())
}

fn for_each_row(
    mut input: impl BufRead,
    digest: &str,
    mut each: impl FnMut(Row<'_>, &[u8]) -> Result<()>,
) -> Result<()> {
    let mut line = Vec::new();
    ensure!(read_line(&mut input, &mut line)?, "missing export header");
    check_header(&line, digest)?;
    while read_line(&mut input, &mut line)? {
        let row: Row<'_> = serde_json::from_slice(&line)?;
        each(row, &line)?;
    }
    Ok(())
}

fn check_header(line: &[u8], digest: &str) -> Result<()> {
    let header: Header<'_> = serde_json::from_slice(line)?;
    ensure!(
        header.artifact == "aws-inventory.native-export"
            && header.version == 1
            && header.projection == "records",
        "expected a native version 1 records export"
    );
    ensure!(
        header.catalog_digest == digest,
        "export catalog does not match"
    );
    Ok(())
}

fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>) -> Result<bool> {
    line.clear();
    if input.take(MAX_LINE).read_until(b'\n', line)? == 0 {
        return Ok(false);
    }
    ensure!(line.ends_with(b"\n"), "truncated or oversized export line");
    Ok(true)
}

fn record_bytes(hex: &str) -> Result<Vec<u8>> {
    base16ct::lower::decode_vec(hex).map_err(|_| anyhow!("invalid record CBOR hex"))
}

fn rule(kind: &str) -> Option<Rule> {
    use Deployment::{Deployed, Excluded, Unclassified};
    Some(match kind {
        "AWS::EC2::Instance" => Rule::Lifecycle {
            path: &["State", "Name"],
            present: &["pending", "running", "stopping", "stopped", "shutting-down"],
            terminal: &["terminated"],
            owner_path: None,
        },
        // Default VPC components are real, addressable resources regardless of who created them.
        "AWS::EC2::VPC"
        | "AWS::EC2::NetworkAcl"
        | "AWS::EC2::Subnet"
        | "AWS::EC2::SecurityGroup" => Rule::Always(Deployed),
        "AWS::ApiOnly::Ec2SecurityGroupRule" => Rule::Text {
            path: &["GroupOwnerId"],
            test: Test::Account,
            matched: Deployed,
            unmatched: Unclassified,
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
        "AWS::EC2::InternetGateway" => Rule::Always(Deployed),
        "AWS::EC2::RouteTable" => Rule::Always(Deployed),
        "AWS::EC2::DHCPOptions" => Rule::DhcpOptions,
        "AWS::EC2::PrefixList" => Rule::Text {
            path: &["OwnerId"],
            test: Test::Account,
            matched: Deployed,
            unmatched: Excluded,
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
        | "AWS::EC2::VPCBlockPublicAccessOptions" => Rule::Always(Excluded),
        "AWS::EC2::NetworkInterface" => Rule::NetworkInterface,
        "AWS::IAM::Role" => aws_default(
            &["Path"],
            Test::Prefix(&["/aws-service-role/", "/aws-reserved/"]),
        ),
        "AWS::IAM::ManagedPolicy" => aws_default(&["Arn"], Test::Prefix(&["arn:aws:iam::aws:"])),
        "AWS::SSM::Document" => Rule::Text {
            path: &["Owner"],
            test: Test::Account,
            matched: Deployed,
            unmatched: Unclassified,
        },
        "AWS::KMS::Key" => Rule::Text {
            path: &["KeyManager"],
            test: Test::In(&["CUSTOMER"]),
            matched: Deployed,
            unmatched: Excluded,
        },
        "AWS::KMS::Alias" => aws_default(&["AliasName"], Test::Prefix(&["alias/aws/"])),
        // The stack object can exist while its child resources are changing.
        // Listing APIs also return deleted stacks and unexecuted change sets.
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
        "AWS::Events::EventBus" | "AWS::ApiOnly::EventBridgeEventBus" => {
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
        | "AWS::ApiGatewayV2::Route"
        | "AWS::Bedrock::ApplicationInferenceProfile"
        | "AWS::Budgets::Budget"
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
        | "AWS::EC2::Volume"
        | "AWS::ECR::Repository"
        | "AWS::ECS::Cluster"
        | "AWS::ECS::Service"
        | "AWS::ElasticLoadBalancingV2::Listener"
        | "AWS::ElasticLoadBalancingV2::LoadBalancer"
        | "AWS::ElasticLoadBalancingV2::TargetGroup"
        | "AWS::Events::Rule"
        | "AWS::IAM::Group"
        | "AWS::IAM::InstanceProfile"
        | "AWS::IAM::OIDCProvider"
        | "AWS::IAM::SAMLProvider"
        | "AWS::IAM::User"
        | "AWS::Logs::DeliverySource"
        | "AWS::Logs::LogGroup"
        | "AWS::Logs::LogStream"
        | "AWS::Lambda::Function"
        | "AWS::RDS::DBInstance"
        | "AWS::RDS::DBCluster"
        | "AWS::S3::Bucket"
        | "AWS::S3Express::DirectoryBucket"
        | "AWS::Scheduler::Schedule"
        | "AWS::SecretsManager::Secret"
        | "AWS::SSM::Association"
        | "AWS::SSM::Parameter"
        | "AWS::SNS::Topic"
        | "AWS::SQS::Queue"
        | "AWS::StepFunctions::StateMachine"
        | "AWS::WAFv2::WebACL" => Rule::Always(Deployed),
        _ => return None,
    })
}

fn classify(row: Row<'_>, catalog: Catalog<'_>) -> Result<Deployment> {
    match rule(row.kind) {
        None => Ok(Deployment::Unclassified),
        Some(Rule::Always(Deployment::Excluded)) => Ok(Deployment::Excluded),
        Some(rule) => {
            let bytes = record_bytes(row.record_cbor_hex)?;
            decide(MapRef::from_bytes(&bytes)?, rule, catalog, row.account)
        }
    }
}

fn decide(root: MapRef<'_>, rule: Rule, catalog: Catalog<'_>, account: &str) -> Result<Deployment> {
    Ok(match rule {
        Rule::Always(deployment) => deployment,
        Rule::NetworkInterface => network_interface(root, catalog, account)?,
        Rule::Text {
            path,
            test,
            matched,
            unmatched,
        } => match text(root, path, catalog)? {
            Some(value) if test.matches(value, account) => matched,
            Some(_) => unmatched,
            None => Deployment::Unclassified,
        },
        Rule::Lifecycle {
            path,
            present,
            terminal,
            owner_path,
        } => {
            if let Some(owner_path) = owner_path {
                match text(root, owner_path, catalog)? {
                    Some(owner)
                        if AccountId::parse(owner).is_ok() && AccountId::parse(account).is_ok() =>
                    {
                        if owner != account {
                            return Ok(Deployment::Excluded);
                        }
                    }
                    _ => return Ok(Deployment::Unclassified),
                }
            }
            match text(root, path, catalog)? {
                Some(value)
                    if present
                        .iter()
                        .any(|state| state.eq_ignore_ascii_case(value)) =>
                {
                    Deployment::Deployed
                }
                Some(value)
                    if terminal
                        .iter()
                        .any(|state| state.eq_ignore_ascii_case(value)) =>
                {
                    Deployment::Excluded
                }
                _ => Deployment::Unclassified,
            }
        }
        Rule::DhcpOptions => dhcp_options(root, catalog)?,
    })
}

fn network_interface(root: MapRef<'_>, catalog: Catalog<'_>, account: &str) -> Result<Deployment> {
    Ok(match flag(root, "RequesterManaged", catalog)? {
        Some(false) => Deployment::Deployed,
        // A requester-managed interface endpoint ENI is a real network resource in its owner account.
        Some(true)
            if text(root, &["InterfaceType"], catalog)? == Some("vpc_endpoint")
                && AccountId::parse(account).is_ok()
                && text(root, &["OwnerId"], catalog)? == Some(account) =>
        {
            Deployment::Deployed
        }
        _ => Deployment::Unclassified,
    })
}

fn dhcp_options(root: MapRef<'_>, catalog: Catalog<'_>) -> Result<Deployment> {
    let Some(ValueRef::List(configurations)) = field(root, "DhcpConfigurations", catalog)? else {
        return Ok(Deployment::Unclassified);
    };
    let mut domain_seen = false;
    let mut default_domain = true;
    let mut amazon_dns = false;
    let mut other = false;
    for configuration in configurations.iter()? {
        let ValueRef::Map(configuration) = configuration? else {
            return Ok(Deployment::Unclassified);
        };
        let Some(key) = text(configuration, &["Key"], catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        if key != "domain-name" && key != "domain-name-servers" {
            other = true;
        }
        let Some(ValueRef::List(values)) = field(configuration, "Values", catalog)? else {
            return Ok(Deployment::Unclassified);
        };
        for entry in values.iter()? {
            let ValueRef::Map(entry) = entry? else {
                return Ok(Deployment::Unclassified);
            };
            let Some(value) = text(entry, &["Value"], catalog)? else {
                return Ok(Deployment::Unclassified);
            };
            match key {
                "domain-name" => {
                    domain_seen = true;
                    default_domain &=
                        value == "ec2.internal" || value.ends_with(".compute.internal");
                }
                "domain-name-servers" if value == "AmazonProvidedDNS" => amazon_dns = true,
                _ => other = true,
            }
        }
    }
    Ok(if domain_seen && default_domain && amazon_dns && !other {
        Deployment::Unclassified
    } else {
        Deployment::Deployed
    })
}

fn flag(root: MapRef<'_>, name: &str, catalog: Catalog<'_>) -> Result<Option<bool>> {
    Ok(match field(root, name, catalog)? {
        Some(ValueRef::Bool(value)) => Some(value),
        _ => None,
    })
}

fn text<'a>(mut root: MapRef<'a>, path: &[&str], catalog: Catalog<'_>) -> Result<Option<&'a str>> {
    let Some((name, parents)) = path.split_last() else {
        return Ok(None);
    };
    for parent in parents {
        let Some(ValueRef::Map(child)) = field(root, parent, catalog)? else {
            return Ok(None);
        };
        root = child;
    }
    Ok(match field(root, name, catalog)? {
        Some(ValueRef::Text(text)) => Some(text),
        _ => None,
    })
}

fn field<'a>(root: MapRef<'a>, name: &str, catalog: Catalog<'_>) -> Result<Option<ValueRef<'a>>> {
    root.iter()?
        .find_map(|entry| {
            let (key, value) = match entry {
                Ok(pair) => pair,
                Err(error) => return Some(Err(error.into())),
            };
            let key = match key {
                KeyRef::Name(key) => key,
                KeyRef::Field(id) => match catalog.field_name(id) {
                    Ok(key) => key,
                    Err(error) => return Some(Err(error.into())),
                },
            };
            (key == name).then_some(Ok(value))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::record::{Key, Record, Value};
    use serde_json::json;

    fn map(entries: Vec<(&str, Value)>) -> Value {
        Value::Map(
            entries
                .into_iter()
                .map(|(name, value)| (Key::Name(name.to_owned()), value))
                .collect(),
        )
    }

    fn text_value(value: &str) -> Value {
        Value::Text(value.to_owned())
    }

    fn export(rows: &[(&str, &str, Value)]) -> Result<Vec<u8>> {
        let header = json!({"artifact":"aws-inventory.native-export","version":1,
            "projection":"records","catalog_digest":"test"});
        let mut source = format!("{header}\n");
        for (kind, id, value) in rows {
            let record = Record::encode(value)?;
            let row = json!({"account":"000000000000","kind":kind,"id":id,"record_cbor_hex":base16ct::lower::encode_string(record.as_bytes())});
            source.push_str(&row.to_string());
            source.push('\n');
        }
        Ok(source.into_bytes())
    }

    fn run_export(source: &[u8]) -> Result<(Counts, Vec<serde_json::Value>)> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let mut output = Vec::new();
        let counts = select(source, &mut output, catalog, "test")?;
        let rows = output
            .split(|b| *b == b'\n')
            .filter(|line| !line.is_empty())
            .map(serde_json::from_slice::<serde_json::Value>)
            .collect::<std::result::Result<_, _>>()?;
        Ok((counts, rows))
    }

    #[test]
    fn late_fatal_row_never_publishes_valid_prefix() -> Result<()> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let valid = export(&[("AWS::S3::Bucket", "early-bucket", map(vec![]))])?;
        let rows = valid.split_inclusive(|byte| *byte == b'\n').skip(1);
        let mut input = valid.clone();
        for row in rows.cycle().take(2048) {
            input.extend_from_slice(row);
        }
        assert!(input.len() > 64 * 1024);
        input.extend_from_slice(b"{malformed}\n");
        let mut output = Vec::new();
        assert!(write_verified_export(input.as_slice(), &mut output, catalog, "test").is_err());
        assert_eq!(output.len(), 0, "fatal export leaked selected bytes");
        Ok(())
    }

    #[test]
    fn valid_export_keeps_selected_bytes_in_input_order() -> Result<()> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let source = export(&[
            ("AWS::S3::Bucket", "z-first", map(vec![])),
            ("AWS::ApiOnly::IAMAccountAlias", "skip", map(vec![])),
            ("AWS::S3::Bucket", "a-last", map(vec![])),
        ])?;
        let mut input = Vec::new();
        let mut expected = Vec::new();
        for (index, line) in source.split_inclusive(|byte| *byte == b'\n').enumerate() {
            if index == 1 || index == 3 {
                input.extend_from_slice(b"  ");
                expected.extend_from_slice(b"  ");
                expected.extend_from_slice(line);
            }
            input.extend_from_slice(line);
        }
        let mut output = Vec::new();
        let counts = write_verified_export(input.as_slice(), &mut output, catalog, "test")?;
        assert_eq!(output, expected);
        assert_eq!(counts.deployed, 2);
        assert_eq!(counts.excluded, 1);
        assert_eq!(counts.unclassified, 0);
        Ok(())
    }

    fn ids(rows: &[serde_json::Value]) -> Vec<Option<&str>> {
        rows.iter()
            .map(|row| row.get("id").and_then(serde_json::Value::as_str))
            .collect()
    }

    #[test]
    fn counts_enabled_and_disabled_eventbridge_rules_by_exact_arn() -> Result<()> {
        let enabled =
            "arn:aws:events:us-east-1:000000000000:rule/inventory-reporter-bus/inventory-enabled";
        let disabled =
            "arn:aws:events:us-east-1:000000000000:rule/inventory-reporter-bus/inventory-disabled";
        let kind = "AWS::Events::Rule";
        let row = |id: &str, state: &str| {
            map(vec![("Arn", text_value(id)), ("State", text_value(state))])
        };
        let source = export(&[
            (kind, disabled, row(disabled, "DISABLED")),
            (kind, enabled, row(enabled, "ENABLED")),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(ids(&rows), vec![Some(disabled), Some(enabled)]);
        assert_eq!(counts.deployed, 2);
        assert!(counts.unclassified_kinds.is_empty());

        let (counts, rows) = run_export(&export(&[(kind, disabled, row(disabled, "DISABLED"))])?)?;
        assert_eq!(ids(&rows), vec![Some(disabled)]);
        assert_eq!(counts.deployed, 1);
        assert!(counts.unclassified_kinds.is_empty());
        Ok(())
    }

    #[test]
    fn counts_ecr_repositories_without_inferring_creation_templates() -> Result<()> {
        let first = "arn:aws:ecr:us-east-1:000000000000:repository/inventory-one";
        let second = "arn:aws:ecr:us-east-1:000000000000:repository/inventory-two";
        let kind = "AWS::ECR::Repository";
        let row = |id: &str| map(vec![("RepositoryArn", text_value(id))]);
        let template = (
            "AWS::ECR::RepositoryCreationTemplate",
            "example",
            map(vec![]),
        );
        let source = export(&[
            (kind, first, row(first)),
            (kind, second, row(second)),
            template,
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(ids(&rows), vec![Some(first), Some(second)]);
        assert_eq!(
            counts
                .unclassified_kinds
                .get("AWS::ECR::RepositoryCreationTemplate"),
            Some(&1)
        );

        let (counts, rows) = run_export(&export(&[(kind, second, row(second))])?)?;
        assert_eq!(ids(&rows), vec![Some(second)]);
        assert!(counts.unclassified_kinds.is_empty());
        Ok(())
    }

    #[test]
    fn counts_metric_composite_and_log_alarms_in_native_export() -> Result<()> {
        let metric = "arn:aws:cloudwatch:us-east-1:000000000000:alarm:inventory-metric";
        let composite = "arn:aws:cloudwatch:us-east-1:000000000000:alarm:inventory-composite";
        let log = "arn:aws:cloudwatch:us-east-1:000000000000:alarm:inventory-log";
        let unknown = "AWS::CloudWatch::FutureAlarm";
        let source = export(&[
            (
                "AWS::CloudWatch::Alarm",
                metric,
                map(vec![("AlarmArn", text_value(metric))]),
            ),
            (
                "AWS::CloudWatch::CompositeAlarm",
                composite,
                map(vec![("AlarmArn", text_value(composite))]),
            ),
            (
                "AWS::CloudWatch::LogAlarm",
                log,
                map(vec![("AlarmArn", text_value(log))]),
            ),
            (unknown, "not-a-known-alarm-kind", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(ids(&rows), [Some(metric), Some(composite), Some(log)]);
        assert_eq!(counts.deployed, 3);
        assert_eq!(counts.excluded, 0);
        assert_eq!(
            counts.unclassified_kinds,
            BTreeMap::from([(unknown.to_owned(), 1)])
        );
        Ok(())
    }

    #[test]
    fn counts_caller_owned_regional_s3_directory_buckets() -> Result<()> {
        let kind = "AWS::S3Express::DirectoryBucket";
        let name = "inventory-storage-one--use1-az1--x-s3";
        let arn =
            "arn:aws:s3express:us-east-1:000000000000:bucket/inventory-storage-one--use1-az1--x-s3";
        let name_only = "inventory-storage-two--use1-az1--x-s3";
        let source = export(&[
            (
                kind,
                arn,
                map(vec![
                    ("Name", text_value(name)),
                    ("BucketArn", text_value(arn)),
                ]),
            ),
            (kind, name_only, map(vec![("Name", text_value(name_only))])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 2,
                ..Counts::default()
            }
        );
        assert_eq!(ids(&rows), [Some(arn), Some(name_only)]);
        Ok(())
    }

    #[test]
    fn cloudformation_counts_existing_stacks_through_lifecycle_changes() -> Result<()> {
        let kind = "AWS::CloudFormation::Stack";
        let alias = "AWS::ApiOnly::CloudFormationStack";
        let state = |value| map(vec![("StackStatus", text_value(value))]);
        let source = export(&[
            (kind, "creating", state("CREATE_IN_PROGRESS")),
            (kind, "complete", state("CREATE_COMPLETE")),
            (kind, "updating", state("UPDATE_IN_PROGRESS")),
            (kind, "deleting", state("DELETE_IN_PROGRESS")),
            (kind, "delete-failed", state("DELETE_FAILED")),
            (alias, "rolling-back", state("UPDATE_ROLLBACK_IN_PROGRESS")),
            (kind, "deleted", state("DELETE_COMPLETE")),
            (kind, "placeholder", state("REVIEW_IN_PROGRESS")),
            (kind, "future", state("FUTURE_STATE")),
            (kind, "not-reported", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            ids(&rows),
            [
                Some("creating"),
                Some("complete"),
                Some("updating"),
                Some("deleting"),
                Some("delete-failed"),
                Some("rolling-back"),
            ]
        );
        assert_eq!(counts.deployed, 6);
        assert_eq!(counts.excluded, 2);
        assert_eq!(counts.unclassified, 2);
        Ok(())
    }

    #[test]
    fn gateway_lifecycle_distinguishes_present_terminal_and_unknown() -> Result<()> {
        let nat = "AWS::EC2::NatGateway";
        let transit = "AWS::EC2::TransitGateway";
        let state = |value| map(vec![("State", text_value(value))]);
        let transit_state = |value, owner| {
            map(vec![
                ("State", text_value(value)),
                ("OwnerId", text_value(owner)),
            ])
        };
        let owned = |value| transit_state(value, "000000000000");
        let source = export(&[
            (nat, "nat-pending", state("pending")),
            (nat, "nat-available", state("available")),
            (nat, "nat-deleting", state("deleting")),
            (nat, "nat-deleted", state("deleted")),
            (nat, "nat-failed", state("failed")),
            (nat, "nat-future", state("future-state")),
            (nat, "nat-no-state", map(vec![])),
            (transit, "tgw-pending", owned("pending")),
            (transit, "tgw-available", owned("available")),
            (transit, "tgw-modifying", owned("modifying")),
            (transit, "tgw-deleting", owned("deleting")),
            (transit, "tgw-deleted", owned("deleted")),
            (transit, "tgw-future", owned("future-state")),
            (
                transit,
                "tgw-shared",
                transit_state("available", "111111111111"),
            ),
            (
                transit,
                "tgw-malformed-owner",
                transit_state("available", "invalid"),
            ),
            (transit, "tgw-no-owner", state("available")),
            (transit, "tgw-no-state", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 7,
                excluded: 4,
                unclassified: 6,
                unclassified_kinds: [(nat.to_owned(), 2), (transit.to_owned(), 4)].into(),
            }
        );
        assert_eq!(
            ids(&rows),
            [
                Some("nat-pending"),
                Some("nat-available"),
                Some("nat-deleting"),
                Some("tgw-pending"),
                Some("tgw-available"),
                Some("tgw-modifying"),
                Some("tgw-deleting"),
            ]
        );
        Ok(())
    }

    #[test]
    fn security_group_rule_counts_each_observed_rule_owned_by_the_account() -> Result<()> {
        let kind = "AWS::ApiOnly::Ec2SecurityGroupRule";
        let rule = |id, owner, referenced| {
            let mut fields = vec![("SecurityGroupRuleId", text_value(id))];
            if let Some(owner) = owner {
                fields.push(("GroupOwnerId", text_value(owner)));
            }
            if let Some(referenced) = referenced {
                fields.push((
                    "ReferencedGroupInfo",
                    map(vec![("GroupId", text_value(referenced))]),
                ));
            }
            map(fields)
        };
        let source = export(&[
            (
                kind,
                "sgr-default-egress",
                rule("sgr-default-egress", Some("000000000000"), None),
            ),
            (
                kind,
                "sgr-explicit-reference",
                rule(
                    "sgr-explicit-reference",
                    Some("000000000000"),
                    Some("sg-other"),
                ),
            ),
            (
                kind,
                "sgr-foreign",
                rule("sgr-foreign", Some("123456789012"), None),
            ),
            (kind, "sgr-no-owner", rule("sgr-no-owner", None, None)),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            ids(&rows),
            vec![Some("sgr-default-egress"), Some("sgr-explicit-reference")]
        );
        assert_eq!(counts.deployed, 2);
        assert_eq!(counts.excluded, 0);
        assert_eq!(counts.unclassified, 2);
        Ok(())
    }

    #[test]
    fn instance_lifecycle_distinguishes_present_terminal_and_unknown() -> Result<()> {
        let kind = "AWS::EC2::Instance";
        let state = |value| map(vec![("State", map(vec![("Name", text_value(value))]))]);
        let source = export(&[
            (kind, "i-pending", state("pending")),
            (kind, "i-running", state("running")),
            (kind, "i-stopping", state("stopping")),
            (kind, "i-stopped", state("stopped")),
            (kind, "i-shutting-down", state("shutting-down")),
            (kind, "i-terminated", state("terminated")),
            (kind, "i-future", state("future-state")),
            (kind, "i-missing", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            (counts.deployed, counts.excluded, counts.unclassified),
            (5, 1, 2)
        );
        assert_eq!(counts.unclassified_kinds.get(kind), Some(&2));
        assert_eq!(
            ids(&rows),
            [
                Some("i-pending"),
                Some("i-running"),
                Some("i-stopping"),
                Some("i-stopped"),
                Some("i-shutting-down"),
            ]
        );
        Ok(())
    }

    #[test]
    fn counts_allocated_elastic_ips_once_regardless_of_association() -> Result<()> {
        let source = export(&[
            (
                "AWS::EC2::EIP",
                "192.0.2.1",
                map(vec![
                    ("PublicIp", text_value("192.0.2.1")),
                    ("AllocationId", text_value("eipalloc-1")),
                    ("AssociationId", text_value("eipassoc-1")),
                ]),
            ),
            (
                "AWS::EC2::EIP",
                "192.0.2.2",
                map(vec![
                    ("PublicIp", text_value("192.0.2.2")),
                    ("AllocationId", text_value("eipalloc-2")),
                ]),
            ),
            (
                "AWS::ApiOnly::Ec2AddressAttribute",
                "eipalloc-1",
                map(vec![
                    ("AllocationId", text_value("eipalloc-1")),
                    ("PtrRecord", text_value("fixture.example")),
                ]),
            ),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(counts.deployed, 2);
        assert_eq!(counts.excluded, 1);
        assert_eq!(counts.unclassified, 0);
        assert_eq!(ids(&rows), [Some("192.0.2.1"), Some("192.0.2.2")]);
        Ok(())
    }

    #[test]
    fn counts_requester_managed_endpoint_eni_only_in_its_proven_owner_account() -> Result<()> {
        let kind = "AWS::EC2::NetworkInterface";
        let managed = |interface_type, owner| {
            let mut fields = vec![
                ("RequesterManaged", Value::Bool(true)),
                ("InterfaceType", text_value(interface_type)),
            ];
            if let Some(owner) = owner {
                fields.push(("OwnerId", text_value(owner)));
            }
            map(fields)
        };
        let source = export(&[
            (
                kind,
                "eni-ordinary",
                map(vec![("RequesterManaged", Value::Bool(false))]),
            ),
            (
                kind,
                "eni-owned-endpoint",
                managed("vpc_endpoint", Some("000000000000")),
            ),
            (
                kind,
                "eni-foreign-endpoint",
                managed("vpc_endpoint", Some("111111111111")),
            ),
            (kind, "eni-owner-unknown", managed("vpc_endpoint", None)),
            (
                kind,
                "eni-unsupported-type",
                managed("nat_gateway", Some("000000000000")),
            ),
            (
                kind,
                "eni-management-unknown",
                map(vec![
                    ("InterfaceType", text_value("vpc_endpoint")),
                    ("OwnerId", text_value("000000000000")),
                ]),
            ),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(counts.deployed, 2);
        assert_eq!(counts.excluded, 0);
        assert_eq!(counts.unclassified, 4);
        assert_eq!(counts.unclassified_kinds.get(kind), Some(&4));
        assert_eq!(
            ids(&rows),
            [Some("eni-ordinary"), Some("eni-owned-endpoint")]
        );
        Ok(())
    }

    #[test]
    fn exports_only_identified_deployments_from_a_mixed_snapshot() -> Result<()> {
        let source = export(&[
            (
                "AWS::EC2::VPC",
                "vpc-default",
                map(vec![("IsDefault", Value::Bool(true))]),
            ),
            (
                "AWS::EC2::VPC",
                "vpc-created",
                map(vec![("IsDefault", Value::Bool(false))]),
            ),
            ("AWS::EC2::VPC", "vpc-unknown", map(vec![])),
            (
                "AWS::ApiOnly::Ec2AccountAttribute",
                "account-limit",
                map(vec![]),
            ),
            ("AWS::S3::Bucket", "bucket-created", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 4,
                excluded: 1,
                unclassified: 0,
                unclassified_kinds: BTreeMap::new(),
            }
        );
        assert_eq!(
            ids(&rows),
            [
                Some("vpc-default"),
                Some("vpc-created"),
                Some("vpc-unknown"),
                Some("bucket-created")
            ]
        );
        assert!(run_export_with_catalog_digest(&source, "wrong-catalog").is_err());
        Ok(())
    }

    #[test]
    fn counts_real_child_resources_but_not_settings_or_quotas() -> Result<()> {
        let source = export(&[
            ("AWS::SQS::Queue", "orders.fifo", map(vec![])),
            ("AWS::Logs::LogStream", "app/worker", map(vec![])),
            (
                "AWS::ElasticLoadBalancingV2::LoadBalancer",
                "app-lb",
                map(vec![]),
            ),
            (
                "AWS::ElasticLoadBalancingV2::Listener",
                "app-listener",
                map(vec![]),
            ),
            (
                "AWS::ElasticLoadBalancingV2::TargetGroup",
                "app-targets",
                map(vec![]),
            ),
            (
                "AWS::ApiOnly::EcsAccountSetting",
                "serviceLongArnFormat",
                map(vec![]),
            ),
            (
                "AWS::ApiOnly::ElasticLoadBalancingV2AccountLimit",
                "target-groups",
                map(vec![]),
            ),
            (
                "AWS::ApiOnly::DynamoDBGlobalTableSettings",
                "orders-settings",
                map(vec![]),
            ),
            (
                "AWS::ApiOnly::IAMAccountAlias",
                "account-alias",
                map(vec![]),
            ),
            ("AWS::Fictional::Resource", "unknown-kind", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 5,
                excluded: 4,
                unclassified: 1,
                unclassified_kinds: BTreeMap::from([("AWS::Fictional::Resource".to_owned(), 1)]),
            }
        );
        assert_eq!(
            ids(&rows),
            [
                Some("orders.fifo"),
                Some("app/worker"),
                Some("app-lb"),
                Some("app-listener"),
                Some("app-targets"),
            ],
        );
        Ok(())
    }

    #[test]
    fn counts_present_vpc_connections_but_not_terminal_or_unknown_states() -> Result<()> {
        const ENDPOINT: &str = "AWS::EC2::VPCEndpoint";
        const PEERING: &str = "AWS::EC2::VPCPeeringConnection";
        let field = |id, value| -> Result<Value> {
            Ok(Value::Map(BTreeMap::from([(
                Key::Field(inventory_core::record::FieldId::new(id)?),
                value,
            )])))
        };
        // These numeric fields match the generated EC2 SDK record emission.
        let endpoint = |state| field(26130, text_value(state));
        let peering = |state| field(26218, field(4497, text_value(state))?);
        let source = export(&[
            (ENDPOINT, "vpce-available", endpoint("Available")?),
            (ENDPOINT, "vpce-pending", endpoint("pendingAcceptance")?),
            (ENDPOINT, "vpce-partial", endpoint("Partial")?),
            (ENDPOINT, "vpce-deleting", endpoint("Deleting")?),
            (ENDPOINT, "vpce-deleted", endpoint("Deleted")?),
            (ENDPOINT, "vpce-rejected", endpoint("Rejected")?),
            (ENDPOINT, "vpce-failed", endpoint("Failed")?),
            (ENDPOINT, "vpce-expired", endpoint("Expired")?),
            (ENDPOINT, "vpce-unknown", endpoint("FutureState")?),
            (ENDPOINT, "vpce-absent", map(vec![])),
            (PEERING, "pcx-active", peering("active")?),
            (PEERING, "pcx-initiating", peering("initiating-request")?),
            (PEERING, "pcx-deleting", peering("deleting")?),
            (PEERING, "pcx-deleted", peering("deleted")?),
            (PEERING, "pcx-rejected", peering("rejected")?),
            (PEERING, "pcx-failed", peering("failed")?),
            (PEERING, "pcx-expired", peering("expired")?),
            (PEERING, "pcx-unknown", peering("future-state")?),
            (PEERING, "pcx-absent", map(vec![])),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 7,
                excluded: 8,
                unclassified: 4,
                unclassified_kinds: BTreeMap::from([
                    (ENDPOINT.to_owned(), 2),
                    (PEERING.to_owned(), 2)
                ]),
            }
        );
        assert_eq!(
            ids(&rows),
            [
                Some("vpce-available"),
                Some("vpce-pending"),
                Some("vpce-partial"),
                Some("vpce-deleting"),
                Some("pcx-active"),
                Some("pcx-initiating"),
                Some("pcx-deleting"),
            ]
        );
        Ok(())
    }

    #[test]
    fn counts_default_named_network_resources_but_not_account_metadata() -> Result<()> {
        let source = export(&[
            (
                "AWS::EC2::VPC",
                "vpc-default",
                map(vec![("IsDefault", Value::Bool(true))]),
            ),
            (
                "AWS::EC2::Subnet",
                "subnet-default",
                map(vec![("DefaultForAz", Value::Bool(true))]),
            ),
            (
                "AWS::EC2::SecurityGroup",
                "sg-default",
                map(vec![
                    ("GroupName", text_value("default")),
                    ("VpcId", text_value("vpc-custom")),
                ]),
            ),
            (
                "AWS::EC2::NetworkAcl",
                "acl-default",
                map(vec![("IsDefault", Value::Bool(true))]),
            ),
            (
                "AWS::ApiOnly::Ec2AccountAttribute",
                "max-instances",
                map(vec![]),
            ),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            (counts.deployed, counts.excluded, counts.unclassified),
            (4, 1, 0)
        );
        assert_eq!(
            ids(&rows),
            [
                Some("vpc-default"),
                Some("subnet-default"),
                Some("sg-default"),
                Some("acl-default")
            ]
        );
        Ok(())
    }

    #[test]
    fn counts_ecs_clusters_and_services_but_not_settings_or_groupings() -> Result<()> {
        let cluster = "arn:aws:ecs:us-east-1:000000000000:cluster/default";
        let service = "arn:aws:ecs:us-east-1:000000000000:service/default/orders";
        let source = export(&[
            (
                "AWS::ECS::Cluster",
                cluster,
                map(vec![("$value", text_value(cluster))]),
            ),
            (
                "AWS::ECS::Service",
                service,
                map(vec![("$value", text_value(service))]),
            ),
            (
                "AWS::ApiOnly::EcsAccountSetting",
                "serviceLongArnFormat",
                map(vec![]),
            ),
            (
                "AWS::ApiOnly::EcsAttribute",
                "ecs.capability.task-eni",
                map(vec![]),
            ),
            (
                "AWS::ApiOnly::EcsTaskDefinitionFamily",
                "orders",
                map(vec![("$value", text_value("orders"))]),
            ),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 2,
                excluded: 3,
                ..Counts::default()
            }
        );
        assert_eq!(ids(&rows), [Some(cluster), Some(service)]);
        Ok(())
    }

    fn run_export_with_catalog_digest(source: &[u8], digest: &str) -> Result<Counts> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        select(source, &mut Vec::new(), catalog, digest)
    }

    #[test]
    fn network_and_service_defaults_follow_their_owning_evidence() -> Result<()> {
        let source = export(&[
            (
                "AWS::EC2::VPC",
                "vpc-default",
                map(vec![
                    ("VpcId", text_value("vpc-default")),
                    ("IsDefault", Value::Bool(true)),
                ]),
            ),
            (
                "AWS::EC2::VPC",
                "vpc-custom",
                map(vec![
                    ("VpcId", text_value("vpc-custom")),
                    ("IsDefault", Value::Bool(false)),
                ]),
            ),
            (
                "AWS::EC2::InternetGateway",
                "igw-default",
                map(vec![(
                    "Attachments",
                    Value::List(vec![map(vec![("VpcId", text_value("vpc-default"))])]),
                )]),
            ),
            (
                "AWS::EC2::InternetGateway",
                "igw-custom",
                map(vec![(
                    "Attachments",
                    Value::List(vec![map(vec![("VpcId", text_value("vpc-custom"))])]),
                )]),
            ),
            (
                "AWS::EC2::InternetGateway",
                "igw-detached",
                map(vec![("Attachments", Value::List(vec![]))]),
            ),
            (
                "AWS::EC2::RouteTable",
                "rtb-main",
                map(vec![(
                    "Associations",
                    Value::List(vec![map(vec![("Main", Value::Bool(true))])]),
                )]),
            ),
            (
                "AWS::EC2::RouteTable",
                "rtb-custom",
                map(vec![(
                    "Associations",
                    Value::List(vec![map(vec![("Main", Value::Bool(false))])]),
                )]),
            ),
            (
                "AWS::EC2::DHCPOptions",
                "dopt-default",
                map(vec![(
                    "DhcpConfigurations",
                    Value::List(vec![
                        map(vec![
                            ("Key", text_value("domain-name")),
                            (
                                "Values",
                                Value::List(vec![map(vec![("Value", text_value("ec2.internal"))])]),
                            ),
                        ]),
                        map(vec![
                            ("Key", text_value("domain-name-servers")),
                            (
                                "Values",
                                Value::List(vec![map(vec![(
                                    "Value",
                                    text_value("AmazonProvidedDNS"),
                                )])]),
                            ),
                        ]),
                    ]),
                )]),
            ),
            (
                "AWS::EC2::DHCPOptions",
                "dopt-custom",
                map(vec![(
                    "DhcpConfigurations",
                    Value::List(vec![map(vec![
                        ("Key", text_value("domain-name")),
                        (
                            "Values",
                            Value::List(vec![map(vec![("Value", text_value("corp.example.com"))])]),
                        ),
                    ])]),
                )]),
            ),
            (
                "AWS::Cassandra::Table",
                "system-table",
                map(vec![("keyspaceName", text_value("system_schema"))]),
            ),
            (
                "AWS::Cassandra::Table",
                "orders-table",
                map(vec![("keyspaceName", text_value("orders"))]),
            ),
            (
                "AWS::ApiOnly::ElasticsearchPackage",
                "analysis-pkg",
                map(vec![("PackageName", text_value("analysis-nori"))]),
            ),
            (
                "AWS::ApiOnly::ElasticsearchPackage",
                "custom-pkg",
                map(vec![("PackageName", text_value("custom-dict"))]),
            ),
        ])?;
        let (counts, rows) = run_export(&source)?;
        assert_eq!(
            counts,
            Counts {
                deployed: 9,
                excluded: 1,
                unclassified: 3,
                unclassified_kinds: BTreeMap::from([
                    ("AWS::ApiOnly::ElasticsearchPackage".to_owned(), 2),
                    ("AWS::EC2::DHCPOptions".to_owned(), 1),
                ]),
            }
        );
        assert_eq!(
            ids(&rows),
            [
                Some("vpc-default"),
                Some("vpc-custom"),
                Some("igw-default"),
                Some("igw-custom"),
                Some("igw-detached"),
                Some("rtb-main"),
                Some("rtb-custom"),
                Some("dopt-custom"),
                Some("orders-table"),
            ]
        );
        Ok(())
    }
    #[test]
    fn scratch_timing_diagnostic() -> Result<()> {
        let catalog = Catalog::open(include_bytes!("../catalog/aws-api.catalog"))?;
        let unit = export(&[("AWS::S3::Bucket", "repeat", map(vec![]))])?;
        let header = unit.iter().position(|b| *b == b'\n').context("header")? + 1;
        let rows = 65_536_usize;
        let mut src = Vec::with_capacity(header + (unit.len() - header) * rows);
        src.extend_from_slice(&unit[..header]);
        for _ in 0..rows {
            src.extend_from_slice(&unit[header..]);
        }
        println!("{} input bytes; {} selected bytes", src.len(), src.len() - header);
        for rep in 0..8 {
            for staged in if rep % 2 == 0 { [false, true] } else { [true, false] } {
                let start = std::time::Instant::now();
                let out = if staged {
                    write_verified_export(src.as_slice(), io::sink(), catalog, "test")?
                } else {
                    select(src.as_slice(), BufWriter::new(io::sink()), catalog, "test")?
                };
                let ms = start.elapsed().as_secs_f64() * 1_000.0;
                assert_eq!(out.deployed, rows as u64);
                println!("{rep} {staged} {ms:.3}");
            }
        }
        Ok(())
    }
}
