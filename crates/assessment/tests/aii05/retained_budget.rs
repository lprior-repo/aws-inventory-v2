use inventory_assessment::iac::terraform_coverage::MAX_STATE_BYTES;
use inventory_assessment::iac::terraform_state::{TfStateError, parse_tf_state};
use serde_json::{Value, json};

const INSTANCE_COUNT: usize = 8_192;
const MAX_ID_BYTES: usize = 1_024;

fn decimal_index_digits(mut index: usize) -> usize {
    let mut digits = 1;
    while index >= 10 {
        index /= 10;
        digits += 1;
    }
    digits
}

fn aggregate_budget_fixture() -> Result<(Value, usize), String> {
    let module = format!(
        "module.{}.module.{}.module.{}.module.{}",
        "a".repeat(256),
        "b".repeat(256),
        "c".repeat(256),
        "d".repeat(225),
    );
    let base_address_length = module.len() + 1 + "aws_item".len() + 1 + "bucket".len();
    let fixed_identity_bytes = (0..INSTANCE_COUNT)
        .try_fold(1_usize, |total, index| {
            total
                .checked_add(base_address_length)?
                .checked_add(decimal_index_digits(index) + 2)?
                .checked_add("hashicorp/aws".len())?
                .checked_add("aws_item".len())
        })
        .ok_or_else(|| "fixed identity metadata overflowed".to_owned())?;
    let id_bytes = MAX_STATE_BYTES
        .checked_sub(fixed_identity_bytes)
        .ok_or_else(|| "fixed identity metadata exceeds the fixture budget".to_owned())?;
    let base_id_length = id_bytes / INSTANCE_COUNT;
    let longer_ids = id_bytes % INSTANCE_COUNT;
    if base_id_length + (if longer_ids > 0 { 1 } else { 0 }) > MAX_ID_BYTES {
        return Err("fixture ID length exceeds the parser limit".to_owned());
    }

    let instances = (0..INSTANCE_COUNT)
        .map(|index| {
            let id_length = base_id_length + (if index < longer_ids { 1 } else { 0 });
            json!({
                "index_key": index,
                "id": "i".repeat(id_length),
            })
        })
        .collect::<Vec<_>>();
    let expected_retained_identity_bytes = fixed_identity_bytes
        .checked_add(id_bytes)
        .ok_or_else(|| "expected retained identity byte count overflowed".to_owned())?;
    Ok((
        json!({
            "version": 4,
            "serial": 1,
            "lineage": "L",
            "resources": [{
                "mode": "managed",
                "type": "aws_item",
                "name": "bucket",
                "module": module,
                "provider": "hashicorp/aws",
                "instances": instances,
            }],
        }),
        expected_retained_identity_bytes,
    ))
}

#[test]
fn aggregate_retained_identity_budget_accepts_exact_limit_and_rejects_one_over()
-> Result<(), String> {
    let (mut fixture, expected_retained_identity_bytes) = aggregate_budget_fixture()?;
    if expected_retained_identity_bytes != MAX_STATE_BYTES {
        return Err("fixture does not land exactly on the aggregate budget".to_owned());
    }
    let bytes = serde_json::to_vec(&fixture).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_STATE_BYTES {
        return Err("exact-budget fixture exceeds the input byte limit".to_owned());
    }
    let state =
        parse_tf_state(&bytes).map_err(|error| format!("exact budget rejected: {error:?}"))?;
    if state.resources().len() != INSTANCE_COUNT {
        return Err("exact-budget parse did not retain every instance".to_owned());
    }
    if state
        .resources()
        .first()
        .and_then(|resource| resource.id().map(String::as_str))
        .is_none()
        || state
            .resources()
            .last()
            .and_then(|resource| resource.id().map(String::as_str))
            .is_none()
    {
        return Err("exact-budget parse lost an instance identity".to_owned());
    }

    let last_id = fixture
        .get_mut("resources")
        .and_then(Value::as_array_mut)
        .and_then(|resources| resources.first_mut())
        .and_then(|resource| resource.get_mut("instances"))
        .and_then(Value::as_array_mut)
        .and_then(|instances| instances.last_mut())
        .and_then(|instance| instance.get_mut("id"))
        .ok_or_else(|| "fixture is missing the last instance ID".to_owned())?;
    let Value::String(string_last_id) = last_id else {
        return Err("fixture last instance ID is not a string".to_owned());
    };
    if string_last_id.len() >= MAX_ID_BYTES {
        return Err("one-over fixture would exceed the per-ID limit".to_owned());
    }
    string_last_id.push('i');
    let over_bytes = serde_json::to_vec(&fixture).map_err(|error| error.to_string())?;
    if over_bytes.len() > MAX_STATE_BYTES {
        return Err("one-over fixture exceeds the input byte limit".to_owned());
    }
    if parse_tf_state(&over_bytes) != Err(TfStateError::InvalidIdentity) {
        return Err("one byte over the aggregate identity budget was not rejected".to_owned());
    }
    if !parse_tf_state(&bytes)
        .is_ok_and(|item_state| item_state.resources().len() == INSTANCE_COUNT)
    {
        return Err("a rejected over-budget state affected the valid parse".to_owned());
    }
    Ok(())
}
