use super::*;
use crate::prices::p01::{Currency, PriceDate};
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use crate::prices::rate::RateQuery;
use CheckId::{
    DuplicateOverlappingLoadBalancer as Duplicate, UnreferencedSharedListener as Listener,
};
use Decision::RemediationRecommended;
use Expect::{NoMatch, Priced, Unknown, Unpriced};
use NotAssessedReason as N;
use ObsMutation as O;
use PriceMutation as P;
use Protection as Prot;
use UnpricedReason as U;
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

fn fixture_failure(message: &str) -> ! {
    std::panic::resume_unwind(Box::new(message.to_owned()))
}

trait RequiredFixture<T> {
    fn required(self) -> T;
}

impl<T> RequiredFixture<T> for Option<T> {
    fn required(self) -> T {
        match self {
            Some(value) => value,
            None => fixture_failure("required test fixture value was absent"),
        }
    }
}

impl<T, E: std::fmt::Debug> RequiredFixture<T> for Result<T, E> {
    fn required(self) -> T {
        match self {
            Ok(value) => value,
            Err(error) => fixture_failure(&format!("required test fixture failed: {error:?}")),
        }
    }
}

fn region_binding() -> RegionBinding {
    RegionBinding::from_region(&Region::parse("us-east-1").required()).required()
}

const RATE_DATE: RateDate = RateDate::new(2026, 12, 19);
const HOURLY_RATE_CODE: &str = "ELB.VALID.hourly";
const INTERVAL: Interval = Interval {
    start_ms: 1_797_638_400_000,
    end_ms: 1_797_638_400_000 + LOOKBACK_MS,
    complete: true,
    date: RATE_DATE,
};
const PROVENANCE: Provenance = Provenance {
    evidence_id: 41,
    scope_digest: 42,
    observation_digest: 43,
};

fn rate_provenance(id: CheckId) -> RateProvenance {
    RateProvenance {
        source_sha256: [7; 32],
        product: id.core().price_unit,
        verification: RateVerification::Verified,
        rate_minor_per_scaled_hour: 25,
        quantity_scaled: MONEY_SCALE,
        currency: *b"USD",
        rate_date: RATE_DATE,
        interval: INTERVAL,
        effective_start: RateDate::new(2026, 1, 1),
        effective_end: None,
        region: region_binding(),
    }
}

fn observation(id: CheckId, subject: u64) -> Observation<u64> {
    let core = id.core();
    Observation {
        id,
        subject,
        region: region_binding(),
        kind: core.kind,
        source: Some(core.source),
        dependency_source: Some(core.dependency_source),
        provenance: Some(PROVENANCE),
        interval: Some(INTERVAL),
        scope: EvidenceScope::Complete,
        signal: Some(Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: Some(MONEY_SCALE),
            active_counterexample: false,
            listener_references: (id == Listener).then_some(ListenerReferenceEvidence {
                rule_count: Some(0),
                target_count: Some(0),
                service_count: Some(0),
                owner_verified: Some(true),
                shared: false,
                health_check: false,
            }),
            duplicate_pair: (id == Duplicate).then_some(DuplicatePairEvidence {
                first_load_balancer: if subject % 2 == 0 {
                    subject - 1
                } else {
                    subject
                },
                second_load_balancer: if subject % 2 == 0 {
                    subject
                } else {
                    subject + 1
                },
                first_configuration: Some(LoadBalancerConfiguration {
                    scheme: LoadBalancerScheme::InternetFacing,
                    availability_zones_digest: [1; 32],
                    listener_rules_digest: [2; 32],
                    target_set_digest: [3; 32],
                }),
                second_configuration: Some(LoadBalancerConfiguration {
                    scheme: LoadBalancerScheme::InternetFacing,
                    availability_zones_digest: [1; 32],
                    listener_rules_digest: [2; 32],
                    target_set_digest: [3; 32],
                }),
                configuration_window: Some(INTERVAL),
                ownership: PairOwnership::Redundant,
            }),
        }),
        protection: Prot::None,
    }
}

fn price(id: CheckId, subject: u64) -> Price<u64> {
    Price {
        id,
        subject,
        interval: INTERVAL,
        unit: id.core().price_unit,
        source: PriceSource::AwsPriceList,
        rate_provenance: Some(rate_provenance(id)),
        quantity_scaled: MONEY_SCALE,
        rate_minor_per_scaled_hour: 25,
        amount_minor: 25,
    }
}

