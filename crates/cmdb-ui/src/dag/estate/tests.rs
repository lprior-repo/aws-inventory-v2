use makepad_widgets::{Rect, dvec2};

use super::input::{LabelHit, hit_at, opened_key, painted_at};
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
fn embedded_line_breaks_cannot_push_the_estate_tip_details_off_screen() {
    let mut entry = row("AWS::EC2::VPC", "vpc-a");
    entry.name =
        "Alpha\nBeta\rGamma\u{2028}Delta\u{2029}Epsilon\u{0085}Zeta\u{000b}Eta\u{000c}Theta".into();
    let model = EstateModel::build(&Estate {
        nodes: vec![entry].into(),
        ..Estate::default()
    });
    assert_eq!(
        model.map_label(0),
        "Alpha Beta Gamma Delta Epsilon Zeta Eta Theta"
    );
    assert_eq!(
        model.tip(0),
        "Alpha Beta Gamma Delta Epsilon Zeta Eta Theta\nEC2 · VPC"
    );
    let failure = super::EstateState::Failed("Disconnected\nRefresh\u{2028}to\u{0085}retry");
    assert_eq!(
        super::estate_message(&failure, &Estate::default()),
        "Disconnected Refresh to retry"
    );
    let failure = super::EstateState::FailedWithUnverified {
        error: "Disconnected\u{000b}Refresh\u{2029}to\u{000c}retry",
        unknown: 2,
        unreadable: 3,
    };
    assert_eq!(
        super::estate_message(&failure, &Estate::default()),
        "Disconnected Refresh to retry · 2 unknown · 3 unreadable"
    );
}

#[test]
fn partial_ready_estate_keeps_verified_nodes_visible() {
    use super::{EstateState, estate_message};

    let partial = Estate {
        nodes: vec![row("AWS::EC2::VPC", "vpc-a")].into(),
        unclassified: 1,
        unreadable: 2,
        ..Estate::default()
    };
    let state = EstateState::ReadyWithUnverified {
        unknown: 1,
        unreadable: 2,
    };

    assert_eq!(estate_message(&state, &partial), "");
    assert_eq!(estate_message(&EstateState::Ready, &partial), "");

    let empty = Estate {
        nodes: Vec::new().into(),
        ..partial
    };
    assert_eq!(
        estate_message(&state, &empty),
        "No deployed resources verified in this snapshot · 1 unknown · 2 unreadable"
    );
    assert_eq!(
        estate_message(&EstateState::Loading, &empty),
        "Loading estate…"
    );
    assert_eq!(
        estate_message(
            &EstateState::FailedWithUnverified {
                error: "Unavailable",
                unknown: 1,
                unreadable: 2,
            },
            &empty,
        ),
        "Unavailable · 1 unknown · 2 unreadable"
    );
}

#[test]
fn message_only_estate_states_keep_their_controls() {
    use super::{EstateState, estate_message};

    let partial = Estate {
        nodes: vec![row("AWS::EC2::VPC", "vpc-a")].into(),
        unclassified: 1,
        unreadable: 2,
        ..Estate::default()
    };
    assert_eq!(
        estate_message(&EstateState::EmptyTags("Team"), &partial),
        "No tags match this search"
    );
    assert_eq!(
        estate_message(&EstateState::Failed("Unavailable"), &partial),
        "Unavailable"
    );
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
    assert_eq!(a.layout().height(), b.layout().height());
}

#[test]
fn groups_count_components_and_standalone_resources() {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    assert_eq!(layout.node_count(), 14);
    assert_eq!(layout.connected_groups(), 3, "two VPCs and lambda/role");
    assert_eq!(layout.standalone(), 6, "five buckets and one topic");
    assert_eq!(layout.edges().len(), 6, "one line per directed pair");
    let captions: Vec<&str> = model
        .captions()
        .iter()
        .map(|caption| caption.text.as_str())
        .collect();
    assert_eq!(
        captions,
        ["S3 standalone · 5 resources", "SNS standalone · 1 resource"]
    );
}

#[test]
fn largest_service_group_is_the_service_with_most_standalone_resources() {
    let model = EstateModel::build(&estate());
    let group = model.largest_service_group().expect("service groups exist");
    assert_eq!(group.size, 5);
    let name = group
        .service
        .and_then(|rank| model.services().get(rank))
        .map(|service| service.name.as_str());
    assert_eq!(name, Some("S3"));
}

