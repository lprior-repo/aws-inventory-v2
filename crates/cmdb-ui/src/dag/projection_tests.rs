use makepad_widgets::{Rect, dvec2};

use super::super::builder;
use super::super::graph::{MAX_NODES, NodeKind};
use super::super::layout::DagLayout;
use super::super::view::{MAX_SCALE, MIN_SCALE, ViewTransform};
use super::projected_row;
use crate::data::{Data, Graph};

#[test]
fn given_a_fresh_and_an_old_row_when_projected_then_only_the_fresh_node_is_ringed() {
    let now = crate::age::now_ms();
    let mut fresh = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::S3::Bucket",
        "fresh",
        "key-fresh",
    );
    fresh.last_changed_ms = Some(now.saturating_sub(60_000));
    let mut old = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::S3::Bucket",
        "old",
        "key-old",
    );
    old.last_changed_ms = Some(now.saturating_sub(90 * 86_400_000));
    let source = Graph {
        nodes: vec![fresh, old],
        ..Graph::default()
    };
    let graph = builder::from_data_graph(&source);
    let next_fresh = graph
        .index_of("key-fresh")
        .and_then(|index| graph.node(index));
    let next_old = graph
        .index_of("key-old")
        .and_then(|index| graph.node(index));
    assert!(next_fresh.is_some_and(|node| node.recently_changed()));
    assert!(next_old.is_some_and(|node| !node.recently_changed()));
}

#[test]
fn live_neighbor_projection_uses_full_resource_keys_and_hierarchy() {
    let mut data = Data::default();
    let source_row = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::EC2::VPC",
        "vpc-a",
        "key-vpc",
    );
    let target_row = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::EC2::Subnet",
        "subnet-a",
        "key-subnet",
    );
    data.replace_page(vec![source_row.clone(), target_row.clone()], 2, false);
    data.set_graph(
        crate::data::Graph {
            nodes: vec![source_row, target_row],
            edges: vec![crate::data::Edge {
                from: "key-vpc".to_owned(),
                to: "key-subnet".to_owned(),
                label: "CONTAINS".to_owned(),
                provenance: "collector".to_owned(),
            }],
            truncated: false,
            ..crate::data::Graph::default()
        },
        None,
    );
    let graph = builder::from_data_graph(&data.visual_graph());
    assert_eq!(graph.len(), 6);
    assert_eq!(graph.edges().len(), 6);
    assert_eq!(graph.dropped_nodes(), 0);
    assert_eq!(graph.dropped_edges(), 0);
}

#[test]
fn empty_neighbor_projection_keeps_selected_row_containment() {
    let mut data = Data::default();
    data.replace_page(
        vec![projected_row(
            "111111111111",
            "us-east-1",
            "AWS::EC2::VPC",
            "vpc-a",
            "key-vpc",
        )],
        1,
        false,
    );
    let graph = builder::from_data_graph(&data.visual_graph());
    assert_eq!(graph.len(), 4);
    assert_eq!(graph.edges().len(), 3);
    assert_eq!(graph.index_of("key-vpc"), Some(3));
}

#[test]
fn fit_centres_and_zoom_keeps_the_anchor() {
    let rect = Rect {
        pos: dvec2(10.0, 20.0),
        size: dvec2(800.0, 600.0),
    };
    let fitted = ViewTransform::fit(rect, 400.0, 300.0);
    assert!(fitted.scale >= MIN_SCALE && fitted.scale <= MAX_SCALE);
    assert!(fitted.offset.x > 0.0 && fitted.offset.y > 0.0);

    let anchor = dvec2(300.0, 250.0);
    let before = fitted.to_world(rect, anchor);
    let zoomed = fitted.zoomed(2.0, anchor, rect);
    let after = zoomed.to_world(rect, anchor);
    assert!((before.0 - after.0).abs() < 0.5);
    assert!((before.1 - after.1).abs() < 0.5);

    let panned = zoomed.panned(dvec2(15.0, -10.0));
    assert!((panned.offset.x - zoomed.offset.x - 15.0).abs() < f64::EPSILON);
}