#[derive(Clone, Copy, Debug)]
enum ObsMutation {
    None,
    MissingSource,
    MissingDependencySource,
    MissingProvenance,
    MissingInterval,
    IncompleteInterval,
    InvalidInterval,
    ShortInterval,
    PartialScope,
    UnknownScope,
    MissingSignal,
    NegativeSignal,
    WrongKind,
    WrongSource,
    WrongDependency,
    WrongUnit,
    WrongState,
    Active,
    NearMiss,
    AboveThreshold,
    Protection(Prot),
}

#[derive(Clone, Copy, Debug)]
enum PriceMutation {
    None,
    Missing,
    Zero,
    Subject,
    Id,
    Interval,
    Unit,
    Source,
    ProvenanceMissing,
    RateMismatch,
    Unverified,
    Stale,
    ProductMismatch,
    CurrencyMismatch,
    NegativeQuantity,
    NegativeRate,
    NegativeAmount,
    Overflow,
    Inexact,
    AmountMismatch,
    Values(i128, i128, i128),
}

#[derive(Clone, Copy, Debug)]
enum Expect {
    Priced(Decision),
    Unpriced(U),
    Unknown(N),
    NoMatch,
}

#[derive(Clone, Copy, Debug)]
struct Control {
    id: CheckId,
    subject: u64,
    observation: O,
    price: P,
    expected: Expect,
}

const fn c(id: CheckId, observation: O, price: P, expected: Expect) -> Control {
    Control {
        id,
        subject: 7,
        observation,
        price,
        expected,
    }
}

const fn cs(subject: u64, id: CheckId, observation: O, price: P, expected: Expect) -> Control {
    Control {
        id,
        subject,
        observation,
        price,
        expected,
    }
}

include!("tests/controls.rs");

fn apply_observation(control: &Control) -> Observation<u64> {
    let mut value = observation(control.id, control.subject);
    match control.price {
        P::Zero => value.signal.as_mut().required().billable_quantity_scaled = Some(0),
        P::Values(quantity, _, _) => {
            value.signal.as_mut().required().billable_quantity_scaled = Some(quantity);
        }
        _ => {}
    }
    match control.observation {
        O::None => {}
        O::MissingSource => value.source = None,
        O::MissingDependencySource => value.dependency_source = None,
        O::MissingProvenance => value.provenance = None,
        O::MissingInterval => value.interval = None,
        O::IncompleteInterval => value.interval.as_mut().required().complete = false,
        O::InvalidInterval => value.interval.as_mut().required().start_ms = -1,
        O::ShortInterval => {
            value.interval.as_mut().required().end_ms -= 1;
        }
        O::PartialScope => value.scope = EvidenceScope::Partial,
        O::UnknownScope => value.scope = EvidenceScope::Unknown,
        O::MissingSignal => value.signal = None,
        O::NegativeSignal => value.signal.as_mut().required().count = -1,
        O::WrongKind => value.kind = Kind::Other,
        O::WrongSource => value.source = Some(AwsSource::Other),
        O::WrongDependency => value.dependency_source = Some(AwsSource::Other),
        O::WrongUnit => {
            value.signal.as_mut().required().unit = match control.id {
                Listener => SignalUnit::OverlappingLoadBalancers,
                Duplicate => SignalUnit::ListenerReferences,
            };
        }
        O::WrongState => {
            value.signal.as_mut().required().state = match control.id {
                Listener => SignalState::Unshared,
                Duplicate => SignalState::Disjoint,
            };
        }
        O::Active => value.signal.as_mut().required().active_counterexample = true,
        O::NearMiss => {
            value.signal.as_mut().required().count = match control.id {
                Listener => 1,
                Duplicate => 0,
            };
        }
        O::AboveThreshold => {
            value.signal.as_mut().required().count = match control.id {
                Listener => 1,
                Duplicate => 2,
            };
        }
        O::Protection(protection) => value.protection = protection,
    }
    value
}

