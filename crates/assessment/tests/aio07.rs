use inventory_assessment::ops::calendar::{LifecycleInputError, parse_date};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use std::error::Error;

fn row<'a>(version: &'a str, extended: Option<&'a str>) -> EksCalendarRow<'a> {
    EksCalendarRow {
        version,
        standard_support_end: "2031-04-05",
        extended_support_end: extended,
    }
}

#[test]
fn accepted_row_keeps_standard_and_extended_dates() -> Result<(), Box<dyn Error>> {
    let milestone = parse_eks_milestone(&row("1.99", Some("2031-10-05")))?;
    assert_eq!(milestone.version().minor(), 99);
    assert_eq!(milestone.standard_end().date(), &parse_date("2031-04-05")?);
    let extended = milestone.extended_end().map(|end| end.date());
    assert_eq!(extended, Some(&parse_date("2031-10-05")?));
    Ok(())
}

#[test]
fn repeated_parse_is_identical() -> Result<(), Box<dyn Error>> {
    let input = row("1.99", Some("2031-10-05"));
    assert_eq!(parse_eks_milestone(&input)?, parse_eks_milestone(&input)?);
    Ok(())
}

#[test]
fn invalid_row_after_success_still_rejected() -> Result<(), Box<dyn Error>> {
    let good = parse_eks_milestone(&row("1.99", Some("2031-10-05")))?;
    assert_eq!(good.version().minor(), 99);
    let bad = parse_eks_milestone(&row("2.1", Some("2031-10-05")));
    assert_eq!(bad, Err(LifecycleInputError::InvalidEksVersion));
    Ok(())
}

#[test]
fn standard_only_boundary_has_no_extended_end() -> Result<(), Box<dyn Error>> {
    let milestone = parse_eks_milestone(&row("1.99", None))?;
    assert!(milestone.extended_end().is_none());
    assert_eq!(milestone.standard_end().date(), &parse_date("2031-04-05")?);
    Ok(())
}

#[test]
fn malformed_versions_are_rejected() {
    for version in ["1.x", "2.1", "1.05", "1.", "", "1.-1"] {
        assert_eq!(
            parse_eks_milestone(&row(version, None)),
            Err(LifecycleInputError::InvalidEksVersion),
            "version {version:?}"
        );
    }
}

#[test]
fn malformed_standard_date_is_rejected() {
    let input = EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-02-30",
        extended_support_end: None,
    };
    assert!(parse_eks_milestone(&input).is_err());
}
