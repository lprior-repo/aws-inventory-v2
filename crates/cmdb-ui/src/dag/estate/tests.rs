use makepad_widgets::{Rect, dvec2};

use super::input::{hit_at, opened_key};
use super::layout::{EstateLayout, MAX_ESTATE_NODES};
use super::model::{EstateModel, fingerprint, service_of};
use super::relight;
use crate::dag::view::ViewTransform;
use crate::dag::widget::paint_style::{change_requests_frame, flow_live, keeps_frames};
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
    edges.push(edge(&lambda, &role));
    edges.push(edge(&role, &lambda));
    edges.push(edge(&lambda, &lambda));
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
        nodes: nodes.into(),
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
    std::sync::Arc::make_mut(&mut reversed.nodes).reverse();
    reversed.edges.reverse();
    let a = EstateModel::build(&forward);
    let b = EstateModel::build(&reversed);
    for row in forward.nodes.iter() {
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
    assert_eq!(layout.edges().len(), 5, "one line per connected pair");
    let captions: Vec<&str> = model
        .captions()
        .iter()
        .map(|caption| caption.text.as_str())
        .collect();
    assert_eq!(captions, ["S3 · 5", "SNS · 1"]);
}

#[test]
fn zero_degree_nodes_are_grouped_as_standalone_even_when_only_self_edges_exist() {
    let layout = EstateLayout::compute(&["only"], &[7], &[(0, 0)]);
    assert_eq!(layout.connected_groups(), 0);
    assert_eq!(layout.standalone(), 1);
    assert_eq!(layout.groups().len(), 1);
    assert_eq!(layout.groups()[0].size, 1);
    assert_eq!(layout.groups()[0].service, Some(7));
    assert_eq!(layout.dropped_edges(), 1);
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

fn lit_keys<'a>(model: &'a EstateModel, lit: &[bool]) -> Vec<&'a str> {
    let mut keys: Vec<&str> = lit
        .iter()
        .enumerate()
        .filter(|(_, on)| **on)
        .filter_map(|(node, _)| model.key(node))
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn given_a_double_click_whose_second_tap_lands_on_another_dot_then_the_dot_under_the_second_tap_opens()
 {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    let first = model.index_of("AWS::IAM::Role/role");
    let bucket = model.index_of("AWS::S3::Bucket/bucket-0");
    assert_ne!(first, bucket);
    let [x, y] = bucket
        .and_then(|node| layout.point(node))
        .unwrap_or_default();
    let map = Rect {
        pos: dvec2(0.0, 0.0),
        size: dvec2(900.0, 700.0),
    };
    let view = ViewTransform::default();
    let abs = view.to_screen(map, x, y);
    let second_tap = hit_at(layout, view, map, abs);
    assert_eq!(second_tap, bucket);
    assert_eq!(
        opened_key(&model, second_tap).as_deref(),
        Some("AWS::S3::Bucket/bucket-0")
    );
}

#[test]
fn moving_the_hover_relights_only_the_new_neighbourhood() {
    let model = EstateModel::build(&estate());
    let vpc = model.index_of("AWS::EC2::VPC/vpc-a");
    let role = model.index_of("AWS::IAM::Role/role");
    let mut lit = vec![false; model.layout().node_count()];
    relight(&mut lit, model.layout(), None, vpc);
    assert_eq!(
        lit_keys(&model, &lit),
        [
            "AWS::EC2::Subnet/subnet-0",
            "AWS::EC2::Subnet/subnet-1",
            "AWS::EC2::VPC/vpc-a"
        ]
    );
    relight(&mut lit, model.layout(), vpc, role);
    assert_eq!(
        lit_keys(&model, &lit),
        ["AWS::IAM::Role/role", "AWS::Lambda::Function/fn"]
    );
    relight(&mut lit, model.layout(), role, None);
    assert!(lit_keys(&model, &lit).is_empty());
}

