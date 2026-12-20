#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/maps/vpc/decision_core.rs"]
mod decision_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn main() {
    proof {
        decision_core::projection_admission_sound();
        decision_core::reveal_relation_code_literals();
        decision_core::reveal_resource_code_literals();
        reveal_strlit("AWS::EC2::Instance");
        reveal_strlit("AWS::IAM::Role");
        reveal_strlit("AWS::S3::AccessPoint");
        reveal_strlit("AWS::MSK::VpcConnection");
        reveal_strlit("AWS::RDS::DBSnapshot");
        reveal_strlit("invented");
        assert(decision_core::relation_code_spec("IN_VPC") == 1);
        assert(decision_core::relation_code_spec("invented") == 0);
        assert(decision_core::resource_code_spec("AWS::EC2::Subnet") == 11);
        assert(decision_core::resource_code_spec("AWS::EC2::VPC") == 29);
    }
    let subnet_membership = decision_core::relation_admitted(
        "IN_VPC",
        "AWS::EC2::Subnet",
        "AWS::EC2::VPC",
    );
    assert(subnet_membership);
    let security_group_membership = decision_core::relation_admitted(
        "IN_VPC",
        "AWS::EC2::SecurityGroup",
        "AWS::EC2::VPC",
    );
    assert(security_group_membership);
    let recognized_relation = decision_core::relation_code("IN_VPC");
    assert(recognized_relation == 1);
    let unknown_relation = decision_core::relation_code("invented");
    assert(unknown_relation == 0);
    let recognized_resource = decision_core::resource_code("AWS::EC2::NetworkInterface");
    assert(recognized_resource == 7);
    let unsupported_resource = decision_core::resource_code("AWS::EC2::Instance");
    assert(unsupported_resource == 0);
    let unknown_resource = decision_core::resource_code("invented");
    assert(unknown_resource == 0);
    let interface_attachment = decision_core::relation_admitted(
        "IN_SUBNET",
        "AWS::EC2::NetworkInterface",
        "AWS::EC2::Subnet",
    );
    assert(interface_attachment);
    let unsupported = decision_core::relation_admitted("IN_VPC", "AWS::IAM::Role", "AWS::EC2::VPC");
    assert(!unsupported);
    let unsupported_instance = decision_core::relation_admitted(
        "IN_VPC",
        "AWS::EC2::Instance",
        "AWS::EC2::VPC",
    );
    assert(!unsupported_instance);
    let unsupported_access_point = decision_core::relation_admitted(
        "IN_VPC",
        "AWS::S3::AccessPoint",
        "AWS::EC2::VPC",
    );
    assert(!unsupported_access_point);
    let unsupported_vpc_connection = decision_core::relation_admitted(
        "IN_VPC",
        "AWS::MSK::VpcConnection",
        "AWS::EC2::VPC",
    );
    assert(!unsupported_vpc_connection);
    let unsupported_snapshot = decision_core::relation_admitted(
        "IN_VPC",
        "AWS::RDS::DBSnapshot",
        "AWS::EC2::VPC",
    );
    assert(!unsupported_snapshot);
    let subnet_edge = decision_core::edge_admitted(true, true, subnet_membership, false);
    assert(subnet_edge);
    let cross_vpc = decision_core::edge_admitted(true, true, subnet_membership, true);
    assert(!cross_vpc);
    let accepted_projection = decision_core::projection_admitted(true, true, true, true, false);
    assert(accepted_projection);
    let unrecorded_projection = decision_core::projection_admitted(false, true, true, true, false);
    assert(!unrecorded_projection);
    let evidence_free_projection = decision_core::projection_admitted(
        true,
        true,
        false,
        false,
        false,
    );
    assert(!evidence_free_projection);
    let no_route_rows = decision_core::classify_route_coverage(false);
    assert(no_route_rows == decision_core::RouteCoverageDecision::Unobserved);
    let observed_route_rows = decision_core::classify_route_coverage(true);
    assert(observed_route_rows == decision_core::RouteCoverageDecision::Partial);
    let empty_vpc_is_observed = decision_core::is_vpc_kind("AWS::EC2::VPC");
    assert(empty_vpc_is_observed);
}

} // verus!
#[cfg(not(inventory_verus))]
fn main() {}
