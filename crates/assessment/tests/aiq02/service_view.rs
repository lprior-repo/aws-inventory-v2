use super::{TestResult, aws_scope, catalog, project_direct};
use inventory_assessment::query::q01::{self, KindState};
use inventory_assessment::query::q02::{ProjectionError, ProjectionStatus, ServiceKind};
use inventory_core::record::{FieldId, KeyRef, RecordBuilder, ValueRef};

type Result<T = ()> = TestResult<T>;

#[test]
fn direct_projection_rejects_mismatched_identity_and_malformed_values_then_recovers() -> Result {
    let catalog = catalog()?;
    let identity = q01::ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: KindState::Known("AWS::EC2::Instance"),
        id: "i-expected",
    };
    let mismatched = super::ec2_record(&catalog, "i-other", "t3.micro", "running", None)?;
    assert_eq!(
        project_direct(
            ServiceKind::Ec2Instance,
            identity,
            aws_scope(),
            mismatched.as_bytes(),
            &catalog
        ),
        Err(ProjectionError::KindMismatch),
    );

    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(FieldId::new(13214)?)),
        ValueRef::Text("i-expected"),
    )?;
    builder.scalar(Some(KeyRef::Field(FieldId::new(13296)?)), ValueRef::Int(42))?;
    builder.end()?;
    let malformed = builder.finish()?;
    assert_eq!(
        project_direct(
            ServiceKind::Ec2Instance,
            identity,
            aws_scope(),
            malformed.as_bytes(),
            &catalog
        ),
        Err(ProjectionError::MalformedRecord),
    );

    let recovered = super::ec2_record(&catalog, "i-expected", "t3.micro", "running", None)?;
    let row = project_direct(
        ServiceKind::Ec2Instance,
        identity,
        aws_scope(),
        recovered.as_bytes(),
        &catalog,
    )?;
    assert_eq!(row.status, ProjectionStatus::Projected);
    assert_eq!(
        row.field("id").and_then(|field| field.as_text()),
        Some("i-expected")
    );
    assert_eq!(
        row.field("type").and_then(|field| field.as_text()),
        Some("t3.micro")
    );
    assert_eq!(
        row.field("state").and_then(|field| field.as_text()),
        Some("running")
    );
    Ok(())
}