#[test]
fn pointer_hits_the_dot_drawn_under_it_after_pan_and_zoom() {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    let role = model.index_of("AWS::IAM::Role/role");
    let [x, y] = role.and_then(|node| layout.point(node)).unwrap_or_default();
    let map = Rect {
        pos: dvec2(120.0, 60.0),
        size: dvec2(900.0, 700.0),
    };
    let view = ViewTransform {
        scale: 2.5,
        offset: dvec2(-35.0, 48.0),
    };
    let abs = view.to_screen(map, x, y);
    assert_eq!(hit_at(layout, view, map, abs), role);
    let plain = ViewTransform::default().to_screen(map, x, y);
    assert_ne!(hit_at(layout, view, map, plain), role);
    let panned = ViewTransform {
        offset: dvec2(-f64::from(x) * 2.5 - 50.0, 48.0),
        ..view
    };
    assert_eq!(
        hit_at(layout, panned, map, panned.to_screen(map, x, y)),
        role
    );
}

#[test]
fn estate_cache_tracks_change_markers_and_tooltip_inputs() {
    let base = fingerprint(&estate());
    for update in [
        (|row: &mut Row| row.last_changed_ms = Some(0)) as fn(&mut Row),
        |row| row.account = "123456789012".to_owned(),
        |row| row.region = "us-east-1".to_owned(),
        |row| row.id = "replacement".to_owned(),
    ] {
        let mut next = estate();
        if let Some(row) = std::sync::Arc::make_mut(&mut next.nodes).first_mut() {
            update(row);
        }
        assert_ne!(fingerprint(&next), base);
    }
}

#[test]
fn renamed_or_retyped_resources_change_the_fingerprint() {
    let base = estate();
    assert_eq!(fingerprint(&base), fingerprint(&estate()));
    let mut renamed = estate();
    if let Some(row) = std::sync::Arc::make_mut(&mut renamed.nodes).first_mut() {
        row.name = "prod-vpc".to_owned();
    }
    assert_ne!(fingerprint(&renamed), fingerprint(&base));
    let mut retyped = estate();
    if let Some(row) = std::sync::Arc::make_mut(&mut retyped.nodes).first_mut() {
        row.kind = "AWS::EC2::TransitGateway".to_owned();
    }
    assert_ne!(fingerprint(&retyped), fingerprint(&base));
}

#[test]
fn estate_model_uses_the_fingerprint_already_computed_by_its_caller() {
    let estate = estate();
    let model = EstateModel::build_with_fingerprint(&estate, 17);
    assert_eq!(model.fingerprint(), 17);
}

#[test]
fn given_a_fresh_and_an_old_resource_when_the_model_is_built_then_only_the_fresh_dot_is_ringed() {
    let now = crate::age::now_ms();
    let fresh = Row {
        last_changed_ms: Some(now.saturating_sub(60_000)),
        ..row("AWS::S3::Bucket", "fresh")
    };
    let old = Row {
        last_changed_ms: Some(now.saturating_sub(90 * 86_400_000)),
        ..row("AWS::S3::Bucket", "old")
    };
    let estate = Estate {
        nodes: vec![fresh, old].into(),
        ..Estate::default()
    };
    let model = EstateModel::build(&estate);
    let fresh = model.index_of("AWS::S3::Bucket/fresh");
    let old = model.index_of("AWS::S3::Bucket/old");
    assert!(fresh.is_some_and(|node| model.recently_changed(node)));
    assert!(old.is_some_and(|node| !model.recently_changed(node)));
}

