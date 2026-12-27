macro_rules! operation_rows {
    ($($service:literal => {
        $($namespace:ident :: $resource:ident => [$($operation:ident),+]),+ $(,)?
    },)+) => {
        &[$($($(
            $crate::kind_map::source::operation(
                $service,
                stringify!($operation),
                concat!("AWS::", stringify!($namespace), "::", stringify!($resource)),
            ),
        )+)+)+]
    };
}

pub(super) use operation_rows;
