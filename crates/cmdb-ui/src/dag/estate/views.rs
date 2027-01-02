use std::collections::HashSet;

use crate::data::{Edge, Estate, Row};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EstateView {
    #[default]
    Estate,
    Containment,
    EventFlow,
}

fn node(kind: &str, id: &str, name: &str, account: &str, region: &str) -> Row {
    Row {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: name.to_owned(),
        key: format!("{kind}/{id}"),
        ..Default::default()
    }
}

fn containment_node(level: &str, id: &str, account: &str, region: &str) -> Row {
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
        id: id.to_owned(),
        name: id.to_owned(),
        key: format!("containment/{level}/{id}"),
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
    let mut nodes: Vec<Row> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let push = |nodes: &mut Vec<Row>, seen: &mut HashSet<String>, row: Row| -> Row {
        if seen.insert(row.key.clone()) {
            nodes.push(row.clone());
        }
        row
    };
    for row in estate.nodes.iter() {
        let account = push(&mut nodes, &mut seen, containment_node("account", &row.account, &row.account, &row.region));
        let region = push(&mut nodes, &mut seen, containment_node("region", &row.region, &row.account, &row.region));
        let vpc = if let Some(vpc) = estate.edges.iter().find(|e| e.from == row.key && e.to.starts_with("AWS::EC2::VPC/")) {
            let id = vpc.to.trim_start_matches("AWS::EC2::VPC/");
            push(&mut nodes, &mut seen, containment_node("vpc", id, &row.account, &row.region))
        } else {
            push(&mut nodes, &mut seen, containment_node("novpc", "No VPC", &row.account, &row.region))
        };
        let subnet = if let Some(subnet) = estate.edges.iter().find(|e| e.from == row.key && e.to.starts_with("AWS::EC2::Subnet/")) {
            let id = subnet.to.trim_start_matches("AWS::EC2::Subnet/");
            push(&mut nodes, &mut seen, containment_node("subnet", id, &row.account, &row.region))
        } else {
            vpc.clone()
        };
        let resource = row.clone();
        edges.push(chain_edge(&account, &region, "contains"));
        edges.push(chain_edge(&region, &vpc, "contains"));
        edges.push(chain_edge(&vpc, &subnet, "contains"));
        edges.push(chain_edge(&subnet, &resource, "contains"));
    }
    Estate {
        nodes: std::sync::Arc::new(nodes),
        edges,
        ..Default::default()
    }
}

pub const EVENT_KINDS: &[&str] = &[
    "AWS::SNS::Topic",
    "AWS::SQS::Queue",
    "AWS::Events::EventBus",
    "AWS::Lambda::Function",
    "AWS::StepFunctions::StateMachine",
];

pub fn event_flow_estate(estate: &Estate) -> Estate {
    let nodes: Vec<Row> = estate
        .nodes
        .iter()
        .filter(|row| EVENT_KINDS.contains(&row.kind.as_str()))
        .cloned()
        .collect();
    let keys: HashSet<&str> = nodes.iter().map(|row| row.key.as_str()).collect();
    let edges: Vec<Edge> = estate
        .edges
        .iter()
        .filter(|edge| keys.contains(edge.from.as_str()) && keys.contains(edge.to.as_str()))
        .cloned()
        .collect();
    Estate {
        nodes: std::sync::Arc::new(nodes),
        edges,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Row as DataRow;

    fn row(kind: &str, id: &str, account: &str, region: &str) -> DataRow {
        DataRow {
            account: account.to_owned(),
            region: region.to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
            name: id.to_owned(),
            key: format!("{kind}/{id}"),
            ..Default::default()
        }
    }

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label: "event".to_owned(),
            provenance: "event".to_owned(),
        }
    }

    #[test]
    fn containment_places_resource_in_subnet_and_vpc() {
        let vpc = row("AWS::EC2::VPC", "vpc-1", "111", "us-east-1");
        let subnet = row("AWS::EC2::Subnet", "subnet-1", "111", "us-east-1");
        let lambda = row("AWS::Lambda::Function", "fn-1", "111", "us-east-1");
        let estate = Estate {
            nodes: vec![vpc, subnet, lambda].into(),
            edges: vec![edge("AWS::Lambda::Function/fn-1", "AWS::EC2::Subnet/subnet-1"), edge("AWS::EC2::Subnet/subnet-1", "AWS::EC2::VPC/vpc-1")],
            ..Default::default()
        };
        let view = containment_estate(&estate);
        assert!(view.nodes.iter().any(|n| n.key == "containment/subnet/subnet-1"));
        assert!(view.edges.iter().any(|e| e.from == "containment/subnet/subnet-1" && e.to == "AWS::Lambda::Function/fn-1"));
    }

    #[test]
    fn containment_without_vpc_goes_to_no_vpc_and_is_not_dropped() {
        let lambda = row("AWS::Lambda::Function", "fn-1", "111", "us-east-1");
        let estate = Estate {
            nodes: vec![lambda].into(),
            edges: vec![],
            ..Default::default()
        };
        let view = containment_estate(&estate);
        assert!(view.nodes.iter().any(|n| n.key == "containment/novpc/No VPC"));
        assert!(view.nodes.iter().any(|n| n.key == "AWS::Lambda::Function/fn-1"));
    }

    #[test]
    fn event_flow_keeps_direction_and_cycles() {
        let topic = row("AWS::SNS::Topic", "t1", "111", "us-east-1");
        let lambda = row("AWS::Lambda::Function", "fn-1", "111", "us-east-1");
        let estate = Estate {
            nodes: vec![topic, lambda].into(),
            edges: vec![edge("AWS::SNS::Topic/t1", "AWS::Lambda::Function/fn-1"), edge("AWS::Lambda::Function/fn-1", "AWS::SNS::Topic/t1")],
            ..Default::default()
        };
        let view = event_flow_estate(&estate);
        assert_eq!(view.edges.len(), 2);
        assert!(view.edges.iter().any(|e| e.from == "AWS::SNS::Topic/t1" && e.to == "AWS::Lambda::Function/fn-1"));
    }

    #[test]
    fn zero_resources_give_zero_nodes() {
        let estate = Estate::default();
        assert_eq!(containment_estate(&estate).nodes.len(), 0);
        assert_eq!(event_flow_estate(&estate).nodes.len(), 0);
    }

    #[test]
    fn containment_count_equals_input_resources() {
        let estate = Estate {
            nodes: vec![
                row("AWS::Lambda::Function", "fn-1", "111", "us-east-1"),
                row("AWS::S3::Bucket", "b1", "111", "us-east-1"),
            ]
            .into(),
            edges: vec![],
            ..Default::default()
        };
        let view = containment_estate(&estate);
        let resource_nodes = view.nodes.iter().filter(|n| n.key.starts_with("AWS::Lambda") || n.key.starts_with("AWS::S3")).count();
        assert_eq!(resource_nodes, estate.nodes.len());
    }
}
