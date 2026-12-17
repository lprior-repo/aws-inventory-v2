use inventory_core::inventory::{MAX_TAG_KEY_CHARS, Tag, TagCoverage, TagObservation, TagSource};
use thiserror::Error;

mod decision;

pub use decision::{EvidenceDisposition, OwnershipStrategy};

pub const MAX_STRATEGY_NAME_BYTES: usize = 128;

impl OwnershipStrategy {
    pub const ALL: [Self; 8] = [
        Self::ExplicitOverride,
        Self::Directory,
        Self::Iac,
        Self::Tags,
        Self::Stack,
        Self::Application,
        Self::DedicatedAccount,
        Self::OptInNaming,
    ];

    pub(crate) const fn fixed_rank(self) -> u8 {
        match self {
            Self::ExplicitOverride => 0,
            Self::Directory => 1,
            Self::Iac => 2,
            Self::Tags => 3,
            Self::Stack => 4,
            Self::Application => 5,
            Self::DedicatedAccount => 6,
            Self::OptInNaming => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrategyPriority(u8);

impl StrategyPriority {
    pub fn new(rank: u8) -> Result<Self, PolicyError> {
        if decision::rank_admitted(rank) {
            Ok(Self(rank))
        } else {
            Err(PolicyError::InvalidOrder)
        }
    }

    pub const fn rank(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TeamKey(String);

impl TeamKey {
    fn validate(value: &str) -> Result<(), PolicyError> {
        if value.len() > MAX_TAG_KEY_CHARS * 4 {
            return Err(PolicyError::InvalidTeamKey);
        }
        let (chars, control) = value.chars().fold((0usize, false), |(n, invalid), ch| {
            (n.saturating_add(1), invalid || ch.is_control())
        });
        if !decision::team_key_shape_admitted(chars, control, MAX_TAG_KEY_CHARS) {
            return Err(PolicyError::InvalidTeamKey);
        }
        Ok(())
    }

    pub fn parse(value: &str) -> Result<Self, PolicyError> {
        Self::validate(value)?;
        Ok(Self(decision::preserve_key(value)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfiguredStrategy {
    pub strategy: String,
    pub priority: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderedStrategy {
    pub strategy: OwnershipStrategy,
    pub priority: StrategyPriority,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimFreshness {
    Current,
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyClaim<'a> {
    NotProvided,
    Unknown,
    Absent,
    Claim {
        source: Option<&'a str>,
        value: &'a str,
        freshness: ClaimFreshness,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategyEvidence<'a> {
    strategy: OwnershipStrategy,
    claim: StrategyClaim<'a>,
}

impl<'a> StrategyEvidence<'a> {
    pub const fn not_provided(strategy: OwnershipStrategy) -> Self {
        Self {
            strategy,
            claim: StrategyClaim::NotProvided,
        }
    }

    pub const fn unknown(strategy: OwnershipStrategy) -> Self {
        Self {
            strategy,
            claim: StrategyClaim::Unknown,
        }
    }

    pub const fn absent(strategy: OwnershipStrategy) -> Self {
        Self {
            strategy,
            claim: StrategyClaim::Absent,
        }
    }

    pub const fn claim(
        strategy: OwnershipStrategy,
        source: Option<&'a str>,
        value: &'a str,
        freshness: ClaimFreshness,
    ) -> Self {
        Self {
            strategy,
            claim: StrategyClaim::Claim {
                source,
                value,
                freshness,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagClaimProvenance<'a> {
    observation: &'a TagObservation,
    tag: &'a Tag,
}

impl<'a> TagClaimProvenance<'a> {
    pub fn new(observation: &'a TagObservation, key: &str) -> Result<Self, PolicyError> {
        if observation.coverage() != TagCoverage::Complete || TeamKey::validate(key).is_err() {
            return Err(PolicyError::InvalidTagClaimProvenance);
        }
        let tag = observation
            .tags()
            .iter()
            .find(|tag| tag.key() == key)
            .ok_or(PolicyError::InvalidTagClaimProvenance)?;
        Ok(Self { observation, tag })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipEvidence<'a> {
    entries: [StrategyEvidence<'a>; 8],
    tag_claim_provenance: Option<TagClaimProvenance<'a>>,
}

impl<'a> OwnershipEvidence<'a> {
    pub fn new(entries: [StrategyEvidence<'a>; 8]) -> Result<Self, PolicyError> {
        Self::with_tag_claim_provenance(entries, None)
    }

    pub fn with_tag_claim_provenance(
        entries: [StrategyEvidence<'a>; 8],
        tag_claim_provenance: Option<TagClaimProvenance<'a>>,
    ) -> Result<Self, PolicyError> {
        for (index, entry) in entries.iter().enumerate() {
            if OwnershipStrategy::ALL.get(index) != Some(&entry.strategy) {
                return Err(PolicyError::InvalidEvidenceOrder);
            }
        }
        let Some(tags_evidence) = entries.get(usize::from(OwnershipStrategy::Tags.fixed_rank()))
        else {
            return Err(PolicyError::InvalidEvidenceOrder);
        };
        if !matches!(tags_evidence.claim, StrategyClaim::NotProvided) {
            return Err(PolicyError::TagEvidenceRequiresObservation);
        }
        Ok(Self {
            entries,
            tag_claim_provenance,
        })
    }

    pub const fn empty() -> Self {
        Self {
            entries: [
                StrategyEvidence::not_provided(OwnershipStrategy::ExplicitOverride),
                StrategyEvidence::not_provided(OwnershipStrategy::Directory),
                StrategyEvidence::not_provided(OwnershipStrategy::Iac),
                StrategyEvidence::not_provided(OwnershipStrategy::Tags),
                StrategyEvidence::not_provided(OwnershipStrategy::Stack),
                StrategyEvidence::not_provided(OwnershipStrategy::Application),
                StrategyEvidence::not_provided(OwnershipStrategy::DedicatedAccount),
                StrategyEvidence::not_provided(OwnershipStrategy::OptInNaming),
            ],
            tag_claim_provenance: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnershipPolicy {
    team_key: TeamKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeamTagEvidenceState<'a> {
    disposition: decision::EvidenceDisposition,
    tag: Option<&'a Tag>,
    claim_source: Option<TagSource>,
}

impl<'a> TeamTagEvidenceState<'a> {
    pub const fn disposition(self) -> decision::EvidenceDisposition {
        self.disposition
    }

    pub const fn tag(self) -> Option<&'a Tag> {
        self.tag
    }

    pub const fn claim_source(self) -> Option<TagSource> {
        self.claim_source
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderedTagEvidence<'a> {
    NotProvided {
        strategy: OwnershipStrategy,
        rank: StrategyPriority,
    },
    TagObservation {
        strategy: OwnershipStrategy,
        rank: StrategyPriority,
        coverage: TagCoverage,
        state: TeamTagEvidenceState<'a>,
    },
    Unknown {
        strategy: OwnershipStrategy,
        rank: StrategyPriority,
    },
    Absent {
        strategy: OwnershipStrategy,
        rank: StrategyPriority,
    },
    Claim {
        strategy: OwnershipStrategy,
        rank: StrategyPriority,
        source: Option<&'a str>,
        value: &'a str,
        disposition: decision::EvidenceDisposition,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamTagEvidence<'a> {
    coverage: TagCoverage,
    observation: &'a TagObservation,
    precedence: &'static [OrderedStrategy; 8],
    tags: &'a [Tag],
    configured_claim: TeamTagEvidenceState<'a>,
    ordered_evidence: [OrderedTagEvidence<'a>; 8],
}

impl<'a> TeamTagEvidence<'a> {
    pub const fn coverage(&self) -> TagCoverage {
        self.coverage
    }

    pub const fn observation(&self) -> &'a TagObservation {
        self.observation
    }

    pub const fn precedence(&self) -> &'static [OrderedStrategy; 8] {
        self.precedence
    }

    pub const fn tags(&self) -> &'a [Tag] {
        self.tags
    }

    pub const fn configured_claim(&self) -> TeamTagEvidenceState<'a> {
        self.configured_claim
    }

    pub const fn ordered_evidence(&self) -> &[OrderedTagEvidence<'a>; 8] {
        &self.ordered_evidence
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PolicyError {
    #[error("unknown ownership strategy: {0}")]
    UnknownStrategy(String),
    #[error("ownership strategy exceeds {MAX_STRATEGY_NAME_BYTES} bytes: {bytes} bytes")]
    StrategyNameTooLong { bytes: usize },
    #[error("duplicate ownership priority {priority:?}: {strategies:?}")]
    DuplicatePriority {
        priority: u8,
        strategies: [OwnershipStrategy; 2],
    },
    #[error("invalid team key")]
    InvalidTeamKey,
    #[error("invalid ownership order")]
    InvalidOrder,
    #[error("invalid ordered ownership evidence")]
    InvalidEvidenceOrder,
    #[error("tag strategy evidence must come from a tag observation")]
    TagEvidenceRequiresObservation,
    #[error("invalid tag claim provenance")]
    InvalidTagClaimProvenance,
    #[error("missing ownership strategy: {0:?}")]
    MissingStrategy(OwnershipStrategy),
    #[error("too many ownership strategies")]
    TooManyStrategies,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PolicyEvaluationError<'a> {
    #[error("unknown ownership strategy: {0}")]
    UnknownStrategy(&'a str),
    #[error(transparent)]
    Policy(PolicyError),
}

impl<'a> From<PolicyEvaluationError<'a>> for PolicyError {
    fn from(error: PolicyEvaluationError<'a>) -> Self {
        match error {
            PolicyEvaluationError::UnknownStrategy(name) => Self::UnknownStrategy(name.to_owned()),
            PolicyEvaluationError::Policy(error) => error,
        }
    }
}

impl<'a> From<PolicyError> for PolicyEvaluationError<'a> {
    fn from(error: PolicyError) -> Self {
        Self::Policy(error)
    }
}

impl OwnershipPolicy {
    pub fn parse(configured: &[ConfiguredStrategy], team_key: &str) -> Result<Self, PolicyError> {
        Self::validate(configured, team_key).map_err(PolicyError::from)?;
        Ok(Self {
            team_key: TeamKey(decision::preserve_key(team_key)),
        })
    }

    fn validate<'c>(
        configured: &'c [ConfiguredStrategy],
        team_key: &str,
    ) -> Result<(), PolicyEvaluationError<'c>> {
        TeamKey::validate(team_key)?;
        if !decision::count_admitted(configured.len()) {
            return Err(PolicyError::TooManyStrategies.into());
        }
        let mut slots: [Option<(OwnershipStrategy, u8)>; 8] = [None; 8];
        slots
            .iter_mut()
            .zip(configured.iter())
            .try_for_each(|(slot, entry)| {
                let bytes = entry.strategy.len();
                if bytes > MAX_STRATEGY_NAME_BYTES {
                    return Err(PolicyError::StrategyNameTooLong { bytes }.into());
                }
                let strategy = decision::parse_strategy(&entry.strategy)
                    .map_err(PolicyEvaluationError::UnknownStrategy)?;
                *slot = Some((strategy, entry.priority));
                Ok::<(), PolicyEvaluationError<'c>>(())
            })?;
        if configured.len() < 8 {
            let missing = OwnershipStrategy::ALL.iter().find(|strategy| {
                !slots
                    .iter()
                    .flatten()
                    .any(|(present, _)| present == *strategy)
            });
            if let Some(strategy) = missing {
                return Err(PolicyError::MissingStrategy(*strategy).into());
            }
        }
        if let Some((priority, strategies)) = first_duplicate(&slots) {
            return Err(PolicyError::DuplicatePriority {
                priority,
                strategies,
            }
            .into());
        }
        let order_valid = slots.iter().flatten().all(|(strategy, priority)| {
            decision::entry_rank_admitted(*priority, strategy.fixed_rank())
        });
        if !order_valid {
            return Err(PolicyError::InvalidOrder.into());
        }
        Ok(())
    }

    pub fn precedence(&self) -> &[OrderedStrategy; 8] {
        Self::precedence_for_evaluation()
    }

    fn precedence_for_evaluation() -> &'static [OrderedStrategy; 8] {
        const PRECEDENCE: [OrderedStrategy; 8] = [
            ordered(OwnershipStrategy::ExplicitOverride),
            ordered(OwnershipStrategy::Directory),
            ordered(OwnershipStrategy::Iac),
            ordered(OwnershipStrategy::Tags),
            ordered(OwnershipStrategy::Stack),
            ordered(OwnershipStrategy::Application),
            ordered(OwnershipStrategy::DedicatedAccount),
            ordered(OwnershipStrategy::OptInNaming),
        ];
        &PRECEDENCE
    }

    pub fn team_key(&self) -> &TeamKey {
        &self.team_key
    }

    pub fn team_tag<'a>(&self, observation: &'a TagObservation) -> TeamTagEvidence<'a> {
        Self::select(
            self.team_key.as_str(),
            observation,
            OwnershipEvidence::empty(),
        )
    }

    pub fn team_tag_with_evidence<'a>(
        &self,
        observation: &'a TagObservation,
        evidence: OwnershipEvidence<'a>,
    ) -> TeamTagEvidence<'a> {
        Self::select(self.team_key.as_str(), observation, evidence)
    }

    fn select<'a>(
        key: &str,
        observation: &'a TagObservation,
        evidence: OwnershipEvidence<'a>,
    ) -> TeamTagEvidence<'a> {
        let matched = observation
            .tags()
            .iter()
            .find_map(|tag| decision::select_tag(key, tag.key(), tag));
        let coverage = observation.coverage();
        let (disposition, tag) = decision::classify_tag_evidence(
            matched,
            coverage == TagCoverage::Complete,
            coverage == TagCoverage::Partial,
        );
        let claim_source = tag.and_then(|observed| {
            if disposition == decision::EvidenceDisposition::Fresh {
                Some(observation.source())
            } else {
                evidence
                    .tag_claim_provenance
                    .filter(|provenance| {
                        provenance.observation.resource() == observation.resource()
                            && provenance.tag == observed
                    })
                    .map(|provenance| provenance.observation.source())
            }
        });
        let configured_claim = TeamTagEvidenceState {
            disposition,
            tag,
            claim_source,
        };
        let [
            explicit,
            directory,
            iac,
            _tags,
            stack,
            application,
            dedicated,
            naming,
        ] = evidence.entries;
        let ordered_evidence = [
            ordered_claim(explicit),
            ordered_claim(directory),
            ordered_claim(iac),
            OrderedTagEvidence::TagObservation {
                strategy: OwnershipStrategy::Tags,
                rank: StrategyPriority(3),
                coverage,
                state: configured_claim,
            },
            ordered_claim(stack),
            ordered_claim(application),
            ordered_claim(dedicated),
            ordered_claim(naming),
        ];
        TeamTagEvidence {
            coverage,
            observation,
            precedence: Self::precedence_for_evaluation(),
            tags: observation.tags(),
            configured_claim,
            ordered_evidence,
        }
    }

    pub fn evaluate<'c, 'o>(
        configured: &'c [ConfiguredStrategy],
        team_key: &str,
        observation: &'o TagObservation,
    ) -> Result<TeamTagEvidence<'o>, PolicyEvaluationError<'c>> {
        Self::evaluate_with_evidence(
            configured,
            team_key,
            observation,
            OwnershipEvidence::empty(),
        )
    }

    pub fn evaluate_with_evidence<'c, 'o>(
        configured: &'c [ConfiguredStrategy],
        team_key: &str,
        observation: &'o TagObservation,
        evidence: OwnershipEvidence<'o>,
    ) -> Result<TeamTagEvidence<'o>, PolicyEvaluationError<'c>> {
        Self::validate(configured, team_key)?;
        Ok(Self::select(team_key, observation, evidence))
    }

    pub fn rank_of(&self, strategy: OwnershipStrategy) -> Option<StrategyPriority> {
        Some(StrategyPriority(strategy.fixed_rank()))
    }
}

fn ordered_claim<'a>(entry: StrategyEvidence<'a>) -> OrderedTagEvidence<'a> {
    let rank = StrategyPriority(entry.strategy.fixed_rank());
    match entry.claim {
        StrategyClaim::NotProvided => OrderedTagEvidence::NotProvided {
            strategy: entry.strategy,
            rank,
        },
        StrategyClaim::Unknown => OrderedTagEvidence::Unknown {
            strategy: entry.strategy,
            rank,
        },
        StrategyClaim::Absent => OrderedTagEvidence::Absent {
            strategy: entry.strategy,
            rank,
        },
        StrategyClaim::Claim {
            source,
            value,
            freshness,
        } => OrderedTagEvidence::Claim {
            strategy: entry.strategy,
            rank,
            source,
            value,
            disposition: match freshness {
                ClaimFreshness::Current => decision::EvidenceDisposition::Fresh,
                ClaimFreshness::Retained => decision::EvidenceDisposition::Retained,
            },
        },
    }
}

const fn ordered(strategy: OwnershipStrategy) -> OrderedStrategy {
    OrderedStrategy {
        strategy,
        priority: StrategyPriority(strategy.fixed_rank()),
    }
}

fn first_duplicate(
    slots: &[Option<(OwnershipStrategy, u8)>; 8],
) -> Option<(u8, [OwnershipStrategy; 2])> {
    slots
        .iter()
        .enumerate()
        .find_map(|(current_index, current)| {
            let (current_strategy, current_priority) = (*current)?;
            slots.iter().take(current_index).find_map(|earlier| {
                let (earlier_strategy, earlier_priority) = (*earlier)?;
                decision::duplicate_priority(earlier_priority, current_priority)
                    .then_some((current_priority, [earlier_strategy, current_strategy]))
            })
        })
}

pub fn validate_order(ordered: &[OrderedStrategy]) -> Result<(), PolicyError> {
    if !decision::count_admitted(ordered.len()) {
        return Err(PolicyError::TooManyStrategies);
    }
    if ordered.len() < 8 {
        let missing = OwnershipStrategy::ALL
            .iter()
            .find(|strategy| !ordered.iter().any(|entry| entry.strategy == **strategy));
        if let Some(strategy) = missing {
            return Err(PolicyError::MissingStrategy(*strategy));
        }
    }
    if let Some((priority, strategies)) = first_ordered_duplicate(ordered) {
        return Err(PolicyError::DuplicatePriority {
            priority,
            strategies,
        });
    }
    let order_valid = ordered
        .iter()
        .zip(OwnershipStrategy::ALL.iter())
        .all(|(entry, fixed)| {
            entry.strategy == *fixed
                && decision::ordered_entry_admitted(
                    entry.strategy.fixed_rank(),
                    fixed.fixed_rank(),
                    entry.priority.rank(),
                )
        });
    if !order_valid {
        return Err(PolicyError::InvalidOrder);
    }
    Ok(())
}

fn first_ordered_duplicate(ordered: &[OrderedStrategy]) -> Option<(u8, [OwnershipStrategy; 2])> {
    ordered
        .iter()
        .enumerate()
        .find_map(|(current_index, current)| {
            ordered.iter().take(current_index).find_map(|earlier| {
                decision::duplicate_priority(earlier.priority.rank(), current.priority.rank())
                    .then_some((
                        current.priority.rank(),
                        [earlier.strategy, current.strategy],
                    ))
            })
        })
}
