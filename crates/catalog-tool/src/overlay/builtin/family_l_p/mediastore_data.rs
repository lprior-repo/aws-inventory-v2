use crate::classes::DenyReason;

define_overlay! { "mediastore-data";
    deny(DenyReason::Mutating) => [DeleteObject, PutObject],
    deny(DenyReason::Content) => [DescribeObject, GetObject, ListItems],
}
