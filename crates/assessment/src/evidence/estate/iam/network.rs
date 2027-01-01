use super::{
    FLOW_LOG, Fields, GraphEdge, Key, ValueRef, account_id, arn, edge, regional_partition,
};
use std::collections::{BTreeMap, BTreeSet};

const VPC: &str = "AWS::EC2::VPC";
const SUBNET: &str = "AWS::EC2::Subnet";
const GATEWAY: &str = "AWS::EC2::InternetGateway";
const TABLE: &str = "AWS::EC2::RouteTable";
const GROUP: &str = "AWS::EC2::SecurityGroup";
const RULE: &str = "AWS::ApiOnly::Ec2SecurityGroupRule";
const DB_GROUP: &str = "AWS::RDS::DBSubnetGroup";

type Records<'a, 'c> = BTreeMap<Key<'a>, Option<Fields<'a, 'c>>>;

pub(super) fn relevant(kind: &str) -> bool {
    matches!(
        kind,
        VPC | SUBNET | GATEWAY | TABLE | GROUP | RULE | DB_GROUP
    )
}

fn maps<'a, 'c>(fields: &Fields<'a, 'c>, name: &str) -> Option<Vec<Fields<'a, 'c>>> {
    let ValueRef::List(list) = fields.field(name)? else {
        return None;
    };
    if list.count().ok()? > 1024 {
        return None;
    }
    let Ok(items) = list.try_iter() else {
        return None;
    };
    items
        .map(|item| {
            let ValueRef::Map(root) = item.ok()? else {
                return None;
            };
            Some(Fields { root, ..*fields })
        })
        .collect()
}

fn matches_arn([account, region, _, id]: Key<'_>, value: &str, prefix: &str) -> bool {
    arn(value, "ec2", region).is_some_and(|(partition, owner, resource)| {
        regional_partition(region) == Some(partition)
            && owner == account
            && resource.strip_prefix(prefix) == Some(id)
    })
}

fn ec2<'r, 'a, 'c>(records: &'r Records<'a, 'c>, key: &Key<'a>) -> Option<&'r Fields<'a, 'c>> {
    let [account, region, kind, id] = *key;
    if !account_id(account) || regional_partition(region).is_none() {
        return None;
    }
    let fields = records.get(key)?.as_ref()?;
    let (prefix, identity, owner) = match kind {
        VPC => ("vpc-", "VpcId", "OwnerId"),
        SUBNET => ("subnet-", "SubnetId", "OwnerId"),
        GATEWAY => ("igw-", "InternetGatewayId", "OwnerId"),
        TABLE => ("rtb-", "RouteTableId", "OwnerId"),
        GROUP => ("sg-", "GroupId", "OwnerId"),
        RULE => ("sgr-", "SecurityGroupRuleId", "GroupOwnerId"),
        _ => return None,
    };
    let suffix = id.strip_prefix(prefix)?;
    if !matches!(suffix.len(), 8 | 17)
        || !suffix.bytes().all(|b| b.is_ascii_hexdigit())
        || fields.text(identity)? != id
        || fields.text(owner)? != account
    {
        return None;
    }
    let optional = match kind {
        SUBNET => Some(("SubnetArn", "subnet/")),
        GROUP => Some(("SecurityGroupArn", "security-group/")),
        RULE => Some(("SecurityGroupRuleArn", "security-group-rule/")),
        _ => None,
    };
    if let Some((field, resource)) = optional
        && let Some(value) = fields.lookup(field)?
        && !matches!(value, ValueRef::Text(inner_value) if matches_arn(*key,inner_value,resource))
    {
        return None;
    }
    Some(fields)
}

fn attachment<'a>(gateway: &Fields<'a, '_>) -> Option<&'a str> {
    let attachments = maps(gateway, "Attachments")?;
    let [attachment] = attachments.as_slice() else {
        return None;
    };
    if attachment.text("State")? != "available" {
        return None;
    }
    attachment.text("VpcId")
}

fn subnet<'a>(
    records: &Records<'a, '_>,
    [account, region, _, _]: Key<'a>,
    id: &'a str,
    vpc: &str,
) -> Option<Key<'a>> {
    let target = [account, region, SUBNET, id];
    let row = ec2(records, &target)?;
    (row.text("VpcId")? == vpc && row.text("State")? == "available").then_some(target)
}

