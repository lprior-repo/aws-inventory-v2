use super::*;
use crate::prices::p01::{Currency, Money, PriceDate, Rate, Unit};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

const SCALE: i128 = DECIMAL_SCALE;
fn caller_rate() -> PriceRequest {
    PriceRequest::Rate(rate())
}

const THRESHOLD: i128 = 10 * SCALE;

fn rate_on(year: u16, month: u8, day: u8) -> Rate {
    Rate::new(
        Money::new(2_500_000_000, Currency::USD),
        Unit::Hours,
        PriceDate::new(year, month, day).unwrap(),
    )
}

fn interval(days: i64, buckets: u32) -> Interval {
    Interval {
        start_ms: 1_000,
        end_ms: 1_000 + days * 24 * 60 * 60 * 1000,
        buckets,
        complete: true,
    }
}

fn orphan() -> Observation {
    Observation {
        check: CheckId::OrphanedClassicBalancer,
        subject: Some("classic-orphan".into()),
        evidence_id: Some("evidence-orphan".into()),
        provenance: Some(Provenance::ClassicElbAndCloudWatch),
        kind: Some(Kind::Classic),
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::ClassicElbAndCloudWatch),
        interval: Some(interval(14, 14 * 24)),
        requests_per_hour: Some(0),
        healthy_targets: Some(0),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_requests: Some(0),
        active_counterexample: false,
    }
}

fn offhours() -> Observation {
    Observation {
        check: CheckId::NonproductionOffHoursLb,
        subject: Some("app-offhours".into()),
        evidence_id: Some("evidence-offhours".into()),
        provenance: Some(Provenance::LoadBalancerAndCloudWatch),
        kind: Some(Kind::Application),
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndCloudWatch),
        interval: Some(interval(30, 30 * 8)),
        requests_per_hour: Some(5 * SCALE),
        healthy_targets: Some(2),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_requests: Some(5 * SCALE),
        active_counterexample: false,
    }
}

#[derive(Clone, Copy)]
enum Field {
    None,
    Requests(i128),
    MissingRequests,
    MissingSubject,
    EmptySubject,
    MissingEvidence,
    EmptyEvidence,
    MissingProvenance,
    UnknownProvenance,
    WrongProvenance,
    MissingKind,
    Kind(Kind),
    MissingSource,
    Source(AwsSource),
    WrongSource,
    MissingInterval,
    InvalidIntervalStart,
    InvalidIntervalEnd,
    IncompleteInterval,
    WrongLookback,
    WrongBuckets,
    ZeroBuckets,
    MissingDependency,
    PartialDependency,
    Protection(Protection),
    Retention(Retention),
    MissingEnvironment,
    Environment(Environment),
    MissingHealthyTargets,
    HealthyTargets(u64),
    Counterexample,
    OffHours(bool),
    MissingOffHours,
    PriceHours(Option<i128>),
    BothProtected,
    UnknownProtectionAndRetained,
    NewIdentity,
}

