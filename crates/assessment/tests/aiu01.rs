#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::ownership::u01::{
    ClaimFreshness, ConfiguredStrategy, OrderedStrategy, OrderedTagEvidence, OwnershipEvidence,
    OwnershipPolicy, OwnershipStrategy, PolicyError, PolicyEvaluationError, StrategyEvidence,
    StrategyPriority, TagClaimProvenance, TeamKey, validate_order,
};
use inventory_assessment::snapshot::s04::{TagHistory, TagPair};
use inventory_core::inventory::{
    AccountId, Kind, MAX_TAG_KEY_CHARS, Region, ResourceId, ResourceKey, Tag, TagCoverage,
    TagObservation, TagSource,
};
use proptest::prelude::*;
use std::io::{Error as IoError, ErrorKind};

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TEAM_KEY: &str = "team-key:owner-team";

fn entry(strategy: &str, priority: u8) -> ConfiguredStrategy {
    ConfiguredStrategy {
        strategy: strategy.to_owned(),
        priority,
    }
}

fn priority(rank: u8) -> Result<StrategyPriority, PolicyError> {
    StrategyPriority::new(rank)
}

fn fixed() -> Vec<ConfiguredStrategy> {
    vec![
        entry("ExplicitOverride", 0),
        entry("Directory", 1),
        entry("Iac", 2),
        entry("Tags", 3),
        entry("Stack", 4),
        entry("Application", 5),
        entry("DedicatedAccount", 6),
        entry("OptInNaming", 7),
    ]
}

fn fixed_order() -> Result<Vec<OrderedStrategy>, Box<dyn std::error::Error>> {
    OwnershipStrategy::ALL
        .iter()
        .enumerate()
        .map(|(index, strategy)| {
            let rank = u8::try_from(index)?;
            Ok(OrderedStrategy {
                strategy: *strategy,
                priority: priority(rank)?,
            })
        })
        .collect()
}

fn set_entry(
    configured: &mut [ConfiguredStrategy],
    index: usize,
    strategy: &str,
    rank: u8,
) -> TestResult {
    let slot = configured
        .get_mut(index)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "configured strategy slot absent"))?;
    *slot = entry(strategy, rank);
    Ok(())
}

fn evidence_with_tag_provenance<'a>(
    observation: &'a TagObservation,
    key: &str,
) -> Result<OwnershipEvidence<'a>, PolicyError> {
    OwnershipEvidence::with_tag_claim_provenance(
        [
            StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
            StrategyEvidence::not_provided(OwnershipStrategy::Directory),
            StrategyEvidence::not_provided(OwnershipStrategy::Iac),
            StrategyEvidence::not_provided(OwnershipStrategy::Tags),
            StrategyEvidence::not_provided(OwnershipStrategy::Stack),
            StrategyEvidence::not_provided(OwnershipStrategy::Application),
            StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
            StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
        ],
        Some(TagClaimProvenance::new(observation, key)?),
    )
}

#[test]
fn accepted_policy_preserves_team_key_and_fixed_precedence() -> TestResult {
    let policy = OwnershipPolicy::parse(&fixed(), TEAM_KEY)?;
    check_eq!(policy.team_key().as_str(), TEAM_KEY);
    let expected = vec![
        OrderedStrategy {
            strategy: OwnershipStrategy::ExplicitOverride,
            priority: priority(0)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::Directory,
            priority: priority(1)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::Iac,
            priority: priority(2)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::Tags,
            priority: priority(3)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::Stack,
            priority: priority(4)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::Application,
            priority: priority(5)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::DedicatedAccount,
            priority: priority(6)?,
        },
        OrderedStrategy {
            strategy: OwnershipStrategy::OptInNaming,
            priority: priority(7)?,
        },
    ];
    check_eq!(policy.precedence().to_vec(), expected);
    check_eq!(policy.team_key(), &TeamKey::parse(TEAM_KEY)?);
    Ok(())
}

#[test]
fn precedence_is_independent_of_configured_order() -> TestResult {
    let mut reversed = fixed();
    reversed.reverse();
    let policy = OwnershipPolicy::parse(&reversed, TEAM_KEY)?;
    check_eq!(policy.precedence().to_vec(), fixed_order()?);
    check_eq!(validate_order(policy.precedence()), Ok(()));
    check_eq!(policy.team_key().as_str(), TEAM_KEY);
    Ok(())
}

#[test]
fn unknown_strategy_is_rejected_after_a_valid_parse_without_stale_success() -> TestResult {
    let before = OwnershipPolicy::parse(&fixed(), TEAM_KEY);
    check_eq!(
        before.map(|policy| policy.team_key().as_str().to_owned()),
        Ok(TEAM_KEY.to_owned())
    );

    let mut configured = fixed();
    set_entry(&mut configured, 5, "cost-center-owner", 5)?;
    let rejection = Err(PolicyError::UnknownStrategy("cost-center-owner".to_owned()));
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        rejection.clone()
    );
    check_eq!(OwnershipPolicy::parse(&configured, TEAM_KEY), rejection);
    Ok(())
}

#[test]
fn unknown_strategy_is_detected_before_missing_counts() {
    let configured = vec![entry("unknown", 0)];
    assert_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::UnknownStrategy("unknown".to_owned()))
    );
}

#[test]
fn strategy_names_are_case_sensitive() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 3, "tags", 3)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::UnknownStrategy("tags".to_owned()))
    );
    Ok(())
}

#[test]
fn strategy_priority_rejects_eight_and_accepts_seven() {
    assert_eq!(StrategyPriority::new(0).map(StrategyPriority::rank), Ok(0));
    assert_eq!(StrategyPriority::new(7).map(StrategyPriority::rank), Ok(7));
    assert_eq!(StrategyPriority::new(8), Err(PolicyError::InvalidOrder));
    assert_eq!(
        StrategyPriority::new(u8::MAX),
        Err(PolicyError::InvalidOrder)
    );
}

