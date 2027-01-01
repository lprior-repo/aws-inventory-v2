use super::{ACCOUNT, REGION, TestResult, runtime::NativeRuntime};
use aws_sdk_ec2::types::ResourceType;
use inventory_core::{
    inventory::{AccountId, Edge, EdgeSource, Kind, Region, ResourceId, ResourceKey},
    record::Value,
};
use std::collections::BTreeMap;

pub(super) type Listing = BTreeMap<ResourceKey, ListedResource>;

pub(super) struct ListedResource {
    pub fields: BTreeMap<String, Value>,
    vpc: Option<ResourceId>,
}

const EC2_RESOURCES: &[(&str, &[&str])] = &[
    ("AWS::EC2::VPC", &["CidrBlock"]),
    ("AWS::EC2::Subnet", &["CidrBlock"]),
    ("AWS::EC2::RouteTable", &["RouteTableId"]),
    ("AWS::EC2::SecurityGroup", &["GroupName", "Description"]),
];
const TAGGED: &[(&str, &str)] = &[
    ("vpc", "AWS::EC2::VPC"),
    ("subnet", "AWS::EC2::Subnet"),
    ("route-table", "AWS::EC2::RouteTable"),
    ("security-group", "AWS::EC2::SecurityGroup"),
];

pub(super) fn vpc_edges(listed: &Listing) -> TestResult<impl Iterator<Item = Edge> + '_> {
    let vpc_kind = Kind::parse("AWS::EC2::VPC")?;
    let relation = inventory_core::inventory::Relation::parse("IN_VPC")?;
    Ok(listed.iter().filter_map(move |(from, resource)| {
        resource.vpc.as_ref().map(|id| Edge {
            from: from.clone(),
            to: ResourceKey {
                account: from.account.clone(),
                region: from.region.clone(),
                kind: vpc_kind.clone(),
                id: id.clone(),
            },
            relation: relation.clone(),
            source: EdgeSource::ReviewedRule,
        })
    }))
}

pub(super) fn supports(kind: &Kind) -> bool {
    EC2_RESOURCES.iter().any(|(name, _)| *name == kind.as_str())
        || kind.as_str() == "AWS::RDS::DBParameterGroup"
}

pub(super) async fn read(native: &NativeRuntime) -> TestResult<Listing> {
    let context = native.sdk_context("native-listing-oracle").await?;
    let ec2 = aws_sdk_ec2::Client::new(context.sdk_config());
    let rds = aws_sdk_rds::Client::new(context.sdk_config());
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let mut listed = Listing::new();
    list_vpcs(&ec2, &account, &region, &mut listed).await?;
    list_subnets(&ec2, &account, &region, &mut listed).await?;
    list_route_tables(&ec2, &account, &region, &mut listed).await?;
    list_security_groups(&ec2, &account, &region, &mut listed).await?;
    list_db_parameter_groups(&rds, &account, &region, &mut listed).await?;
    Ok(listed)
}

async fn list_vpcs(
    client: &aws_sdk_ec2::Client,
    account: &AccountId,
    region: &Region,
    listed: &mut Listing,
) -> TestResult {
    let mut cursor = None;
    for _ in 0..100 {
        let page = client
            .describe_vpcs()
            .max_results(100)
            .set_next_token(cursor.clone())
            .send()
            .await?;
        for vpc in page.vpcs() {
            let id = required(vpc.vpc_id(), "DescribeVpcs.vpcId")?;
            let cidr = required(vpc.cidr_block(), "DescribeVpcs.cidrBlock")?;
            insert_resource(
                listed,
                account,
                region,
                "AWS::EC2::VPC",
                id,
                None,
                &[("CidrBlock", cidr)],
            )?;
        }
        if !advance(&mut cursor, page.next_token(), "DescribeVpcs")? {
            return Ok(());
        }
    }
    Err("DescribeVpcs exceeded the listing page budget".into())
}

