use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteKey",
            deferred_missing_binding(
                &["KvsARN", "Key", "IfMatch"],
                "Deletes the key value pair specified by the key.",
            ),
        ),
        (
            "DescribeKeyValueStore",
            deferred_missing_binding(
                &["KvsARN"],
                "Returns metadata information about Key Value Store.",
            ),
        ),
        (
            "GetKey",
            deferred_missing_binding(&["KvsARN", "Key"], "Returns a key value pair."),
        ),
        ("ListKeys", denied(DenyReason::Content)),
        (
            "PutKey",
            deferred_missing_binding(
                &["Key", "Value", "KvsARN", "IfMatch"],
                "Creates a new key value pair or replaces the value of an existing key.",
            ),
        ),
        (
            "UpdateKeys",
            deferred_missing_binding(
                &["KvsARN", "IfMatch"],
                "Puts or Deletes multiple key value pairs in a single, all-or-nothing operation.",
            ),
        ),
    ])
}