#[test]
fn missing_connections_counts_edges_whose_endpoint_is_not_drawn() {
    let model = EstateModel::build(&estate());
    assert_eq!(model.missing_connections(), 3);
}

#[test]
fn duplicate_key_rows_collapse_to_the_first_row() {
    let mut estate = Estate::default();
    estate.nodes = vec![row("AWS::S3::Bucket", "dup"), row("AWS::S3::Bucket", "dup")].into();
    let model = EstateModel::build(&estate);
    assert_eq!(model.layout().node_count(), 1);
    assert_eq!(model.duplicate_nodes(), 1);
}

#[test]
fn visual_edges_keep_direction_and_self_loops() {
    let layout = EstateLayout::compute(&["a".into(), "b".into()], &[0, 0], &[(1, 0), (0, 0)]);
    assert_eq!(layout.edges().len(), 2);
    assert_eq!(layout.edges()[0], EstateLayout::compute(&["a".into(), "b".into()], &[0, 0], &[(0, 0)]).edges()[0]);
}

#[test]
fn zero_degree_nodes_are_grouped_as_standalone_even_when_only_self_edges_exist() {
    let layout = EstateLayout::compute(&["only"], &[7], &[(0, 0)]);
    assert_eq!(layout.connected_groups(), 0);
    assert_eq!(layout.standalone(), 1);
    assert_eq!(layout.groups().len(), 1);
    assert_eq!(layout.groups()[0].size, 1);
    assert_eq!(layout.groups()[0].service, Some(7));
    assert_eq!(layout.dropped_edges(), 0);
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
fn clicking_a_label_picks_its_owner_and_never_the_covered_dot() -> Result<(), &'static str> {
    let model = EstateModel::build(&estate());
    let layout = model.layout();
    let (Some(owner), Some(covered)) = (
        model.index_of("AWS::IAM::Role/role"),
        model.index_of("AWS::S3::Bucket/bucket-0"),
    ) else {
        return Err("sample nodes missing");
    };
    let view = ViewTransform::default();
    let map = Rect {
        pos: dvec2(0.0, 0.0),
        size: dvec2(900.0, 700.0),
    };
    let [x, y] = layout.point(covered).unwrap_or_default();
    let pointer = view.to_screen(map, x, y);
    let plate = Rect {
        pos: pointer - dvec2(4.0, 4.0),
        size: dvec2(120.0, 20.0),
    };
    let caption = LabelHit::Caption(plate);
    let label = LabelHit::Node(plate, owner);
    let pick = |labels: &[LabelHit]| painted_at(layout, view, map, labels, pointer);
    assert_eq!(pick(&[]), Some(covered));
    assert_eq!(pick(&[caption]), None);
    assert_eq!(pick(&[caption, label]), Some(owner));
    assert_eq!(pick(&[label, caption]), None);
    Ok(())
}

#[test]
fn hover_slop_does_not_turn_blank_pixels_into_clicks() {
    let model = EstateModel::build(&Estate {
        nodes: std::sync::Arc::new(vec![row("AWS::IAM::Role", "role")]),
        ..Estate::default()
    });
    let layout = model.layout();
    let map = Rect {
        pos: dvec2(0.0, 0.0),
        size: dvec2(900.0, 700.0),
    };
    let [x, y] = layout.point(0).unwrap_or_default();
    for scale in [0.1, 1.0, 2.0, 4.0] {
        let view = ViewTransform {
            scale,
            ..Default::default()
        };
        let centre = view.to_screen(map, x, y);
        let radius = (f64::from(layout.radius(0)) * f64::from(scale.min(1.25_f32))).max(2.0);
        let inside = dvec2(centre.x + radius - 0.2, centre.y);
        let outside = dvec2(centre.x + radius + 0.5, centre.y);
        assert_eq!(painted_at(layout, view, map, &[], inside), Some(0));
        assert_eq!(hit_at(layout, view, map, outside), Some(0));
        assert_eq!(painted_at(layout, view, map, &[], outside), None);
    }
}

