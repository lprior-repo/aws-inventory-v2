use super::*;

#[test]
fn empty_arrays_remain_valid_in_every_mode() -> TestResult {
    let bytes = catalog_bytes()?;
    let fixture = Fixture::open(&bytes)?;
    let body = br#"{"Values":[],"Objects":[],"Dates":[],"Epochs":[],"Matrix":[],"Sparse":[],"Document":[]}"#;
    for limits in [
        DecodeLimits::default(),
        DecodeLimits::default().preserve_field_presence(),
        DecodeLimits::default().preserve_raw_values(),
    ] {
        let record = response::decode(fixture.context(body, limits))?;
        for field in [
            "Values", "Objects", "Dates", "Epochs", "Matrix", "Sparse", "Document",
        ] {
            let ValueRef::List(values) = fixture.field(&record, field)? else {
                return Err("empty output is not a list".into());
            };
            assert_eq!(values.count()?, 0, "field={field}");
        }
    }
    Ok(())
}

#[test]
fn all_null_arrays_keep_dense_sparse_and_document_policies() -> TestResult {
    let bytes = catalog_bytes()?;
    let fixture = Fixture::open(&bytes)?;
    for field in [
        "Values", "Objects", "Dates", "Epochs", "Matrix", "Sparse", "Document",
    ] {
        let body = format!("{{\"{field}\":[null,null]}}");
        let sparse = matches!(field, "Sparse" | "Document");
        for (limits, expected) in [
            (DecodeLimits::default(), if sparse { 2 } else { 0 }),
            (DecodeLimits::default().preserve_raw_values(), 2),
        ] {
            let record = response::decode(fixture.context(body.as_bytes(), limits))?;
            let ValueRef::List(values) = fixture.field(&record, field)? else {
                return Err("all-null output is not a list".into());
            };
            assert_eq!(values.count()?, expected, "field={field}");
            for value in values.iter()? {
                assert!(matches!(value?, ValueRef::Null), "field={field}");
            }
        }
        let presence = response::decode(fixture.context(
            body.as_bytes(),
            DecodeLimits::default().preserve_field_presence(),
        ));
        if sparse {
            let record = presence?;
            let ValueRef::List(values) = fixture.field(&record, field)? else {
                return Err("sparse presence output is not a list".into());
            };
            assert_eq!(values.count()?, 2, "field={field}");
        } else {
            assert!(
                matches!(
                    presence,
                    Err(DecodeError::Invalid(
                        "null collection element has no inventory value"
                    ))
                ),
                "field={field}"
            );
        }
    }
    Ok(())
}

#[test]
fn invalid_member_timestamp_traits_fail_before_response_decoding() -> TestResult {
    let mut bytes = catalog_bytes()?;
    let format = b"date-time";
    let offsets = bytes
        .windows(format.len())
        .enumerate()
        .filter_map(|(index, candidate)| (candidate == format).then_some(index))
        .collect::<Vec<_>>();
    assert_eq!(offsets.len(), 1, "fixture must contain one date-time trait");
    let start = offsets.first().copied().ok_or("missing timestamp trait")?;
    let end = start
        .checked_add(format.len())
        .ok_or("trait range overflow")?;
    bytes
        .get_mut(start..end)
        .ok_or("missing timestamp trait bytes")?
        .copy_from_slice(b"no-format");
    // Borrowing is shallow, but obtaining a public Service validates its traits.
    // Even an empty response array cannot bypass that validation boundary.
    let catalog = Catalog::borrow(&bytes)?;
    assert!(catalog.service("ArrayProbe").is_err());
    Ok(())
}