#[test]
fn resize_keeps_the_same_world_point_at_the_canvas_centre() {
    let before_rect = Rect {
        pos: dvec2(10.0, 20.0),
        size: dvec2(800.0, 600.0),
    };
    let after_rect = Rect {
        pos: dvec2(30.0, 40.0),
        size: dvec2(1100.0, 760.0),
    };
    let view = ViewTransform {
        scale: 1.3,
        offset: dvec2(-120.0, 85.0),
    };
    let before_screen = dvec2(
        before_rect.pos.x + before_rect.size.x * 0.5,
        before_rect.pos.y + before_rect.size.y * 0.5,
    );
    let before_world = view.to_world(before_rect, before_screen);
    let resized = view.resized(before_rect, after_rect);
    let after_screen = dvec2(
        after_rect.pos.x + after_rect.size.x * 0.5,
        after_rect.pos.y + after_rect.size.y * 0.5,
    );
    let after_world = resized.to_world(after_rect, after_screen);
    assert!((before_world.0 - after_world.0).abs() < 0.5);
    assert!((before_world.1 - after_world.1).abs() < 0.5);
}

fn native_tag_graph(account: &str, region: &str) -> Graph {
    let mut root = projected_row(account, region, "AWS::EC2::VPC", "vpc-a", "root");
    root.tags.push(inventory_read::model::ResourceTag {
        key: "sql-only".to_owned(),
        value: "not-native".to_owned(),
    });
    Graph {
        nodes: vec![
            root,
            projected_row(account, region, "AWS::EC2::VPC", "vpc-b", "neighbor"),
        ],
        tag_root: Some("root".to_owned()),
        tag_affiliations: vec![cmdb_view::TagAffiliation {
            tag: cmdb_view::ScopedTag {
                account: account.to_owned(),
                region: region.to_owned(),
                key: "Environment".to_owned(),
                value: "production".to_owned(),
            },
            provenance: "resource-tags".to_owned(),
        }],
        ..Graph::default()
    }
}

#[test]
fn tagged_resource_neighborhood_keeps_ranked_resource_edges_and_tag_affiliation() {
    let mut source = native_tag_graph("111111111111", "us-east-1");
    source.edges.push(crate::data::Edge {
        from: "root".to_owned(),
        to: "neighbor".to_owned(),
        label: "references".to_owned(),
        provenance: "service graph".to_owned(),
    });
    assert!(builder::relationship_first(&source));
    let graph = builder::from_relationship_graph(&source);
    assert_eq!(graph.nodes().len(), 3);
    let root = graph.index_of("root").expect("resource root");
    let neighbor = graph.index_of("neighbor").expect("neighbor resource");
    assert_eq!(
        graph.node(root).map(|node| node.kind()),
        Some(NodeKind::Ec2)
    );
    assert!(
        graph.edges().iter().any(|edge| {
            edge.from == root && edge.to == neighbor && edge.layout && edge.overlay
        })
    );
    assert!(graph.edges().iter().any(|edge| {
        graph
            .node(edge.to)
            .is_some_and(|node| node.kind() == NodeKind::Tag)
            && !edge.layout
    }));
    let layout = DagLayout::compute_relationship(&graph);
    assert!(layout.layer(root) < layout.layer(neighbor));
}

#[test]
fn given_native_tags_when_projecting_then_only_the_requested_resource_gets_affiliation_links()
-> Result<(), Box<dyn std::error::Error>> {
    let source = native_tag_graph("111111111111", "us-east-1");
    let graph = builder::from_data_graph(&source);
    let tags: Vec<_> = graph
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, node)| node.kind() == NodeKind::Tag)
        .collect();
    assert_eq!(tags.len(), 1);
    let (tag_index, tag) = tags.first().ok_or("native tag vertex")?;
    assert!(!tag.kind().is_resource());
    assert!(tag.label().starts_with("tag:"));
    let root = graph.index_of("root").ok_or("root vertex")?;
    let neighbor = graph.index_of("neighbor").ok_or("neighbor vertex")?;
    let links: Vec<_> = graph
        .edges()
        .iter()
        .filter(|edge| edge.to == *tag_index)
        .collect();
    assert_eq!(links.len(), 1);
    assert_eq!(
        links.first().map(|edge| (edge.from, edge.overlay)),
        Some((root, true))
    );
    assert!(
        !graph
            .edges()
            .iter()
            .any(|edge| edge.from == root && edge.to == neighbor)
    );
    assert_eq!(graph.len(), 6);
    assert_eq!(graph.edges().len(), 5);
    Ok(())
}

