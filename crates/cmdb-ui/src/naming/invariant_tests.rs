use super::counted;
use super::items;
use super::short_name;
use super::write_friendly_kind;

fn kind(value: &str) -> String {
    let mut out = String::from("stale label");
    write_friendly_kind(value, &mut out);
    out
}

#[test]
fn arn_tail_boundaries_and_malformed_arns() {
    for (arn, expected) in [
        ("arn:aws:ec2:us-east-1:123:instance/i-123:42", "i-123"),
        ("arn:aws:lambda:us-east-1:123:function:myFunc:1", "myFunc"),
        ("arn:aws:lambda:us-east-1:123:function:myFunc:1a", "1a"),
        (
            "arn:aws:cloudwatch:us-east-1:123:alarm:db/read:42",
            "db/read:42",
        ),
        ("arn:aws:s3:::bucket/path///:*", "path"),
        ("arn:aws:s3:::bucket:*", "bucket"),
        ("arn:aws:s3:::bucket/", "bucket"),
        ("arn:aws:cloudwatch:us-east-1:123:alarm:", "alarm"),
        ("arn:aws", "arn:aws"),
        ("arn:aws:ec2", "arn:aws:ec2"),
    ] {
        assert_eq!(short_name("", arn), expected, "{arn}");
    }
}

#[test]
fn friendly_kind_prefix_and_word_boundaries() {
    for (value, expected) in [
        ("AWS::ApiOnly::", ""),
        ("AWS::ApiOnly::S3::HTTPServerID", "S3 · HTTP server ID"),
        ("AWS::S3::CaféBucket", "S3 · CaféBucket"),
        ("AWS::EC2::InstanceType", "EC2 · Instance type"),
        ("EC2Instance", "EC2 instance"),
        ("PlainWord", "Plain word"),
        ("AWS::EC2::Instance", "EC2 · Instance"),
    ] {
        assert_eq!(kind(value), expected, "{value:?}");
    }
}

#[test]
fn counted_singular_plural_boundary() {
    assert_eq!(counted(0, "one", "many"), "0 many");
    assert_eq!(counted(1, "one", "many"), "1 one");
    assert_eq!(counted(2, "one", "many"), "2 many");
    assert_eq!(items(1, "one", "many"), "1 one");
    assert_eq!(items(0, "one", "many"), "0 many");
    assert_eq!(
        items(usize::MAX, "one", "many"),
        match usize::BITS {
            16 => "65,535 many",
            32 => "4,294,967,295 many",
            _ => "18,446,744,073,709,551,615 many",
        }
    );
}
