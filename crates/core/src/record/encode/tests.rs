use super::{Bounded, MAX_RECORD_BYTES, RecordError, Write};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn oversized_chunk_is_rejected_without_copying_any_payload() -> TestResult {
    let mut writer = Bounded::new(MAX_RECORD_BYTES);
    writer.write_all(&[0xA1, 1])?;
    let payload = vec![0; MAX_RECORD_BYTES];

    assert_eq!(writer.write_all(&payload), Err(RecordError::SizeLimit));
    assert_eq!(writer.bytes, [0xA1, 1]);
    Ok(())
}

#[test]
fn aggregate_writes_stop_at_the_inclusive_limit() -> TestResult {
    let mut writer = Bounded::new(MAX_RECORD_BYTES);
    let chunk = vec![0; 1_048_576];
    (0..16).try_for_each(|_| writer.write_all(&chunk))?;
    assert_eq!(writer.bytes.len(), MAX_RECORD_BYTES);

    assert_eq!(writer.write_all(&chunk), Err(RecordError::SizeLimit));
    assert_eq!(writer.bytes.len(), MAX_RECORD_BYTES);
    Ok(())
}

#[test]
fn non_writer_encoder_failures_remain_distinct_from_size_failures() {
    let fault = minicbor::encode::Error::<RecordError>::message("encoding fault");

    assert_eq!(RecordError::from(fault), RecordError::Encode);
}

#[test]
fn borrowed_text_fields_match_owned_records_and_hashes() -> TestResult {
    use crate::record::{Exclusions, FieldId, Key, Record, Value};

    let ids = [
        FieldId::new(1)?,
        FieldId::new(256)?,
        FieldId::new(u32::MAX)?,
    ];
    for first in [None, Some(""), Some("☁")] {
        for second in [None, Some("zero\0byte")] {
            for third in [None, Some("third")] {
                let fields = ids
                    .into_iter()
                    .zip([first, second, third])
                    .collect::<Vec<_>>();
                let owned = Record::encode(&Value::Map(
                    fields
                        .iter()
                        .filter_map(|&(id, value)| {
                            Some((Key::Field(id), Value::Text(value?.to_owned())))
                        })
                        .collect(),
                ))?;
                let borrowed = Record::encode_text_fields(&fields)?;
                assert_eq!(borrowed.as_bytes(), owned.as_bytes());
                let exclusions = Exclusions::none();
                assert_eq!(
                    borrowed.content_hash(&exclusions)?,
                    owned.content_hash(&exclusions)?
                );
            }
        }
    }
    let [first, second, _] = ids;
    for (id, error) in [
        (first, RecordError::KeyOutOfOrder { offset: 5 }),
        (second, RecordError::DuplicateKey { offset: 5 }),
    ] {
        assert_eq!(
            Record::encode_text_fields(&[(second, Some("")), (id, Some(""))]),
            Err(error)
        );
    }
    Ok(())
}

#[test]
fn borrowed_text_honors_the_same_inclusive_record_limit() -> TestResult {
    use crate::record::{FieldId, Key, Record, Value};

    let id = FieldId::new(1)?;
    // One-byte map, one-byte key, five-byte text header.
    let mut value = "a".repeat(MAX_RECORD_BYTES - 7);
    for _ in 0..2 {
        let borrowed = Record::encode_text_fields(&[(id, Some(&value))]);
        let owned = Record::encode(&Value::Map(
            [(Key::Field(id), Value::Text(value.clone()))].into(),
        ));
        assert!(borrowed == owned);
        value.push('b');
    }
    Ok(())
}
