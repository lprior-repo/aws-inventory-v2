#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OwnershipStrategy {
    ExplicitOverride,
    Directory,
    Iac,
    Tags,
    Stack,
    Application,
    DedicatedAccount,
    OptInNaming,
}

#[cfg_attr(inventory_verus, verus_spec(key => ensures key@ == configured@,))]
pub(crate) fn preserve_key(configured: &str) -> String {
    configured.to_string()
}

#[cfg_attr(inventory_verus, verus_spec(selected => ensures
    selected == (if configured@ == observed@ { Some(candidate) } else { None }),
))]
pub(crate) fn select_tag<'a, T>(
    configured: &str,
    observed: &str,
    candidate: &'a T,
) -> Option<&'a T> {
    if team_key_matches(configured, observed) {
        Some(candidate)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceDisposition {
    Fresh,
    Retained,
    Absent,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_spec(disposition => ensures
    disposition == (if has_claim {
        if fresh { EvidenceDisposition::Fresh } else { EvidenceDisposition::Retained }
    } else if complete {
        EvidenceDisposition::Absent
    } else {
        EvidenceDisposition::Unknown
    }),
))]
#[inline]
pub(crate) fn evidence_disposition(
    has_claim: bool,
    fresh: bool,
    complete: bool,
) -> EvidenceDisposition {
    match (has_claim, fresh, complete) {
        (true, true, _) => EvidenceDisposition::Fresh,
        (true, false, _) => EvidenceDisposition::Retained,
        (false, _, true) => EvidenceDisposition::Absent,
        (false, _, false) => EvidenceDisposition::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_spec(evidence => ensures
    evidence.1 == claim,
    evidence.0 == (if partial {
        EvidenceDisposition::Unknown
    } else if claim is Some {
        if complete { EvidenceDisposition::Fresh } else { EvidenceDisposition::Retained }
    } else if complete { EvidenceDisposition::Absent } else { EvidenceDisposition::Unknown }),
))]
#[inline]
pub(crate) fn classify_tag_evidence<T>(
    claim: Option<T>,
    complete: bool,
    partial: bool,
) -> (EvidenceDisposition, Option<T>) {
    if partial {
        (EvidenceDisposition::Unknown, claim)
    } else {
        (
            evidence_disposition(claim.is_some(), complete, complete),
            claim,
        )
    }
}

#[cfg_attr(flux, flux::sig(fn(configured: &str, observed: &str) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(matched => ensures
    matched == (configured@ == observed@),
))]
pub(crate) fn team_key_matches(configured: &str, observed: &str) -> bool {
    configured == observed
}

#[cfg_attr(flux, flux::sig(fn(name: &str) -> u8{v: v <= 8}))]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    (code == 0) == (name@ == "ExplicitOverride"@),
    (code == 1) == (name@ == "Directory"@),
    (code == 2) == (name@ == "Iac"@),
    (code == 3) == (name@ == "Tags"@),
    (code == 4) == (name@ == "Stack"@),
    (code == 5) == (name@ == "Application"@),
    (code == 6) == (name@ == "DedicatedAccount"@),
    (code == 7) == (name@ == "OptInNaming"@),
    code <= 8,
))]
pub(crate) fn strategy_code(name: &str) -> u8 {
    if name == "ExplicitOverride" {
        0
    } else if name == "Directory" {
        1
    } else if name == "Iac" {
        2
    } else if name == "Tags" {
        3
    } else if name == "Stack" {
        4
    } else if name == "Application" {
        5
    } else if name == "DedicatedAccount" {
        6
    } else if name == "OptInNaming" {
        7
    } else {
        8
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (if name@ == "ExplicitOverride"@ { Ok(OwnershipStrategy::ExplicitOverride) }
        else if name@ == "Directory"@ { Ok(OwnershipStrategy::Directory) }
        else if name@ == "Iac"@ { Ok(OwnershipStrategy::Iac) }
        else if name@ == "Tags"@ { Ok(OwnershipStrategy::Tags) }
        else if name@ == "Stack"@ { Ok(OwnershipStrategy::Stack) }
        else if name@ == "Application"@ { Ok(OwnershipStrategy::Application) }
        else if name@ == "DedicatedAccount"@ { Ok(OwnershipStrategy::DedicatedAccount) }
        else if name@ == "OptInNaming"@ { Ok(OwnershipStrategy::OptInNaming) }
        else { Err(name) }),
))]
pub(crate) fn parse_strategy(name: &str) -> Result<OwnershipStrategy, &str> {
    match strategy_code(name) {
        0 => Ok(OwnershipStrategy::ExplicitOverride),
        1 => Ok(OwnershipStrategy::Directory),
        2 => Ok(OwnershipStrategy::Iac),
        3 => Ok(OwnershipStrategy::Tags),
        4 => Ok(OwnershipStrategy::Stack),
        5 => Ok(OwnershipStrategy::Application),
        6 => Ok(OwnershipStrategy::DedicatedAccount),
        7 => Ok(OwnershipStrategy::OptInNaming),
        _ => Err(name),
    }
}