#[test]
fn estates_past_the_cap_draw_the_first_rows_and_count_the_rest() {
    let extra = 7;
    let nodes: Vec<Row> = (0..MAX_ESTATE_NODES + extra)
        .map(|n| {
            row(
                if n % 2 == 0 {
                    "AWS::S3::Bucket"
                } else {
                    "AWS::SNS::Topic"
                },
                &format!("r{n}"),
            )
        })
        .collect();
    let last_drawn = nodes.get(MAX_ESTATE_NODES - 1).map(|row| row.key.clone());
    let first_dropped = nodes.get(MAX_ESTATE_NODES).map(|row| row.key.clone());
    let estate = Estate {
        nodes: nodes.into(),
        ..Estate::default()
    };
    let model = EstateModel::build(&estate);
    let layout = model.layout();
    assert_eq!(layout.node_count(), MAX_ESTATE_NODES);
    assert_eq!(layout.dropped_nodes(), extra);
    assert!(last_drawn.is_some_and(|key| model.index_of(&key).is_some()));
    assert!(first_dropped.is_some_and(|key| model.index_of(&key).is_none()));
    assert_eq!(model.key(MAX_ESTATE_NODES), None);
    let grouped: usize = layout.groups().iter().map(|group| group.size).sum();
    assert_eq!(grouped, MAX_ESTATE_NODES);
    assert_eq!(model.fingerprint(), fingerprint(&estate));
}

fn tree_layout(count: usize) -> EstateLayout {
    let keys: Vec<String> = (0..count).map(|n| format!("node-{n}")).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let services = vec![0; count];
    let edges: Vec<(usize, usize)> = (1..count).map(|n| (n, (n - 1) / 3)).collect();
    EstateLayout::compute(&keys, &services, &edges)
}

#[test]
fn layout_work_grows_linearly_with_the_estate() {
    let small = tree_layout(1_000);
    let large = tree_layout(3_000);
    assert_eq!(large.node_count(), 3_000);
    assert_eq!(large.connected_groups(), 1);
    assert!(
        large.pair_checks() < small.pair_checks() * 6,
        "1000 nodes: {} checks, 3000 nodes: {}",
        small.pair_checks(),
        large.pair_checks()
    );
}

#[test]
fn service_chips_and_status_include_unknown_and_unreadable_denominators() -> Result<(), &'static str>
{
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason, EstateRecord};
    use inventory_deployment::EvidenceSource;

    let vpc = row("AWS::EC2::VPC", "vpc-1");
    let catalog_only = EstateRecord {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::S3::Bucket".to_owned(),
        id: "catalog-bucket".to_owned(),
        disposition: EstateDisposition::Excluded,
        reason: EstateReason::RuleExcluded,
        evidence: Default::default(),
    };
    let estate = Estate {
        nodes: vec![vpc.clone()].into(),
        excluded: 1,
        unclassified: 1,
        unreadable: 1,
        records: vec![
            EstateRecord {
                account: "111111111111".to_owned(),
                region: "us-east-1".to_owned(),
                kind: "AWS::EC2::VPC".to_owned(),
                id: "vpc-1".to_owned(),
                disposition: EstateDisposition::Deployed,
                reason: EstateReason::OwnerCreated,
                evidence: Default::default(),
            },
            EstateRecord {
                account: "111111111111".to_owned(),
                region: "us-east-1".to_owned(),
                kind: "AWS::EC2::RouteTable".to_owned(),
                id: "route-table".to_owned(),
                disposition: EstateDisposition::Unknown,
                reason: EstateReason::IncompleteResource,
                evidence: inventory_deployment::EvidenceProvenance {
                    sources: vec![EvidenceSource {
                        account: "111111111111".to_owned(),
                        region: "us-east-1".to_owned(),
                        kind: "AWS::EC2::VPC".to_owned(),
                        id: "vpc-1".to_owned(),
                    }],
                    ..Default::default()
                },
            },
            EstateRecord {
                account: "111111111111".to_owned(),
                region: "us-east-1".to_owned(),
                kind: "AWS::EC2::RouteTable".to_owned(),
                id: "bad-route-table".to_owned(),
                disposition: EstateDisposition::Unreadable,
                reason: EstateReason::UnresolvedField,
                evidence: Default::default(),
            },
            catalog_only,
        ]
        .into(),
        ..Estate::default()
    };
    let model = EstateModel::build(&estate);
    let ec2 = model.services().first().ok_or("missing EC2 service")?;
    assert_eq!(
        (ec2.name.as_str(), ec2.count, ec2.unknown, ec2.unreadable),
        ("EC2", 1, 1, 1)
    );
    assert_eq!(
        super::scope::service_chips(model.services())
            .first()
            .map(|chip| chip.text.as_str()),
        Some("EC2 · 1 · 1 unknown · 1 unreadable")
    );
    let s3 = model
        .services()
        .iter()
        .find(|service| service.name == "S3")
        .ok_or("missing S3 service")?;
    assert_eq!((s3.count, s3.excluded), (0, 1));
    assert!(s3.explanations.iter().any(
        |line| line.contains("catalog-bucket") && line.contains("deployment rule excluded it")
    ));
    assert_eq!(
        super::scope::service_chips(model.services())
            .iter()
            .find(|chip| chip.text.starts_with("S3"))
            .map(|chip| chip.text.as_str()),
        Some("S3 · 1 excluded")
    );
    assert!(
        ec2.explanations
            .iter()
            .any(|line| line.contains("incomplete resource")
                && line.contains("route-table")
                && line.contains("evidence: AWS::EC2::VPC vpc-1"))
    );
    assert!(
        ec2.explanations
            .iter()
            .any(|line| line.contains("unresolved field") && line.contains("bad-route-table"))
    );
    assert_eq!(
        super::estate_message(
            super::EstateState::ReadyWithUnverified {
                unknown: 1,
                unreadable: 1
            },
            &Estate {
                nodes: Vec::new().into(),
                ..estate
            },
        ),
        "No deployed resources verified in this snapshot · 1 unknown · 1 unreadable · 1 excluded"
    );
    assert_eq!(
        super::estate_message(super::EstateState::Ready, &Estate::default()),
        "No deployed resources verified in this snapshot"
    );
    Ok(())
}