fn apply_price(control: &Control) -> Option<Price<u64>> {
    if matches!(control.price, P::Missing) {
        return None;
    }
    let mut value = price(control.id, control.subject);
    match control.price {
        P::None | P::Missing => {}
        P::Zero => {
            value.quantity_scaled = 0;
            value.amount_minor = 0;
            value.rate_provenance.as_mut().required().quantity_scaled = 0;
        }
        P::Subject => value.subject += 1,
        P::Id => {
            value.id = match control.id {
                Listener => Duplicate,
                Duplicate => Listener,
            };
        }
        P::Interval => value.interval.start_ms += 1,
        P::Unit => value.unit = PriceUnit::Other,
        P::Source => value.source = PriceSource::Unknown,
        P::ProvenanceMissing => value.rate_provenance = None,
        P::RateMismatch => value.rate_minor_per_scaled_hour = 26,
        P::Unverified => {
            value.rate_provenance.as_mut().required().verification = RateVerification::Unverified;
        }
        P::Stale => {
            value.rate_provenance.as_mut().required().effective_end = Some(RATE_DATE);
        }
        P::ProductMismatch => {
            value.rate_provenance.as_mut().required().product = PriceUnit::Other;
        }
        P::CurrencyMismatch => {
            value.rate_provenance.as_mut().required().currency = *b"EUR";
        }
        P::NegativeQuantity => value.quantity_scaled = -1,
        P::NegativeRate => value.rate_minor_per_scaled_hour = -1,
        P::NegativeAmount => value.amount_minor = -1,
        P::Overflow => {
            value.quantity_scaled = i128::MAX;
            value.rate_minor_per_scaled_hour = 2;
            value.amount_minor = 0;
            let provenance = value.rate_provenance.as_mut().required();
            provenance.quantity_scaled = value.quantity_scaled;
            provenance.rate_minor_per_scaled_hour = value.rate_minor_per_scaled_hour;
        }
        P::Inexact => {
            value.quantity_scaled = 1;
            value.rate_minor_per_scaled_hour = 1;
            value.amount_minor = 0;
            let provenance = value.rate_provenance.as_mut().required();
            provenance.quantity_scaled = value.quantity_scaled;
            provenance.rate_minor_per_scaled_hour = value.rate_minor_per_scaled_hour;
        }
        P::AmountMismatch => value.amount_minor = 24,
        P::Values(quantity, rate, amount) => {
            value.quantity_scaled = quantity;
            value.rate_minor_per_scaled_hour = rate;
            value.amount_minor = amount;
            let provenance = value.rate_provenance.as_mut().required();
            provenance.quantity_scaled = quantity;
            provenance.rate_minor_per_scaled_hour = rate;
        }
    }
    Some(value)
}

fn run_control(control: &Control) {
    let result = classify(apply_observation(control), apply_price(control));
    match control.expected {
        Priced(decision) => match result {
            Classification::Match(assessment) => {
                assert_eq!(assessment.id, control.id);
                assert_eq!(assessment.subject, control.subject);
                assert!(matches!(assessment.pricing, Pricing::Priced(_)));
                assert_eq!(assessment.decision, decision);
            }
            other => fixture_failure(&format!(
                "expected priced {} control, got {other:?}",
                control.id.as_str()
            )),
        },
        Unpriced(reason) => match result {
            Classification::Match(assessment) => {
                assert_eq!(assessment.id, control.id);
                assert_eq!(assessment.pricing, Pricing::Unpriced(reason));
                assert_eq!(assessment.decision, Decision::NotAssessed);
            }
            other => fixture_failure(&format!(
                "expected unpriced {} control, got {other:?}",
                control.id.as_str()
            )),
        },
        Unknown(reason) => assert_eq!(result, Classification::Unknown(reason)),
        NoMatch => assert_eq!(result, Classification::NoMatch),
    }
}

macro_rules! independent_controls {
    ($($name:ident : $index:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                match CONTROLS.get($index) {
                    Some(control) => run_control(control),
                    None => fixture_failure(&format!("control index {} is outside the table", $index)),
                }
            }
        )*
    };
}

