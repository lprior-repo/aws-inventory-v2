use super::{EncodeError, WireError, bucket_path, path};

#[test]
fn bucket_path_rejects_special_and_empty_buckets() -> Result<(), Box<dyn std::error::Error>> {
    let rejected = [
        "",
        "arn:aws:s3:us-east-1:123456789012:accesspoint/ap",
        "abc--x-s3",
        "abc--op-s3",
        "abc--table-s3",
    ];
    for bucket in rejected {
        assert!(
            matches!(bucket_path("/", bucket), Err(EncodeError::Wire(WireError::BucketAddressing { bucket: rejected_name })) if rejected_name.as_ref() == bucket)
        );
    }
    assert_eq!(bucket_path("/", "abc--x-s3-east")?, "/abc--x-s3-east");
    Ok(())
}

#[test]
fn bucket_path_appends_bucket_after_stripped_base() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        ("", "abc", "/abc"),
        ("/", "abc", "/abc"),
        ("/base", "abc", "/base/abc"),
        ("/base/", "abc", "/base/abc"),
        ("/base/", "a/b %é", "/base/a%2Fb%20%25%C3%A9"),
    ];
    for (base, bucket, expected) in cases {
        assert_eq!(bucket_path(base, bucket)?, expected);
    }
    Ok(())
}

#[test]
fn path_composes_base_bucket_and_target() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(path("/", None, "/k".to_string())?, "/k");
    assert_eq!(path("", None, "/k".to_string())?, "/k");
    assert_eq!(path("/base/", None, "/k".to_string())?, "/base/k");
    assert_eq!(path("/", Some("abc"), "/k".to_string())?, "/abc/k");
    assert_eq!(
        path("/base/", Some("a/b"), "/k%20v?x=1".into())?,
        "/base/a%2Fb/k%20v?x=1"
    );
    assert!(
        matches!(path("/", Some("abc--x-s3"), "/k".to_string()), Err(EncodeError::Wire(WireError::BucketAddressing { bucket })) if bucket.as_ref() == "abc--x-s3")
    );
    Ok(())
}