#[cfg_attr(flux, flux::sig(fn(chars: usize, max: usize) -> bool[chars > 0 && chars <= max]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (chars > 0 && chars <= max),
))]
pub(crate) fn team_key_admitted(chars: usize, max: usize) -> bool {
    chars > 0 && chars <= max
}

#[cfg_attr(flux, flux::sig(fn(chars: usize, control: bool, max: usize) -> bool[chars > 0 && chars <= max && !control]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (chars > 0 && chars <= max && !control),
))]
pub(crate) fn team_key_shape_admitted(chars: usize, control: bool, max: usize) -> bool {
    team_key_admitted(chars, max) && !control
}

#[cfg_attr(flux, flux::sig(fn(rank: u8) -> bool[rank <= 7]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (rank <= 7),
))]
pub(crate) fn rank_admitted(rank: u8) -> bool {
    rank <= 7
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 8]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count <= 8),
))]
pub(crate) fn count_admitted(count: usize) -> bool {
    count <= 8
}

#[cfg_attr(flux, flux::sig(fn(priority: u8, fixed_rank: u8) -> bool[priority <= 7 && priority == fixed_rank]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (priority <= 7 && priority == fixed_rank),
))]
pub(crate) fn entry_rank_admitted(priority: u8, fixed_rank: u8) -> bool {
    rank_admitted(priority) && priority == fixed_rank
}

#[cfg_attr(flux, flux::sig(fn(code: u8, fixed_rank: u8, priority: u8) -> bool[code <= 7 && code == fixed_rank && priority <= 7 && priority == fixed_rank]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (code <= 7 && code == fixed_rank && priority <= 7 && priority == fixed_rank),
))]
pub(crate) fn ordered_entry_admitted(code: u8, fixed_rank: u8, priority: u8) -> bool {
    rank_admitted(code) && code == fixed_rank && entry_rank_admitted(priority, fixed_rank)
}

#[cfg_attr(flux, flux::sig(fn(earlier: u8, current: u8) -> bool[earlier == current]))]
#[cfg_attr(inventory_verus, verus_spec(duplicated => ensures
    duplicated == (earlier == current),
))]
pub(crate) fn duplicate_priority(earlier: u8, current: u8) -> bool {
    earlier == current
}

#[cfg(kani)]
mod verification {
    use super::{
        classify_tag_evidence, count_admitted, duplicate_priority, entry_rank_admitted,
        ordered_entry_admitted, rank_admitted, strategy_code, team_key_admitted,
        team_key_matches, team_key_shape_admitted, EvidenceDisposition,
    };
    use crate::ownership::u01::{
        ConfiguredStrategy, OrderedStrategy, OwnershipPolicy, OwnershipStrategy, PolicyError,
        StrategyPriority, validate_order,
    };

    use inventory_core::inventory::{MAX_TAG_KEY_CHARS, TagCoverage};