#[test]
fn given_the_same_classification_with_new_evidence_sources_when_fingerprinted_then_the_estate_refreshes()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason, EstateRecord};
    use inventory_deployment::{EvidenceProvenance, EvidenceSource};

    let source = |id: &str| EvidenceSource {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::VPC".to_owned(),
        id: id.to_owned(),
    };
    let record = |reason, id| EstateRecord {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::RouteTable".to_owned(),
        id: "route-table".to_owned(),
        disposition: EstateDisposition::Unknown,
        reason,
        evidence: EvidenceProvenance {
            sources: vec![source(id)],
            ..Default::default()
        },
    };
    let first = Estate {
        records: vec![record(EstateReason::AmbiguousVpcEvidence, "vpc-a")].into(),
        ..Estate::default()
    };
    let next = Estate {
        records: vec![record(EstateReason::IncompleteVpcEvidence, "vpc-b")].into(),
        ..Estate::default()
    };

    let first_record = first.records.first().ok_or("missing first record")?;
    let next_record = next.records.first().ok_or("missing next record")?;
    assert_eq!(first_record.disposition, next_record.disposition);
    assert_ne!(fingerprint(&first), fingerprint(&next));
    let first_model = EstateModel::build(&first);
    let next_model = EstateModel::build(&next);
    let first_service = first_model
        .services()
        .first()
        .ok_or("missing first service")?;
    let next_service = next_model
        .services()
        .first()
        .ok_or("missing next service")?;
    assert_ne!(first_service.explanations, next_service.explanations);
    Ok(())
}