#[test]
fn minimum_painted_dot_stays_hoverable_at_very_low_zoom() {
    let model = EstateModel::build(&Estate {
        nodes: std::sync::Arc::new(vec![row("AWS::IAM::Role", "role")]),
        ..Estate::default()
    });
    let layout = model.layout();
    let map = Rect {
        pos: dvec2(0.0, 0.0),
        size: dvec2(900.0, 700.0),
    };
    let [x, y] = layout.point(0).unwrap_or_default();
    for (scale, hover_outside) in [(0.001, None), (0.1, Some(0))] {
        let view = ViewTransform {
            scale,
            ..Default::default()
        };
        let centre = view.to_screen(map, x, y);
        let radius = (f64::from(layout.radius(0)) * f64::from(scale.min(1.25_f32))).max(2.0);
        let inside = dvec2(centre.x + radius - 0.2, centre.y);
        let outside = dvec2(centre.x + radius + 0.5, centre.y);
        assert_eq!(painted_at(layout, view, map, &[], inside), Some(0));
        assert_eq!(hit_at(layout, view, map, inside), Some(0));
        assert_eq!(painted_at(layout, view, map, &[], outside), None);
        assert_eq!(hit_at(layout, view, map, outside), hover_outside);
    }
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
fn every_service_and_component_is_reachable_after_paging_fit_and_zoom() {
    use super::scope::{page_count, page_label, page_of, page_services, service_chips};
    let mut rows = Vec::new();
    let mut edges = Vec::new();
    for index in 0..121 {
        let kind = format!("AWS::Service{index:03}::Resource");
        let a = row(&kind, "a");
        let b = row(&kind, "b");
        edges.push(edge(&a, &b));
        edges.push(edge(&b, &a));
        edges.push(Edge {
            label: "reads".to_owned(),
            ..edge(&a, &b)
        });
        rows.extend([a, b]);
    }
    let estate = Estate {
        nodes: rows.into(),
        edges,
        ..Estate::default()
    };
    let model = EstateModel::build(&estate);
    let layout = model.layout();
    assert_eq!(estate.edges.len(), 363);
    assert_eq!(layout.edges().len(), 121);
    assert_eq!(layout.connected_groups(), 121);
    let services = model.services();
    assert_eq!(services.len(), 121);
    let pages = page_count(services.len());
    assert_eq!(pages, 16);
    assert_eq!(page_label(services.len(), pages - 1), "121–121 of 121");
    let mut visited = 0;
    for page in 0..pages {
        let entries = page_services(services, page);
        let chips = service_chips(entries);
        assert_eq!(entries.len(), chips.len());
        for (service, chip) in entries.iter().zip(chips) {
            assert_eq!(model.rank_of_service(&service.name), Some(visited));
            assert_eq!(page_of(visited), page);
            assert_eq!(chip.text, format!("{} · 2", service.name));
            visited += 1;
        }
    }
    assert_eq!(visited, services.len());
    for size in [dvec2(680.0, 256.0), dvec2(1110.0, 650.0)] {
        let rect = Rect {
            pos: dvec2(30.0, 220.0),
            size,
        };
        let floor = ViewTransform::zoom_floor(&rect, layout.width(), layout.height());
        let fit = ViewTransform::fit_within(rect, layout.width(), layout.height(), floor);
        for (node, &[x, y]) in layout.points().iter().enumerate() {
            let anchor = fit.to_screen(rect, x, y);
            let radius = f64::from(layout.radius(node) * fit.scale).max(2.0);
            let margin = dvec2(radius, radius);
            assert!(rect.contains(anchor - margin));
            assert!(rect.contains(anchor + margin));
            let closer = fit.zoomed_within(2.5, anchor, rect, floor).kept_in_view(
                rect,
                layout.width(),
                layout.height(),
                super::PAN_KEEP,
            );
            let centre = closer.to_screen(rect, x, y);
            assert!((centre - anchor).length() < 0.01);
            assert_eq!(painted_at(layout, closer, rect, &[], anchor), Some(node));
            let delta = dvec2(9.0, -7.0);
            let moved = closer.panned(delta).kept_in_view(
                rect,
                layout.width(),
                layout.height(),
                super::PAN_KEEP,
            );
            assert_eq!(
                painted_at(layout, moved, rect, &[], anchor + delta),
                Some(node)
            );
        }
    }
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
    let next_fresh = model.index_of("AWS::S3::Bucket/fresh");
    let next_old = model.index_of("AWS::S3::Bucket/old");
    assert!(next_fresh.is_some_and(|node| model.recently_changed(node)));
    assert!(next_old.is_some_and(|node| !model.recently_changed(node)));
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
    let keys_iter: Vec<&str> = keys.iter().map(String::as_str).collect();
    let services = vec![0; count];
    let edges: Vec<(usize, usize)> = (1..count).map(|n| (n, (n - 1) / 3)).collect();
    EstateLayout::compute(&keys_iter, &services, &edges)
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
        exclusion: None,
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
                exclusion: None,
                evidence: Default::default(),
            },
            EstateRecord {
                account: "111111111111".to_owned(),
                region: "us-east-1".to_owned(),
                kind: "AWS::EC2::RouteTable".to_owned(),
                id: "route-table".to_owned(),
                disposition: EstateDisposition::Unknown,
                reason: EstateReason::IncompleteResource,
                exclusion: None,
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
                exclusion: None,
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
    assert!(
        s3.explanations
            .iter()
            .any(|line| line.contains("catalog-bucket")
                && line.contains("not a separate deployment"))
    );
    assert_eq!(
        super::scope::service_chips(model.services())
            .iter()
            .find(|chip| chip.text.starts_with("S3"))
            .map(|chip| chip.text.as_str()),
        Some("S3 · 1 metadata record")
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
            &super::EstateState::ReadyWithUnverified {
                unknown: 1,
                unreadable: 1
            },
            &Estate {
                nodes: Vec::new().into(),
                ..estate
            },
        ),
        "No deployed resources verified in this snapshot · 1 unknown · 1 unreadable · 1 metadata record"
    );
    assert_eq!(
        super::estate_message(&super::EstateState::Ready, &Estate::default()),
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
        exclusion: None,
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
        exclusion: None,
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
        exclusion: None,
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
    assert!(
        services
            .iter()
            .skip(11)
            .all(|e| e.color == super::model::OTHER)
    );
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
    let isolated = Row {
        last_changed_ms: Some(CHANGED - WEEK - 1),
        ..row("AWS::S3::Bucket", "isolated")
    };
    let fresh = Row {
        last_changed_ms: Some(CHANGED),
        ..row("AWS::S3::Bucket", "fresh")
    };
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
    assert_ne!(
        sample.nodes.first().map(|row| &row.key),
        full.nodes.first().map(|row| &row.key)
    );
    let hash = fingerprint(&full);
    let mut active = EstateModel::build_with_fingerprint_at(&full, hash, CHANGED);
    let mut alternate = EstateModel::build_with_fingerprint_at(&sample, hash ^ (1 << 63), CHANGED);
    for now in [CHANGED + WEEK, CHANGED + WEEK + 1] {
        for _ in 0..2 {
            let layout = active.layout().clone();
            let services = active.services().to_vec();
            let next_fresh = active.index_of("AWS::S3::Bucket/fresh");
            let next_isolated = active.index_of("AWS::S3::Bucket/isolated");
            let next_unknown = active.index_of("AWS::S3::Bucket/unknown");
            active.refresh_recent(now);
            assert!(
                next_fresh
                    .is_some_and(|node| active.recently_changed(node) == (now == CHANGED + WEEK))
            );
            assert!(next_isolated.is_some_and(|node| !active.recently_changed(node)));
            assert!(next_unknown.is_some_and(|node| !active.recently_changed(node)));
            assert_eq!(active.layout(), &layout);
            assert_eq!(active.services(), services);
            assert_eq!(active.index_of("AWS::S3::Bucket/fresh"), next_fresh);
            std::mem::swap(&mut active, &mut alternate);
        }
    }
}

#[test]
fn large_hub_labels_count_distinct_visible_links_and_keep_the_original_name() {
    for (kind, name, expected) in [
        (
            "AWS::Tags::SharedTag",
            "Project=demo",
            "12 resources · Project=demo",
        ),
        ("AWS::IAM::Role", "role", "12 links · role"),
    ] {
        let hub = row(kind, name);
        let mut nodes = vec![hub.clone()];
        let mut edges = Vec::new();
        for n in 0..12 {
            let leaf = row("AWS::Lambda::Function", &format!("function-{n}"));
            edges.push(edge(&leaf, &hub));
            edges.push(edge(&hub, &leaf));
            nodes.push(leaf);
        }
        let model = EstateModel::build(&Estate {
            nodes: nodes.into(),
            edges,
            ..Estate::default()
        });
        assert_eq!(model.label(0), name);
        assert_eq!(model.map_label(0), expected);
        assert_eq!(model.map_label(1), "function-0");
    }
}

#[test]
fn tag_search_distinguishes_missing_memberships_from_an_empty_account() {
    use super::{EstateState, estate_message};
    for (query, expected) in [
        ("  ", "No tags recorded for these resources"),
        ("xyz", "No tags match this search"),
    ] {
        assert_eq!(
            estate_message(&EstateState::EmptyTags(query), &Estate::default()),
            expected
        );
    }
}