#[test]
fn boundary_a_adjacent_duplicate_priority_reports_configured_order() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 1, "Directory", 2)?;
    set_entry(&mut configured, 2, "Iac", 2)?;
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("i-0abc123")?,
    };
    let observation = TagObservation::new(resource, TagCoverage::Complete, vec![])?;
    check_eq!(
        OwnershipPolicy::evaluate(&configured, TEAM_KEY, &observation),
        Err(PolicyEvaluationError::Policy(
            PolicyError::DuplicatePriority {
                priority: 2,
                strategies: [OwnershipStrategy::Directory, OwnershipStrategy::Iac],
            }
        ))
    );
    Ok(())
}

#[test]
fn duplicate_priority_reports_earlier_and_current_in_configured_order() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 0, "ExplicitOverride", 7)?;
    set_entry(&mut configured, 4, "Stack", 7)?;
    set_entry(&mut configured, 7, "OptInNaming", 7)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::DuplicatePriority {
            priority: 7,
            strategies: [
                OwnershipStrategy::ExplicitOverride,
                OwnershipStrategy::Stack
            ],
        })
    );
    Ok(())
}

#[test]
fn duplicate_invalid_priority_is_rejected_before_invalid_order() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 1, "Directory", 8)?;
    set_entry(&mut configured, 2, "Iac", 8)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::DuplicatePriority {
            priority: 8,
            strategies: [OwnershipStrategy::Directory, OwnershipStrategy::Iac],
        })
    );
    Ok(())
}

#[test]
fn boundary_b_missing_strategy_names_first_absent_in_fixed_order() -> TestResult {
    let mut configured = vec![
        entry("ExplicitOverride", 0),
        entry("Directory", 1),
        entry("Iac", 2),
        entry("Tags", 3),
        entry("Stack", 4),
        entry("DedicatedAccount", 6),
        entry("OptInNaming", 7),
    ];
    assert_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::MissingStrategy(OwnershipStrategy::Application))
    );
    configured.remove(3);
    assert_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::MissingStrategy(OwnershipStrategy::Tags))
    );
    for position in 0..fixed().len() {
        let mut next_configured = fixed();
        next_configured.remove(position);
        let expected = OwnershipStrategy::ALL
            .get(position)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "expected strategy absent"))?;
        check_eq!(
            OwnershipPolicy::parse(&next_configured, TEAM_KEY),
            Err(PolicyError::MissingStrategy(*expected))
        );
    }
    Ok(())
}

#[test]
fn boundary_c_more_than_eight_entries_fails_before_per_entry_checks() -> TestResult {
    let mut configured = fixed();
    configured.push(entry("Tags", 8));
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::TooManyStrategies)
    );
    let mut unknown = fixed();
    set_entry(&mut unknown, 5, "cost-center-owner", 5)?;
    unknown.push(entry("UnknownTenth", 8));
    check_eq!(
        OwnershipPolicy::parse(&unknown, TEAM_KEY),
        Err(PolicyError::TooManyStrategies)
    );
    Ok(())
}

#[test]
fn boundary_d_team_key_rejects_empty_control_and_overlong() {
    let configured = fixed();
    assert_eq!(
        OwnershipPolicy::parse(&configured, ""),
        Err(PolicyError::InvalidTeamKey)
    );
    assert_eq!(
        OwnershipPolicy::parse(&configured, "team\u{7}key"),
        Err(PolicyError::InvalidTeamKey)
    );
    assert_eq!(
        OwnershipPolicy::parse(&configured, "team\nkey"),
        Err(PolicyError::InvalidTeamKey)
    );
    let max = "k".repeat(MAX_TAG_KEY_CHARS);
    assert_eq!(
        OwnershipPolicy::parse(&configured, &max)
            .map(|policy| policy.team_key().as_str().to_owned()),
        Ok(max)
    );
    let max_unicode = "🦀".repeat(MAX_TAG_KEY_CHARS);
    assert_eq!(
        OwnershipPolicy::parse(&configured, &max_unicode)
            .map(|policy| policy.team_key().as_str().to_owned()),
        Ok(max_unicode)
    );
    let too_long = "k".repeat(MAX_TAG_KEY_CHARS + 1);
    assert_eq!(
        OwnershipPolicy::parse(&configured, &too_long),
        Err(PolicyError::InvalidTeamKey)
    );
    let too_long_unicode = "🦀".repeat(MAX_TAG_KEY_CHARS + 1);
    assert_eq!(
        OwnershipPolicy::parse(&configured, &too_long_unicode),
        Err(PolicyError::InvalidTeamKey)
    );
    assert_eq!(TeamKey::parse(""), Err(PolicyError::InvalidTeamKey));
    assert_eq!(
        TeamKey::parse("ok").map(|key| key.as_str().to_owned()),
        Ok("ok".to_owned())
    );
}

#[test]
fn team_key_validation_runs_before_count_validation() {
    let nine = vec![entry("x", 0); 9];
    assert_eq!(
        OwnershipPolicy::parse(&nine, ""),
        Err(PolicyError::InvalidTeamKey)
    );
}

#[test]
fn team_key_rejection_precedes_unknown_strategy() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 5, "cost-center-owner", 5)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, ""),
        Err(PolicyError::InvalidTeamKey)
    );
    check_eq!(
        OwnershipPolicy::parse(&configured, "team\u{7}key"),
        Err(PolicyError::InvalidTeamKey)
    );
    check_eq!(
        OwnershipPolicy::parse(&configured, &"k".repeat(MAX_TAG_KEY_CHARS + 1)),
        Err(PolicyError::InvalidTeamKey)
    );
    Ok(())
}

