use super::*;

#[test]
fn snapshot_reader_binds_equal_time_dedicated_precedence_to_sweep_identity() -> TestResult {
    let resource = resource()?;
    let listing_file = snapshot_file(
        &resource,
        TagSource::Inline,
        100,
        "sweep-current",
        &[("team", "listing")],
    )?;
    let same_sweep_file = snapshot_file(
        &resource,
        TagSource::Dedicated,
        100,
        "sweep-current",
        &[("team", "same-sweep")],
    )?;
    let old_sweep_file = snapshot_file(
        &resource,
        TagSource::Dedicated,
        100,
        "sweep-previous",
        &[("team", "old-sweep")],
    )?;
    let earlier_same_sweep_file = snapshot_file(
        &resource,
        TagSource::Dedicated,
        99,
        "sweep-current",
        &[("team", "earlier-same-sweep")],
    )?;
    let fresh_sweep_file = snapshot_file(
        &resource,
        TagSource::Dedicated,
        101,
        "sweep-previous",
        &[("team", "newer-time")],
    )?;
    let listing_snapshot = read_snapshot(&listing_file)?;
    let listing = sweep_history(&listing_snapshot)?;

    let same_sweep_snapshot = read_snapshot(&same_sweep_file)?;
    let same_sweep = sweep_history(&same_sweep_snapshot)?;
    let same_sweep_result = listing_snapshot
        .reconcile_tag_histories(&listing, Some(&same_sweep))?;
    assert_published(
        &same_sweep_result,
        &resource,
        TagSource::Dedicated,
        &[("team", "same-sweep")],
    )?;
    let earlier_same_sweep_snapshot = read_snapshot(&earlier_same_sweep_file)?;
    let earlier_same_sweep = sweep_history(&earlier_same_sweep_snapshot)?;
    let earlier_result = listing_snapshot
        .reconcile_tag_histories(&listing, Some(&earlier_same_sweep))?;
    assert_published(
        &earlier_result,
        &resource,
        TagSource::Dedicated,
        &[("team", "earlier-same-sweep")],
    )?;

    let old_sweep_snapshot = read_snapshot(&old_sweep_file)?;
    let old_sweep = sweep_history(&old_sweep_snapshot)?;
    let stale_result = listing_snapshot.reconcile_tag_histories(&listing, Some(&old_sweep))?;
    assert_published(
        &stale_result,
        &resource,
        TagSource::Inline,
        &[("team", "listing")],
    )?;

    let fresh_sweep_snapshot = read_snapshot(&fresh_sweep_file)?;
    let fresh_sweep = sweep_history(&fresh_sweep_snapshot)?;
    let fresh_result = listing_snapshot.reconcile_tag_histories(&listing, Some(&fresh_sweep))?;
    assert_published(
        &fresh_result,
        &resource,
        TagSource::Dedicated,
        &[("team", "newer-time")],
    )?;

    let empty_file = snapshot_file(
        &resource,
        TagSource::Dedicated,
        100,
        "sweep-current",
        &[],
    )?;
    let empty_snapshot = read_snapshot(&empty_file)?;
    let empty = sweep_history(&empty_snapshot)?;
    let empty_result = listing_snapshot.reconcile_tag_histories(&listing, Some(&empty))?;
    assert_published(&empty_result, &resource, TagSource::Dedicated, &[])
}
