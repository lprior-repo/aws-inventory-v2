#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::inherited_ownership::{
    InheritedOwnershipQuery, InheritedOwnershipView,
};
use inventory_assessment::ownership::report::{CoverageAsset, CoverageClass, OwnershipReport};
use inventory_assessment::ownership::u01::{
    ConfiguredStrategy, OrderedTagEvidence, OwnershipPolicy, OwnershipStrategy, PolicyError,
    PolicyEvaluationError, StrategyPriority, TeamKey, validate_order,
};
use inventory_assessment::ownership::u02::{DirectOwnerQuery, TagKey, TagObservationRef};
use inventory_assessment::ownership::u03::{AccountClass, AllowedRelation};
use inventory_core::inventory::{
    AccountId, Kind, MAX_TAG_KEY_CHARS, Region, ResourceId, ResourceKey, ScopeOutcome, Tag,
    TagCoverage, TagObservation,
};
use libfuzzer_sys::fuzz_target;

const TEAM_KEY: &str = "team-key:owner-team";
const UNKNOWN_STRATEGY: &str = "__fuzz_unknown_strategy__";
const MAX_INPUT_BYTES: usize = 16_384;
const EXPECTED: [(&str, OwnershipStrategy, u8); 8] = [
    ("ExplicitOverride", OwnershipStrategy::ExplicitOverride, 0),
    ("Directory", OwnershipStrategy::Directory, 1),
    ("Iac", OwnershipStrategy::Iac, 2),
    ("Tags", OwnershipStrategy::Tags, 3),
    ("Stack", OwnershipStrategy::Stack, 4),
    ("Application", OwnershipStrategy::Application, 5),
    ("DedicatedAccount", OwnershipStrategy::DedicatedAccount, 6),
    ("OptInNaming", OwnershipStrategy::OptInNaming, 7),
];

fn fixed_configuration(rotation: usize) -> Vec<ConfiguredStrategy> {
    EXPECTED
        .iter()
        .cycle()
        .skip(rotation)
        .take(EXPECTED.len())
        .map(|(name, _, priority)| ConfiguredStrategy {
            strategy: (*name).to_owned(),
            priority: *priority,
        })
        .collect()
}

fn assert_expected_policy(policy: &OwnershipPolicy, team_key: &str) {
    assert_eq!(policy.team_key().as_str(), team_key);
    assert_eq!(policy.precedence().len(), EXPECTED.len());
    assert_eq!(validate_order(policy.precedence()), Ok(()));
    for (actual, (_, strategy, rank)) in policy.precedence().iter().zip(EXPECTED) {
        assert_eq!(actual.strategy, strategy);
        assert_eq!(actual.priority.rank(), rank);
        assert_eq!(
            policy.rank_of(strategy).map(StrategyPriority::rank),
            Some(rank)
        );
    }

    let Ok(configured_tag) = Tag::new(team_key, "configured-team") else {
        panic!("accepted team key was rejected as a tag key");
    };
    let other_key = if team_key == "alternate-team-key" {
        "different-team-key"
    } else {
        "alternate-team-key"
    };
    let Ok(other_tag) = Tag::new(other_key, "other-team") else {
        panic!("fixed alternate tag key was rejected");
    };
    let (Ok(account), Ok(region), Ok(kind), Ok(id)) = (
        AccountId::parse("123456789012"),
        Region::parse("us-east-1"),
        Kind::parse("aws::ec2::instance"),
        ResourceId::parse("i-0abc123"),
    ) else {
        panic!("invalid resource fixture");
    };
    let resource = ResourceKey {
        account,
        region,
        kind,
        id,
    };
    let Ok(tags) = TagObservation::new(
        resource,
        TagCoverage::Partial,
        vec![configured_tag, other_tag],
    ) else {
        panic!("bounded unique tags rejected");
    };
    let configuration = fixed_configuration(0);
    let evidence = OwnershipPolicy::evaluate(&configuration, team_key, &tags)
        .unwrap_or_else(|_| panic!("valid configured policy rejected"));
    assert_eq!(evidence.coverage(), TagCoverage::Partial);
    assert_eq!(evidence.tags(), tags.tags());
    assert_eq!(
        evidence.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
    );
    assert_eq!(evidence.configured_claim().claim_source(), None);
    let Some(tag) = evidence.configured_claim().tag() else {
        panic!("partial configured team tag absent");
    };
    assert_eq!(tag.key(), team_key);
    assert_eq!(tag.value(), "configured-team");
    assert_eq!(
        evidence.ordered_evidence()[3],
        OrderedTagEvidence::TagObservation {
            strategy: OwnershipStrategy::Tags,
            rank: StrategyPriority::new(3).unwrap_or(StrategyPriority::new(0).unwrap()),
            coverage: TagCoverage::Partial,
            state: evidence.configured_claim(),
        }
    );
    let Ok(empty) = TagObservation::new(tags.resource().clone(), TagCoverage::Complete, vec![])
    else {
        panic!("empty observation rejected");
    };
    let absence = OwnershipPolicy::evaluate(&configuration, team_key, &empty)
        .unwrap_or_else(|_| panic!("valid policy rejected complete absence"));
    assert_eq!(
        absence.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Absent
    );
    assert!(absence.configured_claim().tag().is_none());
    assert_eq!(absence.coverage(), TagCoverage::Complete);
    let Ok(unobserved) =
        TagObservation::new(tags.resource().clone(), TagCoverage::Unobserved, vec![])
    else {
        panic!("empty unobserved input rejected");
    };
    let unknown = OwnershipPolicy::evaluate(&configuration, team_key, &unobserved)
        .unwrap_or_else(|_| panic!("valid policy rejected unknown coverage"));
    assert_eq!(
        unknown.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
    );
    assert!(unknown.configured_claim().tag().is_none());
    assert_eq!(unknown.coverage(), TagCoverage::Unobserved);
}