#[test]
fn team_tag_honors_configured_team_key_and_reports_absence() -> TestResult {
    let unknown_key = "team-key:unknown";
    let partial_absence = TagObservation::new(
        ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("aws::ec2::instance")?,
            id: ResourceId::parse("i-0absent")?,
        },
        TagCoverage::Partial,
        vec![Tag::new("owner", "team-red")?],
    )?;
    let partial = OwnershipPolicy::evaluate(&fixed(), unknown_key, &partial_absence)
        .map_err(PolicyError::from)?;
    check_eq!(
        partial.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
    );
    check_eq!(partial.configured_claim().tag(), None);
    let absent = TagObservation::new(
        partial_absence.resource().clone(),
        TagCoverage::Complete,
        vec![Tag::new("owner", "team-red")?],
    )?;
    let complete =
        OwnershipPolicy::evaluate(&fixed(), unknown_key, &absent).map_err(PolicyError::from)?;
    check_eq!(
        complete.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Absent
    );
    check_eq!(complete.configured_claim().tag(), None);
    let configured_key = "team-key:payments";
    let policy = OwnershipPolicy::parse(&fixed(), configured_key)?;
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("i-0abc123")?,
    };
    let tags = TagObservation::new(
        resource.clone(),
        TagCoverage::Partial,
        vec![
            Tag::new("owner", "team-red")?,
            Tag::new(TEAM_KEY, "owner-team-default")?,
            Tag::new(configured_key, "team-blue")?,
            Tag::new("team-key:zz-decoy", "team-decoy")?,
        ],
    )?;
    let complete_tags = TagObservation::dedicated(
        tags.resource().clone(),
        TagCoverage::Complete,
        tags.tags().to_vec(),
    )?;
    check_eq!(
        TagClaimProvenance::new(&tags, configured_key),
        Err(PolicyError::InvalidTagClaimProvenance)
    );
    let partial_with_prior_claim = OwnershipPolicy::evaluate_with_evidence(
        &fixed(),
        configured_key,
        &tags,
        evidence_with_tag_provenance(&complete_tags, configured_key)?,
    )
    .map_err(PolicyError::from)?;
    check_eq!(
        partial_with_prior_claim.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
    );
    check_eq!(
        partial_with_prior_claim
            .configured_claim()
            .tag()
            .map(Tag::value),
        Some("team-blue")
    );
    check_eq!(
        partial_with_prior_claim.configured_claim().claim_source(),
        Some(TagSource::Dedicated)
    );
    let inline_prior = TagObservation::new(
        tags.resource().clone(),
        TagCoverage::Complete,
        vec![Tag::new(configured_key, "team-blue")?],
    )?;
    let partial_complete = OwnershipPolicy::evaluate_with_evidence(
        &fixed(),
        configured_key,
        &complete_tags,
        evidence_with_tag_provenance(&inline_prior, configured_key)?,
    )
    .map_err(PolicyError::from)?;
    check_eq!(
        partial_complete.configured_claim().disposition(),
        inventory_assessment::ownership::u01::EvidenceDisposition::Fresh
    );
    check_eq!(
        partial_complete.configured_claim().claim_source(),
        Some(TagSource::Dedicated)
    );
    let mut configured = fixed();
    for _ in 0..2 {
        let evidence = OwnershipPolicy::evaluate(&configured, configured_key, &tags)
            .map_err(PolicyError::from)?;
        check_eq!(evidence.coverage(), TagCoverage::Partial);
        check_eq!(evidence.observation(), &tags);
        check_eq!(evidence.tags(), tags.tags());
        check_eq!(evidence.precedence(), policy.precedence());
        check_eq!(
            evidence.configured_claim().disposition(),
            inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
        );
        check_eq!(evidence.configured_claim().claim_source(), None);
        let matched = evidence
            .configured_claim()
            .tag()
            .ok_or("retained configured team tag absent")?;
        let expected_slots = [
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::ExplicitOverride,
                rank: priority(0)?,
            },
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::Directory,
                rank: priority(1)?,
            },
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::Iac,
                rank: priority(2)?,
            },
            OrderedTagEvidence::TagObservation {
                strategy: OwnershipStrategy::Tags,
                rank: priority(3)?,
                coverage: TagCoverage::Partial,
                state: evidence.configured_claim(),
            },
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::Stack,
                rank: priority(4)?,
            },
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::Application,
                rank: priority(5)?,
            },
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::DedicatedAccount,
                rank: priority(6)?,
            },
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::OptInNaming,
                rank: priority(7)?,
            },
        ];
        check_eq!(evidence.ordered_evidence(), &expected_slots);
        check_eq!(
            evidence.ordered_evidence()[0],
            OrderedTagEvidence::NotProvided {
                strategy: OwnershipStrategy::ExplicitOverride,
                rank: priority(0)?,
            }
        );
        check_eq!(
            evidence.ordered_evidence()[3],
            OrderedTagEvidence::TagObservation {
                strategy: OwnershipStrategy::Tags,
                rank: priority(3)?,
                coverage: TagCoverage::Partial,
                state: evidence.configured_claim(),
            }
        );
        check_eq!(matched.key(), configured_key);
        check_eq!(matched.value(), "team-blue");
    }
    set_entry(&mut configured, 5, "cost-center-owner", 5)?;
    let rejected = OwnershipPolicy::evaluate(&configured, configured_key, &tags);
    check_eq!(
        rejected,
        Err(PolicyEvaluationError::UnknownStrategy("cost-center-owner"))
    );
    let rejection_name = match rejected {
        Err(PolicyEvaluationError::UnknownStrategy(name)) => name,
        _ => return Err("unknown strategy was not rejected".into()),
    };
    check!(std::ptr::eq(
        rejection_name,
        configured[5].strategy.as_str()
    ));
    for duplicate_priority in [2, 8] {
        let mut duplicate_configuration = fixed();
        set_entry(
            &mut duplicate_configuration,
            1,
            "Directory",
            duplicate_priority,
        )?;
        set_entry(&mut duplicate_configuration, 2, "Iac", duplicate_priority)?;
        check_eq!(
            OwnershipPolicy::evaluate(&duplicate_configuration, configured_key, &tags),
            Err(PolicyEvaluationError::Policy(
                PolicyError::DuplicatePriority {
                    priority: duplicate_priority,
                    strategies: [OwnershipStrategy::Directory, OwnershipStrategy::Iac],
                }
            ))
        );
    }
    let recovered_configuration = fixed();
    let recovered_observation = TagObservation::new(
        tags.resource().clone(),
        TagCoverage::Complete,
        vec![Tag::new(TEAM_KEY, "team-green")?],
    )?;
    let recovered =
        match OwnershipPolicy::evaluate(&recovered_configuration, TEAM_KEY, &recovered_observation)
        {
            Ok(evidence) => evidence,
            Err(_) => return Err("valid policy failed after unknown rejection".into()),
        };
    let recovered_tag = recovered
        .configured_claim()
        .tag()
        .ok_or("new valid result absent after rejection")?;
    check_eq!(recovered_tag.value(), "team-green");
    for coverage in [
        TagCoverage::Complete,
        TagCoverage::Partial,
        TagCoverage::Failed,
        TagCoverage::Unobserved,
    ] {
        let observation = TagObservation::new(
            resource.clone(),
            coverage,
            vec![Tag::new(TEAM_KEY, "default")?],
        )?;
        let evidence = OwnershipPolicy::evaluate(&fixed(), configured_key, &observation)
            .map_err(PolicyError::from)?;
        let expected = if coverage == TagCoverage::Complete {
            inventory_assessment::ownership::u01::EvidenceDisposition::Absent
        } else {
            inventory_assessment::ownership::u01::EvidenceDisposition::Unknown
        };
        check_eq!(evidence.configured_claim().disposition(), expected);
        check_eq!(evidence.configured_claim().tag(), None);
        check_eq!(
            evidence.ordered_evidence()[3],
            OrderedTagEvidence::TagObservation {
                strategy: OwnershipStrategy::Tags,
                rank: priority(3)?,
                coverage,
                state: evidence.configured_claim(),
            }
        );
        check_eq!(evidence.coverage(), coverage);
        check_eq!(evidence.tags(), observation.tags());
    }
    let failed = TagObservation::new(
        resource,
        TagCoverage::Failed,
        vec![Tag::new(configured_key, "previous-team")?],
    )?;
    let retained =
        OwnershipPolicy::evaluate(&fixed(), configured_key, &failed).map_err(PolicyError::from)?;
    check_eq!(retained.coverage(), TagCoverage::Failed);
    check_eq!(retained.tags(), failed.tags());
    check_eq!(retained.configured_claim().claim_source(), None);
    let retained_tag = match (
        retained.configured_claim().disposition(),
        retained.configured_claim().tag(),
    ) {
        (inventory_assessment::ownership::u01::EvidenceDisposition::Retained, Some(tag)) => tag,
        _ => return Err("failed observation was not marked retained".into()),
    };
    check_eq!(retained_tag.key(), configured_key);
    check_eq!(retained_tag.value(), "previous-team");
    check_eq!(
        retained.ordered_evidence()[3],
        OrderedTagEvidence::TagObservation {
            strategy: OwnershipStrategy::Tags,
            rank: priority(3)?,
            coverage: TagCoverage::Failed,
            state: retained.configured_claim(),
        }
    );
    Ok(())
}