independent_controls! {
    control_001: 0, control_002: 1, control_003: 2, control_004: 3, control_005: 4,
    control_006: 5, control_007: 6, control_008: 7, control_009: 8, control_010: 9,
    control_011: 10, control_012: 11, control_013: 12, control_014: 13, control_015: 14,
    control_016: 15, control_017: 16, control_018: 17, control_019: 18, control_020: 19,
    control_021: 20, control_022: 21, control_023: 22, control_024: 23, control_025: 24,
    control_026: 25, control_027: 26, control_028: 27, control_029: 28, control_030: 29,
    control_031: 30, control_032: 31, control_033: 32, control_034: 33, control_035: 34,
    control_036: 35, control_037: 36, control_038: 37, control_039: 38, control_040: 39,
    control_041: 40, control_042: 41, control_043: 42, control_044: 43, control_045: 44,
    control_046: 45, control_047: 46, control_048: 47, control_049: 48, control_050: 49,
    control_051: 50, control_052: 51, control_053: 52, control_054: 53, control_055: 54,
    control_056: 55, control_057: 56, control_058: 57, control_059: 58, control_060: 59,
    control_061: 60, control_062: 61, control_063: 62, control_064: 63, control_065: 64,
    control_066: 65, control_067: 66, control_068: 67, control_069: 68, control_070: 69,
    control_071: 70, control_072: 71, control_073: 72, control_074: 73, control_075: 74,
    control_076: 75, control_077: 76, control_078: 77, control_079: 78, control_080: 79,
    control_081: 80, control_082: 81, control_083: 82, control_084: 83, control_085: 84,
    control_086: 85, control_087: 86, control_088: 87, control_089: 88, control_090: 89,
    control_091: 90, control_092: 91, control_093: 92, control_094: 93, control_095: 94,
    control_096: 95, control_097: 96, control_098: 97, control_099: 98, control_100: 99,
    control_101: 100, control_102: 101, control_103: 102, control_104: 103, control_105: 104,
    control_106: 105, control_107: 106, control_108: 107, control_109: 108, control_110: 109,
    control_111: 110, control_112: 111, control_113: 112, control_114: 113, control_115: 114,
    control_116: 115, control_117: 116, control_118: 117, control_119: 118, control_120: 119,
    control_121: 120, control_122: 121, control_123: 122, control_124: 123, control_125: 124,
    control_126: 125, control_127: 126, control_128: 127, control_129: 128, control_130: 129,
    control_131: 130, control_132: 131, control_133: 132, control_134: 133, control_135: 134,
    control_136: 135, control_137: 136, control_138: 137, control_139: 138, control_140: 139,
    control_141: 140, control_142: 141, control_143: 142, control_144: 143, control_145: 144,
    control_146: 145, control_147: 146, control_148: 147, control_149: 148, control_150: 149,
    control_151: 150, control_152: 151, control_153: 152, control_154: 153, control_155: 154,
    control_156: 155, control_157: 156, control_158: 157, control_159: 158, control_160: 159,
}

