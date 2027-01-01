pub const DEFAULT_JOBS: usize = 2;

const MAX_JOBS: usize = 8;

#[must_use]
pub fn valid_jobs(jobs: usize) -> bool {
    (1..=MAX_JOBS).contains(&jobs)
}

#[test]
fn jobs_are_bounded_to_one_through_eight() {
    assert!(!valid_jobs(0));
    assert!((1..=8).all(valid_jobs));
    assert!(!valid_jobs(9));
}