#[test]
fn evaluate_preserves_conflicting_ordered_claims_and_every_policy_slot() -> TestResult {
    use inventory_assessment::ownership::u01::EvidenceDisposition;

    let configured_key = "team-key:payments";
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("i-0ordered")?,
    };
    let observation = TagObservation::dedicated(
        resource,
        TagCoverage::Complete,
        vec![Tag::new(configured_key, "tag-green")?],
    )?;
    let policy = OwnershipPolicy::parse(&fixed(), configured_key)?;
    let direct = policy.team_tag(&observation);
    check_eq!(
        direct.configured_claim().disposition(),
        EvidenceDisposition::Fresh
    );
    check_eq!(
        direct.configured_claim().claim_source(),
        Some(inventory_core::inventory::TagSource::Dedicated)
    );
    check_eq!(
        direct.configured_claim().tag().map(Tag::value),
        Some("tag-green")
    );
    let supplied = OwnershipEvidence::with_tag_claim_provenance(
        [
            StrategyEvidence::claim(
                OwnershipStrategy::ExplicitOverride,
                Some("config/override"),
                "override-red",
                ClaimFreshness::Current,
            ),
            StrategyEvidence::claim(
                OwnershipStrategy::Directory,
                Some("catalog/path"),
                "directory-blue",
                ClaimFreshness::Retained,
            ),
            StrategyEvidence::unknown(OwnershipStrategy::Iac),
            StrategyEvidence::not_provided(OwnershipStrategy::Tags),
            StrategyEvidence::absent(OwnershipStrategy::Stack),
            StrategyEvidence::claim(
                OwnershipStrategy::Application,
                Some("application/metadata"),
                "application-yellow",
                ClaimFreshness::Current,
            ),
            StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
            StrategyEvidence::claim(
                OwnershipStrategy::OptInNaming,
                Some("account/name"),
                "naming-purple",
                ClaimFreshness::Retained,
            ),
        ],
        Some(TagClaimProvenance::new(&observation, configured_key)?),
    )?;
    let evidence =
        OwnershipPolicy::evaluate_with_evidence(&fixed(), configured_key, &observation, supplied)
            .map_err(PolicyError::from)?;
    let expected = [
        OrderedTagEvidence::Claim {
            strategy: OwnershipStrategy::ExplicitOverride,
            rank: priority(0)?,
            source: Some("config/override"),
            value: "override-red",
            disposition: EvidenceDisposition::Fresh,
        },
        OrderedTagEvidence::Claim {
            strategy: OwnershipStrategy::Directory,
            rank: priority(1)?,
            source: Some("catalog/path"),
            value: "directory-blue",
            disposition: EvidenceDisposition::Retained,
        },
        OrderedTagEvidence::Unknown {
            strategy: OwnershipStrategy::Iac,
            rank: priority(2)?,
        },
        OrderedTagEvidence::TagObservation {
            strategy: OwnershipStrategy::Tags,
            rank: priority(3)?,
            coverage: TagCoverage::Complete,
            state: evidence.configured_claim(),
        },
        OrderedTagEvidence::Absent {
            strategy: OwnershipStrategy::Stack,
            rank: priority(4)?,
        },
        OrderedTagEvidence::Claim {
            strategy: OwnershipStrategy::Application,
            rank: priority(5)?,
            source: Some("application/metadata"),
            value: "application-yellow",
            disposition: EvidenceDisposition::Fresh,
        },
        OrderedTagEvidence::NotProvided {
            strategy: OwnershipStrategy::DedicatedAccount,
            rank: priority(6)?,
        },
        OrderedTagEvidence::Claim {
            strategy: OwnershipStrategy::OptInNaming,
            rank: priority(7)?,
            source: Some("account/name"),
            value: "naming-purple",
            disposition: EvidenceDisposition::Retained,
        },
    ];
    check_eq!(evidence.ordered_evidence(), &expected);
    check_eq!(evidence.precedence(), policy.precedence());
    check_eq!(
        evidence.configured_claim().disposition(),
        EvidenceDisposition::Fresh
    );
    check_eq!(
        evidence.configured_claim().claim_source(),
        Some(inventory_core::inventory::TagSource::Dedicated)
    );
    check_eq!(
        evidence.configured_claim().tag().map(Tag::value),
        Some("tag-green")
    );

    let complete_history = TagHistory::new(
        evidence.observation().resource().clone(),
        TagCoverage::Complete,
        TagSource::Inline,
        100,
        Some(100),
        vec![TagPair {
            key: configured_key,
            value: "tag-green",
        }],
    )?;
    let prior_inline = complete_history.observation()?;
    let failed_history = complete_history.failed(TagSource::Dedicated, 101)?;
    let failed_dedicated = failed_history.observation()?;
    let retained = OwnershipPolicy::evaluate_with_evidence(
        &fixed(),
        configured_key,
        &failed_dedicated,
        evidence_with_tag_provenance(&prior_inline, configured_key)?,
    )
    .map_err(PolicyError::from)?;
    check_eq!(
        retained.observation().source(),
        inventory_core::inventory::TagSource::Dedicated
    );
    check_eq!(
        retained.configured_claim().disposition(),
        EvidenceDisposition::Retained
    );
    check_eq!(
        retained.configured_claim().claim_source(),
        Some(inventory_core::inventory::TagSource::Inline)
    );
    check_eq!(
        retained.configured_claim().tag().map(Tag::value),
        Some("tag-green")
    );
    let mut other_resource = prior_inline.resource().clone();
    other_resource.id = ResourceId::parse("i-0other")?;
    let other_resource_prior = TagObservation::new(
        other_resource,
        TagCoverage::Complete,
        vec![Tag::new(configured_key, "tag-green")?],
    )?;
    let other_value_prior = TagObservation::new(
        prior_inline.resource().clone(),
        TagCoverage::Complete,
        vec![Tag::new(configured_key, "tag-orange")?],
    )?;
    for unrelated in [&other_resource_prior, &other_value_prior] {
        let unmatched = OwnershipPolicy::evaluate_with_evidence(
            &fixed(),
            configured_key,
            &failed_dedicated,
            evidence_with_tag_provenance(unrelated, configured_key)?,
        )
        .map_err(PolicyError::from)?;
        check_eq!(
            unmatched.configured_claim().disposition(),
            EvidenceDisposition::Retained
        );
        check_eq!(
            unmatched.configured_claim().tag().map(Tag::value),
            Some("tag-green")
        );
        check_eq!(unmatched.configured_claim().claim_source(), None);
    }
    let unobserved = TagObservation::new(
        evidence.observation().resource().clone(),
        TagCoverage::Unobserved,
        vec![Tag::new(configured_key, "tag-green")?],
    )?;
    let unknown_with_prior_claim = OwnershipPolicy::evaluate_with_evidence(
        &fixed(),
        configured_key,
        &unobserved,
        evidence_with_tag_provenance(&observation, configured_key)?,
    )
    .map_err(PolicyError::from)?;
    check_eq!(
        unknown_with_prior_claim.configured_claim().disposition(),
        EvidenceDisposition::Retained
    );
    check_eq!(
        unknown_with_prior_claim.configured_claim().claim_source(),
        Some(TagSource::Dedicated)
    );
    Ok(())
}