#[test]
fn given_estate_reasons_and_evidence_when_service_explanations_are_built_then_linked_mismatches_remain_distinct_from_missing_evidence()
-> Result<(), &'static str> {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason, EstateRecord};
    use inventory_deployment::{EvidenceProvenance, EvidenceSource};

    let source = EvidenceSource {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::IAM::Role".to_owned(),
        id: "owner-role".to_owned(),
    };
    let mismatch = EstateRecord {
        account: source.account.clone(),
        region: source.region.clone(),
        kind: "AWS::IAM::RolePolicy".to_owned(),
        id: "10:owner-role|6:other".to_owned(),
        disposition: EstateDisposition::Unknown,
        reason: EstateReason::IdentityMismatch,
        evidence: EvidenceProvenance {
            sources: vec![source],
            ..Default::default()
        },
    };
    let missing = EstateRecord {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::IAM::RolePolicy".to_owned(),
        id: "10:absent-role|5:other".to_owned(),
        disposition: EstateDisposition::Unknown,
        reason: EstateReason::MissingRoleEvidence,
        evidence: EvidenceProvenance {
            missing: true,
            ..Default::default()
        },
    };
    let model = EstateModel::build(&Estate {
        records: vec![mismatch, missing].into(),
        ..Estate::default()
    });
    let service = model
        .services()
        .first()
        .ok_or("missing IAM service summary")?;

    assert_eq!(service.name, "IAM");
    assert_eq!(service.unknown, 2);
    assert_eq!(
        service
            .explanations
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "AWS::IAM::RolePolicy 10:owner-role|6:other: unknown (linked identity mismatch) · evidence: AWS::IAM::Role owner-role (111111111111/us-east-1)",
            "AWS::IAM::RolePolicy 10:absent-role|5:other: unknown (missing role evidence)"
        ]
    );
    Ok(())
}

#[test]
fn services_rank_by_size() {
    let model = EstateModel::build(&estate());
    let services: Vec<String> = model
        .services()
        .iter()
        .map(|service| format!("{} · {}", service.name, service.count))
        .collect();
    assert_eq!(
        services,
        ["EC2 · 6", "S3 · 5", "IAM · 1", "Lambda · 1", "SNS · 1"]
    );
    assert_eq!(model.rank_of_service("S3"), Some(1));
    assert_eq!(service_of("AWS::EC2::VPC"), "EC2");
    assert_eq!(service_of("AWS::ApiOnly::Bedrock::Agent"), "Bedrock");
}