#[test]
fn listener_closure_and_pair_configuration_fail_closed() {
    let listener = observation(Listener, 7);
    for mutate in 0..4 {
        let mut incomplete = listener;
        let references = incomplete
            .signal
            .as_mut()
            .required()
            .listener_references
            .as_mut()
            .required();
        match mutate {
            0 => references.rule_count = None,
            1 => references.target_count = None,
            2 => references.service_count = None,
            _ => references.owner_verified = None,
        }
        let expected = if mutate == 3 {
            N::MissingOwnerVerification
        } else {
            N::IncompleteReferenceClosure
        };
        assert_eq!(
            classify(incomplete, None),
            Classification::Unknown(expected)
        );
        let report = assess_report(&[incomplete], &[]).required();
        assert_eq!(report.recommended_savings_minor, 0);
        assert!(
            matches!(report.items.first(), Some(Item::Unknown { reason, .. }) if *reason == expected)
        );
    }
    for (shared, health_check, references) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let mut excluded = listener;
        let evidence = excluded
            .signal
            .as_mut()
            .required()
            .listener_references
            .as_mut()
            .required();
        evidence.shared = shared;
        evidence.health_check = health_check;
        if references {
            evidence.rule_count = Some(1);
        }
        assert_eq!(classify(excluded, None), Classification::NoMatch);
    }

    let first = observation(Duplicate, 7);
    let mut second = observation(Duplicate, 8);
    let pair = DuplicatePairEvidence {
        first_load_balancer: 7,
        second_load_balancer: 8,
        first_configuration: Some(LoadBalancerConfiguration {
            scheme: LoadBalancerScheme::InternetFacing,
            availability_zones_digest: [1; 32],
            listener_rules_digest: [2; 32],
            target_set_digest: [3; 32],
        }),
        second_configuration: Some(LoadBalancerConfiguration {
            scheme: LoadBalancerScheme::InternetFacing,
            availability_zones_digest: [1; 32],
            listener_rules_digest: [2; 32],
            target_set_digest: [3; 32],
        }),
        configuration_window: Some(INTERVAL),
        ownership: PairOwnership::Redundant,
    };
    let mut first = first;
    first.signal.as_mut().required().duplicate_pair = Some(pair);
    second.signal.as_mut().required().duplicate_pair = Some(pair);
    assert_eq!(
        classify(first, None),
        Classification::Match(Box::new(Assessment {
            id: Duplicate,
            subject: 7,
            evidence: first,
            pricing: Pricing::Unpriced(U::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        }))
    );
    assert_eq!(
        classify(second, None),
        Classification::Match(Box::new(Assessment {
            id: Duplicate,
            subject: 8,
            evidence: second,
            pricing: Pricing::Unpriced(U::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        }))
    );
    let report = assess_report(&[first, second], &[]).required();
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.recommended_savings_minor, 0);

    let mut changed_targets = first;
    changed_targets
        .signal
        .as_mut()
        .required()
        .duplicate_pair
        .as_mut()
        .required()
        .second_configuration
        .as_mut()
        .required()
        .target_set_digest = [4; 32];
    assert_eq!(classify(changed_targets, None), Classification::NoMatch);
    let mut distinct_owner = first;
    distinct_owner
        .signal
        .as_mut()
        .required()
        .duplicate_pair
        .as_mut()
        .required()
        .ownership = PairOwnership::DistinctFunctions;
    assert_eq!(classify(distinct_owner, None), Classification::NoMatch);
    for mutate in 0..3 {
        let mut incomplete = first;
        let pair = incomplete
            .signal
            .as_mut()
            .required()
            .duplicate_pair
            .as_mut()
            .required();
        match mutate {
            0 => pair.second_configuration = None,
            1 => pair.ownership = PairOwnership::Unverified,
            _ => pair.configuration_window = None,
        }
        let expected = if mutate == 1 {
            N::MissingPairOwnership
        } else {
            N::MissingPairConfiguration
        };
        assert_eq!(
            classify(incomplete, None),
            Classification::Unknown(expected)
        );
        let report = assess_report(&[incomplete], &[]).required();
        assert_eq!(report.recommended_savings_minor, 0);
        assert!(
            matches!(report.items.first(), Some(Item::Unknown { reason, .. }) if *reason == expected)
        );
    }
}

#[test]
fn public_consumer_isolates_ids_and_repeats_the_accepted_result() {
    for id in CheckId::ALL {
        let evidence = observation(id, 77);
        let own_price = price(id, 77);
        let other_id = match id {
            Listener => Duplicate,
            Duplicate => Listener,
        };
        let other_price = price(other_id, 77);
        let first = assess_batch(&[evidence], &[own_price, other_price]).required();
        let second = assess_batch(&[evidence], &[other_price, own_price]).required();
        assert_eq!(first, second);
        assert_eq!(first.items.len(), 1);
        assert_eq!(first.items.get(0).required().id(), id);
        assert_eq!(first.items.get(0).required().subject(), &77);
        if id == Listener {
            let Item::Assessed(assessment) = &first.items.get(0).required() else {
                fixture_failure("listener batch result must preserve the assessed unpriced match");
            };
            assert_eq!(assessment.pricing, Pricing::Unpriced(U::NoAvoidableCharge));
            assert_eq!(assessment.decision, Decision::NotAssessed);
            assert_eq!(first.items.get(0).required().publication(), None);

            for (expected_reason, mutate) in
                [(N::MissingInterval, 0u8), (N::MissingDependencySource, 1u8)]
            {
                let mut rejected_evidence = evidence;
                match mutate {
                    0 => rejected_evidence.interval = None,
                    _ => rejected_evidence.dependency_source = None,
                }
                let rejected = assess_batch(&[rejected_evidence], &[own_price]).required();
                assert_eq!(rejected.items.len(), 1);
                assert!(matches!(
                    rejected.items.get(0).required(),
                    Item::Unknown { reason, .. } if *reason == expected_reason
                ));
                assert_eq!(rejected.items.get(0).required().amount_minor(), None);
                assert_eq!(rejected.items.get(0).required().publication(), None);
                let rejected_report = assess_report(&[rejected_evidence], &[own_price]).required();
                assert_eq!(rejected_report.recommended_savings_minor, 0);
                assert_eq!(rejected_report.items, rejected.items);
                assert!(matches!(
                    rejected.items.get(0).required(),
                    Item::Unknown { reason: actual, .. } if *actual == expected_reason
                ));

                let recovered = assess_batch(&[evidence], &[own_price]).required();
                assert_eq!(recovered, first);
                let recovered_report = assess_report(&[evidence], &[own_price]).required();
                assert_eq!(
                    recovered_report.items.get(0).required().amount_minor(),
                    None
                );
                assert_eq!(recovered_report.recommended_savings_minor, 0);
                assert_eq!(recovered_report.items.get(0).required().publication(), None);
            }
        }
        let report = assess_report(&[evidence], &[own_price, other_price]).required();
        assert_eq!(report.items, first.items);
        match id {
            Listener => {
                assert_eq!(report.recommended_savings_minor, 0);
                let Item::Assessed(assessment) = &report.items.get(0).required() else {
                    fixture_failure(
                        "listener with complete evidence must remain an assessed unpriced match",
                    );
                };
                assert_eq!(assessment.pricing, Pricing::Unpriced(U::NoAvoidableCharge));
                assert_eq!(assessment.decision, Decision::NotAssessed);
                assert_eq!(assessment.remediation(), None);
            }
            Duplicate => assert_eq!(report.recommended_savings_minor, 0),
        }
        assert_eq!(
            first.items.get(0).required().amount_minor(),
            match id {
                Listener => None,
                Duplicate => None,
            }
        );
        let Classification::Match(assessment) = classify(evidence, Some(own_price)) else {
            fixture_failure("own price did not match");
        };
        if id == Listener {
            assert_eq!(assessment.pricing, Pricing::Unpriced(U::NoAvoidableCharge));
            assert_eq!(assessment.decision, Decision::NotAssessed);
        }
    }
}

