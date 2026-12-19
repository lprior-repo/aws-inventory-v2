#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! compute_constants {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

compute_constants! {
    pub const INSTANCE_KIND: &str = "aws::ec2::instance";
    pub const VOLUME_KIND: &str = "aws::ec2::volume";
    pub const ATTACHMENT_RELATION: &str = "attached-to";
    pub const DEPENDENCY_RELATION: &str = "depends-on";
    pub const CANONICAL_INSTANCE_KIND: &str = "AWS::EC2::Instance";
    pub const CANONICAL_VOLUME_KIND: &str = "AWS::EC2::Volume";
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compute_kind_spec(kind),
))]
pub(crate) fn is_compute_resource_kind(kind: &str) -> bool {
    let instance = kind == INSTANCE_KIND || kind == CANONICAL_INSTANCE_KIND;
    let volume = kind == VOLUME_KIND || kind == CANONICAL_VOLUME_KIND;
    compute_kind_from_facts(instance, volume)
}

#[cfg_attr(flux, flux::sig(fn(instance: bool, volume: bool) -> bool[instance || volume]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (instance || volume)))]
fn compute_kind_from_facts(instance: bool, volume: bool) -> bool {
    instance || volume
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compute_relation_spec(relation),
))]
pub(crate) fn is_compute_relation(relation: &str) -> bool {
    let attachment = relation == ATTACHMENT_RELATION;
    let dependency = relation == DEPENDENCY_RELATION;
    compute_relation_from_facts(attachment, dependency)
}

#[cfg_attr(flux, flux::sig(fn(attachment: bool, dependency: bool) -> bool[attachment || dependency]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (attachment || dependency)))]
fn compute_relation_from_facts(attachment: bool, dependency: bool) -> bool {
    attachment || dependency
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(compatible => ensures
    compatible == attachment_kinds_compatible_spec(source_kind, target_kind),
))]
pub(crate) fn attachment_kinds_compatible(source_kind: &str, target_kind: &str) -> bool {
    let source_instance = source_kind == INSTANCE_KIND;
    let target_volume = target_kind == VOLUME_KIND;
    let canonical_source = source_kind == CANONICAL_INSTANCE_KIND;
    let canonical_target = target_kind == CANONICAL_VOLUME_KIND;
    attachment_kinds_from_facts(
        source_instance,
        target_volume,
        canonical_source,
        canonical_target,
    )
}

#[cfg_attr(flux, flux::sig(fn(source_instance: bool, target_volume: bool, canonical_source: bool, canonical_target: bool) -> bool[(source_instance && target_volume) || (canonical_source && canonical_target)]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((source_instance && target_volume) || (canonical_source && canonical_target)),
))]
fn attachment_kinds_from_facts(
    source_instance: bool,
    target_volume: bool,
    canonical_source: bool,
    canonical_target: bool,
) -> bool {
    (source_instance && target_volume) || (canonical_source && canonical_target)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == compute_attachment_claim_spec(relation, source_kind, target_kind),
))]
pub(crate) fn is_compute_attachment_claim(
    relation: &str,
    source_kind: &str,
    target_kind: &str,
) -> bool {
    let attachment = relation == ATTACHMENT_RELATION;
    let endpoints_compatible = attachment_kinds_compatible(source_kind, target_kind);
    compute_attachment_from_facts(attachment, endpoints_compatible)
}

#[cfg_attr(flux, flux::sig(fn(attachment: bool, endpoints_compatible: bool) -> bool[attachment && endpoints_compatible]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (attachment && endpoints_compatible),
))]
fn compute_attachment_from_facts(attachment: bool, endpoints_compatible: bool) -> bool {
    attachment && endpoints_compatible
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(same => ensures
    same == same_scope_spec(source_account, source_region, target_account, target_region),
))]
pub(crate) fn same_scope(
    source_account: &str,
    source_region: &str,
    target_account: &str,
    target_region: &str,
) -> bool {
    let same_account = source_account == target_account;
    let same_region = source_region == target_region;
    same_scope_from_facts(same_account, same_region)
}

