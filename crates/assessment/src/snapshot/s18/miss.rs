//! Snapshot-boundary scope outcomes for miss accounting.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissScopeCompletion {
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissScopeOutcome<'a> {
    pub sweep_id: &'a str,
    pub sequence: u64,
    pub completion: MissScopeCompletion,
}
