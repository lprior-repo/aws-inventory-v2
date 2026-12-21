#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork07.rs"]
mod wnetwork07;

#[flux::sig(fn() -> bool[true])]
pub fn exact_threshold_is_priced() -> bool {
    wnetwork07::priced(100, 100)
}
#[flux::sig(fn() -> bool[true])]
pub fn policy_ids_are_distinct() -> bool {
    wnetwork07::PolicyId::UnreferencedEndpoint.as_str()
        != wnetwork07::PolicyId::DisabledRegionRetainedAddress.as_str()
}

#[flux::sig(fn() -> bool[false])]
pub fn one_below_threshold_is_not_priced() -> bool {
    wnetwork07::priced(99, 100)
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_is_never_priced() -> bool {
    wnetwork07::priced(0, 100)
}

#[flux::sig(fn() -> bool[true])]
pub fn above_threshold_is_priced() -> bool {
    wnetwork07::priced(201, 200)
}

#[flux::sig(fn() -> bool[true])]
pub fn assessment_keeps_policy_identity_and_evidence() -> bool {
    let id = wnetwork07::PolicyId::UnreferencedEndpoint;
    let evidence = wnetwork07::Evidence {
        deployed: Some(true),
        interval: Some(wnetwork07::Interval {
            start_hour: 0,
            end_hour: 720,
        }),
        dependency_scope: Some(wnetwork07::DependencyScope::Complete {
            active_references: 0,
        }),
        region_enabled: Some(false),
        address_retained: Some(true),
        protected: false,
        retention_required: false,
    };
    let assessment = wnetwork07::assess(
        id,
        wnetwork07::NetworkKind::VpcEndpoint,
        evidence,
        wnetwork07::ChargeEvidence {
            quantity_scaled: Some(720 * wnetwork07::HOUR_SCALE),
            amount_minor: Some(100),
            currency: Some(wnetwork07::Currency::Usd),
            source: Some(wnetwork07::PriceSource::AwsPriceIndex),
            provenance_present: true,
            unpriced_reason: None,
        },
    );
    assessment.id == id && assessment.evidence == evidence
}
