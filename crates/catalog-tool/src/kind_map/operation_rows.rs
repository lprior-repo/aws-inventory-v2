macro_rules! operation_rows {
    ($($service:literal => {$($operation:literal => $kind:literal,)+},)+) => {
        &[$($(
            $crate::kind_map::source::operation($service, $operation, $kind),
        )+)+]
    };
    ($($service:literal => $operation:literal => $kind:literal,)+) => {
        &[$($crate::kind_map::source::operation($service, $operation, $kind),)+]
    };
}

pub(super) use operation_rows;
