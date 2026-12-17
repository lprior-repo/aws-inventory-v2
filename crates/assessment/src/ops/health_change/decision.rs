#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64) -> bool[start <= end]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (start <= end),
))]
pub fn interval_is_ordered(start: i64, end: i64) -> bool {
    start <= end
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Change<A, S, R, T, I> {
    pub arn: A,
    pub source: A,
    pub status: S,
    pub region: R,
    pub targets: T,
    pub start: I,
    pub end: Option<I>,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (start, end) {
        (Err(error), _) => Err(error),
        (Ok(_), Some(Err(error))) => Err(error),
        (Ok(first), Some(Ok(last))) => Ok(Change {
            arn, source, status, region, targets, start: first, end: Some(last),
        }),
        (Ok(first), None) => Ok(Change {
            arn, source, status, region, targets, start: first, end: None,
        }),
    },
))]
pub fn retain<A, S, R, T, I, E>(
    arn: A,
    source: A,
    status: S,
    region: R,
    targets: T,
    start: Result<I, E>,
    end: Option<Result<I, E>>,
) -> Result<Change<A, S, R, T, I>, E> {
    Ok(Change {
        arn,
        source,
        status,
        region,
        targets,
        start: start?,
        end: match end {
            Some(parsed) => Some(parsed?),
            None => None,
        },
    })
}

#[cfg(kani)]
mod verification {
    use super::interval_is_ordered;

    #[kani::proof]
    fn ordered_interval_accepts_equal_bounds() {
        let timestamp: i64 = kani::any();
        kani::cover!(timestamp == 0, "epoch timestamp reachable");
        assert!(interval_is_ordered(timestamp, timestamp));
    }

    #[kani::proof]
    fn ordered_interval_rejects_reversed_bounds() {
        let start: i64 = kani::any();
        let end: i64 = kani::any();
        kani::assume(start > end);
        kani::cover!(start == 1 && end == 0, "adjacent reversed bounds reachable");
        assert!(!interval_is_ordered(start, end));
    }
}