fn apply(field: Field, observation: &mut Observation) {
    match field {
        Field::None => {}
        Field::Requests(value) => {
            observation.requests_per_hour = Some(value);
            observation.off_hours_requests = Some(value);
        }
        Field::MissingRequests => {
            observation.requests_per_hour = None;
            observation.off_hours_requests = None;
        }
        Field::MissingSubject => observation.subject = None,
        Field::EmptySubject => observation.subject = Some(String::new()),
        Field::MissingEvidence => observation.evidence_id = None,
        Field::EmptyEvidence => observation.evidence_id = Some(String::new()),
        Field::MissingProvenance => observation.provenance = None,
        Field::UnknownProvenance => observation.provenance = Some(Provenance::Unknown),
        Field::WrongProvenance => {
            observation.provenance = Some(match observation.check {
                CheckId::OrphanedClassicBalancer => Provenance::LoadBalancerAndCloudWatch,
                CheckId::NonproductionOffHoursLb => Provenance::ClassicElbAndCloudWatch,
            });
        }
        Field::MissingKind => observation.kind = None,
        Field::Kind(kind) => observation.kind = Some(kind),
        Field::MissingSource => observation.source = None,
        Field::Source(source) => observation.source = Some(source),
        Field::WrongSource => {
            observation.source = Some(match observation.check {
                CheckId::OrphanedClassicBalancer => AwsSource::AppOrNetworkElbAndCloudWatch,
                CheckId::NonproductionOffHoursLb => AwsSource::ClassicElbAndCloudWatch,
            });
        }
        Field::MissingInterval => observation.interval = None,
        Field::InvalidIntervalStart => {
            observation.interval.as_mut().unwrap().start_ms = -1;
        }
        Field::InvalidIntervalEnd => observation.interval.as_mut().unwrap().end_ms = 0,
        Field::IncompleteInterval => observation.interval.as_mut().unwrap().complete = false,
        Field::WrongLookback => observation.interval.as_mut().unwrap().end_ms += 1_000,
        Field::WrongBuckets => observation.interval.as_mut().unwrap().buckets += 1,
        Field::ZeroBuckets => observation.interval.as_mut().unwrap().buckets = 0,
        Field::MissingDependency => observation.dependency_scope = None,
        Field::PartialDependency => {
            observation.dependency_scope = Some(DependencyScope::Partial);
        }
        Field::Protection(value) => observation.protection = value,
        Field::Retention(value) => observation.retention = value,
        Field::MissingEnvironment => observation.environment = None,
        Field::Environment(value) => observation.environment = Some(value),
        Field::MissingHealthyTargets => observation.healthy_targets = None,
        Field::HealthyTargets(value) => observation.healthy_targets = Some(value),
        Field::Counterexample => observation.active_counterexample = true,
        Field::OffHours(value) => {
            observation.off_hours = Some(value);
            if value {
                observation.off_hours_requests = observation.requests_per_hour;
            }
        }
        Field::MissingOffHours => observation.off_hours = None,
        Field::PriceHours(_) => {}
        Field::BothProtected => {
            observation.protection = Protection::Enabled;
            observation.retention = Retention::Enabled;
        }
        Field::UnknownProtectionAndRetained => {
            observation.protection = Protection::Unknown;
            observation.retention = Retention::Enabled;
        }
        Field::NewIdentity => {
            observation.subject = Some("new-subject".into());
            observation.evidence_id = Some("new-evidence".into());
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Expected {
    Priced(i128),
    Unpriced(UnpricedReason),
    NoMatch(NoMatchReason),
    Unknown(UnknownReason),
    Blocked(BlockedReason),
}

use Expected::{Blocked, NoMatch, Unknown, Unpriced};
use NoMatchReason::{
    AboveThreshold, ActiveCounterexample, ActiveTargets, NotOffHours, WrongEnvironment, WrongKind,
    WrongLookback, WrongSource,
};
use UnknownReason::{
    ConflictingEvidence, IncompleteDependencyScope, IncompleteInterval, InvalidInterval,
    InvalidPrice, InvalidPriceQuantity, InvalidRequests, MissingDependencyScope,
    MissingEnvironment, MissingEvidenceId, MissingHealthyTargets, MissingInterval, MissingKind,
    MissingOffHours, MissingPrice, MissingPriceQuantity, MissingProvenance, MissingRequests,
    MissingSource, MissingSubject, UnknownProtection, UnknownRetention,
};

struct Control {
    name: String,
    observation: Observation,
    price: PriceRequest,
    expected: Expected,
}

impl Control {
    fn new(
        name: String,
        mut observation: Observation,
        field: Field,
        price: PriceRequest,
        expected: Expected,
    ) -> Self {
        let mut price = price;
        apply(field, &mut observation);
        let expected = match (expected, price) {
            (expected @ (Unknown(_) | NoMatch(_) | Blocked(_)), _) => expected,
            (_, PriceRequest::Rate(_) | PriceRequest::RateFor(_, _)) => {
                Unpriced(UnpricedReason::RateNotResolved)
            }
            (Priced(_), PriceRequest::Unavailable(reason)) => Unpriced(reason),
            (expected, _) => expected,
        };
        Self {
            name,
            observation,
            price,
            expected,
        }
    }
}

fn verify(control: &Control) {
    let assessment = assess(&control.observation, control.price);
    assert_eq!(
        assessment.check, control.observation.check,
        "{}",
        control.name
    );
    match (assessment.decision, control.expected) {
        (Decision::Match(PricedComponent::Priced(actual)), Priced(expected)) => {
            assert_eq!(actual.minor_units, expected, "{}", control.name);
            assert_eq!(actual.currency, *b"USD", "{}", control.name);
            assert_eq!(actual.unit, PriceUnit::Hours, "{}", control.name);
            let item = assessment.item.as_ref().unwrap();
            assert_eq!(item.check, control.observation.check, "{}", control.name);
            assert_eq!(
                item.id,
                control.observation.check.as_str(),
                "{}",
                control.name
            );
            assert_eq!(item.amount(), Some(actual), "{}", control.name);
            assert_eq!(
                item.subject,
                control.observation.subject.as_deref().unwrap(),
                "{}",
                control.name
            );
            assert_eq!(
                item.evidence_id,
                control.observation.evidence_id.as_deref().unwrap(),
                "{}",
                control.name
            );
            assert_eq!(
                item.source,
                control.observation.source.unwrap(),
                "{}",
                control.name
            );
            assert_eq!(
                item.provenance,
                control.observation.provenance.unwrap(),
                "{}",
                control.name
            );
            assert_eq!(
                item.interval,
                control.observation.interval.unwrap(),
                "{}",
                control.name
            );
            assert_eq!(item.unit, SignalUnit::RequestsPerHour, "{}", control.name);
            assert!(item.remediation.is_some(), "{}", control.name);
        }
        (Decision::Match(PricedComponent::Unpriced(actual)), Unpriced(expected)) => {
            assert_eq!(actual, expected, "{}", control.name);
            let item = assessment.item.as_ref().unwrap();
            assert_eq!(item.amount(), None, "{}", control.name);
            assert_eq!(item.check, control.observation.check, "{}", control.name);
            assert_eq!(
                item.id,
                control.observation.check.as_str(),
                "{}",
                control.name
            );
            assert_eq!(
                item.subject,
                control.observation.subject.as_deref().unwrap(),
                "{}",
                control.name
            );
            assert_eq!(
                item.evidence_id,
                control.observation.evidence_id.as_deref().unwrap(),
                "{}",
                control.name
            );
            assert_eq!(
                item.priced,
                Some(PricedComponent::Unpriced(expected)),
                "{}",
                control.name
            );
        }
        (Decision::NoMatch(actual), NoMatch(expected)) => {
            assert_eq!(actual, expected, "{}", control.name);
            assert!(assessment.item.is_none(), "{}", control.name);
        }
        (Decision::Unknown(actual), Unknown(expected)) => {
            assert_eq!(actual, expected, "{}", control.name);
            assert!(assessment.item.is_none(), "{}", control.name);
            assert_eq!(
                assessment.decision.priced_amount(),
                None,
                "{}",
                control.name
            );
        }
        (Decision::Blocked(actual), Blocked(expected)) => {
            assert_eq!(actual, expected, "{}", control.name);
            let item = assessment.item.as_ref().unwrap();
            assert_eq!(item.amount(), None, "{}", control.name);
            assert!(item.remediation.is_none(), "{}", control.name);
        }
        (actual, expected) => panic!(
            "{}: got {:?}, expected {:?}",
            control.name, actual, expected
        ),
    }
}

#[test]
fn all_162_independent_controls() {
    let mut controls = Vec::new();
    macro_rules! both {
        ($name:expr, $field:expr, $price:expr, $orphan:expr, $offhours:expr) => {{
            controls.push(Control::new(
                format!("orphan/{}", $name),
                orphan(),
                $field,
                $price,
                $orphan,
            ));
            controls.push(Control::new(
                format!("offhours/{}", $name),
                offhours(),
                $field,
                $price,
                $offhours,
            ));
        }};
    }
    use BlockedReason::{Protection as ProtectionBlocked, Retention as RetentionBlocked};
    use Field::*;
    use Protection::{Enabled as Protected, None as Unprotected, Unknown as ProtectionUnknown};
    use Retention::{Enabled as Retained, Unknown as RetentionUnknown};

    both!(
        "valid",
        None,
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "credible-zero-requests",
        Requests(0),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "credible-zero-price",
        PriceHours(Some(0)),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "exact-threshold",
        Requests(THRESHOLD),
        caller_rate(),
        NoMatch(AboveThreshold),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "above-threshold",
        Requests(THRESHOLD + 1),
        caller_rate(),
        NoMatch(AboveThreshold),
        NoMatch(AboveThreshold)
    );
    both!(
        "below-threshold",
        Requests(THRESHOLD - 1),
        caller_rate(),
        NoMatch(AboveThreshold),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "negative-requests",
        Requests(-1),
        caller_rate(),
        Unknown(InvalidRequests),
        Unknown(InvalidRequests)
    );
    both!(
        "missing-requests",
        MissingRequests,
        caller_rate(),
        Unknown(MissingRequests),
        Unknown(MissingRequests)
    );
    both!(
        "missing-subject",
        MissingSubject,
        caller_rate(),
        Unknown(MissingSubject),
        Unknown(MissingSubject)
    );
    both!(
        "empty-subject",
        EmptySubject,
        caller_rate(),
        Unknown(MissingSubject),
        Unknown(MissingSubject)
    );
    both!(
        "missing-evidence",
        MissingEvidence,
        caller_rate(),
        Unknown(MissingEvidenceId),
        Unknown(MissingEvidenceId)
    );
    both!(
        "empty-evidence",
        EmptyEvidence,
        caller_rate(),
        Unknown(MissingEvidenceId),
        Unknown(MissingEvidenceId)
    );
    both!(
        "missing-provenance",
        MissingProvenance,
        caller_rate(),
        Unknown(MissingProvenance),
        Unknown(MissingProvenance)
    );
    both!(
        "unknown-provenance",
        UnknownProvenance,
        caller_rate(),
        Unknown(ConflictingEvidence),
        Unknown(ConflictingEvidence)
    );
    both!(
        "wrong-provenance",
        WrongProvenance,
        caller_rate(),
        Unknown(ConflictingEvidence),
        Unknown(ConflictingEvidence)
    );
    both!(
        "missing-kind",
        MissingKind,
        caller_rate(),
        Unknown(MissingKind),
        Unknown(MissingKind)
    );
    both!(
        "unknown-kind",
        Kind(Kind::Unknown),
        caller_rate(),
        Unknown(MissingKind),
        Unknown(MissingKind)
    );
    both!(
        "classic-kind",
        Kind(Kind::Classic),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        NoMatch(WrongKind)
    );
    both!(
        "application-kind",
        Kind(Kind::Application),
        caller_rate(),
        NoMatch(WrongKind),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "network-kind",
        Kind(Kind::Network),
        caller_rate(),
        NoMatch(WrongKind),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "gateway-kind",
        Kind(Kind::Gateway),
        caller_rate(),
        NoMatch(WrongKind),
        NoMatch(WrongKind)
    );
    both!(
        "missing-source",
        MissingSource,
        caller_rate(),
        Unknown(MissingSource),
        Unknown(MissingSource)
    );
    both!(
        "elb-only",
        Source(AwsSource::ElbOnly),
        caller_rate(),
        NoMatch(WrongSource),
        NoMatch(WrongSource)
    );
    both!(
        "cloudwatch-only",
        Source(AwsSource::CloudWatchOnly),
        caller_rate(),
        NoMatch(WrongSource),
        NoMatch(WrongSource)
    );
    both!(
        "unknown-source",
        Source(AwsSource::Unknown),
        caller_rate(),
        Unknown(MissingSource),
        Unknown(MissingSource)
    );
    both!(
        "wrong-source",
        WrongSource,
        caller_rate(),
        NoMatch(WrongSource),
        NoMatch(WrongSource)
    );
    both!(
        "missing-interval",
        MissingInterval,
        caller_rate(),
        Unknown(MissingInterval),
        Unknown(MissingInterval)
    );
    both!(
        "invalid-interval-start",
        InvalidIntervalStart,
        caller_rate(),
        Unknown(InvalidInterval),
        Unknown(InvalidInterval)
    );
    both!(
        "invalid-interval-end",
        InvalidIntervalEnd,
        caller_rate(),
        Unknown(InvalidInterval),
        Unknown(InvalidInterval)
    );
    both!(
        "incomplete-interval",
        IncompleteInterval,
        caller_rate(),
        Unknown(IncompleteInterval),
        Unknown(IncompleteInterval)
    );
    both!(
        "wrong-lookback",
        WrongLookback,
        caller_rate(),
        NoMatch(WrongLookback),
        NoMatch(WrongLookback)
    );
    both!(
        "wrong-buckets",
        WrongBuckets,
        caller_rate(),
        NoMatch(WrongLookback),
        NoMatch(WrongLookback)
    );
    both!(
        "zero-buckets",
        ZeroBuckets,
        caller_rate(),
        NoMatch(WrongLookback),
        NoMatch(WrongLookback)
    );
    both!(
        "missing-dependency",
        MissingDependency,
        caller_rate(),
        Unknown(MissingDependencyScope),
        Unknown(MissingDependencyScope)
    );
    both!(
        "partial-dependency",
        PartialDependency,
        caller_rate(),
        Unknown(IncompleteDependencyScope),
        Unknown(IncompleteDependencyScope)
    );
    both!(
        "complete-dependency",
        None,
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "unknown-protection",
        Protection(ProtectionUnknown),
        caller_rate(),
        Unknown(UnknownProtection),
        Unknown(UnknownProtection)
    );
    both!(
        "enabled-protection",
        Protection(Protected),
        caller_rate(),
        Blocked(ProtectionBlocked),
        Blocked(ProtectionBlocked)
    );
    both!(
        "unknown-retention",
        Retention(RetentionUnknown),
        caller_rate(),
        Unknown(UnknownRetention),
        Unknown(UnknownRetention)
    );
    both!(
        "enabled-retention",
        Retention(Retained),
        caller_rate(),
        Blocked(RetentionBlocked),
        Blocked(RetentionBlocked)
    );
    both!(
        "missing-environment",
        MissingEnvironment,
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unknown(MissingEnvironment)
    );
    both!(
        "production-environment",
        Environment(Environment::Production),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        NoMatch(WrongEnvironment)
    );
    both!(
        "nonproduction-environment",
        Environment(Environment::Nonproduction),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "missing-healthy-targets",
        MissingHealthyTargets,
        caller_rate(),
        Unknown(MissingHealthyTargets),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "active-healthy-targets",
        HealthyTargets(1),
        caller_rate(),
        NoMatch(ActiveTargets),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "zero-healthy-targets",
        HealthyTargets(0),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "active-counterexample",
        Counterexample,
        caller_rate(),
        NoMatch(ActiveCounterexample),
        NoMatch(ActiveCounterexample)
    );
    both!(
        "not-off-hours",
        OffHours(false),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        NoMatch(NotOffHours)
    );
    both!(
        "off-hours",
        OffHours(true),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "missing-off-hours",
        MissingOffHours,
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unknown(MissingOffHours)
    );
    both!(
        "missing-price-binding",
        PriceHours(None),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "negative-rate-binding",
        PriceHours(Some(-1)),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "mismatched-price-interval",
        PriceHours(Some(1)),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "overflow-price",
        PriceHours(Some(i128::MAX)),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "price-not-requested",
        None,
        PriceRequest::NotRequested,
        Unknown(MissingPrice),
        Unknown(MissingPrice)
    );
    both!(
        "price-unknown",
        None,
        PriceRequest::Unknown(InvalidPrice),
        Unknown(InvalidPrice),
        Unknown(InvalidPrice)
    );
    both!(
        "rate-unresolved",
        None,
        PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "resolution-unit-mismatch",
        None,
        PriceRequest::Unavailable(UnpricedReason::UnitMismatch),
        Unpriced(UnpricedReason::UnitMismatch),
        Unpriced(UnpricedReason::UnitMismatch)
    );
    both!(
        "wrong-rate-unit",
        None,
        PriceRequest::Rate(Rate::new(
            Money::new(2_500_000_000, Currency::USD),
            Unit::Requests,
            PriceDate::new(2026, 1, 1).unwrap()
        )),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "negative-rate",
        None,
        PriceRequest::Rate(negative_rate()),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "overflow-rate",
        None,
        PriceRequest::Rate(Rate::new(
            Money::new(i128::MAX, Currency::USD),
            Unit::Hours,
            PriceDate::new(2026, 1, 1).unwrap()
        )),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "currency-mismatch",
        None,
        PriceRequest::RateFor(rate(), Currency::EUR),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "requested-usd",
        None,
        PriceRequest::RateFor(rate(), Currency::USD),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "requested-eur",
        None,
        PriceRequest::RateFor(rate_on(2026, 1, 1), Currency::EUR),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "no-match-never-priced",
        Requests(THRESHOLD + 1),
        caller_rate(),
        NoMatch(AboveThreshold),
        NoMatch(AboveThreshold)
    );
    both!(
        "unknown-never-priced",
        MissingRequests,
        caller_rate(),
        Unknown(MissingRequests),
        Unknown(MissingRequests)
    );
    both!(
        "protection-never-priced",
        Protection(Protected),
        caller_rate(),
        Blocked(ProtectionBlocked),
        Blocked(ProtectionBlocked)
    );
    both!(
        "retention-never-priced",
        Retention(Retained),
        caller_rate(),
        Blocked(RetentionBlocked),
        Blocked(RetentionBlocked)
    );
    both!(
        "counterexample-not-unpriced",
        Counterexample,
        PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        NoMatch(ActiveCounterexample),
        NoMatch(ActiveCounterexample)
    );
    both!(
        "source-precedes-price",
        WrongSource,
        PriceRequest::Unknown(InvalidPrice),
        NoMatch(WrongSource),
        NoMatch(WrongSource)
    );
    both!(
        "interval-precedes-price",
        MissingInterval,
        PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        Unknown(MissingInterval),
        Unknown(MissingInterval)
    );
    both!(
        "zero-requests-unpriced",
        Requests(0),
        PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "zero-hours-unpriced",
        PriceHours(Some(0)),
        PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "missing-binding-with-rate",
        PriceHours(None),
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "unavailable-never-invents-quantity",
        PriceHours(Some(-1)),
        PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "rate-date-bound",
        None,
        PriceRequest::Rate(rate_on(2027, 2, 3)),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "one-request",
        Requests(1),
        caller_rate(),
        NoMatch(AboveThreshold),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "targets-do-not-change-offhours",
        HealthyTargets(99),
        caller_rate(),
        NoMatch(ActiveTargets),
        Unpriced(UnpricedReason::RateNotResolved)
    );
    both!(
        "protection-precedence",
        BothProtected,
        caller_rate(),
        Blocked(ProtectionBlocked),
        Blocked(ProtectionBlocked)
    );
    both!(
        "unknown-protection-precedes-retention",
        UnknownProtectionAndRetained,
        caller_rate(),
        Unknown(UnknownProtection),
        Unknown(UnknownProtection)
    );
    both!(
        "identity-bound",
        NewIdentity,
        caller_rate(),
        Unpriced(UnpricedReason::RateNotResolved),
        Unpriced(UnpricedReason::RateNotResolved)
    );

    assert_eq!(controls.len(), 162);
    for control in &controls {
        verify(control);
    }
}

#[test]
fn caller_minted_rates_never_publish_savings_or_unpriced_reasons() {
    for observation in [orphan(), offhours()] {
        let foreign = Rate::new(
            Money::new(9_999_999, Currency::EUR),
            Unit::Hours,
            PriceDate::new(2035, 7, 9).unwrap(),
        );
        let assessment = assess(&observation, PriceRequest::Rate(foreign));
        assert!(matches!(
            assessment.decision,
            Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
        ));
        assert_eq!(assessment.item.as_ref().and_then(WasteItem::amount), None);
        let assessment_item = assessment.item.as_ref().unwrap();
        assert_eq!(assessment_item.check, observation.check);
        assert_eq!(assessment_item.id, observation.check.as_str());
        assert_eq!(
            assessment_item.subject,
            observation.subject.as_deref().unwrap()
        );
        assert_eq!(
            assessment_item.evidence_id,
            observation.evidence_id.as_deref().unwrap()
        );
        let pack = assess_pack(&[observation.clone()], PriceRequest::Rate(foreign)).unwrap();
        assert!(pack.priced_totals().unwrap().is_empty());
        assert_eq!(pack.assessments.len(), 1);
        let packed = pack.items().next().unwrap();
        assert_eq!(packed.check, observation.check);
        assert_eq!(packed.id, observation.check.as_str());
        assert_eq!(packed.subject, observation.subject.as_deref().unwrap());
        assert_eq!(
            packed.evidence_id,
            observation.evidence_id.as_deref().unwrap()
        );
        assert_eq!(packed.amount(), None);

        let unavailable = assess(
            &observation,
            PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        );
        assert!(matches!(
            unavailable.decision,
            Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
        ));
        assert_eq!(unavailable.item.as_ref().and_then(WasteItem::amount), None);

        // This leaf has no PriceIndex/item-query inputs, so an authoritative
        // regional quote cannot be supplied or used to recover a priced result.
        let retry = assess(&observation, PriceRequest::Rate(rate()));
        assert!(matches!(
            retry.decision,
            Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
        ));
        assert_eq!(retry.item.as_ref().and_then(WasteItem::amount), None);
        assert_eq!(retry, unavailable);
        let repeated = assess(&observation, PriceRequest::Rate(foreign));
        assert_eq!(repeated, assessment);
        let repeated_item = repeated.item.as_ref().unwrap();
        assert_eq!(repeated_item.check, observation.check);
        assert_eq!(repeated_item.id, observation.check.as_str());
        assert_eq!(
            repeated_item.subject,
            observation.subject.as_deref().unwrap()
        );
        assert_eq!(
            repeated_item.evidence_id,
            observation.evidence_id.as_deref().unwrap()
        );
    }
}
#[test]
fn public_consumer_repeats_then_recovers_without_stale_success() {
    for observation in [orphan(), offhours()] {
        let first = assess(&observation, caller_rate());
        let repeated = assess(&observation, caller_rate());
        assert_eq!(first, repeated);
        assert!(matches!(
            first.decision,
            Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
        ));
        assert_eq!(first.decision.priced_amount(), None);
        let item = first.item.as_ref().unwrap();
        assert_eq!(item.check, observation.check);
        assert_eq!(item.id, observation.check.as_str());
        assert_eq!(item.subject, observation.subject.as_deref().unwrap());
        assert_eq!(
            item.evidence_id,
            observation.evidence_id.as_deref().unwrap()
        );

        let mut missing_scope = observation.clone();
        missing_scope.dependency_scope = None;
        let scope_rejected = assess(&missing_scope, caller_rate());
        assert_eq!(scope_rejected.check, observation.check);
        assert_eq!(
            scope_rejected.decision,
            Decision::Unknown(MissingDependencyScope)
        );
        assert!(scope_rejected.item.is_none());
        assert_eq!(scope_rejected.decision.priced_amount(), None);

        let after_scope_recovery = assess(&observation, caller_rate());
        assert_eq!(after_scope_recovery, first);
        assert_eq!(
            after_scope_recovery
                .item
                .as_ref()
                .and_then(WasteItem::amount),
            None
        );

        let mut rejected = observation.clone();
        rejected.interval = None;
        let unknown = assess(&rejected, caller_rate());
        assert!(matches!(
            unknown.decision,
            Decision::Unknown(MissingInterval)
        ));
        assert!(unknown.item.is_none());

        rejected = observation.clone();
        rejected.active_counterexample = true;
        let no_match = assess(&rejected, caller_rate());
        assert!(matches!(
            no_match.decision,
            Decision::NoMatch(ActiveCounterexample)
        ));
        assert!(no_match.item.is_none());

        let recovered = assess(&observation, caller_rate());
        assert_eq!(recovered, first);
        assert_eq!(recovered.item.as_ref().and_then(WasteItem::amount), None);
        let recovered_item = recovered.item.as_ref().unwrap();
        assert_eq!(recovered_item.check, observation.check);
        assert_eq!(recovered_item.id, observation.check.as_str());
        assert_eq!(
            recovered_item.subject,
            observation.subject.as_deref().unwrap()
        );
        assert_eq!(
            recovered_item.evidence_id,
            observation.evidence_id.as_deref().unwrap()
        );
    }
}

#[test]
fn pack_deduplicates_conflicts_reordering_and_recovers() {
    for observation in [orphan(), offhours()] {
        let duplicate = observation.clone();
        let pack = assess_pack(&[observation.clone(), duplicate], caller_rate()).unwrap();
        assert_eq!(pack.exact_duplicates, 1);
        assert_eq!(pack.items().count(), 1);
        assert!(pack.priced_totals().unwrap().is_empty());

        let mut above = observation.clone();
        above.requests_per_hour = Some(THRESHOLD + 1);
        above.off_hours_requests = Some(THRESHOLD + 1);
        let mut active = observation.clone();
        active.active_counterexample = true;
        for (rejected, expected) in [
            (above, Decision::NoMatch(AboveThreshold)),
            (active, Decision::NoMatch(ActiveCounterexample)),
        ] {
            assert_eq!(assess(&rejected, caller_rate()).decision, expected);
            let forward =
                assess_pack(&[observation.clone(), rejected.clone()], caller_rate()).unwrap();
            let reverse = assess_pack(&[rejected, observation.clone()], caller_rate()).unwrap();
            assert_eq!(forward, reverse);
            assert_eq!(forward.assessments.len(), 1);
            assert!(matches!(
                forward.assessments[0].decision,
                Decision::Unknown(ConflictingEvidence)
            ));
            assert_eq!(forward.items().count(), 0);
            assert!(forward.priced_totals().unwrap().is_empty());
        }

        let other = if observation.check == CheckId::OrphanedClassicBalancer {
            offhours()
        } else {
            orphan()
        };
        let forward = assess_pack(&[observation.clone(), other.clone()], caller_rate()).unwrap();
        let reverse = assess_pack(&[other, observation.clone()], caller_rate()).unwrap();
        assert_eq!(forward.items().count(), 2);
        assert_eq!(
            forward.priced_totals().unwrap(),
            reverse.priced_totals().unwrap()
        );

        let recovered = assess_pack(&[observation.clone()], caller_rate()).unwrap();
        assert_eq!(recovered.items().count(), 1);
        assert!(recovered.priced_totals().unwrap().is_empty());
    }
}

#[test]
fn cross_id_identity_conflict_rejects_both_before_public_totals() {
    let first = orphan();
    let mut second = offhours();
    second.subject = first.subject.clone();
    second.evidence_id = first.evidence_id.clone();

    // Each observation is independently eligible and production-priced. Only
    // their contradictory shared identity makes the consumer reject both.
    assert!(assess(&first, caller_rate()).is_match());
    assert!(assess(&second, caller_rate()).is_match());
    for observations in [
        vec![first.clone(), second.clone()],
        vec![second.clone(), first.clone()],
    ] {
        let pack = assess_pack(&observations, caller_rate()).unwrap();
        assert_eq!(pack.assessments.len(), 2);
        for observation in &observations {
            let assessment = pack
                .assessments
                .iter()
                .find(|assessment| assessment.check == observation.check)
                .unwrap();
            assert!(matches!(
                assessment.decision,
                Decision::Unknown(ConflictingEvidence)
            ));
            assert!(assessment.item.is_none());
        }
        assert_eq!(pack.items().count(), 0);
        assert!(pack.priced_totals().unwrap().is_empty());
    }

    let recovered = assess_pack(&[first.clone()], caller_rate()).unwrap();
    assert_eq!(recovered.items().count(), 1);
    assert!(recovered.priced_totals().unwrap().is_empty());
}

#[test]
fn reused_evidence_identity_cannot_double_count_across_subjects_or_ids() {
    let first = orphan();
    let mut second = offhours();
    second.evidence_id = first.evidence_id.clone();
    assert!(assess(&first, caller_rate()).is_match());
    assert!(assess(&second, caller_rate()).is_match());

    let forward = assess_pack(&[first.clone(), second.clone()], caller_rate()).unwrap();
    let reverse = assess_pack(&[second, first], caller_rate()).unwrap();
    assert_eq!(forward, reverse);
    for pack in [&forward, &reverse] {
        assert_eq!(pack.items().count(), 0);
        assert_eq!(pack.assessments.len(), 2);
        assert!(pack.assessments.iter().all(|assessment| {
            matches!(assessment.decision, Decision::Unknown(ConflictingEvidence))
        }));
        assert!(pack.priced_totals().unwrap().is_empty());
    }
}

#[test]
fn shared_evidence_preserves_individual_rejections_in_both_orders() {
    let eligible = orphan();
    let mut active = offhours();
    active.evidence_id = eligible.evidence_id.clone();
    active.active_counterexample = true;
    let mut unknown = active.clone();
    unknown.active_counterexample = false;
    unknown.interval = None;

    for (rejected, expected) in [
        (active, Decision::NoMatch(ActiveCounterexample)),
        (unknown, Decision::Unknown(MissingInterval)),
    ] {
        assert_eq!(assess(&rejected, caller_rate()).decision, expected);
        let forward = assess_pack(&[eligible.clone(), rejected.clone()], caller_rate()).unwrap();
        let reverse = assess_pack(&[rejected.clone(), eligible.clone()], caller_rate()).unwrap();
        assert_eq!(forward, reverse);
        assert_eq!(forward.assessments.len(), 2);
        let eligible_result = forward
            .assessments
            .iter()
            .find(|assessment| assessment.check == eligible.check)
            .unwrap();
        let rejected_result = forward
            .assessments
            .iter()
            .find(|assessment| assessment.check == rejected.check)
            .unwrap();
        assert!(matches!(
            eligible_result.decision,
            Decision::Unknown(ConflictingEvidence)
        ));
        assert_eq!(rejected_result.decision, expected);
        assert!(eligible_result.item.is_none());
        assert!(rejected_result.item.is_none());
        assert!(forward.priced_totals().unwrap().is_empty());
    }
}

#[test]
fn policy_table_and_real_core_witnesses_are_bound() {
    assert_eq!(POLICIES.len(), 2);
    assert_ne!(POLICIES[0].check, POLICIES[1].check);
    assert_eq!(
        CheckId::OrphanedClassicBalancer.as_str(),
        "orphaned-classic-balancer"
    );
    assert_eq!(
        CheckId::NonproductionOffHoursLb.as_str(),
        "nonproduction-off-hours-lb"
    );
    for policy in POLICIES {
        assert_eq!(policy.unit, SignalUnit::RequestsPerHour);
        assert!(policy.lookback_ms > 0);
        assert!(policy.expected_buckets > 0);
    }
    assert_eq!(
        policy(CheckId::OrphanedClassicBalancer).threshold_requests_per_hour,
        0
    );
    assert_eq!(
        policy(CheckId::NonproductionOffHoursLb).threshold_requests_per_hour,
        THRESHOLD
    );
    assert!(duration_matches(
        14 * 24 * 60 * 60 * 1000,
        policy(CheckId::OrphanedClassicBalancer).lookback_ms,
        14 * 24,
        14 * 24,
        true
    ));
    assert!(within_threshold(THRESHOLD, THRESHOLD));
    assert!(!within_threshold(THRESHOLD + 1, THRESHOLD));

    for observation in [orphan(), offhours()] {
        let evidence = core_evidence(&observation);
        let quote = price_quote(&observation, caller_rate());
        let decision = decide(observation.check, evidence, quote);
        assert!(matches!(
            decision,
            Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
        ));
        assert_eq!(decision.priced_amount(), None);
        let mut missing = evidence;
        missing.interval = None;
        assert!(matches!(
            decide(observation.check, missing, quote),
            Decision::Unknown(MissingInterval)
        ));
        let mut active = evidence;
        active.active_counterexample = true;
        assert!(matches!(
            decide(observation.check, active, quote),
            Decision::NoMatch(ActiveCounterexample)
        ));
    }
}

#[test]
fn caller_rate_date_does_not_change_unpriced_status() {
    for observation in [orphan(), offhours()] {
        let foreign = Rate::new(
            Money::new(9_999_999, Currency::EUR),
            Unit::Hours,
            PriceDate::new(2035, 7, 9).unwrap(),
        );
        let untrusted = assess(&observation, PriceRequest::Rate(foreign));
        assert!(matches!(
            untrusted.decision,
            Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
        ));
        assert_eq!(untrusted.item.as_ref().and_then(WasteItem::amount), None);
        assert_eq!(assess(&observation, PriceRequest::Rate(rate())), untrusted);

        let unavailable = assess(
            &observation,
            PriceRequest::Unavailable(UnpricedReason::RateNotResolved),
        );
        assert_eq!(unavailable, untrusted);
    }
}

#[test]
fn pack_input_is_bounded() {
    let observations = vec![orphan(); MAX_PACK_OBSERVATIONS + 1];
    assert_eq!(
        assess_pack(&observations, caller_rate()),
        Err(PackError::TooManyObservations)
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(0xA1B0_0404),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_assessment_thresholds_match_policy_oracle(
        requests in prop_oneof![
            Just(0i128),
            Just(THRESHOLD),
            Just(THRESHOLD + 1),
            0i128..=(THRESHOLD + SCALE),
        ]
    ) {
        for (mut observation, threshold) in [
            (orphan(), 0),
            (offhours(), THRESHOLD),
        ] {
            observation.requests_per_hour = Some(requests);
            if observation.check == CheckId::NonproductionOffHoursLb {
                observation.off_hours_requests = Some(requests);
            }
            let expected = if requests <= threshold {
                Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
            } else {
                Decision::NoMatch(AboveThreshold)
            };

            let assessment = assess(&observation, caller_rate());
            prop_assert_eq!(assessment.check, observation.check);
            prop_assert_eq!(assessment.decision, expected);
            prop_assert_eq!(assessment.item.is_some(), requests <= threshold);
            prop_assert_eq!(assessment.item.as_ref().and_then(WasteItem::amount), None);

            let pack = assess_pack(std::slice::from_ref(&observation), caller_rate())
                .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
            prop_assert_eq!(pack.assessments.len(), 1);
            let packed = pack.assessments.first().ok_or_else(|| {
                TestCaseError::fail("single-observation pack omitted its assessment")
            })?;
            prop_assert_eq!(packed.check, observation.check);
            prop_assert_eq!(packed.decision, expected);
            prop_assert_eq!(packed.item.is_some(), requests <= threshold);
            let totals = pack
                .priced_totals()
                .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
            prop_assert!(totals.is_empty());
        }
    }
}
