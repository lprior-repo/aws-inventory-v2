/// Whether the saturating sum of the two byte lengths exceeds `cap`.
pub(crate) fn exceeds(used: usize, next: usize, cap: usize) -> bool {
    used.saturating_add(next) > cap
}
