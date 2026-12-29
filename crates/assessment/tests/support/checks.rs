macro_rules! check {
    ($condition:expr $(,)?) => {
        if !$condition {
            Err::<(), _>(format!(
                "{}:{}: {}",
                file!(),
                line!(),
                stringify!($condition)
            ))?;
        }
    };
}

#[allow(unused_macros, reason = "Some integration targets require only check!")]
macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                Err::<(), _>(format!(
                    "{}:{}: {} != {} (left {left:?}, right {right:?})",
                    file!(),
                    line!(),
                    stringify!($left),
                    stringify!($right)
                ))?;
            }
            _ => {}
        }
    };
}
