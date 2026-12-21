#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wnetwork07.rs"]
mod wnetwork07;

#[flux::sig(fn() -> bool[true])]
pub fn exact_threshold_is_priced() -> bool {
    let amount = 100;
    let threshold = 100;
    wnetwork07::priced(amount, threshold)
}
#[flux::sig(fn() -> bool[true])]
pub fn policy_ids_have_exact_thresholds() -> bool {
    let endpoint = wnetwork07::PolicyId::UnreferencedEndpoint;
    let address = wnetwork07::PolicyId::DisabledRegionRetainedAddress;
    wnetwork07::threshold_for(endpoint) == 100 && wnetwork07::threshold_for(address) == 200
}

#[flux::sig(fn() -> bool[false])]
pub fn one_below_threshold_is_not_priced() -> bool {
    let amount = 99;
    let threshold = 100;
    wnetwork07::priced(amount, threshold)
}

#[flux::sig(fn() -> bool[false])]
pub fn zero_is_never_priced() -> bool {
    let amount = 0;
    let threshold = 100;
    wnetwork07::priced(amount, threshold)
}
#[flux::sig(fn() -> bool[true])]
pub fn above_threshold_is_priced() -> bool {
    let amount = 201;
    let threshold = 200;
    wnetwork07::priced(amount, threshold)
}
#[flux::sig(fn() -> bool[true])]
pub fn assessment_keeps_policy_identity() -> bool {
    let id = wnetwork07::PolicyId::UnreferencedEndpoint;
    let kind = wnetwork07::NetworkKind::VpcEndpoint;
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
        kind,
        evidence,
        wnetwork07::ChargeEvidence {
            quantity_scaled: Some(7_200_000_000_000i128),
            amount_minor: Some(100),
            currency: Some(wnetwork07::Currency::Usd),
            source: Some(wnetwork07::PriceSource::AwsPriceIndex),
            provenance_present: true,
            unpriced_reason: None,
        },
    );
    assessment.id == id && assessment.evidence == evidence
}
