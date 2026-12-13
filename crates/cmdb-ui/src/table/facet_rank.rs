use std::collections::HashMap;

use crate::data::{Facet, Row};

/// Most-frequent-first order for each facet, learned from the unfiltered
/// inventory. The rail only has a few chips per facet, and the data layer
/// lists options in arrival (= alphabetical) order, so without this a 48-kind
/// inventory showed four obscure `AWS::ApiOnly::Bedrock…` kinds as the quick
/// filters. The order is frozen while a filter is active, so the chips do not
/// reshuffle under the operator when the filtered page holds a single value.
#[derive(Default)]
pub(super) struct FacetRank {
    account: FacetOrder,
    region: FacetOrder,
    kind: FacetOrder,
}

type FacetOrder = HashMap<String, usize>;

const FACETS: [Facet; 3] = [Facet::Account, Facet::Region, Facet::Kind];

fn value(row: &Row, facet: Facet) -> &str {
    match facet {
        Facet::Account => &row.account,
        Facet::Region => &row.region,
        Facet::Kind => &row.kind,
    }
}

impl FacetRank {
    fn order_mut(&mut self, facet: Facet) -> &mut FacetOrder {
        match facet {
            Facet::Account => &mut self.account,
            Facet::Region => &mut self.region,
            Facet::Kind => &mut self.kind,
        }
    }

    fn order(&self, facet: Facet) -> &FacetOrder {
        match facet {
            Facet::Account => &self.account,
            Facet::Region => &self.region,
            Facet::Kind => &self.kind,
        }
    }

    pub(super) fn learn(&mut self, rows: &[Row]) {
        for facet in FACETS {
            // value -> (count, first arrival) so equal counts keep arrival order.
            let mut seen: HashMap<&str, (usize, usize)> = HashMap::new();
            for (arrival, row) in rows.iter().enumerate() {
                let (count, _) = seen.entry(value(row, facet)).or_insert((0, arrival));
                *count = count.saturating_add(1);
            }
            let mut ranked: Vec<_> = seen.into_iter().collect();
            ranked
                .sort_unstable_by_key(|&(_, (count, arrival))| (std::cmp::Reverse(count), arrival));
            *self.order_mut(facet) = ranked
                .into_iter()
                .enumerate()
                .map(|(position, (name, _))| (name.to_owned(), position))
                .collect();
        }
    }

    /// Reorders `options` most-frequent first; values the unfiltered inventory
    /// never showed keep their arrival order after the ranked ones.
    pub(super) fn rank(&self, facet: Facet, mut options: Vec<String>) -> Vec<String> {
        let positions = self.order(facet);
        options.sort_by_cached_key(|option| positions.get(option).copied().unwrap_or(usize::MAX));
        options
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::{Config, RngSeed};

    fn row(kind: &str, region: &str) -> Row {
        Row {
            account: "111111111111".into(),
            region: region.into(),
            kind: kind.into(),
            ..Row::default()
        }
    }

    #[test]
    fn options_are_most_frequent_first_with_ties_and_unseen_in_arrival_order() {
        let rows = [
            row("AWS::ApiGateway::Account", "ap-northeast-1"),
            row("AWS::EC2::Subnet", "us-east-1"),
            row("AWS::EC2::SecurityGroup", "us-east-1"),
            row("AWS::EC2::Subnet", "us-east-1"),
            row("AWS::EC2::SecurityGroup", "eu-west-1"),
            row("AWS::EC2::Subnet", "eu-west-1"),
        ];
        let mut rank = FacetRank::default();
        rank.learn(&rows);
        let arrival = [
            "AWS::ApiGateway::Account",
            "AWS::Lambda::Function",
            "AWS::EC2::Subnet",
            "AWS::EC2::SecurityGroup",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            rank.rank(Facet::Kind, arrival),
            [
                "AWS::EC2::Subnet",
                "AWS::EC2::SecurityGroup",
                "AWS::ApiGateway::Account",
                "AWS::Lambda::Function",
            ]
        );
        let regions = ["ap-northeast-1", "eu-west-1", "us-east-1"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            rank.rank(Facet::Region, regions),
            ["us-east-1", "eu-west-1", "ap-northeast-1"]
        );
    }

    #[test]
    fn unlearned_rank_keeps_arrival_order() {
        let options = ["b", "a", "c"].map(String::from).to_vec();
        assert_eq!(
            FacetRank::default().rank(Facet::Account, options.clone()),
            options
        );
    }

    #[test]
    fn empty_learning_clears_cached_positions() {
        let mut rank = FacetRank::default();
        rank.learn(&[row("known", "us-east-1")]);
        rank.learn(&[]);
        let options = ["unseen-b", "known", "unseen-a"].map(String::from).to_vec();
        assert_eq!(rank.rank(Facet::Kind, options.clone()), options);
    }

    fn property_config() -> Config {
        Config {
            cases: 128,
            max_shrink_iters: 1000,
            rng_seed: RngSeed::Fixed(0x4641_4345_5452_414E),
            ..Config::default()
        }
    }

    fn generated_row(values: (u8, u8, u8)) -> Row {
        let label = |value| format!("value-{value}");
        Row {
            account: label(values.0),
            region: label(values.1),
            kind: label(values.2),
            ..Row::default()
        }
    }

    fn naive_rank(rows: &[Row], facet: Facet, mut options: Vec<String>) -> Vec<String> {
        // Independent reference. Count each candidate directly in the input,
        // breaking ties by first appearance and leaving unseen values last.
        options.sort_by_cached_key(|option| {
            let occurrences = rows
                .iter()
                .filter(|row| value(row, facet) == option)
                .count();
            let first = rows.iter().position(|row| value(row, facet) == option);
            (std::cmp::Reverse(occurrences), first)
        });
        options
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn cached_ranks_match_naive_order_after_repeated_learning(
            first in prop::collection::vec((0_u8..5, 0_u8..4, 0_u8..6), 0..80),
            second in prop::collection::vec((0_u8..5, 0_u8..4, 0_u8..6), 0..80),
            candidates in prop::collection::vec(0_u8..8, 0..40),
        ) {
            let first: Vec<_> = first.into_iter().map(generated_row).collect();
            let second: Vec<_> = second.into_iter().map(generated_row).collect();
            let options: Vec<_> = candidates
                .into_iter()
                .map(|value| format!("value-{value}"))
                .collect();
            let mut rank = FacetRank::default();

            for rows in [&first, &second] {
                rank.learn(rows);
                for facet in FACETS {
                    prop_assert_eq!(
                        rank.rank(facet, options.clone()),
                        naive_rank(rows, facet, options.clone()),
                        "facet {:?}", facet
                    );
                }
            }
        }
    }
}