#[test]
fn exact_duplicates_and_reordering_produce_one_item_per_subject_and_id() {
    let listener = observation(Listener, 7);
    let duplicate = observation(Duplicate, 7);
    let listener_price = price(Listener, 7);
    let duplicate_price = price(Duplicate, 7);
    let forward = assess_batch(
        &[listener, listener, duplicate, duplicate],
        &[
            listener_price,
            listener_price,
            duplicate_price,
            duplicate_price,
        ],
    )
    .required();
    let reverse = assess_batch(
        &[duplicate, duplicate, listener, listener],
        &[
            duplicate_price,
            duplicate_price,
            listener_price,
            listener_price,
        ],
    )
    .required();
    assert_eq!(forward, reverse);
    assert_eq!(forward.items.len(), 2);
    assert_eq!(
        forward
            .items
            .iter()
            .filter_map(Item::amount_minor)
            .sum::<i128>(),
        0
    );
}

#[test]
fn conflicting_evidence_is_unknown_and_has_no_savings() {
    let first = observation(Listener, 7);
    let mut second = first;
    second.signal.as_mut().required().count = 1;
    let batch = assess_batch(&[first, second], &[price(Listener, 7)]).required();
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items.get(0).required().amount_minor(), None);
    assert!(matches!(
        batch.items.get(0).required(),
        Item::Unknown {
            reason: N::ConflictingEvidence,
            ..
        }
    ));
}

#[test]
fn conflicting_prices_are_explicitly_unpriced() {
    let evidence = observation(Duplicate, 7);
    let first = price(Duplicate, 7);
    let mut second = first;
    second.amount_minor = 26;
    let batch = assess_batch(&[evidence], &[first, second]).required();
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items.get(0).required().amount_minor(), None);
    match &batch.items.get(0).required() {
        Item::Assessed(assessment) => {
            assert_eq!(assessment.pricing, Pricing::Unpriced(U::ConflictingPrice));
            assert_eq!(assessment.decision, Decision::NotAssessed);
            assert_eq!(assessment.remediation(), None);
        }
        other => fixture_failure(&format!("expected assessed unpriced item, got {other:?}")),
    }
}

#[test]
fn active_counterexample_is_no_match_not_unknown_or_zero() {
    let mut evidence = observation(Listener, 7);
    evidence.signal.as_mut().required().active_counterexample = true;
    assert_eq!(
        classify(evidence, Some(price(Listener, 7))),
        Classification::NoMatch
    );
    assert!(
        assess_batch(&[evidence], &[price(Listener, 7)])
            .required()
            .items
            .is_empty()
    );
}