    const TEAM_KEY: &str = "team-key:owner-team";

    fn configured(strategy: &str, priority: u8) -> ConfiguredStrategy {
        ConfiguredStrategy {
            strategy: String::from(strategy),
            priority,
        }
    }

    fn fixed_configuration() -> [ConfiguredStrategy; 8] {
        [
            configured("ExplicitOverride", 0),
            configured("Directory", 1),
            configured("Iac", 2),
            configured("Tags", 3),
            configured("Stack", 4),
            configured("Application", 5),
            configured("DedicatedAccount", 6),
            configured("OptInNaming", 7),
        ]
    }

    fn fixed_order() -> [OrderedStrategy; 8] {
        [
            OrderedStrategy {
                strategy: OwnershipStrategy::ExplicitOverride,
                priority: StrategyPriority(0),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::Directory,
                priority: StrategyPriority(1),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::Iac,
                priority: StrategyPriority(2),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::Tags,
                priority: StrategyPriority(3),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::Stack,
                priority: StrategyPriority(4),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::Application,
                priority: StrategyPriority(5),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::DedicatedAccount,
                priority: StrategyPriority(6),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::OptInNaming,
                priority: StrategyPriority(7),
            },
        ]
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn claim_disposition_respects_all_tag_coverage_and_claim_states() {
        let coverage_code: u8 = kani::any();
        let coverage = match coverage_code {
            0 => TagCoverage::Complete,
            1 => TagCoverage::Partial,
            2 => TagCoverage::Failed,
            _ => TagCoverage::Unobserved,
        };
        let has_claim: bool = kani::any();
        let claim = if has_claim { Some(7_u8) } else { None };
        let complete = coverage == TagCoverage::Complete;
        let partial = coverage == TagCoverage::Partial;
        let (disposition, retained_claim) = classify_tag_evidence(claim, complete, partial);
        let expected = match coverage {
            TagCoverage::Complete => match claim {
                Some(_) => EvidenceDisposition::Fresh,
                None => EvidenceDisposition::Absent,
            },
            TagCoverage::Partial => EvidenceDisposition::Unknown,
            TagCoverage::Failed | TagCoverage::Unobserved => match claim {
                Some(_) => EvidenceDisposition::Retained,
                None => EvidenceDisposition::Unknown,
            },
        };
        assert_eq!(disposition, expected);
        assert_eq!(retained_claim, claim);
        kani::cover!(coverage_code == 0, "complete coverage reached");
        kani::cover!(coverage_code == 1, "partial coverage reached");
        kani::cover!(coverage_code == 2, "failed coverage reached");
        kani::cover!(coverage_code == 3, "unobserved coverage reached");
        kani::cover!(claim.is_some(), "claim present");
        kani::cover!(claim.is_none(), "claim absent");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn strategy_code_recognizes_all_names_and_rejects_lowercase() {
        assert!(strategy_code("ExplicitOverride") == 0);
        assert!(strategy_code("Directory") == 1);
        assert!(strategy_code("Iac") == 2);
        assert!(strategy_code("Tags") == 3);
        assert!(strategy_code("Stack") == 4);
        assert!(strategy_code("Application") == 5);
        assert!(strategy_code("DedicatedAccount") == 6);
        assert!(strategy_code("OptInNaming") == 7);
        assert!(strategy_code("tags") == 8);
        assert!(strategy_code("cost-center-owner") == 8);
        assert!(strategy_code("") == 8);
        kani::cover!(strategy_code("Tags") == 3, "known strategy code");
        kani::cover!(
            strategy_code("tags") == 8,
            "case sensitive unknown rejected"
        );
        kani::cover!(
            strategy_code("cost-center-owner") == 8,
            "unknown strategy code"
        );
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn configured_team_key_matches_exact_observed_key() {
        assert!(team_key_matches("team-key:payments", "team-key:payments"));
        assert!(!team_key_matches(
            "team-key:payments",
            "team-key:owner-team"
        ));
        assert!(!team_key_matches("team-key:payments", "team-key:payment"));
        assert!(!team_key_matches("team-key:payments", "Team-Key:Payments"));
        assert!(!team_key_matches("", "team-key:payments"));
        kani::cover!(
            team_key_matches("team-key:payments", "team-key:payments"),
            "configured key matched exactly"
        );
        kani::cover!(
            !team_key_matches("team-key:payments", "team-key:owner-team"),
            "non-configured key rejected"
        );
        kani::cover!(
            !team_key_matches("team-key:payments", "team-key:payment"),
            "prefix rejected"
        );
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn decision_bounds_are_exact_with_inclusive_limits() {
        let chars: usize = kani::any();
        let in_range = (1..=MAX_TAG_KEY_CHARS).contains(&chars);
        assert_eq!(team_key_admitted(chars, MAX_TAG_KEY_CHARS), in_range);
        kani::cover!(chars == 0, "empty team key rejected");
        kani::cover!(chars == 1, "minimum team key accepted");
        kani::cover!(chars == MAX_TAG_KEY_CHARS, "maximum team key accepted");
        kani::cover!(
            chars == MAX_TAG_KEY_CHARS + 1,
            "oversized team key rejected"
        );

        let control: bool = kani::any();
        let accepted = team_key_shape_admitted(chars, control, MAX_TAG_KEY_CHARS);
        assert_eq!(accepted, !control && in_range);
        kani::cover!(accepted && !control, "control-free key accepted");
        kani::cover!(!accepted && control && in_range, "control key rejected");

        let rank: u8 = kani::any();
        assert!(rank_admitted(rank) == (rank <= 7));
        kani::cover!(rank == 0, "minimum rank");
        kani::cover!(rank == 3, "tags rank");
        kani::cover!(rank == 7, "maximum rank");
        kani::cover!(rank == 8, "first invalid rank");
        kani::cover!(rank == u8::MAX, "largest invalid rank");

        let count: usize = kani::any();
        assert!(count_admitted(count) == (count <= 8));
        kani::cover!(count == 0, "empty configured list");
        kani::cover!(count == 8, "exact configured count");
        kani::cover!(count == 9, "too many configured entries");

        let priority: u8 = kani::any();
        let fixed: u8 = kani::any();
        assert!(entry_rank_admitted(priority, fixed) == (priority <= 7 && priority == fixed));
        kani::cover!(entry_rank_admitted(priority, fixed), "admitted fixed rank");
        kani::cover!(priority == 8 && fixed == 8, "invalid equal rank rejected");

        let code: u8 = kani::any();
        assert!(
            ordered_entry_admitted(code, fixed, priority)
                == (code <= 7 && code == fixed && priority <= 7 && priority == fixed)
        );
        kani::cover!(
            ordered_entry_admitted(code, fixed, priority),
            "ordered entry permitted"
        );
        kani::cover!(
            !ordered_entry_admitted(code, fixed, priority),
            "ordered entry rejected"
        );

        let earlier: u8 = kani::any();
        assert!(duplicate_priority(earlier, priority) == (earlier == priority));
        kani::cover!(
            duplicate_priority(earlier, priority),
            "duplicate priority reached"
        );
        kani::cover!(
            !duplicate_priority(earlier, priority),
            "distinct priority reached"
        );
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn parse_accepts_fixed_policy_and_preserves_team_key() {
        let configuration = fixed_configuration();
        let parsed = OwnershipPolicy::parse(&configuration, TEAM_KEY);
        kani::cover!(parsed.is_ok(), "accepted configuration reachable");
        let Ok(policy) = parsed else {
            assert!(false);
            return;
        };
        assert!(policy.team_key().as_str() == TEAM_KEY);
        assert!(policy.precedence() == &fixed_order());
        assert!(validate_order(policy.precedence()) == Ok(()));
        OwnershipStrategy::ALL.iter().for_each(|strategy| {
            let expected = StrategyPriority::new(strategy.fixed_rank());
            assert!(policy.rank_of(*strategy) == expected.ok());
        });
        kani::cover!(
            policy.team_key().as_str() == TEAM_KEY,
            "configured team key preserved"
        );
        kani::cover!(
            policy.rank_of(OwnershipStrategy::Tags) == StrategyPriority::new(3).ok(),
            "tags rank three"
        );
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn unknown_strategy_is_rejected_after_valid_parse_without_stale_success() {
        assert!(OwnershipPolicy::parse(&fixed_configuration(), TEAM_KEY).is_ok());
        let mut configuration = fixed_configuration();
        if let Some(entry) = configuration.get_mut(5) {
            entry.strategy = String::from("cost-center-owner");
        }
        let rejected = matches!(
            OwnershipPolicy::parse(&configuration, TEAM_KEY),
            Err(PolicyError::UnknownStrategy(_))
        );
        kani::cover!(rejected, "unknown strategy rejected after success");
        assert!(rejected);
        let mut lowercase = fixed_configuration();
        if let Some(entry) = lowercase.get_mut(3) {
            entry.strategy = String::from("tags");
        }
        let lowercase_rejected = matches!(
            OwnershipPolicy::parse(&lowercase, TEAM_KEY),
            Err(PolicyError::UnknownStrategy(_))
        );
        assert!(lowercase_rejected);
        kani::cover!(lowercase_rejected, "case-different strategy rejected");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn adjacent_duplicate_priorities_are_diagnosed_including_invalid_values() {
        let priority: u8 = kani::any();
        let mut configuration = fixed_configuration();
        if let Some(entry) = configuration.get_mut(1) {
            entry.priority = priority;
        }
        if let Some(entry) = configuration.get_mut(2) {
            entry.priority = priority;
        }
        let expected = if priority == 0 {
            [
                OwnershipStrategy::ExplicitOverride,
                OwnershipStrategy::Directory,
            ]
        } else {
            [OwnershipStrategy::Directory, OwnershipStrategy::Iac]
        };
        let parsed = OwnershipPolicy::parse(&configuration, TEAM_KEY);
        assert!(
            parsed
                == Err(PolicyError::DuplicatePriority {
                    priority,
                    strategies: expected,
                })
        );
        kani::cover!(
            priority == 0,
            "adjacent duplicate collides with explicit override"
        );
        kani::cover!(priority == 3, "adjacent duplicate at tags priority");
        kani::cover!(
            priority == 7,
            "adjacent duplicate at maximum valid priority"
        );
        kani::cover!(
            priority == 8,
            "adjacent duplicate at first invalid priority"
        );
        kani::cover!(
            priority == u8::MAX,
            "adjacent duplicate at maximum invalid priority"
        );
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_empty_team_key_before_entry_checks() {
        let rejected = matches!(
            OwnershipPolicy::parse(&fixed_configuration(), ""),
            Err(PolicyError::InvalidTeamKey)
        );
        assert!(rejected);
        kani::cover!(rejected, "empty key rejected before entry checks");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_control_team_key_before_entry_checks() {
        let rejected = matches!(
            OwnershipPolicy::parse(&fixed_configuration(), "team\u{7}key"),
            Err(PolicyError::InvalidTeamKey)
        );
        assert!(rejected);
        kani::cover!(rejected, "control key rejected before entry checks");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_too_many_entries_before_duplicate_priorities() {
        let nine = [
            configured("ExplicitOverride", 0),
            configured("Directory", 2),
            configured("Iac", 2),
            configured("Tags", 3),
            configured("Stack", 4),
            configured("Application", 5),
            configured("DedicatedAccount", 6),
            configured("OptInNaming", 7),
            configured("Tags", 8),
        ];
        let rejected = matches!(
            OwnershipPolicy::parse(&nine, TEAM_KEY),
            Err(PolicyError::TooManyStrategies)
        );
        assert!(rejected);
        kani::cover!(rejected, "too many rejected before duplicate priority");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_too_many_entries_before_unknown_strategies() {
        let nine_unknown = [
            configured("ExplicitOverride", 0),
            configured("Directory", 1),
            configured("Iac", 2),
            configured("Tags", 3),
            configured("Stack", 4),
            configured("Application", 5),
            configured("DedicatedAccount", 6),
            configured("OptInNaming", 7),
            configured("UnknownTenth", 8),
        ];
        let rejected = matches!(
            OwnershipPolicy::parse(&nine_unknown, TEAM_KEY),
            Err(PolicyError::TooManyStrategies)
        );
        assert!(rejected);
        kani::cover!(rejected, "too many rejected before unknown strategy");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_missing_strategy() {
        let missing = [
            configured("ExplicitOverride", 0),
            configured("Directory", 1),
            configured("Iac", 2),
            configured("Tags", 3),
            configured("Stack", 4),
            configured("DedicatedAccount", 6),
            configured("OptInNaming", 7),
        ];
        let rejected = matches!(
            OwnershipPolicy::parse(&missing, TEAM_KEY),
            Err(PolicyError::MissingStrategy(OwnershipStrategy::Application))
        );
        assert!(rejected);
        kani::cover!(rejected, "missing application diagnosed");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_out_of_range_rank() {
        let mut invalid_rank = fixed_configuration();
        if let Some(entry) = invalid_rank.get_mut(1) {
            entry.priority = 8;
        }
        let rejected = matches!(
            OwnershipPolicy::parse(&invalid_rank, TEAM_KEY),
            Err(PolicyError::InvalidOrder)
        );
        assert!(rejected);
        kani::cover!(rejected, "priority eight rejected as invalid order");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_reordered_fixed_precedence() {
        let mut reordered = fixed_configuration();
        if let Some(entry) = reordered.get_mut(0) {
            entry.priority = 1;
        }
        if let Some(entry) = reordered.get_mut(1) {
            entry.priority = 0;
        }
        let rejected = matches!(
            OwnershipPolicy::parse(&reordered, TEAM_KEY),
            Err(PolicyError::InvalidOrder)
        );
        assert!(rejected);
        kani::cover!(rejected, "swapped fixed precedence rejected");
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validation_rejects_duplicate_invalid_priorities_before_order_validation() {
        let mut duplicate_invalid = fixed_configuration();
        if let Some(entry) = duplicate_invalid.get_mut(1) {
            entry.priority = 8;
        }
        if let Some(entry) = duplicate_invalid.get_mut(2) {
            entry.priority = 8;
        }
        let rejected = matches!(
            OwnershipPolicy::parse(&duplicate_invalid, TEAM_KEY),
            Err(PolicyError::DuplicatePriority {
                priority: 8,
                strategies: [OwnershipStrategy::Directory, OwnershipStrategy::Iac],
            })
        );
        assert!(rejected);
        kani::cover!(
            rejected,
            "duplicate invalid priority diagnosed before invalid order"
        );
    }

    #[kani::proof]
    #[kani::unwind(48)]
    fn validate_order_accepts_exact_fixed_order_and_rejects_permutation() {
        let order = fixed_order();
        let oversized = [order[0]; 9];
        let rejected = matches!(
            validate_order(&oversized),
            Err(PolicyError::TooManyStrategies)
        );
        assert!(rejected);
        kani::cover!(rejected);
        let accepted = validate_order(&order).is_ok();
        assert!(accepted);
        kani::cover!(accepted, "fixed ordered list accepted");
        let swapped = [
            OrderedStrategy {
                strategy: OwnershipStrategy::Directory,
                priority: StrategyPriority(0),
            },
            OrderedStrategy {
                strategy: OwnershipStrategy::ExplicitOverride,
                priority: StrategyPriority(1),
            },
            order[2],
            order[3],
            order[4],
            order[5],
            order[6],
            order[7],
        ];
        let rejected = matches!(validate_order(&swapped), Err(PolicyError::InvalidOrder));
        assert!(rejected);
        kani::cover!(rejected, "misordered list rejected");
    }
}
