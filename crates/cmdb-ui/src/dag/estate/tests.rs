use super::layout::EstateLayout;
use super::model::{EstateModel, service_of};
use crate::data::{Edge, Estate, Row};

fn row(kind: &str, id: &str) -> Row {
    Row {
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: id.to_owned(),
        key: format!("{kind}/{id}"),
        ..Row::default()
    }
}

fn edge(from: &Row, to: &Row) -> Edge {
    Edge {
        from: from.key.clone(),
        to: to.key.clone(),
        label: "uses".to_owned(),
        provenance: "aws".to_owned(),
    }
}

/// Two VPC neighbourhoods, a lambda/role pair and standalone buckets/topics.
fn estate() -> Estate {
    let vpc_a = row("AWS::EC2::VPC", "vpc-a");
    let vpc_b = row("AWS::EC2::VPC", "vpc-b");
    let subnets: Vec<Row> = (0..4)
        .map(|n| row("AWS::EC2::Subnet", &format!("subnet-{n}")))
        .collect();
    let lambda = row("AWS::Lambda::Function", "fn");
    let role = row("AWS::IAM::Role", "role");
    let buckets: Vec<Row> = (0..5)
        .map(|n| row("AWS::S3::Bucket", &format!("bucket-{n}")))
        .collect();
    let topic = row("AWS::SNS::Topic", "topic");
    let mut edges = Vec::new();
    for (n, subnet) in subnets.iter().enumerate() {
        edges.push(edge(subnet, if n < 2 { &vpc_a } else { &vpc_b }));
    }
    edges.push(edge(&lambda, &role));
    // Duplicate and dangling edges must not draw twice or at all.
    edges.push(edge(&lambda, &role));
    edges.push(Edge {
        from: lambda.key.clone(),
        to: "missing".to_owned(),
        label: String::new(),
        provenance: String::new(),
    });
    let mut nodes = vec![vpc_a, vpc_b, lambda, role, topic];
    nodes.extend(subnets);
    nodes.extend(buckets);
    Estate {
        nodes,
        edges,
        ..Estate::default()
    }
}

fn position(model: &EstateModel, key: &str) -> [f32; 2] {
    let node = model.index_of(key).unwrap_or(usize::MAX);
    model.layout().point(node).unwrap_or([f32::NAN, f32::NAN])
}

#[test]
fn layout_ignores_input_order() {
    let forward = estate();
    let mut reversed = forward.clone();
    reversed.nodes.reverse();
    reversed.edges.reverse();
    let a = EstateModel::build(&forward);
    let b = EstateModel::build(&reversed);
    for row in &forward.nodes {
        assert_eq!(
            position(&a, &row.key),
            position(&b, &row.key),
            "{}",
            row.key
        );
    }
    assert_eq!(a.layout().width(), b.layout().width());
}

#[test]
fn groups_count_components_and_standalone_resources() {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    assert_eq!(layout.node_count(), 14);
    assert_eq!(layout.connected_groups(), 3, "two VPCs and lambda/role");
    assert_eq!(layout.standalone(), 6, "five buckets and one topic");
    assert_eq!(layout.edges().len(), 5, "duplicate and dangling edges drop");
    let captions: Vec<&str> = model
        .captions()
        .iter()
        .map(|caption| caption.text.as_str())
        .collect();
    assert_eq!(captions, ["S3 · 5", "SNS · 1"]);
}

#[test]
fn dots_never_overlap_and_stay_in_bounds() {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    let points = layout.points();
    for (a, pa) in points.iter().enumerate() {
        let ra = layout.radius(a);
        assert!(pa[0] - ra >= 0.0 && pa[0] + ra <= layout.width(), "{a} x");
        assert!(pa[1] - ra >= 0.0 && pa[1] + ra <= layout.height(), "{a} y");
        for (b, pb) in points.iter().enumerate().skip(a + 1) {
            let gap = (pa[0] - pb[0]).hypot(pa[1] - pb[1]) - ra - layout.radius(b);
            assert!(gap >= 0.0, "{a} and {b} overlap by {}", -gap);
        }
    }
}

#[test]
fn connected_resources_sit_closer_than_strangers() {
    let model = EstateModel::build(&estate());
    let distance = |a: &str, b: &str| {
        let (pa, pb) = (position(&model, a), position(&model, b));
        (pa[0] - pb[0]).hypot(pa[1] - pb[1])
    };
    let linked = distance("AWS::EC2::Subnet/subnet-0", "AWS::EC2::VPC/vpc-a");
    let apart = distance("AWS::EC2::Subnet/subnet-0", "AWS::EC2::VPC/vpc-b");
    assert!(linked < apart, "linked {linked} apart {apart}");
}

#[test]
fn hit_test_finds_the_dot_under_the_pointer_only() {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    let node = model.index_of("AWS::IAM::Role/role").unwrap_or(usize::MAX);
    let [x, y] = layout.point(node).unwrap_or_default();
    assert_eq!(layout.hit_test(x + 1.0, y - 1.0, 0.0), Some(node));
    assert_eq!(layout.hit_test(-50.0, -50.0, 4.0), None);
}

#[test]
fn hovering_lights_exactly_the_neighbourhood() {
    let model = EstateModel::build(&estate());
    let vpc = model.index_of("AWS::EC2::VPC/vpc-a").unwrap_or(usize::MAX);
    let mut neighbours: Vec<&str> = model
        .layout()
        .neighbours_of(vpc)
        .iter()
        .filter_map(|&node| model.key(node))
        .collect();
    neighbours.sort_unstable();
    assert_eq!(
        neighbours,
        ["AWS::EC2::Subnet/subnet-0", "AWS::EC2::Subnet/subnet-1"]
    );
}

#[test]
fn legend_ranks_services_by_size() {
    let model = EstateModel::build(&estate());
    let legend: Vec<&str> = model.legend().iter().map(|e| e.text.as_str()).collect();
    assert_eq!(
        legend,
        ["EC2 · 6", "S3 · 5", "IAM · 1", "Lambda · 1", "SNS · 1"]
    );
    assert_eq!(service_of("AWS::EC2::VPC"), "EC2");
    assert_eq!(service_of("AWS::ApiOnly::Bedrock::Agent"), "Bedrock");
}

#[test]
fn flat_api_only_kinds_join_their_service() {
    let mut estate = estate();
    estate.nodes.push(row(
        "AWS::ApiOnly::Ec2SecurityGroupVpcAssociation",
        "sg-assoc",
    ));
    estate
        .nodes
        .push(row("AWS::ApiOnly::EventBridgeEventBusPolicy", "bus"));
    let model = EstateModel::build(&estate);
    let legend: Vec<&str> = model.legend().iter().map(|e| e.text.as_str()).collect();
    assert_eq!(
        legend,
        [
            "EC2 · 7",
            "S3 · 5",
            "EventBridgeEventBusPolicy · 1",
            "IAM · 1",
            "Lambda · 1",
            "SNS · 1"
        ]
    );
}

#[test]
fn empty_estate_lays_out_nothing() {
    let layout = EstateLayout::compute(&[], &[], &[]);
    assert_eq!(layout.node_count(), 0);
    assert_eq!(layout.hit_test(0.0, 0.0, 10.0), None);
}