#[cfg_attr(flux, flux::sig(fn(same_account: bool, same_region: bool) -> bool[same_account && same_region]))]
#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (same_account && same_region)))]
fn same_scope_from_facts(same_account: bool, same_region: bool) -> bool {
    same_account && same_region
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn compute_kind_spec(kind: &str) -> bool {
        kind@ == "aws::ec2::instance"@ || kind@ == "aws::ec2::volume"@
            || kind@ == "AWS::EC2::Instance"@ || kind@ == "AWS::EC2::Volume"@
    }
    pub open spec fn compute_relation_spec(relation: &str) -> bool {
        relation@ == "attached-to"@ || relation@ == "depends-on"@
    }
    pub open spec fn attachment_kinds_compatible_spec(source_kind: &str, target_kind: &str) -> bool {
        (source_kind@ == "aws::ec2::instance"@ && target_kind@ == "aws::ec2::volume"@)
            || (source_kind@ == "AWS::EC2::Instance"@ && target_kind@ == "AWS::EC2::Volume"@)
    }
    pub open spec fn compute_attachment_claim_spec(
        relation: &str,
        source_kind: &str,
        target_kind: &str,
    ) -> bool {
        relation@ == "attached-to"@ && attachment_kinds_compatible_spec(source_kind, target_kind)
    }
    pub open spec fn same_scope_spec(
        source_account: &str,
        source_region: &str,
        target_account: &str,
        target_region: &str,
    ) -> bool {
        source_account@ == target_account@ && source_region@ == target_region@
    }
    proof fn only_compute_kind_spec_accepts_instance_and_volume() {
        assert(compute_kind_spec("aws::ec2::instance"));
        assert(compute_kind_spec("aws::ec2::volume"));
        assert(compute_kind_spec("AWS::EC2::Instance"));
        assert(compute_kind_spec("AWS::EC2::Volume"));
        assert(!compute_kind_spec("aws::ec2::subnet"));
        assert(!compute_kind_spec("AWS::EC2::Subnet"));
    }

    proof fn only_configured_relation_spec_accepts_compute_relations() {
        assert(compute_relation_spec("attached-to"));
        assert(compute_relation_spec("depends-on"));
        assert(!compute_relation_spec("references"));
        assert(!compute_relation_spec("attaches"));
    }

    proof fn attachment_spec_is_instance_to_volume() {
        assert(attachment_kinds_compatible_spec("aws::ec2::instance", "aws::ec2::volume"));
        assert(!attachment_kinds_compatible_spec("aws::ec2::volume", "aws::ec2::instance"));
        assert(compute_attachment_claim_spec("attached-to", "aws::ec2::instance", "aws::ec2::volume"));
        assert(!compute_attachment_claim_spec("attached-to", "aws::ec2::volume", "aws::ec2::instance"));
        assert(!compute_attachment_claim_spec("attached-to", "aws::ec2::instance", "aws::ec2::subnet"));
        assert(!compute_attachment_claim_spec("references", "aws::ec2::instance", "aws::ec2::volume"));
        assert(!attachment_kinds_compatible_spec("aws::ec2::instance", "aws::ec2::instance"));
        assert(attachment_kinds_compatible_spec("AWS::EC2::Instance", "AWS::EC2::Volume"));
        assert(!attachment_kinds_compatible_spec("AWS::EC2::Volume", "AWS::EC2::Instance"));
    }

    proof fn scope_spec_compares_account_and_region() {
        assert(same_scope_spec("123456789012", "us-east-1", "123456789012", "us-east-1"));
        assert(!same_scope_spec("123456789012", "us-east-1", "210987654321", "us-east-1"));
        assert(!same_scope_spec("123456789012", "us-east-1", "123456789012", "us-west-2"));
    }
}
