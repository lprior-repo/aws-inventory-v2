use super::{URN, check_equal, check_true};
use inventory_assessment::iac::pulumi_export::{PulumiError, parse_pulumi_export};

const NODE_LIMIT: usize = 1_000_000;
const BYTE_LIMIT: usize = 16 * 1024 * 1024;
const OBJECT_MEMBER_NODES: usize = 2;
const FIXED_EXPORT_NODES: usize = 2 + 7 * OBJECT_MEMBER_NODES;
const CHUNK_NODES: usize = 50_000;
const FULL_CHUNK_VALUES: usize = CHUNK_NODES - 1;
const FULL_CHUNKS: usize = (NODE_LIMIT - FIXED_EXPORT_NODES) / CHUNK_NODES;
const FINAL_CHUNK_VALUES: usize = (NODE_LIMIT - FIXED_EXPORT_NODES) % CHUNK_NODES - 1;
const PREFIX: &[u8] = concat!(
    r#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::aws:s3/bucket:Bucket::b","type":"aws:s3/bucket:Bucket"}],"#,
    r#""metadata":{"padding":["#,
)
.as_bytes();
const SUFFIX: &[u8] = b"]]}}}";
const BUFFER_CAPACITY: usize = PREFIX.len() + 2 * NODE_LIMIT + SUFFIX.len();

#[test]
fn aggregate_json_node_budget_accepts_exact_limit_and_rejects_one_more() -> Result<(), String> {
    let mut bytes = Vec::with_capacity(BUFFER_CAPACITY);
    bytes.extend_from_slice(PREFIX);
    for _ in 0..FULL_CHUNKS {
        append_chunk_values(&mut bytes, FULL_CHUNK_VALUES);
        bytes.extend_from_slice(b"],");
    }
    append_chunk_values(&mut bytes, FINAL_CHUNK_VALUES);
    let last_value_end = bytes.len();
    bytes.extend_from_slice(SUFFIX);

    let export = parse_pulumi_export(&bytes).map_err(|error| error.to_string())?;
    check_equal(
        export.stack().map(|stack| stack.as_str()),
        Some("dev::proj"),
    )?;
    check_true(
        export.declarations().map(|row| row.urn().key()).eq([URN]),
        "expected exactly the fixture URN at the node limit",
    )?;

    bytes.truncate(last_value_end);
    bytes.extend_from_slice(b",0");
    bytes.extend_from_slice(SUFFIX);
    check_true(
        bytes.len() < BYTE_LIMIT,
        "fixture must stay below the export byte limit",
    )?;
    check_equal(
        parse_pulumi_export(&bytes),
        Err(PulumiError::ExportTooComplex),
    )
}

fn append_chunk_values(bytes: &mut Vec<u8>, count: usize) {
    bytes.extend_from_slice(b"[0");
    for _ in 1..count {
        bytes.extend_from_slice(b",0");
    }
}
