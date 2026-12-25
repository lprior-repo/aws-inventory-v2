#![feature(proc_macro_hygiene)]
#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/waste/webs05.rs"]
mod webs05;

use vstd::prelude::*;

#[cfg(inventory_verus)]
use webs05::flux_core::{
    Binding, Relation, SignalFacts, VolumeIdentity, identity_gate, relation_gate,
    spec_relation_binds, spec_same_volume,
};

verus! {

fn deployed_checked_multiply_has_exact_result(quantity: i128, rate: i128)
    requires
        webs05::checked_product_fits(quantity, rate),
{
    let result = webs05::checked_monthly_micros(quantity, rate);
    assert(result.is_some());
    match result {
        Some(value) => assert(value as int == quantity as int * rate as int),
        None => assert(false),
    }
}

fn deployed_checked_multiply_accepts_known_priced_volume() {
    let result = webs05::checked_monthly_micros(40, 8_000);
    assert(result == Some(320_000));
}

fn deployed_checked_multiply_rejects_overflow() {
    let result = webs05::checked_monthly_micros(i128::MAX, 2);
    assert(result.is_none());
}

fn deployed_identity_gate_accepts_exact_binding() {
    let resource = VolumeIdentity {
        kind: b"AWS::EC2::Volume",
        account: b"111111111111",
        region: b"us-east-1",
        id: b"vol-A",
    };
    let binding = Binding {
        resource,
        subject: b"subject-A",
        rule_id: b"ebs.stopped_instance_retention",
        rule_version: b"v1",
        period: 17,
    };
    let accepted = identity_gate(binding, binding);
    assert(accepted);
}

fn deployed_relation_gate_accepts_exact_attachment() {
    let resource = VolumeIdentity {
        kind: b"AWS::EC2::Volume",
        account: b"111111111111",
        region: b"us-east-1",
        id: b"vol-A",
    };
    let signal = SignalFacts {
        target: resource,
        relation: Relation::Attachment {
            instance_account: b"111111111111",
            instance_region: b"us-east-1",
            volume_id: b"vol-A",
        },
        reference: b"reference-A",
        observed_at_ms: 1234,
    };
    let accepted = relation_gate(true, resource, signal, b"reference-A", 1234);
    assert(accepted);
}

fn deployed_relation_gate_accepts_exact_claim() {
    let resource = VolumeIdentity {
        kind: b"AWS::EBS::Volume",
        account: b"111111111111",
        region: b"us-east-1",
        id: b"vol-A",
    };
    let signal = SignalFacts {
        target: resource,
        relation: Relation::Claim {
            cluster: b"cluster-A",
            namespace: b"namespace-A",
            uid: b"uid-A",
            volume_handle: b"vol-A",
        },
        reference: b"reference-A",
        observed_at_ms: 1234,
    };
    let accepted = relation_gate(false, resource, signal, b"reference-A", 1234);
    assert(accepted);
}

fn deployed_identity_gate_rejects_any_identity_mismatch(
    assessment: Binding,
    finding: Binding,
)
    requires
        !spec_same_volume(assessment.resource, finding.resource)
            || assessment.subject@ != finding.subject@
            || assessment.rule_id@ != finding.rule_id@
            || assessment.rule_version@ != finding.rule_version@
            || assessment.period != finding.period,
{
    let accepted = identity_gate(assessment, finding);
    assert(!accepted);
}

fn deployed_relation_gate_rejects_any_relation_mismatch(
    stopped_check: bool,
    assessment_resource: VolumeIdentity,
    signal: SignalFacts,
    finding_reference: &[u8],
    finding_observed_at_ms: u64,
)
    requires
        !spec_same_volume(assessment_resource, signal.target)
            || !spec_relation_binds(stopped_check, signal.target, signal.relation)
            || finding_reference@ != signal.reference@
            || finding_observed_at_ms != signal.observed_at_ms,
{
    let accepted = relation_gate(
        stopped_check,
        assessment_resource,
        signal,
        finding_reference,
        finding_observed_at_ms,
    );
    assert(!accepted);
}

}