async fn list_subnets(
    client: &aws_sdk_ec2::Client,
    account: &AccountId,
    region: &Region,
    listed: &mut Listing,
) -> TestResult {
    let mut cursor = None;
    for _ in 0..100 {
        let page = client
            .describe_subnets()
            .max_results(100)
            .set_next_token(cursor.clone())
            .send()
            .await?;
        for subnet in page.subnets() {
            let id = required(subnet.subnet_id(), "DescribeSubnets.subnetId")?;
            let cidr = required(subnet.cidr_block(), "DescribeSubnets.cidrBlock")?;
            let vpc = subnet.vpc_id();
            insert_resource(
                listed,
                account,
                region,
                "AWS::EC2::Subnet",
                id,
                vpc,
                &[("CidrBlock", cidr)],
            )?;
        }
        if !advance(&mut cursor, page.next_token(), "DescribeSubnets")? {
            return Ok(());
        }
    }
    Err("DescribeSubnets exceeded the listing page budget".into())
}

async fn list_route_tables(
    client: &aws_sdk_ec2::Client,
    account: &AccountId,
    region: &Region,
    listed: &mut Listing,
) -> TestResult {
    let mut cursor = None;
    for _ in 0..100 {
        let page = client
            .describe_route_tables()
            .max_results(100)
            .set_next_token(cursor.clone())
            .send()
            .await?;
        for table in page.route_tables() {
            let id = required(table.route_table_id(), "DescribeRouteTables.routeTableId")?;
            insert_resource(
                listed,
                account,
                region,
                "AWS::EC2::RouteTable",
                id,
                table.vpc_id(),
                &[("RouteTableId", id)],
            )?;
        }
        if !advance(&mut cursor, page.next_token(), "DescribeRouteTables")? {
            return Ok(());
        }
    }
    Err("DescribeRouteTables exceeded the listing page budget".into())
}

async fn list_security_groups(
    client: &aws_sdk_ec2::Client,
    account: &AccountId,
    region: &Region,
    listed: &mut Listing,
) -> TestResult {
    let mut cursor = None;
    for _ in 0..100 {
        let page = client
            .describe_security_groups()
            .max_results(100)
            .set_next_token(cursor.clone())
            .send()
            .await?;
        for group in page.security_groups() {
            let id = required(group.group_id(), "DescribeSecurityGroups.groupId")?;
            let name = required(group.group_name(), "DescribeSecurityGroups.groupName")?;
            let description = required(group.description(), "DescribeSecurityGroups.description")?;
            insert_resource(
                listed,
                account,
                region,
                "AWS::EC2::SecurityGroup",
                id,
                group.vpc_id(),
                &[("GroupName", name), ("Description", description)],
            )?;
        }
        if !advance(&mut cursor, page.next_token(), "DescribeSecurityGroups")? {
            return Ok(());
        }
    }
    Err("DescribeSecurityGroups exceeded the listing page budget".into())
}

async fn list_db_parameter_groups(
    client: &aws_sdk_rds::Client,
    account: &AccountId,
    region: &Region,
    listed: &mut Listing,
) -> TestResult {
    let mut cursor = None;
    for _ in 0..100 {
        let page = client
            .describe_db_parameter_groups()
            .max_records(20)
            .set_marker(cursor.clone())
            .send()
            .await?;
        for group in page.db_parameter_groups() {
            let id = required(
                group.db_parameter_group_arn(),
                "DescribeDBParameterGroups.DBParameterGroupArn",
            )?;
            let name = required(
                group.db_parameter_group_name(),
                "DescribeDBParameterGroups.DBParameterGroupName",
            )?;
            let family = required(
                group.db_parameter_group_family(),
                "DescribeDBParameterGroups.DBParameterGroupFamily",
            )?;
            let description =
                required(group.description(), "DescribeDBParameterGroups.Description")?;
            insert_resource(
                listed,
                account,
                region,
                "AWS::RDS::DBParameterGroup",
                id,
                None,
                &[
                    ("DBParameterGroupName", name),
                    ("DBParameterGroupFamily", family),
                    ("Description", description),
                ],
            )?;
        }
        if !advance(&mut cursor, page.marker(), "DescribeDBParameterGroups")? {
            return Ok(());
        }
    }
    Err("DescribeDBParameterGroups exceeded the listing page budget".into())
}

