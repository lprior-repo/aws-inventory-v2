// Propagate mismatches so the caller can still drain workers and clean up
// the test database. Evaluate each operand once and borrow non-Copy inputs.
macro_rules! check {
    ($condition:expr $(,)?) => {
        check!($condition, "check failed: {}", stringify!($condition))
    };
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            Err::<(), _>(format!("{}:{}: {}", file!(), line!(), format_args!($($message)+)))?;
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        check_eq!($left, $right, "{} != {}", stringify!($left), stringify!($right))
    };
    ($left:expr, $right:expr, $($message:tt)+) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                check!(false, "{} (left {left:?}, right {right:?})", format_args!($($message)+));
            }
            _ => {}
        }
    };
}
