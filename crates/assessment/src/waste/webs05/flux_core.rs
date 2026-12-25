#[cfg(inventory_verus)]
use vstd::prelude::{
    OptionAdditionalFns, SpecEq, SpecMul, SpecNeg, SpecOrd, View, int, proof, verus, verus_spec,
    verus_verify,
};

#[cfg_attr(flux, flux::sig(fn() -> i128[31]))]
pub const fn stopped_threshold_days() -> i128 {
    31
}

#[cfg_attr(flux, flux::sig(fn() -> i128[31]))]
pub const fn unclaimed_threshold_days() -> i128 {
    31
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
pub const fn stopped_lookback_days() -> i128 {
    90
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
pub const fn unclaimed_lookback_days() -> i128 {
    90
}

#[cfg_attr(flux, flux::sig(fn(
    check: i32{check == 0 || check == 1},
    instance: i32{instance == -1 || instance == 0 || instance == 1},
    claim: i32{claim == -1 || claim == 0 || claim == 1}
) -> i32[
    if check == 0 {
        if instance == -1 { 1 } else if instance == 0 { 3 } else { 0 }
    } else {
        if claim == -1 { 2 } else if claim == 0 { 3 } else { 0 }
    }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if check == 0 {
        if instance == -1 { 1_i32 } else if instance == 0 { 3_i32 } else { 0_i32 }
    } else if claim == -1 { 2_i32 } else if claim == 0 { 3_i32 } else { 0_i32 }
))]
pub fn signal_decision(check: i32, instance: i32, claim: i32) -> i32 {
    if check == 0 {
        if instance == -1 {
            1
        } else if instance == 0 {
            3
        } else {
            0
        }
    } else if claim == -1 {
        2
    } else if claim == 0 {
        3
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(
    window_present: bool,
    window: i128,
    observed_present: bool,
    observed: i128,
    lookback: i128
) -> i32[
    if !window_present { 1 }
    else if !observed_present { 2 }
    else if window < 0 || observed < 0 { 3 }
    else if observed > window { 4 }
    else if window < lookback { 5 }
    else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !window_present { 1_i32 }
        else if !observed_present { 2_i32 }
        else if window < 0 || observed < 0 { 3_i32 }
        else if observed > window { 4_i32 }
        else if window < lookback { 5_i32 }
        else { 0_i32 }
))]
pub fn interval_decision(
    window_present: bool,
    window: i128,
    observed_present: bool,
    observed: i128,
    lookback: i128,
) -> i32 {
    if !window_present {
        1
    } else if !observed_present {
        2
    } else if window < 0 || observed < 0 {
        3
    } else if observed > window {
        4
    } else if window < lookback {
        5
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(present: bool, complete: bool) -> i32[if !present { 1 } else if !complete { 2 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !present { 1_i32 } else if !complete { 2_i32 } else { 0_i32 }
))]
pub fn scope_decision(present: bool, complete: bool) -> i32 {
    if !present {
        1
    } else if !complete {
        2
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(present: bool, observed: i128, threshold: i128) -> i32[if !present { 1 } else if observed < threshold { 2 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !present { 1_i32 } else if observed < threshold { 2_i32 } else { 0_i32 }
))]
pub fn threshold_decision(present: bool, observed: i128, threshold: i128) -> i32 {
    if !present {
        1
    } else if observed < threshold {
        2
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> Option<i128{v: v == scaled / 10000}>))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub const fn scaled_rate_micros(scaled: i128) -> Option<i128> {
    if scaled < 0 || scaled % 10_000 != 0 {
        None
    } else {
        Some(scaled / 10_000)
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        (result is Some) == (i128::MIN as int <= quantity as int * rate as int <= i128::MAX as int),
        (result is Some) ==> result->Some_0 as int == quantity as int * rate as int,
    )
)]
pub fn checked_monthly_micros(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate > 0]))]
pub fn positive_rate(rate: i128) -> bool {
    rate > 0
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn spec_same_volume(a: VolumeIdentity<'_>, b: VolumeIdentity<'_>) -> bool {
    a.kind@ == b.kind@ && a.account@ == b.account@ && a.region@ == b.region@ && a.id@ == b.id@
}

pub open spec fn spec_relation_binds(
    stopped_check: bool,
    target: VolumeIdentity<'_>,
    relation: Relation<'_>,
) -> bool {
    match relation {
        Relation::Attachment { instance_account, instance_region, volume_id } => stopped_check
            && instance_account@ == target.account@
            && instance_region@ == target.region@
            && volume_id@ == target.id@,
        Relation::Claim { cluster, namespace, uid, volume_handle } => !stopped_check
            && cluster@.len() > 0
            && namespace@.len() > 0
            && uid@.len() > 0
            && volume_handle@ == target.id@,
    }
}

}

