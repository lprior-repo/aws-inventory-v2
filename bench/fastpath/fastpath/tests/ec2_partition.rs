//! Offline prefix coverage only. A service may reject wildcard filters.
use fastpath::shard::partition;

fn matches_filter(filters: &[String], id: &str) -> bool {
    filters.iter().any(|filter| {
        filter
            .strip_suffix('*')
            .is_some_and(|prefix| id.starts_with(prefix))
    })
}

fn assignment(shards: &[Vec<String>], id: &str) -> Vec<usize> {
    shards
        .iter()
        .enumerate()
        .filter_map(|(index, filters)| matches_filter(filters, id).then_some(index))
        .collect()
}

#[test]
fn ec2_prefixes_cover_long_and_short_instance_ids_exactly_once() {
    for count in [2, 4, 8, 16] {
        let shards = partition("i", count).expect("supported shard count");
        let mut used = std::collections::BTreeSet::new();
        for digit in 0..16 {
            let hex = char::from_digit(digit, 16).expect("hex digit");
            let long = format!("i-0{hex}123456789abcdef");
            let legacy = format!("i-0{hex}123456");
            for id in [&long, &legacy] {
                let assigned = assignment(&shards, id);
                assert_eq!(assigned.len(), 1, "{id}");
                used.insert(assigned[0]);
            }
        }
        for digit in 1..16 {
            let hex = char::from_digit(digit, 16).expect("hex digit");
            let legacy = format!("i-{hex}1234567");
            let assigned = assignment(&shards, &legacy);
            assert_eq!(assigned.len(), 1, "{legacy}");
            used.insert(assigned[0]);
        }
        assert_eq!(used.len(), count, "all shard filters are represented");
    }
}
