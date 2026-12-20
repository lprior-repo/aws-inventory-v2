macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other("test condition failed").into());
        }
    };
    ($condition:expr, $message:literal $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other($message).into());
        }
    };
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            return Err(std::io::Error::other(format!($($message)+)).into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                return Err(std::io::Error::other(format!(
                    "test equality failed: left={left:?}, right={right:?}"
                ))
                .into());
            }
            _ => {}
        }
    };
    ($left:expr, $right:expr, $message:literal $(,)?) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                return Err(std::io::Error::other(format!(
                    "{}: left={left:?}, right={right:?}",
                    $message
                ))
                .into());
            }
            _ => {}
        }
    };
    ($left:expr, $right:expr, $($message:tt)+) => {
        match (&$left, &$right) {
            (left, right) if left != right => {
                return Err(std::io::Error::other(format!(
                    "{}: left={left:?}, right={right:?}",
                    format_args!($($message)+)
                ))
                .into());
            }
            _ => {}
        }
    };
}

#[path = "aiu03/consumer.rs"]
mod consumer;
#[path = "aiu03/engine.rs"]
mod engine;
#[path = "aiu03/fixtures.rs"]
mod fixtures;
