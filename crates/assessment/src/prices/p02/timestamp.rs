use super::*;

pub(super) fn parse_publication_date(value: &str) -> Result<PriceDate, OfferListError> {
    parse_utc_timestamp(value)
        .map(|(date, _, _, _)| date)
        .map_err(|_| OfferListError::InvalidPublicationDate)
}

impl PriceInstant {
    /// Convert an exact, nonnegative Unix millisecond timestamp to the
    /// second-resolution UTC time used by Price List lookups.
    pub fn from_unix_millis(value: u64) -> Option<Self> {
        if value == 0 || value % 1_000 != 0 || i64::try_from(value).is_err() {
            return None;
        }
        let seconds = value / 1_000;
        let days = seconds / 86_400;
        let second = u32::try_from(seconds % 86_400).ok()?;
        let z = days.checked_add(719_468)?;
        let era = z / 146_097;
        let day_of_era = z - era * 146_097;
        let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let mut year = year_of_era.checked_add(era.checked_mul(400)?)?;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_prime = (5 * day_of_year + 2) / 153;
        let day = day_of_era - (153 * month_prime + 2) / 5 + 1;
        let month = if month_prime < 10 { month_prime + 3 } else { month_prime - 9 };
        if month <= 2 {
            year = year.checked_add(1)?;
        }
        let date = PriceDate::new(
            u16::try_from(year).ok()?,
            u8::try_from(month).ok()?,
            u8::try_from(day).ok()?,
        ).ok()?;
        Some(Self { date, second })
    }

    pub const fn midnight(date: PriceDate) -> Self {
        Self { date, second: 0 }
    }

    pub const fn date(self) -> PriceDate {
        self.date
    }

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
        let second = u32::from(hour)
            .saturating_mul(3_600)
            .saturating_add(u32::from(minute).saturating_mul(60))
            .saturating_add(u32::from(second));
        Ok(Self { date, second })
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
    let hour = value
        .get(11..13)
        .and_then(|part| part.parse::<u8>().ok())
        .ok_or(())?;
    let minute = value
        .get(14..16)
        .and_then(|part| part.parse::<u8>().ok())
        .ok_or(())?;
    let second = value
        .get(17..19)
        .and_then(|part| part.parse::<u8>().ok())
        .ok_or(())?;
    if hour >= 24 || minute >= 60 || second >= 60 {
        return Err(());
    }
    Ok((date, hour, minute, second))
}