fn expected_strategy(name: &str) -> Option<(OwnershipStrategy, u8)> {
    EXPECTED
        .iter()
        .find(|(candidate, _, _)| *candidate == name)
        .map(|(_, strategy, rank)| (*strategy, *rank))
}

fn expected_arbitrary_result(
    rotation: usize,
    slot: usize,
    strategy_name: &str,
    priority: u8,
) -> Result<(), PolicyError> {
    if strategy_name.len() > 128 {
        return Err(PolicyError::StrategyNameTooLong {
            bytes: strategy_name.len(),
        });
    }
    let Some((candidate_strategy, candidate_rank)) = expected_strategy(strategy_name) else {
        return Err(PolicyError::UnknownStrategy(strategy_name.to_owned()));
    };
    let mut strategies = [OwnershipStrategy::ExplicitOverride; 8];
    let mut priorities = [0_u8; 8];
    let mut ranks = [0_u8; 8];
    for index in 0..EXPECTED.len() {
        let base_index = (rotation + index) % EXPECTED.len();
        let Some((_, base_strategy, base_rank)) = EXPECTED.get(base_index) else {
            return Err(PolicyError::InvalidOrder);
        };
        let (strategy, rank, configured_priority) = if index == slot {
            (candidate_strategy, candidate_rank, priority)
        } else {
            (*base_strategy, *base_rank, *base_rank)
        };
        let (Some(strategy_slot), Some(priority_slot), Some(rank_slot)) = (
            strategies.get_mut(index),
            priorities.get_mut(index),
            ranks.get_mut(index),
        ) else {
            return Err(PolicyError::InvalidOrder);
        };
        *strategy_slot = strategy;
        *priority_slot = configured_priority;
        *rank_slot = rank;
    }

    for current in 0..EXPECTED.len() {
        let (Some(&current_priority), Some(&current_strategy)) =
            (priorities.get(current), strategies.get(current))
        else {
            return Err(PolicyError::InvalidOrder);
        };
        for earlier in 0..current {
            let (Some(&earlier_priority), Some(&earlier_strategy)) =
                (priorities.get(earlier), strategies.get(earlier))
            else {
                return Err(PolicyError::InvalidOrder);
            };
            if earlier_priority == current_priority {
                return Err(PolicyError::DuplicatePriority {
                    priority: current_priority,
                    strategies: [earlier_strategy, current_strategy],
                });
            }
        }
    }
    if priorities
        .iter()
        .zip(ranks)
        .all(|(priority, rank)| *priority == rank)
    {
        Ok(())
    } else {
        Err(PolicyError::InvalidOrder)
    }
}

