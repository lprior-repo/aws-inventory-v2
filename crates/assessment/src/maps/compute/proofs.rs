use super::decision::{
    ATTACHMENT_RELATION, DEPENDENCY_RELATION, INSTANCE_KIND, VOLUME_KIND,
    attachment_kinds_compatible, is_compute_attachment_claim, is_compute_relation,
    is_compute_resource_kind, same_scope,
};

#[kani::proof]
fn only_instance_and_volume_are_compute_resources() {
    assert!(is_compute_resource_kind(INSTANCE_KIND));
    assert!(is_compute_resource_kind(VOLUME_KIND));
    assert!(!is_compute_resource_kind("aws::ec2::subnet"));
    kani::cover!(
        is_compute_resource_kind(INSTANCE_KIND),
        "instance is retained"
    );
    kani::cover!(is_compute_resource_kind(VOLUME_KIND), "volume is retained");
    kani::cover!(
        !is_compute_resource_kind("aws::ec2::subnet"),
        "unrelated kind is excluded"
    );
}

#[kani::proof]
fn only_explicit_compute_relations_are_selected() {
    assert!(is_compute_relation(ATTACHMENT_RELATION));
    assert!(is_compute_relation(DEPENDENCY_RELATION));
    assert!(!is_compute_relation("references"));
}

#[kani::proof]
fn attachment_selection_requires_relation_and_compatible_endpoints() {
    assert!(is_compute_attachment_claim(
        ATTACHMENT_RELATION,
        INSTANCE_KIND,
        VOLUME_KIND
    ));
    assert!(!is_compute_attachment_claim(
        "references",
        INSTANCE_KIND,
        VOLUME_KIND
    ));
    assert!(!is_compute_attachment_claim(
        ATTACHMENT_RELATION,
        VOLUME_KIND,
        INSTANCE_KIND
    ));
    assert!(!is_compute_attachment_claim(
        ATTACHMENT_RELATION,
        INSTANCE_KIND,
        "aws::ec2::subnet"
    ));
    kani::cover!(
        is_compute_attachment_claim(ATTACHMENT_RELATION, INSTANCE_KIND, VOLUME_KIND),
        "accepted typed claim"
    );
    kani::cover!(
        !is_compute_attachment_claim(ATTACHMENT_RELATION, INSTANCE_KIND, "aws::ec2::subnet"),
        "wrong candidate kind rejected"
    );
}

#[kani::proof]
fn attachments_require_instance_volume_and_matching_scope() {
    assert!(attachment_kinds_compatible(INSTANCE_KIND, VOLUME_KIND));
    assert!(!attachment_kinds_compatible(VOLUME_KIND, INSTANCE_KIND));
    assert!(same_scope(
        "123456789012",
        "us-east-1",
        "123456789012",
        "us-east-1"
    ));
    assert!(!same_scope(
        "123456789012",
        "us-east-1",
        "210987654321",
        "us-east-1"
    ));
    assert!(!same_scope(
        "123456789012",
        "us-east-1",
        "123456789012",
        "us-west-2"
    ));
}