#[test]
fn ordered_evidence_rejects_permuted_or_duplicate_slots_and_tag_fabrication() -> TestResult {
    let invalid_order = OwnershipEvidence::new([
        StrategyEvidence::not_provided(OwnershipStrategy::Directory),
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::Iac),
        StrategyEvidence::not_provided(OwnershipStrategy::Tags),
        StrategyEvidence::not_provided(OwnershipStrategy::Stack),
        StrategyEvidence::not_provided(OwnershipStrategy::Application),
        StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
        StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
    ]);
    check_eq!(invalid_order, Err(PolicyError::InvalidEvidenceOrder));
    let duplicate_slot = OwnershipEvidence::new([
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::Iac),
        StrategyEvidence::not_provided(OwnershipStrategy::Tags),
        StrategyEvidence::not_provided(OwnershipStrategy::Stack),
        StrategyEvidence::not_provided(OwnershipStrategy::Application),
        StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
        StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
    ]);
    check_eq!(duplicate_slot, Err(PolicyError::InvalidEvidenceOrder));
    let no_tags = TagObservation::new(
        ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("aws::ec2::instance")?,
            id: ResourceId::parse("i-0empty")?,
        },
        TagCoverage::Complete,
        Vec::new(),
    )?;
    for key in ["", TEAM_KEY] {
        check_eq!(
            TagClaimProvenance::new(&no_tags, key),
            Err(PolicyError::InvalidTagClaimProvenance)
        );
    }
    let next_invalid_order = OwnershipEvidence::new([
        StrategyEvidence::not_provided(OwnershipStrategy::Directory),
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::Iac),
        StrategyEvidence::not_provided(OwnershipStrategy::Tags),
        StrategyEvidence::not_provided(OwnershipStrategy::Stack),
        StrategyEvidence::not_provided(OwnershipStrategy::Application),
        StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
        StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
    ]);
    check_eq!(next_invalid_order, Err(PolicyError::InvalidEvidenceOrder));
    let next_duplicate_slot = OwnershipEvidence::new([
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::Iac),
        StrategyEvidence::not_provided(OwnershipStrategy::Tags),
        StrategyEvidence::not_provided(OwnershipStrategy::Stack),
        StrategyEvidence::not_provided(OwnershipStrategy::Application),
        StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
        StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
    ]);
    check_eq!(next_duplicate_slot, Err(PolicyError::InvalidEvidenceOrder));

    let fabricated_tag = OwnershipEvidence::new([
        StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
        StrategyEvidence::not_provided(OwnershipStrategy::Directory),
        StrategyEvidence::not_provided(OwnershipStrategy::Iac),
        StrategyEvidence::unknown(OwnershipStrategy::Tags),
        StrategyEvidence::not_provided(OwnershipStrategy::Stack),
        StrategyEvidence::not_provided(OwnershipStrategy::Application),
        StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
        StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
    ]);
    check_eq!(
        fabricated_tag,
        Err(PolicyError::TagEvidenceRequiresObservation)
    );
    Ok(())
}

