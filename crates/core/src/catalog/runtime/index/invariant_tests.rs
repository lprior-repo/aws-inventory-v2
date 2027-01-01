use super::{
    FNV_OFFSET, Index, KindNamePath, RuntimeCatalogError, hash_bytes, hash_pair, hash_str, sorted,
};
use crate::inventory::Kind;
use crate::record::FieldId;

#[test]
fn fnv_oracle_vectors_and_pair_separator_invariant() {
    assert_eq!(hash_bytes(FNV_OFFSET, b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(hash_bytes(FNV_OFFSET, b"a"), 0xaf63_dc4c_8601_ec8c);
    let mask = u64::MAX >> (64 - usize::BITS);
    assert_eq!(hash_str("svc::op") as u64, 0x17df_bf7f_782c_2e19 & mask);
    assert_eq!(hash_pair("svc", "op") as u64, 0xacb0_28d1_26c8_6bcf & mask);
    assert_ne!(hash_pair("a", "bc"), hash_pair("ab", "c"));
    assert_ne!(hash_pair("", "op"), hash_pair("op", ""));
    assert_ne!(hash_str("svc"), hash_pair("svc", ""));
}

#[test]
fn sorted_orders_by_key_and_stabilizes_ties_by_position() -> Result<(), RuntimeCatalogError> {
    let items = [3_u32, 1, 3, 1];
    let got = sorted(&items, |value| *value)?;
    assert_eq!(got.as_ref(), &[1_usize, 3, 0, 2]);
    let descending = [9_u32, 7, 5];
    let reversed = sorted(&descending, |value| *value)?;
    assert_eq!(reversed.as_ref(), &[2_usize, 1, 0]);
    let single = [42_u32];
    let one = sorted(&single, |value| *value)?;
    assert_eq!(one.as_ref(), &[0_usize]);
    let empty: [u32; 0] = [];
    assert!(sorted(&empty, |value| *value)?.is_empty());
    Ok(())
}

#[test]
fn name_path_probe_misses_when_slice_lacks_queried_kind() -> Result<(), RuntimeCatalogError> {
    let entries = vec![KindNamePath {
        kind: Kind::parse("AWS::Test::Alpha")?,
        path: vec![FieldId::new(1)?].into_boxed_slice(),
    }];
    let index = Index::new(&[], &entries, &[])?;
    let alpha = Kind::parse("AWS::Test::Alpha")?;
    assert_eq!(
        index
            .name_path(&entries, &alpha)
            .map(|entry| entry.path.as_ref()),
        Some([FieldId::new(1)?].as_slice())
    );
    assert!(index.name_path(&[], &alpha).is_none());
    let other = vec![KindNamePath {
        kind: Kind::parse("AWS::Test::Beta")?,
        path: vec![FieldId::new(2)?].into_boxed_slice(),
    }];
    assert!(index.name_path(&other, &alpha).is_none());
    Ok(())
}
