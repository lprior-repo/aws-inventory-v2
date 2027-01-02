use std::collections::{BTreeMap, HashMap, HashSet};

use crate::data::{Edge, Estate, Row};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EstateView {
    #[default]
    Estate,
    Containment,
    EventFlow,
}

pub const NO_VPC: &str = "No VPC";
pub const NO_SUBNET: &str = "No subnet";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceNode<'a> {
    pub row: &'a Row,
    pub count: usize,
}

impl<'a> ResourceNode<'a> {
    fn new(row: &'a Row) -> Self {
        Self { row, count: 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubnetNode<'a> {
    pub key: String,
    pub scanned: bool,
    pub resources: Vec<ResourceNode<'a>>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VpcNode<'a> {
    pub key: String,
    pub scanned: bool,
    pub subnets: Vec<SubnetNode<'a>>,
    pub resources: Vec<ResourceNode<'a>>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionNode<'a> {
    pub region: String,
    pub vpcs: Vec<VpcNode<'a>>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountNode<'a> {
    pub account: String,
    pub regions: Vec<RegionNode<'a>>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstateTree<'a> {
    pub accounts: Vec<AccountNode<'a>>,
    pub count: usize,
}

fn key_of(row: &Row) -> String {
    if row.key.is_empty() {
        format!("{}/{}", row.kind, row.id)
    } else {
        row.key.clone()
    }
}

fn is_vpc(row: &Row) -> bool {
    row.kind.eq_ignore_ascii_case("AWS::EC2::VPC") || row.kind.eq_ignore_ascii_case("AWS::EC2::Vpc")
}

fn is_subnet(row: &Row) -> bool {
    row.kind.eq_ignore_ascii_case("AWS::EC2::Subnet")
}

#[derive(Default)]
struct Placement {
    vpc_key: String,
    vpc_scanned: bool,
    subnet_key: String,
    subnet_scanned: bool,
}

fn build<'a>(estate: &'a Estate) -> EstateTree<'a> {
    let nodes: &'a [Row] = &estate.nodes;
    let by_key: HashMap<String, &'a Row> = nodes.iter().map(|r| (key_of(r), r)).collect();
    let mut in_vpc: HashMap<String, String> = HashMap::new();
    let mut in_subnet: HashMap<String, String> = HashMap::new();
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    for edge in &estate.edges {
        if !seen.insert((edge.from.clone(), edge.to.clone(), edge.label.clone())) {
            continue;
        }
        match edge.label.as_str() {
            "IN_VPC" => {
                in_vpc.entry(edge.from.clone()).or_insert(edge.to.clone());
            }
            "IN_SUBNET" => {
                in_subnet.entry(edge.from.clone()).or_insert(edge.to.clone());
            }
            _ => {}
        }
    }
    let mut accounts: BTreeMap<String, BTreeMap<String, BTreeMap<String, VpcNode<'a>>>> =
        BTreeMap::new();
    for row in nodes {
        let rk = key_of(row);
        let place = if is_vpc(row) {
            Placement {
                vpc_key: rk.clone(),
                vpc_scanned: true,
                subnet_key: NO_SUBNET.to_owned(),
                subnet_scanned: false,
            }
        } else if let Some(subnet) = in_subnet.get(&rk) {
            let vpc = in_vpc
                .get(subnet)
                .cloned()
                .unwrap_or_else(|| NO_VPC.to_owned());
            Placement {
                vpc_key: vpc,
                vpc_scanned: true,
                subnet_key: subnet.clone(),
                subnet_scanned: true,
            }
        } else if let Some(vpc) = in_vpc.get(&rk) {
            Placement {
                vpc_key: vpc.clone(),
                vpc_scanned: true,
                subnet_key: NO_SUBNET.to_owned(),
                subnet_scanned: false,
            }
        } else {
            Placement {
                vpc_key: NO_VPC.to_owned(),
                vpc_scanned: false,
                subnet_key: NO_SUBNET.to_owned(),
                subnet_scanned: false,
            }
        };
        let vpc_node = accounts
            .entry(row.account.clone())
            .or_default()
            .entry(row.region.clone())
            .or_default()
            .entry(place.vpc_key.clone())
            .or_insert_with(|| VpcNode {
                key: place.vpc_key.clone(),
                scanned: by_key.contains_key(&place.vpc_key),
                subnets: Vec::new(),
                resources: Vec::new(),
                count: 0,
            });
        if place.subnet_key == NO_SUBNET {
            vpc_node.resources.push(ResourceNode::new(row));
        } else {
            let at = vpc_node.subnets.iter().position(|s| s.key == place.subnet_key).unwrap_or_else(|| {
                vpc_node.subnets.push(SubnetNode {
                    key: place.subnet_key.clone(),
                    scanned: by_key.contains_key(&place.subnet_key),
                    resources: Vec::new(),
                    count: 0,
                });
                vpc_node.subnets.len() - 1
            });
            let subnet_node = &mut vpc_node.subnets[at];
            subnet_node.resources.push(ResourceNode::new(row));
        }
    }
    let mut accounts_out = Vec::new();
    for (account, regions) in accounts {
        let mut regions_out = Vec::new();
        for (region, vpcs) in regions {
            let mut vpcs_out = Vec::new();
            for (_, mut vpc) in vpcs {
                for subnet in &mut vpc.subnets {
                    subnet.count = subnet.resources.len();
                    subnet.resources.sort_by(|a, b| key_of(a.row).cmp(&key_of(b.row)));
                }
                vpc.subnets.sort_by(|a, b| a.key.cmp(&b.key));
                vpc.resources.sort_by(|a, b| key_of(a.row).cmp(&key_of(b.row)));
                vpc.count = vpc.subnets.iter().map(|s| s.count).sum::<usize>()
                    + vpc.resources.len();
                vpcs_out.push(vpc);
            }
            vpcs_out.sort_by(|a, b| a.key.cmp(&b.key));
            let count = vpcs_out.iter().map(|v| v.count).sum();
            regions_out.push(RegionNode { region, vpcs: vpcs_out, count });
        }
        regions_out.sort_by(|a, b| a.region.cmp(&b.region));
        let count = regions_out.iter().map(|r| r.count).sum();
        accounts_out.push(AccountNode { account, regions: regions_out, count });
    }
    accounts_out.sort_by(|a, b| a.account.cmp(&b.account));
    let count = accounts_out.iter().map(|a| a.count).sum();
    EstateTree { accounts: accounts_out, count }
}

pub fn estate_tree(estate: &Estate) -> EstateTree<'_> {
    build(estate)
}


fn containment_node(level: &str, path: &str, account: &str, region: &str) -> Row {
    let kind = match level {
        "account" => "AWS::Account",
        "region" => "AWS::Region",
        "vpc" => "AWS::EC2::VPC",
        "subnet" => "AWS::EC2::Subnet",
        _ => "AWS::NoVPC",
    };
    Row {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: path.to_owned(),
        name: path.to_owned(),
        key: format!("containment/{level}/{path}"),
        ..Default::default()
    }
}

fn chain_edge(from: &Row, to: &Row, label: &str) -> Edge {
    Edge {
        from: from.key.clone(),
        to: to.key.clone(),
        label: label.to_owned(),
        provenance: "containment".to_owned(),
    }
}

pub fn containment_estate(estate: &Estate) -> Estate {
    let tree = estate_tree(estate);
    let mut nodes: Vec<Row> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut chain: HashSet<(String, String, String)> = HashSet::new();
    let push = |nodes: &mut Vec<Row>, seen: &mut HashSet<String>, row: Row| -> Row {
        if seen.insert(row.key.clone()) {
            nodes.push(row.clone());
        }
        row
    };
    let add_chain = |edges: &mut Vec<Edge>, chain: &mut HashSet<(String, String, String)>, from: &Row, to: &Row| {
        if chain.insert((from.key.clone(), to.key.clone(), "contains".to_owned())) {
            edges.push(chain_edge(from, to, "contains"));
        }
    };
    for account in &tree.accounts {
        let account_node = push(&mut nodes, &mut seen, containment_node("account", &account.account, &account.account, &account.account));
        for region in &account.regions {
            let region_node = push(&mut nodes, &mut seen, containment_node("region", &format!("{}/{}", account.account, region.region), &account.account, &region.region));
            add_chain(&mut edges, &mut chain, &account_node, &region_node);
            for vpc in &region.vpcs {
                let vpc_node = push(&mut nodes, &mut seen, containment_node("vpc", &format!("{}/{}/{}", account.account, region.region, vpc.key), &account.account, &region.region));
                add_chain(&mut edges, &mut chain, &region_node, &vpc_node);
                for subnet in &vpc.subnets {
                    let subnet_node = push(&mut nodes, &mut seen, containment_node("subnet", &format!("{}/{}/{}/{}", account.account, region.region, vpc.key, subnet.key), &account.account, &region.region));
                    add_chain(&mut edges, &mut chain, &vpc_node, &subnet_node);
                    for resource in &subnet.resources {
                        let resource = resource.row.clone();
                        add_chain(&mut edges, &mut chain, &subnet_node, &resource);
                        if seen.insert(resource.key.clone()) { nodes.push(resource); }
                    }
                }
                for resource in &vpc.resources {
                    let resource = resource.row.clone();
                    add_chain(&mut edges, &mut chain, &vpc_node, &resource);
                    if seen.insert(resource.key.clone()) { nodes.push(resource); }
                }
            }
        }
    }
    Estate { nodes: std::sync::Arc::new(nodes), edges, ..Default::default() }
}

pub const EVENT_KINDS: &[&str] = &[
    "AWS::SNS::Topic",
    "AWS::SQS::Queue",
    "AWS::Events::EventBus",
    "AWS::Lambda::Function",
    "AWS::StepFunctions::StateMachine",
];

pub fn event_flow_estate(estate: &Estate) -> Estate {
    let nodes: Vec<Row> = estate.nodes.iter().filter(|row| EVENT_KINDS.contains(&row.kind.as_str())).cloned().collect();
    let keys: HashSet<&str> = nodes.iter().map(|row| row.key.as_str()).collect();
    let edges: Vec<Edge> = estate.edges.iter().filter(|edge| keys.contains(edge.from.as_str()) && keys.contains(edge.to.as_str())).cloned().collect();
    Estate { nodes: std::sync::Arc::new(nodes), edges, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Row as DataRow;

    fn row(kind: &str, id: &str, account: &str, region: &str) -> DataRow {
        DataRow { account: account.to_owned(), region: region.to_owned(), kind: kind.to_owned(), id: id.to_owned(), name: id.to_owned(), key: format!("{kind}/{id}"), ..Default::default() }
    }
    fn edge(from: &str, to: &str) -> Edge {
        Edge { from: from.to_owned(), to: to.to_owned(), label: "event".to_owned(), provenance: "event".to_owned() }
    }
    #[test]
    fn containment_places_resource_in_subnet_and_vpc() {
        let vpc = row("AWS::EC2::VPC", "vpc-1", "111", "us-east-1");
        let subnet = row("AWS::EC2::Subnet", "subnet-1", "111", "us-east-1");
        let lambda = row("AWS::Lambda::Function", "fn-1", "111", "us-east-1");
        let estate = Estate { nodes: vec![vpc, subnet, lambda].into(), edges: vec![Edge { from: "AWS::Lambda::Function/fn-1".into(), to: "AWS::EC2::Subnet/subnet-1".into(), label: "IN_SUBNET".into(), provenance: "test".into() }, Edge { from: "AWS::EC2::Subnet/subnet-1".into(), to: "AWS::EC2::VPC/vpc-1".into(), label: "IN_VPC".into(), provenance: "test".into() }], ..Default::default() };
        let view = containment_estate(&estate);
        assert!(view.nodes.iter().any(|n| n.key == "containment/subnet/111/us-east-1/AWS::EC2::VPC/vpc-1/AWS::EC2::Subnet/subnet-1"));
        assert!(view.edges.iter().any(|e| e.from == "containment/subnet/111/us-east-1/AWS::EC2::VPC/vpc-1/AWS::EC2::Subnet/subnet-1" && e.to == "AWS::Lambda::Function/fn-1"));
    }
    #[test]
    fn containment_without_vpc_goes_to_no_vpc_and_is_not_dropped() {
        let lambda = row("AWS::Lambda::Function", "fn-1", "111", "us-east-1");
        let estate = Estate { nodes: vec![lambda].into(), edges: vec![], ..Default::default() };
        let view = containment_estate(&estate);
        assert!(view.nodes.iter().any(|n| n.key == "containment/vpc/111/us-east-1/No VPC"));
        assert!(view.nodes.iter().any(|n| n.key == "AWS::Lambda::Function/fn-1"));
    }
    #[test]
    fn event_flow_keeps_direction_and_cycles() {
        let a = row("AWS::SNS::Topic", "t-1", "111", "us-east-1");
        let b = row("AWS::Lambda::Function", "fn-1", "111", "us-east-1");
        let estate = Estate { nodes: vec![a, b].into(), edges: vec![edge("AWS::SNS::Topic/t-1", "AWS::Lambda::Function/fn-1"), edge("AWS::Lambda::Function/fn-1", "AWS::SNS::Topic/t-1")], ..Default::default() };
        let view = event_flow_estate(&estate);
        assert_eq!(view.nodes.len(), 2);
        assert_eq!(view.edges.len(), 2);
    }
    #[test]
    fn empty_estate_is_empty() {
        let estate = Estate::default();
        assert_eq!(containment_estate(&estate).nodes.len(), 0);
        assert_eq!(event_flow_estate(&estate).nodes.len(), 0);
    }
}
