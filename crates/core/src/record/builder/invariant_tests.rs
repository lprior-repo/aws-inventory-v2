use super::{BuildError, RecordBuilder};

const BUILDER_BYTES: usize = 256;
const BUILDER_NODES: usize = 64;
const BUILDER_DEPTH: usize = 8;

fn assert_state<T>(
    result: Result<T, BuildError>,
    expected: &'static str,
) -> Result<(), Box<dyn std::error::Error>> {
    match result {
        Err(BuildError::State(message)) if message == expected => Ok(()),
        Err(BuildError::State(message)) => {
            Err(format!("state error {message}, expected {expected}").into())
        }
        Err(other) => Err(other.into()),
        Ok(_) => Err(format!("expected state error {expected}").into()),
    }
}

#[test]
fn root_rejects_list_and_latches_terminal_failure() -> Result<(), Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    assert_state(builder.begin_list(None), "root must be a map")?;
    assert_state(builder.begin_map(None), "builder is terminally failed")?;
    assert_state(builder.end(), "builder is terminally failed")?;
    assert_state(builder.finish(), "builder is terminally failed")?;
    Ok(())
}

#[test]
fn finish_requires_stored_root_without_open_frames() -> Result<(), Box<dyn std::error::Error>> {
    let fresh = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    assert_state(fresh.finish(), "root map is missing")?;
    let mut open = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    open.begin_map(None)?;
    assert_state(open.finish(), "containers remain open")?;
    Ok(())
}

#[test]
fn closed_root_finishes_once_then_rejects_reuse() -> Result<(), Box<dyn std::error::Error>> {
    let mut roundtrip = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    roundtrip.begin_map(None)?;
    roundtrip.end()?;
    let record = roundtrip.finish()?;
    assert_eq!(record.root().count()?, 0);
    let mut reused = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    reused.begin_map(None)?;
    reused.end()?;
    assert_state(reused.begin_map(None), "root already completed")?;
    assert_state(reused.end(), "builder is terminally failed")?;
    assert_state(reused.finish(), "builder is terminally failed")?;
    let mut reclosed = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    reclosed.begin_map(None)?;
    reclosed.end()?;
    assert_state(reclosed.end(), "no container to close")?;
    Ok(())
}

#[test]
fn invalid_child_keys_latch_failure_even_with_open_frames() -> Result<(), Box<dyn std::error::Error>>
{
    let key = Some(super::KeyRef::Name("items"));
    let mut map = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    map.begin_map(None)?;
    assert_state(map.begin_list(None), "map child requires a key")?;
    assert_state(map.begin_list(key), "builder is terminally failed")?;
    assert_state(map.finish(), "builder is terminally failed")?;
    let mut list = RecordBuilder::new(BUILDER_BYTES, BUILDER_NODES, BUILDER_DEPTH)?;
    list.begin_map(None)?;
    list.begin_list(key)?;
    assert_state(list.begin_map(key), "list child cannot have a key")?;
    assert_state(list.end(), "builder is terminally failed")?;
    assert_state(list.finish(), "builder is terminally failed")
}
