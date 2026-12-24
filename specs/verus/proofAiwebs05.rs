#![feature(proc_macro_hygiene)]
#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/waste/webs05.rs"]
mod webs05;

use vstd::prelude::*;

#[cfg(inventory_verus)]
use webs05::flux_core::{
    Relation, VolumeIdentity, publication_gate_allows_exact_identity, spec_relation_binds,
    spec_same_volume,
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

fn deployed_publication_gate_accepts_exact_attachment_identity() {
    let resource = VolumeIdentity {
        kind: b"AWS::EC2::Volume",
        account: b"111111111111",
        region: b"us-east-1",
        id: b"vol-A",
    };
    let relation = Relation::Attachment {
        instance_account: b"111111111111",
        instance_region: b"us-east-1",
        volume_id: b"vol-A",
    };
    let accepted = publication_gate_allows_exact_identity(
        true,
        resource,
        resource,
        resource,
        relation,
        b"subject-A",
        b"subject-A",
        b"ebs.stopped_instance_retention",
        b"ebs.stopped_instance_retention",
        b"v1",
        b"v1",
        17,
        17,
        b"reference-A",
        b"reference-A",
        1234,
        1234,
    );
    assert(accepted);
}

fn deployed_publication_gate_accepts_exact_claim_identity() {
    let resource = VolumeIdentity {
        kind: b"AWS::EBS::Volume",
        account: b"111111111111",
        region: b"us-east-1",
        id: b"vol-A",
    };
    let relation = Relation::Claim {
        cluster: b"cluster-A",
        namespace: b"namespace-A",
        uid: b"uid-A",
        volume_handle: b"vol-A",
    };
    let accepted = publication_gate_allows_exact_identity(
        false,
        resource,
        resource,
        resource,
        relation,
        b"subject-A",
        b"subject-A",
        b"ebs.unclaimed_kubernetes_disk",
        b"ebs.unclaimed_kubernetes_disk",
        b"v1",
        b"v1",
        17,
        17,
        b"reference-A",
        b"reference-A",
        1234,
        1234,
    );
    assert(accepted);
}

fn deployed_publication_gate_rejects_any_identity_mismatch(
    stopped_check: bool,
    assessment_resource: VolumeIdentity,
    finding_resource: VolumeIdentity,
    signal_target: VolumeIdentity,
    relation: Relation,
    assessment_subject: &[u8],
    finding_subject: &[u8],
    registered_rule_id: &[u8],
    finding_rule_id: &[u8],
    expected_rule_version: &[u8],
    finding_rule_version: &[u8],
    expected_period: u64,
    finding_period: u64,
    finding_reference: &[u8],
    relation_reference: &[u8],
    finding_observed_at_ms: u64,
    relation_observed_at_ms: u64,
)
    requires
        !spec_same_volume(assessment_resource, finding_resource)
            || !spec_same_volume(assessment_resource, signal_target)
            || assessment_subject@ != finding_subject@
            || registered_rule_id@ != finding_rule_id@
            || expected_rule_version@ != finding_rule_version@
            || expected_period != finding_period
            || finding_reference@ != relation_reference@
            || finding_observed_at_ms != relation_observed_at_ms
            || !spec_relation_binds(stopped_check, signal_target, relation),
{
    let accepted = publication_gate_allows_exact_identity(
        stopped_check,
        assessment_resource,
        finding_resource,
        signal_target,
        relation,
        assessment_subject,
        finding_subject,
        registered_rule_id,
        finding_rule_id,
        expected_rule_version,
        finding_rule_version,
        expected_period,
        finding_period,
        finding_reference,
        relation_reference,
        finding_observed_at_ms,
        relation_observed_at_ms,
    );
    assert(!accepted);
}

}