#[test]
fn byte_limits_preserve_wide_keys_and_bound_unknown_diagnostics() -> TestResult {
    let wide = "\u{10000}".repeat(128);
    check_eq!(
        OwnershipPolicy::parse(&fixed(), &wide)?.team_key().as_str(),
        wide.as_str()
    );
    check_eq!(
        TeamKey::parse(&format!("{wide}x")),
        Err(PolicyError::InvalidTeamKey)
    );
    let exact = "x".repeat(128);
    check_eq!(
        OwnershipPolicy::parse(&[entry(&exact, 0)], TEAM_KEY),
        Err(PolicyError::UnknownStrategy(exact))
    );
    for bytes in [129, 1_048_576] {
        check_eq!(
            OwnershipPolicy::parse(&[entry(&"x".repeat(bytes), 0)], TEAM_KEY),
            Err(PolicyError::StrategyNameTooLong { bytes })
        );
    }
    Ok(())
}

#[test]
fn missing_strategy_precedes_duplicate_for_short_parse_and_validate_order() -> TestResult {
    let mut configured = fixed();
    configured.remove(5);
    set_entry(&mut configured, 1, "Directory", 3)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::MissingStrategy(OwnershipStrategy::Application))
    );

    let mut ordered = fixed_order()?;
    ordered.remove(2);
    let duplicate_slot = ordered
        .get_mut(1)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "duplicate slot absent"))?;
    *duplicate_slot = OrderedStrategy {
        strategy: OwnershipStrategy::Directory,
        priority: priority(3)?,
    };
    check_eq!(
        validate_order(&ordered),
        Err(PolicyError::MissingStrategy(OwnershipStrategy::Iac))
    );
    Ok(())
}

#[test]
fn unknown_strategy_precedes_duplicate_priority_in_parse() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 1, "Directory", 3)?;
    set_entry(&mut configured, 3, "Tags", 3)?;
    set_entry(&mut configured, 6, "cost-center-owner", 6)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::UnknownStrategy("cost-center-owner".to_owned()))
    );
    Ok(())
}

#[test]
fn validate_order_reports_duplicate_before_invalid_order_for_replaced_strategy() -> TestResult {
    let mut repeated = fixed_order()?;
    let third = repeated
        .get_mut(3)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "third slot absent"))?;
    *third = OrderedStrategy {
        strategy: OwnershipStrategy::ExplicitOverride,
        priority: priority(0)?,
    };
    let first = validate_order(&repeated);
    check_eq!(
        first,
        Err(PolicyError::DuplicatePriority {
            priority: 0,
            strategies: [
                OwnershipStrategy::ExplicitOverride,
                OwnershipStrategy::ExplicitOverride
            ],
        })
    );
    check_eq!(validate_order(&repeated), first);

    let mut duplicate_priority = fixed_order()?;
    let second = duplicate_priority
        .get_mut(1)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "second slot absent"))?;
    *second = OrderedStrategy {
        strategy: OwnershipStrategy::Directory,
        priority: priority(2)?,
    };
    let next_third = duplicate_priority
        .get_mut(2)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "third slot absent"))?;
    *next_third = OrderedStrategy {
        strategy: OwnershipStrategy::Iac,
        priority: priority(2)?,
    };
    check_eq!(
        validate_order(&duplicate_priority),
        Err(PolicyError::DuplicatePriority {
            priority: 2,
            strategies: [OwnershipStrategy::Directory, OwnershipStrategy::Iac],
        })
    );

    let mut short_duplicate = fixed_order()?;
    short_duplicate.truncate(7);
    let truncated_third = short_duplicate
        .get_mut(2)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "third slot absent"))?;
    truncated_third.priority = priority(1)?;
    check_eq!(
        validate_order(&short_duplicate),
        Err(PolicyError::MissingStrategy(OwnershipStrategy::OptInNaming))
    );
    Ok(())
}