#[test]
fn given_identical_tag_text_when_scopes_differ_then_tag_vertex_identities_do_not_alias()
-> Result<(), Box<dyn std::error::Error>> {
    let source = native_tag_graph("111111111111", "us-east-1");
    let other_account = native_tag_graph("222222222222", "us-east-1");
    let other_region = native_tag_graph("111111111111", "eu-west-1");
    let tag_id = |next_source: &Graph| -> Result<String, &'static str> {
        builder::from_data_graph(next_source)
            .nodes()
            .iter()
            .find(|node| node.kind() == NodeKind::Tag)
            .map(|node| node.id().to_owned())
            .ok_or("tag vertex")
    };
    assert_ne!(tag_id(&source)?, tag_id(&other_account)?);
    assert_ne!(tag_id(&source)?, tag_id(&other_region)?);
    Ok(())
}

#[test]
fn given_missing_or_foreign_tag_root_when_projecting_then_no_affiliation_is_invented()
-> Result<(), Box<dyn std::error::Error>> {
    let mut source = native_tag_graph("111111111111", "us-east-1");
    source
        .tag_affiliations
        .first_mut()
        .ok_or("affiliation")?
        .tag
        .account = "222222222222".to_owned();
    let graph = builder::from_data_graph(&source);
    assert_eq!(
        graph
            .nodes()
            .iter()
            .filter(|node| node.kind() == NodeKind::Tag)
            .count(),
        0
    );
    source.tag_root = None;
    let next_graph = builder::from_data_graph(&source);
    assert_eq!(
        next_graph
            .nodes()
            .iter()
            .filter(|node| node.kind() == NodeKind::Tag)
            .count(),
        0
    );
    assert_eq!(next_graph.edges().len(), 4);
    Ok(())
}

#[test]
fn given_more_native_tags_than_render_capacity_when_projecting_then_vertices_stay_bounded() {
    let mut source = native_tag_graph("111111111111", "us-east-1");
    source.tag_affiliations = (0..MAX_NODES.saturating_add(10))
        .map(|index| cmdb_view::TagAffiliation {
            tag: cmdb_view::ScopedTag {
                account: "111111111111".to_owned(),
                region: "us-east-1".to_owned(),
                key: format!("key-{index}"),
                value: "value".to_owned(),
            },
            provenance: "resource-tags".to_owned(),
        })
        .collect();
    let graph = builder::from_data_graph(&source);
    assert_eq!(graph.len(), MAX_NODES);
    assert_eq!(graph.dropped_nodes(), 15);
    assert!(graph.edges().len() <= super::super::graph::MAX_EDGES);
    assert_eq!(DagLayout::compute(&graph).node_count(), MAX_NODES);
}

#[test]
fn given_a_row_named_by_its_arn_when_projected_then_cards_carry_the_short_name() {
    let arn = "arn:aws:lambda:us-east-1:294022175841:function:basicFunction";
    let row = projected_row(
        "294022175841",
        "us-east-1",
        "AWS::Lambda::Function",
        arn,
        "key-lambda",
    );
    let source = Graph {
        nodes: vec![row],
        ..Graph::default()
    };
    let label = |graph: &super::super::graph::DagGraph| {
        graph
            .index_of("key-lambda")
            .and_then(|index| graph.node(index))
            .map(|node| node.label().to_owned())
    };

    let hierarchy = builder::from_data_graph(&source);
    assert_eq!(label(&hierarchy).as_deref(), Some("basicFunction"));

    let relationships = builder::from_relationship_graph(&source);
    let card = label(&relationships).unwrap_or_default();
    assert!(
        card.starts_with("basicFunction\n"),
        "relationship card shows {card:?}"
    );
}

#[test]
fn hierarchy_resource_name_cannot_create_a_kind_subtitle() {
    let mut row = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::S3::Bucket",
        "bucket",
        "key-bucket",
    );
    row.name = "alpha\nbeta\rgamma".to_owned();
    let source = Graph {
        nodes: vec![row],
        ..Graph::default()
    };
    let hierarchy = builder::from_data_graph(&source);
    let label = hierarchy
        .index_of("key-bucket")
        .and_then(|i| hierarchy.node(i));
    assert_eq!(label.map(|node| node.label()), Some("alpha beta gamma"));
    let relationships = builder::from_relationship_graph(&source);
    let next_label = relationships
        .index_of("key-bucket")
        .and_then(|i| relationships.node(i));
    assert!(next_label.is_some_and(|node| node.label().starts_with("alpha beta gamma\n")));
}
