use super::*;

#[test]
fn census_identity_matches_only_all_four_canonical_components() {
    let identity = ("123456789012", "us-east-1", EC2_KIND, "cr-1");
    assert!(decision::census_identity_matches(identity, identity));
    assert!(!decision::census_identity_matches(
        identity,
        ("123456789013", "us-east-1", EC2_KIND, "cr-1"),
    ));
    assert!(!decision::census_identity_matches(
        identity,
        ("123456789012", "us-west-2", EC2_KIND, "cr-1"),
    ));
    assert!(!decision::census_identity_matches(
        identity,
        ("123456789012", "us-east-1", "AWS::EC2::Instance", "cr-1"),
    ));
    assert!(!decision::census_identity_matches(
        identity,
        ("123456789012", "us-east-1", EC2_KIND, "cr-2"),
    ));
    assert!(!decision::census_identity_matches(
        ("123456789012", "us-east-1", EC2_KIND, "cr-1"),
        ("123456789012", "us-east-1", "AWS::EC2::CapacityReservatioN", "cr-1"),
    ));
}
