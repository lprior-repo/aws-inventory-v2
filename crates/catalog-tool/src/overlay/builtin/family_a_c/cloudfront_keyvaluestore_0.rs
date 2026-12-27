use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![("ListKeys", denied(DenyReason::Content))])
}

reviewed_deferrals! {
    "DeleteKey" => Requires(&["KvsARN", "Key", "IfMatch"], "Deletes the key value pair specified by the key."),
    "DescribeKeyValueStore" => Requires(&["KvsARN"], "Returns metadata information about Key Value Store."),
    "GetKey" => Requires(&["KvsARN", "Key"], "Returns a key value pair."),
    "PutKey" => Requires(&["Key", "Value", "KvsARN", "IfMatch"], "Creates a new key value pair or replaces the value of an existing key."),
    "UpdateKeys" => Requires(&["KvsARN", "IfMatch"], "Puts or Deletes multiple key value pairs in a single, all-or-nothing operation."),
}