fn accepted_policy(configuration: &[ConfiguredStrategy]) -> OwnershipPolicy {
    let Ok(policy) = OwnershipPolicy::parse(configuration, TEAM_KEY) else {
        panic!("independently valid ownership configuration was rejected");
    };
    assert_expected_policy(&policy, TEAM_KEY);
    policy
}

fn exercise_duplicate_and_rejection(
    configuration: &[ConfiguredStrategy],
    accepted: &OwnershipPolicy,
    rotation: usize,
    slot: usize,
    arbitrary_priority: u8,
) {
    let mut duplicate = configuration.to_vec();
    let Some(priority) = duplicate.first().map(|entry| entry.priority) else {
        return;
    };
    let Some(entry) = duplicate.get_mut(1) else {
        return;
    };
    entry.priority = priority;
    let Some((_, first_strategy, _)) = EXPECTED.get(rotation) else {
        return;
    };
    let second_index = (rotation + 1) % EXPECTED.len();
    let Some((_, second_strategy, _)) = EXPECTED.get(second_index) else {
        return;
    };
    assert_eq!(
        OwnershipPolicy::parse(&duplicate, TEAM_KEY),
        Err(PolicyError::DuplicatePriority {
            priority,
            strategies: [*first_strategy, *second_strategy],
        })
    );

    let mut rejected = configuration.to_vec();
    let Some(entry) = rejected.get_mut(slot) else {
        return;
    };
    entry.strategy = UNKNOWN_STRATEGY.to_owned();
    entry.priority = arbitrary_priority;
    assert_eq!(
        OwnershipPolicy::parse(&rejected, TEAM_KEY),
        Err(PolicyError::UnknownStrategy(UNKNOWN_STRATEGY.to_owned()))
    );
    let (Ok(account), Ok(region), Ok(kind), Ok(id)) = (
        AccountId::parse("123456789012"),
        Region::parse("us-east-1"),
        Kind::parse("aws::ec2::instance"),
        ResourceId::parse("i-0abc123"),
    ) else {
        panic!("invalid resource fixture");
    };
    let observation = TagObservation::new(
        ResourceKey {
            account,
            region,
            kind,
            id,
        },
        TagCoverage::Partial,
        vec![],
    )
    .unwrap_or_else(|_| panic!("valid empty partial observation rejected"));
    assert_eq!(
        OwnershipPolicy::evaluate(&rejected, TEAM_KEY, &observation),
        Err(PolicyEvaluationError::UnknownStrategy(UNKNOWN_STRATEGY))
    );
    let recovered = OwnershipPolicy::evaluate(configuration, TEAM_KEY, &observation)
        .unwrap_or_else(|_| panic!("valid evaluation failed after rejection"));
    assert_eq!(
        recovered.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
    );
    assert!(recovered.configured_claim().tag().is_none());
    assert_eq!(
        OwnershipPolicy::parse(configuration, TEAM_KEY),
        Ok(accepted.clone())
    );
}

fn exercise_arbitrary_strategy(
    configuration: &[ConfiguredStrategy],
    rotation: usize,
    slot: usize,
    strategy_name: &str,
    priority: u8,
) {
    let mut arbitrary = configuration.to_vec();
    let Some(entry) = arbitrary.get_mut(slot) else {
        return;
    };
    entry.strategy = strategy_name.to_owned();
    entry.priority = priority;
    let expected = expected_arbitrary_result(rotation, slot, strategy_name, priority);
    match (OwnershipPolicy::parse(&arbitrary, TEAM_KEY), expected) {
        (Ok(policy), Ok(())) => assert_expected_policy(&policy, TEAM_KEY),
        (Err(actual), Err(expected)) => assert_eq!(actual, expected),
        (Ok(_), Err(expected)) => panic!("parser accepted input expected to fail: {expected:?}"),
        (Err(actual), Ok(())) => panic!("parser rejected independently valid input: {actual:?}"),
    }
}