fn insert_resource(
    listed: &mut Listing,
    account: &AccountId,
    region: &Region,
    kind: &str,
    id: &str,
    vpc: Option<&str>,
    fields: &[(&str, &str)],
) -> TestResult {
    let inner_fields = fields
        .iter()
        .map(|(name, value)| ((*name).to_owned(), Value::Text((*value).to_owned())))
        .collect();
    let key = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    };
    let resource = ListedResource {
        fields: inner_fields,
        vpc: vpc.map(ResourceId::parse).transpose()?,
    };
    if listed.insert(key, resource).is_some() {
        return Err(format!("duplicate independently listed {kind} resource {id}").into());
    }
    Ok(())
}

pub(super) async fn tags(native: &NativeRuntime) -> TestResult<super::tags::TagSets> {
    let context = native.sdk_context("native-tag-oracle").await?;
    let client = aws_sdk_ec2::Client::new(context.sdk_config());
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(REGION)?;
    let mut listed = super::tags::TagSets::new();
    let mut cursor = None;
    for _ in 0..100 {
        let page = client
            .describe_tags()
            .max_results(100)
            .set_next_token(cursor.clone())
            .send()
            .await?;
        for tag in page.tags() {
            let resource_type = required(
                tag.resource_type().map(ResourceType::as_str),
                "DescribeTags.resourceType",
            )?;
            let resource_id = required(tag.resource_id(), "DescribeTags.resourceId")?;
            let key = required(tag.key(), "DescribeTags.key")?.to_owned();
            let value = required(tag.value(), "DescribeTags.value")?.to_owned();
            let Some(kind) = tag_kind(resource_type) else {
                continue;
            };
            let resource = ResourceKey {
                account: account.clone(),
                region: region.clone(),
                kind: Kind::parse(kind)?,
                id: ResourceId::parse(resource_id)?,
            };
            if listed
                .entry(resource)
                .or_default()
                .insert(key, value)
                .is_some()
            {
                return Err("DescribeTags listed a duplicate tag key".into());
            }
        }
        if !advance(&mut cursor, page.next_token(), "DescribeTags")? {
            return Ok(listed);
        }
    }
    Err("DescribeTags exceeded the listing page budget".into())
}

pub(super) async fn add_topic_policies(
    native: &NativeRuntime,
    records: &mut super::safe_fields::Expectations,
) -> TestResult {
    let context = native.sdk_context("native-topic-policy-oracle").await?;
    let client = aws_sdk_sns::Client::new(context.sdk_config());
    for (key, fields) in records {
        if key.kind.as_str() != "AWS::SNS::Topic" {
            continue;
        }
        let output = client
            .get_data_protection_policy()
            .resource_arn(key.id.as_str())
            .send()
            .await?;
        let policy = required(
            output.data_protection_policy(),
            "GetDataProtectionPolicy.DataProtectionPolicy",
        )?;
        if fields
            .insert(
                "DataProtectionPolicy".into(),
                Value::Text(policy.to_owned()),
            )
            .is_some()
        {
            return Err("duplicate independent topic policy expectation".into());
        }
    }
    Ok(())
}

fn required<'a>(value: Option<&'a str>, field: &str) -> TestResult<&'a str> {
    value.ok_or_else(|| format!("SDK response omitted {field}").into())
}

fn advance(cursor: &mut Option<String>, next: Option<&str>, operation: &str) -> TestResult<bool> {
    let inner_next = next.filter(|token| !token.is_empty()).map(str::to_owned);
    if let Some(token) = inner_next.as_ref() {
        if cursor.as_ref() == Some(token) {
            return Err(format!("{operation} repeated its pagination token").into());
        }
    } else {
        return Ok(false);
    }
    *cursor = inner_next;
    Ok(true)
}

fn tag_kind(resource_type: &str) -> Option<&'static str> {
    TAGGED
        .iter()
        .find_map(|(name, kind)| (*name == resource_type).then_some(*kind))
}
