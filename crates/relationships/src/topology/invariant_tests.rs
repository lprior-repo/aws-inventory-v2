use super::{Browse, Directory, Endpoint, Entry, RelationSample, index_links};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

fn sample(
    from_kind: &str,
    relation: &str,
    to_kind: &str,
    pairs: Vec<(Endpoint, Endpoint)>,
) -> RelationSample<Endpoint> {
    RelationSample {
        from_kind: String::from(from_kind),
        relation: String::from(relation),
        to_kind: String::from(to_kind),
        pairs,
    }
}

fn directory() -> Directory {
    let mut members: BTreeMap<String, Vec<Endpoint>> = BTreeMap::new();
    members.insert(
        String::from("A"),
        vec![Endpoint::Resource(1), Endpoint::Tag, Endpoint::Resource(2)],
    );
    let relations = vec![sample(
        "A",
        "links",
        "B",
        vec![
            (Endpoint::Resource(2), Endpoint::Resource(9)),
            (Endpoint::Resource(1), Endpoint::Resource(7)),
            (Endpoint::Resource(1), Endpoint::Tag),
        ],
    )];
    Directory {
        members,
        links: index_links(&relations),
        relations,
    }
}

#[test]
fn index_links_deduplicates_sorts_and_ignores_self_kind() {
    let relations = vec![
        sample(
            "A",
            "links",
            "B",
            vec![
                (Endpoint::Resource(2), Endpoint::Resource(9)),
                (Endpoint::Resource(1), Endpoint::Resource(7)),
                (Endpoint::Resource(1), Endpoint::Tag),
            ],
        ),
        sample(
            "C",
            "links",
            "C",
            vec![(Endpoint::Resource(3), Endpoint::Resource(4))],
        ),
    ];
    assert_eq!(
        index_links(&relations),
        BTreeMap::from([
            (
                String::from("A"),
                BTreeMap::from([(String::from("B"), vec![7, 9])])
            ),
            (
                String::from("B"),
                BTreeMap::from([(String::from("A"), vec![1, 2])])
            ),
        ])
    );
}

#[test]
fn entry_pair_requires_resource_source_and_maps_tag_destination() {
    assert_eq!(Entry::pair(&(Endpoint::Tag, Endpoint::Resource(1))), None);
    assert_eq!(
        Entry::pair(&(Endpoint::Resource(1), Endpoint::Tag)),
        Some(Entry {
            source: 1,
            destination: None
        })
    );
    assert_eq!(
        Entry::pair(&(Endpoint::Resource(1), Endpoint::Resource(2))),
        Some(Entry {
            source: 1,
            destination: Some(2)
        })
    );
}

#[test]
fn directory_browse_kind_drops_tags_and_linked_uses_indexed_links() {
    let catalog = directory();
    assert_eq!(
        catalog.browse(Browse::Kind("A"), |_| true),
        vec![
            Entry {
                source: 1,
                destination: None
            },
            Entry {
                source: 2,
                destination: None
            }
        ]
    );
    assert_eq!(catalog.linked("A", "B"), &[7, 9]);
    assert_eq!(catalog.linked("B", "A"), &[1, 2]);
    assert!(catalog.linked("C", "C").is_empty());
}

#[test]
fn linked_filter_and_pages_use_sorted_distinct_destinations() {
    let catalog = directory();
    let selection = Browse::Linked {
        center: "A",
        kind: "B",
    };
    assert_eq!(
        catalog.browse(selection, |id| id == 7),
        [Entry {
            source: 7,
            destination: None
        }]
    );
    assert_eq!(
        catalog.page(selection, usize::MAX, core::num::NonZeroUsize::MIN),
        super::EntryPage {
            total: 2,
            entries: vec![Entry {
                source: 9,
                destination: None
            }]
        }
    );
}