#[test]
fn removed_evidence_and_active_case_leave_no_stale_success_then_recover() {
    let valid = observation(Duplicate, 7);
    let valid_price = price(Duplicate, 7);
    let accepted = assess_batch(&[valid], &[valid_price]).required();
    assert_eq!(accepted.items.get(0).required().amount_minor(), None);
    assert_eq!(accepted.items.get(0).required().publication(), None);
    let accepted_report = assess_report(&[valid], &[valid_price]).required();
    assert_eq!(accepted_report.recommended_savings_minor, 0);

    let mut missing = valid;
    missing.interval = None;
    let rejected = assess_batch(&[missing], &[valid_price]).required();
    assert_eq!(rejected.items.len(), 1);
    assert_eq!(rejected.items.get(0).required().amount_minor(), None);
    let rejected_report = assess_report(&[missing], &[valid_price]).required();
    assert_eq!(rejected_report.recommended_savings_minor, 0);
    assert!(matches!(
        rejected_report.items.get(0).required(),
        Item::Unknown {
            reason: N::MissingInterval,
            ..
        }
    ));
    assert!(matches!(
        rejected.items.get(0).required(),
        Item::Unknown {
            reason: N::MissingInterval,
            ..
        }
    ));

    let mut active = valid;
    active.signal.as_mut().required().active_counterexample = true;
    assert!(
        assess_batch(&[active], &[price(Duplicate, 7)])
            .required()
            .items
            .is_empty()
    );
    assert_eq!(
        assess_batch(&[valid], &[price(Duplicate, 7)]).required(),
        accepted
    );
}

#[test]
fn protection_and_retention_block_cleanup_guidance() {
    for id in CheckId::ALL {
        for protection in [Prot::Protected, Prot::RetentionLocked] {
            let mut evidence = observation(id, 7);
            evidence.protection = protection;
            let Classification::Match(assessment) = classify(evidence, Some(price(id, 7))) else {
                fixture_failure("protected evidence did not match");
            };
            assert_eq!(assessment.decision, Decision::NotAssessed);
            assert_eq!(assessment.remediation(), None);
        }
        let Classification::Match(assessment) = classify(observation(id, 7), Some(price(id, 7)))
        else {
            fixture_failure("unprotected evidence did not match");
        };
        assert_eq!(assessment.decision, Decision::NotAssessed);
        assert_eq!(assessment.remediation(), None);
    }
}

#[test]
fn unknown_no_match_and_credible_zero_remain_distinct() {
    let mut missing = observation(Listener, 7);
    missing.dependency_source = None;
    assert_eq!(
        classify(missing, Some(price(Listener, 7))),
        Classification::Unknown(N::MissingDependencySource)
    );
    let mut active = observation(Listener, 7);
    active.signal.as_mut().required().active_counterexample = true;
    assert_eq!(
        classify(active, Some(price(Listener, 7))),
        Classification::NoMatch
    );
    let mut zero_evidence = observation(Duplicate, 7);
    zero_evidence
        .signal
        .as_mut()
        .required()
        .billable_quantity_scaled = Some(0);
    let Classification::Match(zero) = classify(
        zero_evidence,
        Some(Price {
            quantity_scaled: 0,
            amount_minor: 0,
            rate_provenance: Some(RateProvenance {
                quantity_scaled: 0,
                ..rate_provenance(Duplicate)
            }),
            ..price(Duplicate, 7)
        }),
    ) else {
        fixture_failure("zero price did not match");
    };
    assert_eq!(zero.decision, Decision::NotAssessed);
    assert_eq!(zero.pricing, Pricing::Unpriced(U::MissingQuantityEvidence));
}

include!("tests/production.rs");
include!("tests/subject_facts.rs");