fn rule<'a>(records: &Records<'a, '_>, key: &Key<'a>, edges: &mut Vec<GraphEdge>) -> Option<()> {
    let [account, region, _, _] = *key;
    let fields = ec2(records, key)?;
    let parent = [account, region, GROUP, fields.text("GroupId")?];
    let vpc = ec2(records, &parent)?.text("VpcId")?;
    edges.push(edge(key, &parent, "RULE_OF", "record:GroupId"));
    let reference = fields.child("ReferencedGroupInfo")?;
    let group = [account, region, GROUP, reference.text("GroupId")?];
    if reference.text("UserId")? == account
        && reference.matches_optional_text("VpcId", vpc)
        && ec2(records, &group)?.text("VpcId")? == vpc
    {
        edges.push(edge(
            key,
            &group,
            "REFERENCES_GROUP",
            "record:ReferencedGroupInfo.GroupId",
        ));
    }
    Some(())
}

fn db_subnets<'a>(
    records: &Records<'a, '_>,
    key: &Key<'a>,
    row: &Fields<'a, '_>,
) -> Option<BTreeSet<Key<'a>>> {
    let [account, region, _, id] = *key;
    let (partition, owner, resource) = arn(id, "rds", region)?;
    if regional_partition(region)? != partition
        || account != owner
        || row.text("DBSubnetGroupArn")? != id
        || resource.strip_prefix("subgrp:")? != row.text("DBSubnetGroupName")?
    {
        return None;
    }
    let vpc = row.text("VpcId")?;
    let mut targets = BTreeSet::new();
    for member in maps(row, "Subnets")? {
        if member.text("SubnetStatus") == Some("Active")
            && let Some(present_id) = member.text("SubnetIdentifier")
            && let Some(target) = subnet(records, *key, present_id, vpc)
        {
            targets.insert(target);
        }
    }
    Some(targets)
}

pub(super) fn append<'a>(records: &Records<'a, '_>, edges: &mut Vec<GraphEdge>) {
    let mut assigned = BTreeMap::new();
    for (key, row) in records {
        let Some(fields) = row else {
            continue;
        };
        let [account, region, kind, id] = *key;
        match kind {
            TABLE => {
                let Some(vpc) = ec2(records, key).and_then(|f| f.text("VpcId")) else {
                    continue;
                };
                if let Some(entries) = maps(fields, "Associations") {
                    for a in entries {
                        if a.text("RouteTableId") == Some(id)
                            && a.child("AssociationState").and_then(|s| s.text("State"))
                                == Some("associated")
                            && matches!(a.field("Main"), Some(ValueRef::Bool(false)))
                            && let Some(sub) = a
                                .text("SubnetId")
                                .and_then(|name| subnet(records, *key, name, vpc))
                        {
                            assigned
                                .entry(sub)
                                .and_modify(|e| *e = None)
                                .or_insert(Some(*key));
                        }
                    }
                }
                let mut gateways = BTreeSet::new();
                if let Some(routes) = maps(fields, "Routes") {
                    for route in routes {
                        if route.text("State") == Some("active")
                            && let Some(gateway) = route.text("GatewayId")
                            && let target = [account, region, GATEWAY, gateway]
                            && ec2(records, &target).and_then(attachment) == Some(vpc)
                            && gateways.insert(target)
                        {
                            edges.push(edge(
                                key,
                                &target,
                                "ROUTES_VIA",
                                "record:Routes[].GatewayId",
                            ));
                        }
                    }
                }
            }
            GATEWAY | FLOW_LOG => {
                let (vpc, label, source) = if kind == GATEWAY {
                    (
                        ec2(records, key).and_then(attachment),
                        "ATTACHED_TO_VPC",
                        "record:Attachments[].VpcId",
                    )
                } else if fields.text("FlowLogId") == Some(id)
                    && fields.text("FlowLogStatus") == Some("ACTIVE")
                {
                    (
                        fields.text("ResourceId"),
                        "MONITORS_VPC",
                        "record:ResourceId",
                    )
                } else {
                    continue;
                };
                if let Some(present_vpc) = vpc {
                    let target = [account, region, VPC, present_vpc];
                    if ec2(records, &target).and_then(|v| v.text("State")) == Some("available") {
                        edges.push(edge(key, &target, label, source));
                    }
                }
            }
            RULE => {
                rule(records, key, edges);
            }
            DB_GROUP => {
                if let Some(subnets) = db_subnets(records, key, fields) {
                    for target in subnets {
                        edges.push(edge(
                            key,
                            &target,
                            "USES_SUBNET",
                            "record:Subnets[].SubnetIdentifier",
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    for (subnet, table) in assigned {
        if let Some(present_table) = table {
            edges.push(edge(
                &subnet,
                &present_table,
                "USES_ROUTE_TABLE",
                "record:RouteTable.Associations[].SubnetId",
            ));
        }
    }
}
