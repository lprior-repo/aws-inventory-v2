use super::{OfferListError, PriceDate, PriceInstant};
use std::ops::Range;

pub(super) fn parse_publication_date(value: &str) -> Result<PriceDate, OfferListError> {
    parse_utc_timestamp(value)
        .map(|(date, _, _, _)| date)
        .map_err(|_| OfferListError::InvalidPublicationDate)
}

impl PriceInstant {
    #[must_use]
    pub const fn midnight(date: PriceDate) -> Self {
        Self { date, second: 0 }
    }

    #[must_use]
    pub const fn date(self) -> PriceDate {
        self.date
    }

    #[must_use]
    pub const fn second_of_day(self) -> u32 {
        self.second
    }

    pub fn parse(value: &str) -> Result<Self, OfferListError> {
        if value.len() == 10 {
            return PriceDate::parse(value)
                .map(Self::midnight)
                .map_err(|_| OfferListError::InvalidEffectiveDate);
        }
        let (date, hour, minute, second) =
            parse_utc_timestamp(value).map_err(|_| OfferListError::InvalidEffectiveDate)?;
        let converted_second = u32::from(hour)
            .saturating_mul(3_600)
            .saturating_add(u32::from(minute).saturating_mul(60))
            .saturating_add(u32::from(second));
        Ok(Self {
            date,
            second: converted_second,
        })
    }
}

fn parse_utc_timestamp(value: &str) -> Result<(PriceDate, u8, u8, u8), ()> {
    let bytes = value.as_bytes();
    if bytes.len() != 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || bytes.get(19) != Some(&b'Z')
        || bytes.iter().enumerate().any(|(index, byte)| {
            !matches!(index, 4 | 7 | 10 | 13 | 16 | 19) && !byte.is_ascii_digit()
        })
    {
        return Err(());
    }
    let date = PriceDate::parse(value.get(..10).ok_or(())?).map_err(|_| ())?;
    let hour = two_digits(value, 11..13)?;
    let minute = two_digits(value, 14..16)?;
    let second = two_digits(value, 17..19)?;
    if hour >= 24 || minute >= 60 || second >= 60 {
        return Err(());
    }
    Ok((date, hour, minute, second))
}

fn two_digits(value: &str, range: Range<usize>) -> Result<u8, ()> {
    value
        .get(range)
        .and_then(|part| part.parse::<u8>().ok())
        .ok_or(())
}