fn valid_team_key(value: &str) -> bool {
    let chars = value.chars().count();
    (1..=MAX_TAG_KEY_CHARS).contains(&chars) && !value.chars().any(char::is_control)
}

fn exercise_arbitrary_team_key(configuration: &[ConfiguredStrategy], team_key: &str) {
    let expected = if valid_team_key(team_key) {
        Ok(team_key.to_owned())
    } else {
        Err(PolicyError::InvalidTeamKey)
    };
    assert_eq!(
        TeamKey::parse(team_key).map(|key| key.as_str().to_owned()),
        expected
    );
    match OwnershipPolicy::parse(configuration, team_key) {
        Ok(policy) => {
            assert!(expected.is_ok());
            assert_expected_policy(&policy, team_key);
        }
        Err(error) => {
            assert_eq!(error, expected.unwrap_err());
        }
    }
}

fn report_oracle_line(group: &str, name: &str, counts: [usize; 7]) -> String {
    let rate = |numerator: usize| {
        if counts[0] == 0 {
            "N/A".to_owned()
        } else {
            let hundredths = numerator * 10_000 / counts[0];
            format!(
                "{numerator}/{}({}.{:02}%)",
                counts[0],
                hundredths / 100,
                hundredths % 100
            )
        }
    };
    format!(
        "{group}\t{name:?}\tdenominator={}\tknown={}\tinferred={}\tconflicting={}\tunmapped={}\tunavailable={}\tnot_assigned={}\n",
        counts[0],
        rate(counts[1]),
        rate(counts[2]),
        rate(counts[3]),
        rate(counts[4]),
        rate(counts[5]),
        rate(counts[6])
    )
}