#[test]
fn unknown_strategy_is_rejected_at_every_position() -> TestResult {
    for position in 0..fixed().len() {
        let mut configured = fixed();
        set_entry(&mut configured, position, "cost-center-owner", 5)?;
        check_eq!(
            OwnershipPolicy::parse(&configured, TEAM_KEY),
            Err(PolicyError::UnknownStrategy("cost-center-owner".to_owned()))
        );
    }
    Ok(())
}

#[test]
fn validate_order_every_prefix_reports_first_absent_fixed_strategy() -> TestResult {
    let ordered = fixed_order()?;
    for length in 0..8usize {
        let prefix = ordered
            .get(..length)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "prefix absent"))?;
        let expected = OwnershipStrategy::ALL
            .get(length)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "expected strategy absent"))?;
        check_eq!(
            validate_order(prefix),
            Err(PolicyError::MissingStrategy(*expected))
        );
    }
    Ok(())
}

#[test]
fn boundary_e_priority_eight_is_invalid_order() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 1, "Directory", 8)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::InvalidOrder)
    );
    Ok(())
}

#[test]
fn boundary_f_reordered_fixed_precedence_is_invalid_order() -> TestResult {
    let mut configured = fixed();
    set_entry(&mut configured, 0, "ExplicitOverride", 1)?;
    set_entry(&mut configured, 1, "Directory", 0)?;
    check_eq!(
        OwnershipPolicy::parse(&configured, TEAM_KEY),
        Err(PolicyError::InvalidOrder)
    );
    Ok(())
}

#[test]
fn every_strategy_rank_mismatch_is_invalid_order() -> TestResult {
    let names = [
        "ExplicitOverride",
        "Directory",
        "Iac",
        "Tags",
        "Stack",
        "Application",
        "DedicatedAccount",
        "OptInNaming",
    ];
    check!(names.len() == 8);
    for (index, name) in names.iter().enumerate() {
        let mut configured = fixed();
        let next = (index + 1) % names.len();
        let rank = u8::try_from(index)?;
        let next_rank = u8::try_from(next)?;
        let next_name = names
            .get(next)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "next strategy absent"))?;
        set_entry(&mut configured, index, name, next_rank)?;
        set_entry(&mut configured, next, next_name, rank)?;
        check_eq!(
            OwnershipPolicy::parse(&configured, TEAM_KEY),
            Err(PolicyError::InvalidOrder)
        );
    }
    Ok(())
}

#[test]
fn rank_of_returns_fixed_priority_for_every_strategy() -> TestResult {
    let policy = OwnershipPolicy::parse(&fixed(), TEAM_KEY)?;
    for (index, strategy) in OwnershipStrategy::ALL.iter().enumerate() {
        let rank = u8::try_from(index)?;
        check_eq!(policy.rank_of(*strategy), StrategyPriority::new(rank).ok());
    }
    check_eq!(
        policy.rank_of(OwnershipStrategy::Tags),
        StrategyPriority::new(3).ok()
    );
    Ok(())
}

#[test]
fn validate_order_accepts_fixed_order_and_rejects_violations() -> TestResult {
    let ordered = fixed_order()?;
    check_eq!(validate_order(&ordered), Ok(()));

    let mut too_many = ordered.clone();
    too_many.push(OrderedStrategy {
        strategy: OwnershipStrategy::Tags,
        priority: priority(7)?,
    });
    check_eq!(
        validate_order(&too_many),
        Err(PolicyError::TooManyStrategies)
    );

    let missing = ordered
        .get(..7)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "ordered prefix absent"))?;
    check_eq!(
        validate_order(missing),
        Err(PolicyError::MissingStrategy(OwnershipStrategy::OptInNaming))
    );

    let mut duplicate = ordered.clone();
    let duplicate_slot = duplicate
        .get_mut(1)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "duplicate strategy slot absent"))?;
    *duplicate_slot = OrderedStrategy {
        strategy: OwnershipStrategy::Directory,
        priority: priority(0)?,
    };
    check_eq!(
        validate_order(&duplicate),
        Err(PolicyError::DuplicatePriority {
            priority: 0,
            strategies: [
                OwnershipStrategy::ExplicitOverride,
                OwnershipStrategy::Directory
            ],
        })
    );

    let mut swapped = ordered;
    swapped.swap(0, 1);
    check_eq!(validate_order(&swapped), Err(PolicyError::InvalidOrder));

    let mut wrong_rank = fixed_order()?;
    let iac_slot = wrong_rank
        .get_mut(2)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "iac strategy slot absent"))?;
    *iac_slot = OrderedStrategy {
        strategy: OwnershipStrategy::Iac,
        priority: priority(3)?,
    };
    let tags_slot = wrong_rank
        .get_mut(3)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "tags strategy slot absent"))?;
    *tags_slot = OrderedStrategy {
        strategy: OwnershipStrategy::Tags,
        priority: priority(2)?,
    };
    check_eq!(validate_order(&wrong_rank), Err(PolicyError::InvalidOrder));
    Ok(())
}