#[test]
fn flat_api_only_kinds_join_their_service() {
    let mut estate = estate();
    std::sync::Arc::make_mut(&mut estate.nodes).push(row(
        "AWS::ApiOnly::Ec2SecurityGroupVpcAssociation",
        "sg-assoc",
    ));
    std::sync::Arc::make_mut(&mut estate.nodes)
        .push(row("AWS::ApiOnly::EventBridgeEventBusPolicy", "bus"));
    let model = EstateModel::build(&estate);
    let services: Vec<String> = model
        .services()
        .iter()
        .map(|service| format!("{} · {}", service.name, service.count))
        .collect();
    assert_eq!(
        services,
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

#[test]
fn services_beyond_the_palette_share_one_grey_colour() {
    let nodes: Vec<Row> = (0..14_usize)
        .flat_map(|service| {
            (0..20 - service)
                .map(move |item| row(&format!("AWS::Svc{service:02}::Thing"), &format!("r{item}")))
        })
        .collect();
    let model = EstateModel::build(&Estate {
        nodes: nodes.into(),
        ..Estate::default()
    });
    let services = model.services();
    assert_eq!(services.len(), 14);
    assert_eq!(services.first().map(|e| e.name.as_str()), Some("Svc00"));
    assert_eq!(services.get(10).map(|e| e.name.as_str()), Some("Svc10"));
    assert!(
        services
            .iter()
            .take(11)
            .all(|e| e.color != super::model::OTHER)
    );
    assert_eq!(services.last().map(|e| e.color), Some(super::model::OTHER));
}

#[test]
fn dot_labels_use_the_short_name_not_the_arn() {
    let task = Row {
        name: String::new(),
        ..row(
            "AWS::ECS::TaskDefinition",
            "arn:aws:ecs:eu-west-1:123456789012:task-definition/backstage-portal-task:3",
        )
    };
    let model = EstateModel::build(&Estate {
        nodes: vec![task, row("AWS::EC2::VPC", "vpc-a")].into(),
        ..Estate::default()
    });
    assert_eq!(model.label(0), "backstage-portal-task");
    assert_eq!(model.label(1), "vpc-a");
}

#[test]
fn given_no_hover_and_a_selection_older_than_three_seconds_when_the_camera_settles_then_no_frame_is_requested()
 {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    let selected = model
        .index_of("AWS::IAM::Role/role")
        .filter(|node| layout.degree(*node) > 0)
        .and(Some(3.0));
    assert!(!keeps_frames(
        flow_live(false, false, selected, false),
        false
    ));
}

#[test]
fn given_an_app_driven_selection_when_motion_is_on_then_a_frame_is_requested() {
    assert!(change_requests_frame(false, true));
    assert!(!change_requests_frame(true, true));
}

#[test]
fn large_estate_sample_keeps_connected_nodes_and_leaves_full_map_intact() {
    let limit = super::layout::SAMPLE_NODES;
    let nodes: Vec<_> = (0..limit + 100)
        .map(|n| row("AWS::S3::Bucket", &format!("bucket-{n}")))
        .collect();
    let edges: Vec<_> = nodes
        .iter()
        .skip(limit)
        .zip(nodes.iter())
        .map(|(from, to)| edge(from, to))
        .collect();
    let estate = Estate {
        nodes: nodes.into(),
        edges,
        ..Estate::default()
    };
    let subset = super::sample_rows(&estate);
    assert_eq!(subset.len(), limit);
    assert_eq!(subset, super::sample_rows(&estate));
    let keys: std::collections::HashSet<_> = subset.iter().map(|row| &row.key).collect();
    assert_eq!(keys.len(), limit);
    assert!(
        estate
            .edges
            .iter()
            .all(|link| { keys.contains(&link.from) && keys.contains(&link.to) })
    );
    let full = EstateModel::build(&estate);
    assert_eq!(full.layout().node_count(), limit + 100);
    assert_eq!(full.layout().dropped_nodes(), 0);
}

#[test]
fn cached_sample_and_full_models_expire_markers_in_display_order() {
    const CHANGED: i64 = 1_000_000_000;
    const WEEK: i64 = 604_800_000;
    let isolated = Row { last_changed_ms: Some(CHANGED - WEEK - 1), ..row("AWS::S3::Bucket", "isolated") };
    let fresh = Row { last_changed_ms: Some(CHANGED), ..row("AWS::S3::Bucket", "fresh") };
    let unknown = row("AWS::S3::Bucket", "unknown");
    let links = vec![edge(&fresh, &unknown)];
    let full = Estate {
        nodes: vec![isolated, fresh, unknown].into(),
        edges: links,
        ..Estate::default()
    };
    let sample = Estate {
        nodes: super::sample_rows(&full).into(),
        edges: full.edges.clone(),
        ..Estate::default()
    };
    assert_ne!(sample.nodes.first().map(|row| &row.key), full.nodes.first().map(|row| &row.key));
    let hash = fingerprint(&full);
    let mut active = EstateModel::build_with_fingerprint_at(&full, hash, CHANGED);
    let mut alternate = EstateModel::build_with_fingerprint_at(&sample, hash ^ (1 << 63), CHANGED);
    for now in [CHANGED + WEEK, CHANGED + WEEK + 1] {
        for _ in 0..2 {
            let layout = active.layout().clone();
            let services = active.services().to_vec();
            let fresh = active.index_of("AWS::S3::Bucket/fresh");
            let isolated = active.index_of("AWS::S3::Bucket/isolated");
            let unknown = active.index_of("AWS::S3::Bucket/unknown");
            active.refresh_recent(now);
            assert!(fresh.is_some_and(|node| active.recently_changed(node) == (now == CHANGED + WEEK)));
            assert!(isolated.is_some_and(|node| !active.recently_changed(node)));
            assert!(unknown.is_some_and(|node| !active.recently_changed(node)));
            assert_eq!(active.layout(), &layout);
            assert_eq!(active.services(), services);
            assert_eq!(active.index_of("AWS::S3::Bucket/fresh"), fresh);
            std::mem::swap(&mut active, &mut alternate);
        }
    }
}