fn exercise_report(data: &[u8]) {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }
    let (Ok(account), Ok(region), Ok(kind), Ok(id), Ok(service), Ok(owner), Ok(tag)) = (
        AccountId::parse("123456789012"),
        Region::parse("us-east-1"),
        Kind::parse("aws::ecs::service"),
        ResourceId::parse("svc-1"),
        inventory_assessment::ownership::app::ServiceId::parse("payments"),
        inventory_assessment::ownership::u02::OwnerId::parse("team-blue"),
        Tag::new("owner", "team-blue"),
    ) else {
        panic!("fixed report fixture rejected");
    };
    let resource = ResourceKey {
        account,
        region,
        kind,
        id,
    };
    let nodes = [resource.clone()];
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    })
    .expect("fixed report graph rejected");
    let configuration = fixed_configuration(0);
    let policy =
        OwnershipPolicy::parse(&configuration, TEAM_KEY).expect("fixed report policy rejected");
    let known_tags = [tag];
    let known_observation =
        TagObservation::dedicated(resource.clone(), TagCoverage::Complete, known_tags.to_vec())
            .expect("fixed complete tag observation rejected");
    let failed_observation =
        TagObservation::dedicated(resource.clone(), TagCoverage::Failed, Vec::new())
            .expect("fixed failed tag observation rejected");
    let known_direct = [DirectOwnerQuery {
        resource: &resource,
        configured_owner_tag_keys: vec![TagKey::parse("owner").expect("fixed owner key rejected")]
            .into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&known_observation)),
    }];
    let failed_direct = [DirectOwnerQuery {
        resource: &resource,
        configured_owner_tag_keys: vec![TagKey::parse("owner").expect("fixed owner key rejected")]
            .into_boxed_slice(),
        explicit_override: None,
        tag_observation: Some(TagObservationRef::from(&failed_observation)),
    }];
    let allowed: [AllowedRelation; 0] = [];
    let make_view = |direct| {
        InheritedOwnershipView::resolve(
            &graph,
            &InheritedOwnershipQuery {
                resource: &resource,
                account_class: AccountClass::Dedicated,
                allowed_relations: &allowed,
                graph_coverage: ScopeOutcome::Complete,
                max_hops: 0,
                policy: &policy,
                edges: &[],
                direct_owner_queries: direct,
                directory_facts: &[],
                shared_opt_in: None,
            },
        )
        .expect("fixed report ownership query rejected")
    };
    let known = make_view(&known_direct);
    let failed = make_view(&failed_direct);
    assert_eq!(known.owner(), Some(&owner));
    assert!(failed.owner().is_none());

    const MAX_REPORT_ASSETS: usize = 32;
    let count = data
        .first()
        .map_or(0, |byte| usize::from(byte & 0x1f))
        .min(MAX_REPORT_ASSETS);
    let mut assets = Vec::with_capacity(count);
    let mut total = [0usize; 7];
    let mut team = [0usize; 7];
    for index in 0..count {
        let selector = data
            .get(index + 1)
            .copied()
            .or_else(|| data.first().copied())
            .unwrap_or(0);
        let state = match selector % 3 {
            0 => Some(&known),
            1 => Some(&failed),
            _ => None,
        };
        let deployed = selector & 0x08 == 0;
        let eligible = selector & 0x10 == 0;
        assets.push(CoverageAsset {
            service: &service,
            deployed,
            eligible,
            ownership: state,
        });
        if !deployed || !eligible {
            continue;
        }
        let column = if state.is_none() || selector % 3 == 1 {
            5
        } else {
            1
        };
        total[0] += 1;
        total[column] += 1;
        if column == 1 {
            team[0] += 1;
            team[1] += 1;
        }
    }
    assert!(count <= MAX_REPORT_ASSETS);
    let report = OwnershipReport::from_assets(&assets);
    let actual = report.coverage();
    assert_eq!(actual.total.denominator, total[0]);
    assert_eq!(
        (
            actual.total.known,
            actual.total.inferred,
            actual.total.conflicting,
            actual.total.unmapped,
            actual.total.unavailable,
            actual.total.not_assigned
        ),
        (total[1], total[2], total[3], total[4], total[5], total[6])
    );
    assert_eq!(
        actual.total.known
            + actual.total.inferred
            + actual.total.conflicting
            + actual.total.unmapped
            + actual.total.unavailable
            + actual.total.not_assigned,
        total[0]
    );
    for (class, column) in [
        (CoverageClass::Known, 1),
        (CoverageClass::Inferred, 2),
        (CoverageClass::Conflicting, 3),
        (CoverageClass::Unmapped, 4),
        (CoverageClass::Unavailable, 5),
        (CoverageClass::NotAssigned, 6),
    ] {
        assert_eq!(
            actual
                .total
                .rate(class)
                .map(|rate| (rate.numerator, rate.denominator)),
            (total[0] != 0).then_some((total[column], total[0]))
        );
    }
    let mut expected = String::from("ownership-coverage-v1\n");
    expected.push_str(&report_oracle_line("total", "all", total));
    if total[0] != 0 {
        expected.push_str(&report_oracle_line("service", "payments", total));
    }
    if team[0] != 0 {
        expected.push_str(&report_oracle_line("team", "team-blue", team));
    }
    assert_eq!(report.render(), expected);
    if total[0] == 0 {
        assert!(report.render().contains("denominator=0\tknown=N/A"));
    }
}

fn exercise(data: &[u8]) {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }
    let payload = data.get(3..).unwrap_or_default();
    let split = payload.len() / 2;
    let strategy_name = String::from_utf8_lossy(&payload[..split]);
    let team_key = String::from_utf8_lossy(&payload[split..]);
    let rotation = data
        .first()
        .map_or(0, |byte| usize::from(*byte) % EXPECTED.len());
    let slot = data
        .get(1)
        .map_or(0, |byte| usize::from(*byte) % EXPECTED.len());
    let arbitrary_priority = data.get(2).copied().unwrap_or(0);
    assert_eq!(
        StrategyPriority::new(arbitrary_priority).map(StrategyPriority::rank),
        if arbitrary_priority <= 7 {
            Ok(arbitrary_priority)
        } else {
            Err(PolicyError::InvalidOrder)
        }
    );

    let configuration = fixed_configuration(rotation);
    let accepted = accepted_policy(&configuration);
    exercise_duplicate_and_rejection(
        &configuration,
        &accepted,
        rotation,
        slot,
        arbitrary_priority,
    );
    exercise_arbitrary_strategy(
        &configuration,
        rotation,
        slot,
        &strategy_name,
        arbitrary_priority,
    );
    exercise_arbitrary_team_key(&configuration, &team_key);
}

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }
    exercise(data);
    exercise_report(data);
});
