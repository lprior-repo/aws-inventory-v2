use inventory_core::catalog::runtime::{RuntimeCatalog, stored_kinds_without_tag_source};

pub(crate) fn unsourced_kinds<'a>(
    bytes: &[u8],
    stored_kinds: impl IntoIterator<Item = &'a str>,
) -> Option<Vec<String>> {
    let catalog = RuntimeCatalog::from_bytes(bytes).ok()?;
    Some(
        stored_kinds_without_tag_source(&catalog, stored_kinds)
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_catalog_bytes_report_no_tag_source_kinds() {
        assert_eq!(unsourced_kinds(b"not a catalog", []), None);
    }

    #[test]
    fn stored_kinds_without_a_tag_source_are_every_reported_kind() {
        let kinds = unsourced_kinds(
            include_bytes!("../../../../catalog/aws-api.catalog"),
            ["AWS::Lambda::Function", "AWS::EC2::Instance"],
        )
        .expect("the reviewed catalog decodes");
        assert!(
            kinds.contains(&"AWS::Lambda::Function".to_owned()),
            "Lambda functions have no tag source: {kinds:?}"
        );
        assert!(
            !kinds.contains(&"AWS::EC2::Instance".to_owned()),
            "EC2 instances carry inline tags: {kinds:?}"
        );
    }

    #[test]
    fn a_stored_kind_missing_from_the_catalog_has_no_tag_source() {
        let kinds = unsourced_kinds(
            include_bytes!("../../../../catalog/aws-api.catalog"),
            ["AWS::Retired::Thing"],
        )
        .expect("the reviewed catalog decodes");
        assert_eq!(kinds, ["AWS::Retired::Thing"]);
    }
}
