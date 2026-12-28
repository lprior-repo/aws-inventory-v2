#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wnetwork07.rs"]
mod wnetwork07;

#[flux::sig(fn() -> wnetwork07::DeploymentGate[0])]
pub fn deployment_gate_witnesses_not_eligible() -> wnetwork07::DeploymentGate {
    wnetwork07::deployment_gate(false, false, false, false, false)
}

#[flux::sig(fn() -> wnetwork07::DeploymentGate[1])]
pub fn deployment_gate_witnesses_missing_deployment() -> wnetwork07::DeploymentGate {
    wnetwork07::deployment_gate(true, false, false, false, false)
}

#[flux::sig(fn() -> wnetwork07::DeploymentGate[2])]
pub fn deployment_gate_witnesses_not_deployed() -> wnetwork07::DeploymentGate {
    wnetwork07::deployment_gate(true, true, false, false, false)
}

#[flux::sig(fn() -> wnetwork07::DeploymentGate[3])]
pub fn deployment_gate_witnesses_missing_interval() -> wnetwork07::DeploymentGate {
    wnetwork07::deployment_gate(true, true, true, false, false)
}

#[flux::sig(fn() -> wnetwork07::DeploymentGate[4])]
pub fn deployment_gate_witnesses_invalid_interval() -> wnetwork07::DeploymentGate {
    wnetwork07::deployment_gate(true, true, true, true, false)
}

#[flux::sig(fn() -> wnetwork07::DeploymentGate[5])]
pub fn deployment_gate_witnesses_ready() -> wnetwork07::DeploymentGate {
    wnetwork07::deployment_gate(true, true, true, true, true)
}

#[flux::sig(fn() -> bool[true])]
pub fn endpoint_scope_gate_preserves_missing_and_active_evidence() -> bool {
    wnetwork07::endpoint_scope_gate(false, u64::MAX) == 0
        && wnetwork07::endpoint_scope_gate(true, 0) == 2
        && wnetwork07::endpoint_scope_gate(true, 1) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn address_evidence_gate_preserves_missing_and_no_match_evidence() -> bool {
    wnetwork07::address_evidence_gate(false, true, true, true) == 0
        && wnetwork07::address_evidence_gate(true, true, false, true) == 1
        && wnetwork07::address_evidence_gate(true, false, false, true) == 2
        && wnetwork07::address_evidence_gate(true, false, true, false) == 3
        && wnetwork07::address_evidence_gate(true, false, true, true) == 4
}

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
    assessment.id.indexed() == id.indexed()
        && assessment.evidence.protected == evidence.protected
        && assessment.evidence.retention_required == evidence.retention_required
}