#[cfg(not(inventory_verus))]
macro_rules! kernel_type {
    ($item:item) => {
        $item
    };
}

#[cfg(inventory_verus)]
macro_rules! kernel_type {
    ($item:item) => {
        verus! { $item }
    };
}

kernel_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct VolumeIdentity<'a> {
        pub kind: &'a [u8],
        pub account: &'a [u8],
        pub region: &'a [u8],
        pub id: &'a [u8],
    }
}

kernel_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Relation<'a> {
        Attachment {
            instance_account: &'a [u8],
            instance_region: &'a [u8],
            volume_id: &'a [u8],
        },
        Claim {
            cluster: &'a [u8],
            namespace: &'a [u8],
            uid: &'a [u8],
            volume_handle: &'a [u8],
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left@ == right@),
))]
fn bytes_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len().saturating_sub(index),
    ))]
    while index < left.len() {
        let (Some(left_byte), Some(right_byte)) = (left.get(index), right.get(index)) else {
            return false;
        };
        if *left_byte != *right_byte {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_same_volume(a, b)
))]
pub fn same_volume(a: VolumeIdentity<'_>, b: VolumeIdentity<'_>) -> bool {
    bytes_equal(a.kind, b.kind)
        && bytes_equal(a.account, b.account)
        && bytes_equal(a.region, b.region)
        && bytes_equal(a.id, b.id)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_relation_binds(stopped_check, target, relation)
))]
pub fn relation_binds_target(
    stopped_check: bool,
    target: VolumeIdentity<'_>,
    relation: Relation<'_>,
) -> bool {
    match relation {
        Relation::Attachment {
            instance_account,
            instance_region,
            volume_id,
        } => {
            stopped_check
                && bytes_equal(instance_account, target.account)
                && bytes_equal(instance_region, target.region)
                && bytes_equal(volume_id, target.id)
        }
        Relation::Claim {
            cluster,
            namespace,
            uid,
            volume_handle,
        } => {
            !stopped_check
                && !cluster.is_empty()
                && !namespace.is_empty()
                && !uid.is_empty()
                && bytes_equal(volume_handle, target.id)
        }
    }
}

kernel_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Binding<'a> {
        pub resource: VolumeIdentity<'a>,
        pub subject: &'a [u8],
        pub rule_id: &'a [u8],
        pub rule_version: &'a [u8],
        pub period: u64,
    }
}

kernel_type! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SignalFacts<'a> {
        pub target: VolumeIdentity<'a>,
        pub relation: Relation<'a>,
        pub reference: &'a [u8],
        pub observed_at_ms: u64,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (spec_same_volume(assessment.resource, finding.resource)
        && assessment.subject@ == finding.subject@
        && assessment.rule_id@ == finding.rule_id@
        && assessment.rule_version@ == finding.rule_version@
        && assessment.period == finding.period),
))]
pub fn identity_gate(assessment: Binding<'_>, finding: Binding<'_>) -> bool {
    same_volume(assessment.resource, finding.resource)
        && bytes_equal(assessment.subject, finding.subject)
        && bytes_equal(assessment.rule_id, finding.rule_id)
        && bytes_equal(assessment.rule_version, finding.rule_version)
        && assessment.period == finding.period
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (spec_same_volume(assessment_resource, signal.target)
        && spec_relation_binds(stopped_check, signal.target, signal.relation)
        && finding_reference@ == signal.reference@
        && finding_observed_at_ms == signal.observed_at_ms),
))]
pub fn relation_gate(
    stopped_check: bool,
    assessment_resource: VolumeIdentity<'_>,
    signal: SignalFacts<'_>,
    finding_reference: &[u8],
    finding_observed_at_ms: u64,
) -> bool {
    same_volume(assessment_resource, signal.target)
        && relation_binds_target(stopped_check, signal.target, signal.relation)
        && bytes_equal(finding_reference, signal.reference)
        && finding_observed_at_ms == signal.observed_at_ms
}
