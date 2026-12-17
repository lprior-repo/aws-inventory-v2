use super::{EksCalendarRow, parse_eks_milestone};
use crate::ops::calendar::parse_date;
use std::error::Error;

#[test]
fn keeps_standard_and_extended_dates_separate() -> Result<(), Box<dyn Error>> {
    let row = EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-04-05",
        extended_support_end: Some("2031-10-05"),
    };
    let milestone = parse_eks_milestone(&row)?;
    assert_eq!(milestone.version().minor(), 99);
    assert_eq!(milestone.standard_end().date(), &parse_date("2031-04-05")?);
    let extended = milestone.extended_end().map(|end| end.date());
    assert_eq!(extended, Some(&parse_date("2031-10-05")?));
    assert_ne!(Some(milestone.standard_end().date()), extended);
    Ok(())
}
