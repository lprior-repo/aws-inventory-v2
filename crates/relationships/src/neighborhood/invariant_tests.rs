use super::{Neighborhood, Page, View, page};
use crate::schema::SchemaFold;
use core::num::NonZeroUsize;

#[test]
fn pagination_links_neighbor_pages_and_clamps_the_first_out_of_range_request() {
    let width = NonZeroUsize::MIN.saturating_add(4);
    assert_eq!(
        page(12, 0, width),
        Page {
            range: 0..5,
            previous: None,
            next: Some(1)
        }
    );
    assert_eq!(
        page(12, 1, width),
        Page {
            range: 5..10,
            previous: Some(0),
            next: Some(2)
        }
    );
    assert_eq!(
        page(12, 2, width),
        Page {
            range: 10..12,
            previous: Some(1),
            next: None
        }
    );
    assert_eq!(
        page(12, 3, width),
        Page {
            range: 10..12,
            previous: Some(1),
            next: None
        }
    );
    assert_eq!(
        page(5, 4, width),
        Page {
            range: 0..5,
            previous: None,
            next: None
        }
    );
}

#[test]
fn neighborhood_edges_are_symmetric_and_isolated_kinds_view_nothing() -> Result<(), &'static str> {
    let mut fold = SchemaFold::new(&[
        ("AWS::Alpha::Source".into(), 1),
        ("AWS::Alpha::Sink".into(), 1),
        ("AWS::Alpha::Island".into(), 4),
    ]);
    fold.add(
        "AWS::Alpha::Source",
        "EMITS_INTO",
        "AWS::Alpha::Sink",
        "observed",
    );
    let model = fold.finish(false, None);
    let source = View::Around("AWS::Alpha::Source".into())
        .center(&model)
        .ok_or("missing source")?;
    let sink = View::Around("AWS::Alpha::Sink".into())
        .center(&model)
        .ok_or("missing sink")?;
    let emission = model.relations.first().ok_or("missing emission")?;
    assert_neighbors(&model, source, sink, emission);
    let island = View::Around("AWS::Alpha::Island".into())
        .center(&model)
        .ok_or("island kind vanished")?;
    let quiet = Neighborhood::of(&model, island);
    if !quiet.neighbors.is_empty() || !quiet.relations.is_empty() {
        return Err("isolated node unexpectedly connected");
    }
    Ok(())
}

fn assert_neighbors(
    model: &crate::schema::OntologyModel,
    source: &crate::schema::KindNode,
    sink: &crate::schema::KindNode,
    emission: &crate::schema::KindRelation,
) {
    assert_eq!(emission.relation, "EMITS_INTO");
    for (center, peer) in [(source, sink), (sink, source)] {
        let local = Neighborhood::of(model, center);
        assert_eq!(local.center, center);
        assert_eq!(local.neighbors, [peer]);
        assert_eq!(local.relations, [(0, emission)]);
    }
}

#[test]
fn automatic_center_ranks_degree_over_resources_and_skips_unconnected_kinds() {
    let mut fold = SchemaFold::new(&[
        ("AWS::Hub::Central".into(), 1),
        ("AWS::Hub::Spoke".into(), 1),
        ("AWS::Rich::Passive".into(), 99),
        ("AWS::Rich::Isolated".into(), 500),
    ]);
    for (from, name, to) in [
        ("AWS::Hub::Central", "LINKS", "AWS::Hub::Spoke"),
        ("AWS::Hub::Spoke", "LINKS", "AWS::Hub::Central"),
        ("AWS::Hub::Central", "LINKS", "AWS::Rich::Passive"),
    ] {
        fold.add(from, name, to, "observed");
    }
    let model = fold.finish(false, None);
    assert_eq!(
        View::Automatic
            .center(&model)
            .map(|node| node.kind.as_str()),
        Some("AWS::Hub::Central")
    );
}

#[test]
fn empty_and_maximal_totals_clamp_without_wrapping() {
    assert_eq!(
        page(0, usize::MAX, NonZeroUsize::MAX),
        Page {
            range: 0..0,
            previous: None,
            next: None
        }
    );
    assert_eq!(
        page(usize::MAX, usize::MAX, NonZeroUsize::MIN),
        Page {
            range: usize::MAX - 1..usize::MAX,
            previous: Some(usize::MAX - 2),
            next: None
        }
    );
}

#[test]
fn automatic_center_excludes_an_unpopulated_role_but_prefers_a_populated_one() {
    for (resources, chosen) in [(0, "A"), (1, super::IAM_ROLE)] {
        let mut fold = SchemaFold::new(&[
            ("A".into(), 10),
            ("B".into(), 10),
            (super::IAM_ROLE.into(), resources),
        ]);
        fold.add("A", "uses", "B", "observed");
        fold.add("A", "assumes", super::IAM_ROLE, "observed");
        let model = fold.finish(false, None);
        assert_eq!(
            View::Automatic
                .center(&model)
                .map(|node| node.kind.as_str()),
            Some(chosen)
        );
    }
}
