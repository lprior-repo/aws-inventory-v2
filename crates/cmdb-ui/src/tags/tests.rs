use super::*;
use inventory_read::model::ResourceTag;

fn row(tags: &[(&str, &str)]) -> Row {
    Row {
        tags: tags
            .iter()
            .map(|(key, value)| ResourceTag {
                key: (*key).into(),
                value: (*value).into(),
            })
            .collect(),
        ..Row::default()
    }
}

fn directory(rows: &[Row]) -> Directory {
    let mut d = Directory::default();
    d.replace(rows.iter());
    d
}

#[test]
fn filtering_intersects_name_and_value_without_collapsing_distinct_aws_keys() {
    let rows = [
        row(&[
            ("City", "Göteborg"),
            ("City", "Göteborg"),
            ("zone", "Göteborg"),
        ]),
        row(&[("City", "Göteborg"), ("city", "GÖTEBORG")]),
        row(&[("City", "Oslo"), ("", "Göteborg")]),
    ];
    let mut d = directory(&rows);
    d.search(" CI ", " GÖT ", false);
    let picked = d.entry(0).unwrap();
    assert_eq!(picked.count, 2);
    assert_eq!(picked.filter().key, "City");
    assert_eq!(picked.filter().value.as_deref(), Some("Göteborg"));
    assert_eq!(d.entry(1).unwrap().name, "city");
    assert!(d.entry(2).is_none());
    d.search("", "Göte", false);
    assert_eq!(d.matches.len(), 3);
    d.search("city", "missing", false);
    assert!(d.entry(0).is_none());
}

#[test]
fn empty_values_and_equals_signs_drill_by_identity_not_display_text() {
    let mut d = directory(&[row(&[("a=b", ""), ("a", "b="), ("b", "No value")])]);
    d.search("", "", true);
    assert_eq!(d.matches.len(), 1);
    let filter = d.entry(0).unwrap().filter();
    assert_eq!(filter.key, "a=b");
    assert_eq!(filter.value.as_deref(), Some(""));
    d.search("", "no value", false);
    assert_eq!(d.entry(0).unwrap().name, "b");
    d.search("a", "=", false);
    assert_eq!(d.entry(0).unwrap().value, "b=");
}

#[test]
fn the_full_directory_includes_pairs_that_do_not_fit_in_the_overview() {
    let rows: Vec<_> = (0..1300)
        .map(|i| row(&[("Project", &format!("name-{i:04}"))]))
        .collect();
    let mut d = directory(&rows);
    d.search("", "1299", false);
    assert_eq!(d.entry(0).unwrap().value, "name-1299");
    d.column = Column::Value;
    d.reverse = true;
    d.sort();
    d.search("", "", false);
    assert_eq!(d.entry(0).unwrap().value, "name-1299");
    assert_eq!(d.entry(1299).unwrap().value, "name-0000");
}

#[test]
fn literal_values_remain_distinct_from_empty_value_chip() {
    assert_eq!(tag_value_text(""), "");
    assert_eq!(tag_value_text("staging"), "staging");
    assert_eq!(tag_value_text("No value"), r#""No value""#);
    assert_eq!(tag_value_text(r#""No value""#), r#""\"No value\"""#);
    assert_eq!(tag_value_text(" "), r#"" ""#);
    assert_eq!(tag_value_text("a\nb"), r#""a\nb""#);
}

fn stored_row(kind: &str) -> Row {
    Row {
        kind: kind.to_owned(),
        ..Row::default()
    }
}

#[test]
fn only_stored_kinds_without_a_tag_source_are_reported() {
    let rows = [
        stored_row("AWS::Lambda::Function"),
        stored_row("AWS::EC2::Instance"),
        stored_row("AWS::Lambda::Function"),
        stored_row("AWS::Retired::Thing"),
    ];
    let declared = vec![
        "AWS::Lambda::Function".to_owned(),
        "AWS::Retired::Thing".to_owned(),
    ];
    let unsourced = stored_unsourced_kinds(&declared, rows.iter());
    assert_eq!(
        unsourced,
        [
            "AWS::Lambda::Function".to_owned(),
            "AWS::Retired::Thing".to_owned()
        ]
    );
}

#[test]
fn a_stored_kind_missing_from_the_alarm_list_is_not_reported() {
    let rows = [stored_row("AWS::EC2::Instance")];
    let declared = vec!["AWS::Lambda::Function".to_owned()];
    assert!(stored_unsourced_kinds(&declared, rows.iter()).is_empty());
}

#[test]
fn a_stored_kind_without_a_tag_source_is_reported() {
    let kinds = super::super::worker::tag_sources::unsourced_kinds(
        include_bytes!("../../../../catalog/aws-api.catalog"),
        ["AWS::Lambda::Function", "AWS::EC2::Instance"].into_iter(),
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
fn an_unsourced_catalog_schema_that_is_not_stored_does_not_raise_the_alarm() {
    let kinds = super::super::worker::tag_sources::unsourced_kinds(
        include_bytes!("../../../../catalog/aws-api.catalog"),
        ["AWS::EC2::Instance"].into_iter(),
    )
    .expect("the reviewed catalog decodes");
    assert!(kinds.is_empty(), "EC2 is sourced, so no alarm: {kinds:?}");
}