#[test]
fn observations_with_reused_local_subject_ids_remain_region_scoped() {
    let east_region = Region::parse("us-east-1").required();
    let west_region = Region::parse("eu-west-1").required();
    let east = observation(Listener, 7);
    let mut west = observation(Listener, 7);
    west.region = RegionBinding::from_region(&west_region).required();

    let independent = assess_batch(&[east, west], &[]).required();
    assert_eq!(independent.items.len(), 2);
    assert_eq!(independent, assess_batch(&[west, east], &[]).required());
    assert!(
        independent
            .items
            .iter()
            .all(|item| matches!(item, Item::Assessed(assessment) if assessment.id == Listener))
    );
    let observed_regions: Vec<_> = independent
        .items
        .iter()
        .map(|item| match item {
            Item::Assessed(assessment) => assessment.evidence.region,
            Item::Unknown { .. } => {
                fixture_failure("region-scoped evidence must not conflict");
            }
        })
        .collect();
    assert!(observed_regions.contains(&RegionBinding::from_region(&east_region).required()));
    assert!(observed_regions.contains(&RegionBinding::from_region(&west_region).required()));

    let report = assess_report(&[east, west], &[]).required();
    assert_eq!(report.items.len(), 2);
    assert_eq!(report.recommended_savings_minor, 0);
    assert_eq!(
        assess_batch(&[east, east], &[]).required().items.len(),
        1,
        "exact duplicates within one region should still collapse"
    );

    let east_duplicate = observation(Duplicate, 8);
    let mut west_duplicate = observation(Duplicate, 8);
    west_duplicate.region = RegionBinding::from_region(&west_region).required();
    let east_price = price(Duplicate, 8);
    let mut west_price = price(Duplicate, 8);
    let mut west_provenance = west_price.rate_provenance.required();
    west_provenance.region = west_duplicate.region;
    west_price.rate_provenance = Some(west_provenance);
    let regional_prices =
        assess_report(&[east_duplicate, west_duplicate], &[east_price, west_price]).required();
    assert_eq!(regional_prices.items.len(), 2);
    assert_eq!(regional_prices.recommended_savings_minor, 0);
    assert!(
        regional_prices
            .items
            .iter()
            .all(|item| { item.amount_minor().is_none() && item.publication().is_none() })
    );
}

#[test]
fn policy_table_has_stable_ids_sources_units_thresholds_lookback_and_exclusions() {
    assert_eq!(Listener.as_str(), "balancing.unreferenced_shared_listener");
    assert_eq!(
        Duplicate.as_str(),
        "balancing.duplicate_overlapping_lb_footprint"
    );
    for id in CheckId::ALL {
        let policy = id.policy();
        match id {
            Listener => {
                assert_eq!(
                    policy.eligible_kind,
                    "AWS::ElasticLoadBalancingV2::Listener"
                );
                assert_eq!(
                    policy.sources,
                    [AwsSource::DescribeListeners, AwsSource::DescribeRules]
                );
            }
            Duplicate => {
                assert_eq!(
                    policy.eligible_kind,
                    "AWS::ElasticLoadBalancingV2::LoadBalancer"
                );
                assert_eq!(
                    policy.sources,
                    [
                        AwsSource::DescribeLoadBalancers,
                        AwsSource::DescribeListeners
                    ]
                );
            }
        }
        assert_eq!(policy.aws_service, "Elastic Load Balancing v2");
        assert_eq!(policy.core.lookback_ms, LOOKBACK_MS);
        assert_eq!(
            policy.exclusions,
            [Exclusion::Protection, Exclusion::RetentionLock]
        );
        assert!(!policy.units.is_empty());
        assert!(!policy.evidenced_signal.is_empty());
        assert!(!policy.threshold_rule.is_empty());
        assert!(!policy.remediation_guidance.is_empty());
    }
    assert_eq!(Listener.core().threshold, 0);
    assert!(!Listener.core().at_least);
    assert_eq!(Duplicate.core().threshold, 1);
    assert!(Duplicate.core().at_least);
    assert!(threshold_met(0, 0, false));
    assert!(!threshold_met(1, 0, false));
    assert!(threshold_met(1, 1, true));
    assert!(!threshold_met(0, 1, true));
    assert!(threshold_met(2, 1, true));
}

#[test]
fn batch_input_bounds_are_enforced() {
    let evidence = observation(Listener, 7);
    let observations = vec![evidence; MAX_OBSERVATIONS + 1];
    assert_eq!(
        assess_batch(&observations, &[]),
        Err(BatchError::TooManyObservations)
    );
    let price = price(Listener, 7);
    let prices = vec![price; MAX_PRICES + 1];
    assert_eq!(
        assess_batch(&[evidence], &prices),
        Err(BatchError::TooManyPrices)
    );
}