const KNOWN: [(&str, OwnershipStrategy, u8); 8] = [
    ("ExplicitOverride", OwnershipStrategy::ExplicitOverride, 0),
    ("Directory", OwnershipStrategy::Directory, 1),
    ("Iac", OwnershipStrategy::Iac, 2),
    ("Tags", OwnershipStrategy::Tags, 3),
    ("Stack", OwnershipStrategy::Stack, 4),
    ("Application", OwnershipStrategy::Application, 5),
    ("DedicatedAccount", OwnershipStrategy::DedicatedAccount, 6),
    ("OptInNaming", OwnershipStrategy::OptInNaming, 7),
];

fn oracle(
    configured: &[ConfiguredStrategy],
    team_key: &str,
) -> Result<(Vec<(OwnershipStrategy, u8)>, String), PolicyError> {
    let chars = team_key.chars().count();
    if chars == 0 || chars > MAX_TAG_KEY_CHARS || team_key.chars().any(char::is_control) {
        return Err(PolicyError::InvalidTeamKey);
    }
    if configured.len() > 8 {
        return Err(PolicyError::TooManyStrategies);
    }
    let mut parsed: Vec<(OwnershipStrategy, u8)> = Vec::new();
    for entry in configured {
        if entry.strategy.len() > 128 {
            return Err(PolicyError::StrategyNameTooLong {
                bytes: entry.strategy.len(),
            });
        }
        let found = KNOWN
            .iter()
            .find(|(name, _, _)| *name == entry.strategy)
            .ok_or_else(|| PolicyError::UnknownStrategy(entry.strategy.clone()))?;
        parsed.push((found.1, entry.priority));
    }
    if configured.len() < 8 {
        let missing = KNOWN
            .iter()
            .find(|(_, strategy, _)| !parsed.iter().any(|(present, _)| present == strategy))
            .ok_or(PolicyError::InvalidOrder)?;
        return Err(PolicyError::MissingStrategy(missing.1));
    }
    for (current_index, (current_strategy, current_priority)) in parsed.iter().enumerate() {
        for (earlier_strategy, earlier_priority) in parsed.iter().take(current_index) {
            if earlier_priority == current_priority {
                return Err(PolicyError::DuplicatePriority {
                    priority: *current_priority,
                    strategies: [*earlier_strategy, *current_strategy],
                });
            }
        }
    }
    if parsed
        .iter()
        .any(|(strategy, priority)| *priority > 7 || *priority != strategy_rank(*strategy))
    {
        return Err(PolicyError::InvalidOrder);
    }
    let precedence = KNOWN
        .iter()
        .map(|(_, strategy, rank)| (*strategy, *rank))
        .collect();
    Ok((precedence, team_key.to_owned()))
}

fn strategy_rank(strategy: OwnershipStrategy) -> u8 {
    match strategy {
        OwnershipStrategy::ExplicitOverride => 0,
        OwnershipStrategy::Directory => 1,
        OwnershipStrategy::Iac => 2,
        OwnershipStrategy::Tags => 3,
        OwnershipStrategy::Stack => 4,
        OwnershipStrategy::Application => 5,
        OwnershipStrategy::DedicatedAccount => 6,
        OwnershipStrategy::OptInNaming => 7,
    }
}

fn any_name() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::sample::select(vec![
            "ExplicitOverride",
            "Directory",
            "Iac",
            "Tags",
            "Stack",
            "Application",
            "DedicatedAccount",
            "OptInNaming",
        ]),
        prop::sample::select(vec!["", "tags", "cost-center-owner", "Unknown", "IAC"]),
    ]
    .prop_map(str::to_owned)
}

fn any_safe_team_key() -> impl Strategy<Value = String> {
    let alphabet =
        prop::sample::select(vec!['a', 'b', 'z', 'A', 'Z', '0', '9', ':', '_', '.', '-']);
    prop::collection::vec(alphabet, 1..=MAX_TAG_KEY_CHARS)
        .prop_map(|chars| chars.into_iter().collect())
}

fn any_team_key() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just(TEAM_KEY.to_owned()),
        Just("team\u{7}key".to_owned()),
        Just("k".repeat(MAX_TAG_KEY_CHARS)),
        Just("k".repeat(MAX_TAG_KEY_CHARS + 1)),
        prop::collection::vec(any::<char>(), 0..=131)
            .prop_map(|chars| chars.into_iter().collect::<String>()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x01_01),
        ..ProptestConfig::default()
    })]

    #[test]
    fn parse_matches_independent_fixed_order_oracle(
        pairs in prop::collection::vec((any_name(), any::<u8>()), 0..=10),
        team_key in any_team_key(),
    ) {
        let configured: Vec<ConfiguredStrategy> = pairs
            .into_iter()
            .map(|(strategy, priority)| ConfiguredStrategy { strategy, priority })
            .collect();
        let actual = OwnershipPolicy::parse(&configured, &team_key)
            .map(|policy| {
                (
                    policy
                        .precedence()
                        .iter()
                        .map(|entry| (entry.strategy, entry.priority.rank()))
                        .collect::<Vec<_>>(),
                    policy.team_key().as_str().to_owned(),
                )
            });
        prop_assert_eq!(actual, oracle(&configured, &team_key));
    }

    #[test]
    fn rotated_fixed_configuration_always_parses_to_fixed_precedence(
        rotation in 0usize..8,
        team_key in any_safe_team_key(),
    ) {
        let mut configured = fixed();
        configured.rotate_left(rotation);
        let policy = OwnershipPolicy::parse(&configured, &team_key);
        prop_assert_eq!(
            policy
                .map(|parsed| {
                    (
                        parsed.precedence().to_vec(),
                        parsed.team_key().as_str().to_owned(),
                    )
                })
                .ok(),
            fixed_order().ok().map(|order| (order, team_key))
        );
    }
}
