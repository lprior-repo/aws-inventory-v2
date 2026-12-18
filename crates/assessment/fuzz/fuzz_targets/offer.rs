#![no_main]
#![forbid(unsafe_code)]

use std::io::Write;

use inventory_assessment::prices::{
    p01::{Currency, Money, PriceDate},
    p02::{IndexedRate, OfferListError, PriceIndex, PriceInstant, activate_offer_file},
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use libfuzzer_sys::fuzz_target;

const REGION: &str = "us-east-1";
const MISS_REGION: &str = "us-east-2";
const CN_REGION: &str = "cn-north-1";
const CN_OTHER_REGION: &str = "cn-northwest-1";
const MAX_RAW_JSON_BYTES: usize = 4_096;
const RATED_SKU: &str = "Z-RATED";

#[derive(Clone, Copy)]
enum Attempt<'a> {
    Replace,
    Truncated(u8),
    NegativeEur,
    DuplicateDate,
    BadDimensionIdentity,
    DuplicateJsonKey,
    RegionalMiss,
    WrongPartition,
    Trailing(&'a [u8]),
    WrongPartitionCn,
    MissingSelectedSkuTerms,
}

impl Attempt<'_> {
    fn region(self) -> &'static str {
        match self {
            Self::RegionalMiss | Self::MissingSelectedSkuTerms => MISS_REGION,
            Self::WrongPartitionCn => CN_REGION,
            _ => REGION,
        }
    }

    fn product_region(self) -> &'static str {
        match self {
            Self::WrongPartition => CN_REGION,
            _ => REGION,
        }
    }

    fn other_region(self) -> &'static str {
        match self {
            Self::MissingSelectedSkuTerms => MISS_REGION,
            Self::WrongPartitionCn => CN_OTHER_REGION,
            _ => "us-west-2",
        }
    }

    fn partition(self) -> Partition {
        match self {
            Self::WrongPartitionCn => Partition::AwsCn,
            _ => Partition::Aws,
        }
    }

    fn expected(self) -> Result<(), OfferListError> {
        match self {
            Self::Replace | Self::RegionalMiss => Ok(()),
            Self::NegativeEur => Err(OfferListError::NegativePrice),
            Self::DuplicateDate => Err(OfferListError::DuplicateRate),
            Self::BadDimensionIdentity => Err(OfferListError::InconsistentSku),
            Self::WrongPartition | Self::WrongPartitionCn => Err(OfferListError::InvalidScope),
            Self::MissingSelectedSkuTerms => Err(OfferListError::Malformed),
            Self::Trailing(tail)
                if tail
                    .iter()
                    .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n')) =>
            {
                Ok(())
            }
            Self::Truncated(_) | Self::DuplicateJsonKey | Self::Trailing(_) => {
                Err(OfferListError::Malformed)
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Publication {
    day: u8,
    timestamp: &'static str,
    price_offset: u32,
}

const PRIOR: Publication = Publication {
    day: 1,
    timestamp: "2026-03-01T12:30:45Z",
    price_offset: 0,
};
const NEXT: Publication = Publication {
    day: 2,
    timestamp: "2026-03-02T01:02:03Z",
    price_offset: 1_000_000,
};

#[derive(Clone, Copy)]
struct Term {
    month: u8,
    day: u8,
    code: &'static str,
    prefix: &'static str,
    price_base: u32,
}

#[derive(Clone, Copy)]
struct Tier {
    suffix: &'static str,
    begin: &'static str,
    end: &'static str,
    price_offset: u32,
}

const LOW: Tier = Tier {
    suffix: "A",
    begin: "00",
    end: "010",
    price_offset: 0,
};
const HIGH: Tier = Tier {
    suffix: "Z",
    begin: "10",
    end: "Inf",
    price_offset: 1_000_000_000,
};

struct Offer {
    early: Term,
    late: Term,
    reverse_terms: bool,
    compound: bool,
    unit: &'static str,
    description: &'static str,
    description_json: &'static str,
    separate_families: bool,
}

impl Offer {
    fn decode(bytes: &[u8]) -> Option<(Self, Attempt<'_>)> {
        let (&[mode, flags, jan, feb, lo, hi], tail) = bytes.split_first_chunk::<6>()?;
        if tail.len() > 256 {
            return None;
        }
        let attempt = match mode % 10 {
            0 => Attempt::Replace,
            1 => Attempt::Truncated(lo),
            2 => Attempt::NegativeEur,
            3 => Attempt::DuplicateDate,
            4 => Attempt::BadDimensionIdentity,
            5 => Attempt::DuplicateJsonKey,
            6 => Attempt::RegionalMiss,
            7 => Attempt::WrongPartition,
            8 if flags & 32 != 0 => Attempt::WrongPartitionCn,
            9 => Attempt::MissingSelectedSkuTerms,
            _ => Attempt::Trailing(tail),
        };
        let (description, description_json) = if flags & 8 == 0 {
            (
                "Compute \"metered\" \\ tier",
                r#""Compute \"metered\" \\ tier""#,
            )
        } else {
            ("Compute é 🚀", r#""Compute \u00e9 \ud83d\ude80""#)
        };
        let seed = u32::from(u16::from_le_bytes([lo, hi]));
        let offer = Self {
            early: Term {
                month: 1,
                day: 2 + jan % 27,
                code: "ZZ",
                prefix: "Z-RATED.ZZ.",
                price_base: seed,
            },
            late: Term {
                month: 2,
                day: 2 + feb % 27,
                code: "AA",
                prefix: "Z-RATED.AA.",
                price_base: seed + 100_000,
            },
            reverse_terms: flags & 1 != 0,
            compound: flags & 2 != 0,
            unit: if flags & 4 == 0 { "Hrs" } else { "GB-Mo" },
            description,
            description_json,
            separate_families: flags & 16 != 0 && !matches!(attempt, Attempt::DuplicateDate),
        };
        Some((offer, attempt))
    }

    fn nested_prefix(&self, term: Term) -> &'static str {
        if self.compound { term.prefix } else { "" }
    }

    fn encode(&self, wire: &mut Vec<u8>, publication: Publication, attempt: Attempt<'_>) {
        self.encode_for_regions(
            wire,
            publication,
            attempt,
            attempt.product_region(),
            attempt.other_region(),
        );
    }

    fn encode_for_regions(
        &self,
        wire: &mut Vec<u8>,
        publication: Publication,
        attempt: Attempt<'_>,
        product_region: &str,
        other_region: &str,
    ) {
        wire.clear();
        write!(
            wire,
            r#"{{"formatVersion":"v1.0","publicationDate":"{}","#,
            publication.timestamp
        )
        .expect("write offer header");
        if matches!(attempt, Attempt::DuplicateJsonKey) {
            wire.extend_from_slice(br#""formatVersion":"v1.0","#);
        }
        wire.extend_from_slice(br#""products":{"Z-RATED":{"sku":"Z-RATED","attributes":{"shape":"metal","regionCode":""#);
        wire.extend_from_slice(product_region.as_bytes());
        wire.extend_from_slice(
            br#"","operation":""}},"M-OTHER":{"sku":"M-OTHER","attributes":{"regionCode":""#,
        );
        wire.extend_from_slice(other_region.as_bytes());
        wire.extend_from_slice(br#""}},"A-BARE":{"sku":"A-BARE","attributes":{"regionCode":""#);
        wire.extend_from_slice(if matches!(attempt, Attempt::MissingSelectedSkuTerms) {
            MISS_REGION.as_bytes()
        } else {
            product_region.as_bytes()
        });
        wire.extend_from_slice(br#""}}},"terms":{"OnDemand":{"#);
        wire.extend_from_slice(br#""M-OTHER":{"M-OTHER.OTHER":{"sku":"M-OTHER","offerTermCode":"OTHER","effectiveDate":"2026-01-02","termAttributes":{},"priceDimensions":{"M-OTHER.OTHER.hourly":{"rateCode":"M-OTHER.OTHER.hourly","description":"Other-region rate","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}}}}},"#);
        if !matches!(attempt, Attempt::MissingSelectedSkuTerms) {
            self.encode_bare_term(wire, publication);
            wire.push(b',');
        }
        wire.extend_from_slice(br#""Z-RATED":{"#);
        let terms = if self.reverse_terms && !matches!(attempt, Attempt::NegativeEur) {
            [self.late, self.early]
        } else {
            [self.early, self.late]
        };
        let [first, second] = terms;
        self.encode_term(wire, publication, first, attempt);
        wire.push(b',');
        self.encode_term(wire, publication, second, attempt);
        wire.extend_from_slice(b"}}}}");
        match attempt {
            Attempt::Truncated(cut) => {
                wire.truncate(wire.len().saturating_sub(1 + usize::from(cut)))
            }
            Attempt::Trailing(tail) => wire.extend_from_slice(tail),
            _ => {}
        }
    }

    fn encode_bare_term(&self, wire: &mut Vec<u8>, publication: Publication) {
        wire.extend_from_slice(br#""A-BARE":{"A-BARE.FREE":{"sku":"A-BARE","offerTermCode":"FREE","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"A-BARE.FREE.hourly":{"rateCode":"A-BARE.FREE.hourly","description":"Base rate","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":""#);
        wire.extend_from_slice(if publication.price_offset == 0 {
            b"0.0000000007"
        } else {
            b"0.0001000007"
        });
        wire.extend_from_slice(br#""}}}}}"#);
    }

    fn encode_term(
        &self,
        wire: &mut Vec<u8>,
        publication: Publication,
        term: Term,
        attempt: Attempt<'_>,
    ) {
        let late = term.month == 2;
        let (month, day, time) = if late && matches!(attempt, Attempt::DuplicateDate) {
            (1, self.early.day, "")
        } else if late {
            (term.month, term.day, "T00:00:00Z")
        } else {
            (term.month, term.day, "")
        };
        let code = term.code;
        let separate_family = self.separate_families && late;
        let class = if separate_family {
            "Dedicated"
        } else {
            "Standard"
        };
        write!(wire, r#""Z-RATED.{code}":{{"sku":"Z-RATED","offerTermCode":"{code}","effectiveDate":"2026-{month:02}-{day:02}{time}","termAttributes":{{"operation":"","Class":"{class}"}},"priceDimensions":{{"#)
            .expect("write offer term");
        for (tier, separator) in [(HIGH, ""), (LOW, ",")] {
            let corrupt = late && tier.suffix == LOW.suffix;
            let prefix = if corrupt && matches!(attempt, Attempt::BadDimensionIdentity) {
                "BAD-SKU."
            } else {
                term.prefix
            };
            let sign = if corrupt && matches!(attempt, Attempt::NegativeEur) {
                "-"
            } else {
                ""
            };
            let nested = self.nested_prefix(term);
            let Tier {
                suffix, begin, end, ..
            } = tier;
            let eur = scaled(publication, term, tier, Currency::EUR);
            let usd = scaled(publication, term, tier, Currency::USD);
            let applies_to = if separate_family {
                ("Gamma", "Beta", "Gamma")
            } else {
                ("Zulu", "Alpha", "Zulu")
            };
            let (description, unit) = (self.description_json, self.unit);
            write!(wire, r#"{separator}"{prefix}{nested}{suffix}":{{"rateCode":"{prefix}{nested}{suffix}","description":{description},"unit":"{unit}","beginRange":"{begin}","endRange":"{end}","appliesTo":["{}","{}","{}"],"pricePerUnit":{{"USD":"0.{usd:010}","EUR":"{sign}0.{eur:010}"}}}}"#, applies_to.0, applies_to.1, applies_to.2)
                .expect("write offer dimension");
        }
        wire.extend_from_slice(b"}}");
    }
}

fn scaled(publication: Publication, term: Term, tier: Tier, currency: Currency) -> u32 {
    publication.price_offset
        + term.price_base
        + tier.price_offset
        + u32::from(currency == Currency::USD)
}

fn date(month: u8, day: u8) -> PriceDate {
    PriceDate::new(2026, month, day).expect("generated calendar date")
}

fn assert_metadata(
    term_attributes: &[(String, String)],
    applies_to: &[String],
    offer: &Offer,
    term: Term,
) {
    let separate_family = offer.separate_families && term.month == 2;
    let (class, expected_applies_to) = if separate_family {
        ("Dedicated", ["Beta", "Gamma"])
    } else {
        ("Standard", ["Alpha", "Zulu"])
    };
    assert!(
        term_attributes
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .eq([("Class", class), ("operation", "")])
    );
    assert!(
        applies_to
            .iter()
            .map(String::as_str)
            .eq(expected_applies_to)
    );
}

fn assert_rate(
    rate: &IndexedRate,
    term_attributes: &[(String, String)],
    applies_to: &[String],
    offer: &Offer,
    publication: Publication,
    term: Term,
    tier: Tier,
    currency: Currency,
) {
    assert_eq!(rate.term_type(), "OnDemand");
    assert_eq!(rate.offer_term_code(), term.code);
    assert_metadata(term_attributes, applies_to, offer, term);
    let code = rate.dimension_code();
    assert_eq!(rate.rate_code(), code);
    assert_eq!(
        code.strip_prefix(term.prefix)
            .and_then(|suffix| suffix.strip_prefix(offer.nested_prefix(term))),
        Some(tier.suffix)
    );
    assert_eq!(rate.description(), offer.description);
    assert_eq!(rate.unit(), offer.unit);
    assert_eq!(
        (rate.begin_range(), rate.end_range()),
        (tier.begin, tier.end)
    );
    assert_eq!(rate.amount().currency(), currency);
    assert_eq!(
        rate.amount().scaled_units(),
        i128::from(scaled(publication, term, tier, currency))
    );
    let interval = rate.effective_interval();
    assert_eq!(interval.starts_on(), date(term.month, term.day));
    assert_eq!(
        interval.ends_before(),
        (term.month == 1 && !offer.separate_families).then(|| date(2, offer.late.day))
    );
}

fn assert_rate_projection(actual: &IndexedRate, expected: &IndexedRate) {
    assert_eq!(actual.term_type(), expected.term_type());
    assert_eq!(actual.offer_term_code(), expected.offer_term_code());
    assert_eq!(actual.dimension_code(), expected.dimension_code());
    assert_eq!(actual.rate_code(), expected.rate_code());
    assert_eq!(actual.description(), expected.description());
    assert_eq!(actual.unit(), expected.unit());
    assert_eq!(actual.begin_range(), expected.begin_range());
    assert_eq!(actual.end_range(), expected.end_range());
    assert_eq!(actual.effective_interval(), expected.effective_interval());
    assert_eq!(actual.amount(), expected.amount());
    assert_eq!(actual.fixed_fee(), expected.fixed_fee());
    assert_eq!(actual.as_rate(), expected.as_rate());
}

fn assert_index_projection(actual: &PriceIndex, expected: &PriceIndex) {
    assert_eq!(actual.partition(), expected.partition());
    assert_eq!(actual.region(), expected.region());
    assert_eq!(
        actual.publication_timestamp(),
        expected.publication_timestamp()
    );
    assert_eq!(actual.source_date(), expected.source_date());
    assert_eq!(actual.rate_count(), expected.rate_count());
    assert_eq!(actual.products().len(), expected.products().len());
    for product in actual.products() {
        let projected = expected
            .products()
            .iter()
            .find(|candidate| {
                candidate.sku() == product.sku() && candidate.dimensions() == product.dimensions()
            })
            .expect("matching product exists after independent activation");
        assert_eq!(product.dimensions(), projected.dimensions());
        assert_eq!(product.rates().len(), projected.rates().len());
        for position in 0..product.rates().len() {
            let rate = product.rates().get(position).expect("rate position exists");
            let projected_rate = projected
                .rates()
                .get(position)
                .expect("projected rate position exists");
            assert_rate_projection(rate, projected_rate);
            assert_eq!(
                product.rate_metadata(position),
                projected.rate_metadata(position)
            );
        }
    }
}

fn assert_index(
    active: &Option<PriceIndex>,
    offer: &Offer,
    publication: Publication,
    partition: Partition,
    region: &str,
    other_region: &str,
) {
    let index = active.as_ref().expect("offer is active");
    assert_eq!(index.partition(), partition);
    assert_eq!(index.region().as_str(), region);
    assert_eq!(index.publication_timestamp(), publication.timestamp);
    assert_eq!(index.source_date(), date(3, publication.day));
    assert!(
        index
            .sku("M-OTHER", &[("regionCode", other_region)])
            .is_none()
    );
    if region == MISS_REGION {
        assert_eq!(index.rate_count(), 0);
        assert!(index.products().is_empty());
        let dimensions = [
            ("operation", ""),
            ("regionCode", region),
            ("shape", "metal"),
        ];
        assert!(index.sku(RATED_SKU, &dimensions).is_none());
        return;
    }
    let [bare, rated] = index.products() else {
        panic!("expected two regional products")
    };
    assert_eq!(bare.sku(), "A-BARE");
    assert_eq!(rated.sku(), RATED_SKU);
    let dimensions = [
        ("operation", ""),
        ("regionCode", region),
        ("shape", "metal"),
    ];
    assert!(
        bare.dimensions()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .eq([("regionCode", region)])
    );
    assert_eq!(bare.rates().len(), 1);
    let bare_rate = bare.rates().first().expect("bare product rate is indexed");
    assert_eq!(bare_rate.unit(), "Hrs");
    assert_eq!(
        bare_rate.amount().scaled_units(),
        i128::from(publication.price_offset) + 7
    );
    assert_eq!(
        bare_rate.effective_interval().starts_at(),
        PriceInstant::midnight(date(1, 1))
    );
    assert!(
        bare.rates_at_instant(bare_rate.effective_interval().starts_at())
            .any(|rate| std::ptr::eq(rate, bare_rate))
    );
    assert!(
        index
            .sku("A-BARE", &[("regionCode", region)])
            .is_some_and(|lookup| std::ptr::eq(lookup, bare))
    );
    assert!(
        rated
            .dimensions()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .eq(dimensions)
    );
    let [operation, region_code, shape] = dimensions;
    let sku = index
        .sku(RATED_SKU, &[shape, region_code, operation])
        .expect("exact dimension lookup");
    assert!(std::ptr::eq(sku, rated));
    assert!(
        index
            .sku(RATED_SKU, &[shape, region_code, ("operation", "wrong")])
            .is_none()
    );
    assert!(index.sku(RATED_SKU, &[shape, region_code, shape]).is_none());
    assert!(index.sku(RATED_SKU, &[shape, region_code]).is_none());
    assert_eq!(index.rate_count(), 9);
    assert_eq!(sku.rates().len(), 8);
    let expected = [offer.early, offer.late].into_iter().flat_map(|term| {
        [LOW, HIGH].into_iter().flat_map(move |tier| {
            [Currency::EUR, Currency::USD].map(|currency| (term, tier, currency))
        })
    });
    for (position, (rate, (term, tier, currency))) in sku.rates().iter().zip(expected).enumerate() {
        let metadata = sku
            .rate_metadata(position)
            .expect("metadata matches original rate position");
        assert_rate(
            rate,
            metadata.term_attributes(),
            metadata.applies_to(),
            offer,
            publication,
            term,
            tier,
            currency,
        );
    }
    assert!(sku.rates_at(date(1, 1)).next().is_none());
    for day in [date(1, offer.early.day), date(2, offer.late.day - 1)] {
        assert!(
            sku.rates_at(day).map(std::ptr::from_ref).eq(sku
                .rates()
                .iter()
                .take(4)
                .map(std::ptr::from_ref))
        );
        for (position, _) in sku.rate_positions_at(day) {
            let metadata = sku
                .rate_metadata(position)
                .expect("filtered rate keeps its original position");
            assert_metadata(
                metadata.term_attributes(),
                metadata.applies_to(),
                offer,
                offer.early,
            );
        }
    }
    let late_date = date(2, offer.late.day);
    if offer.separate_families {
        assert!(
            sku.rates_at(late_date)
                .map(std::ptr::from_ref)
                .eq(sku.rates().iter().map(std::ptr::from_ref))
        );
        for (position, rate) in sku.rate_positions_at(late_date) {
            let metadata = sku
                .rate_metadata(position)
                .expect("filtered rate keeps its original position");
            let term = if rate.effective_interval().starts_on() == date(1, offer.early.day) {
                offer.early
            } else {
                offer.late
            };
            assert_metadata(
                metadata.term_attributes(),
                metadata.applies_to(),
                offer,
                term,
            );
        }
    } else {
        assert!(
            sku.rates_at(late_date).map(std::ptr::from_ref).eq(sku
                .rates()
                .iter()
                .skip(4)
                .map(std::ptr::from_ref))
        );
        for (position, _) in sku.rate_positions_at(late_date) {
            let metadata = sku
                .rate_metadata(position)
                .expect("filtered rate keeps its original position");
            assert_metadata(
                metadata.term_attributes(),
                metadata.applies_to(),
                offer,
                offer.late,
            );
        }
    }
}

fn activate(
    active: &mut Option<PriceIndex>,
    region: &str,
    wire: &[u8],
) -> Result<(), OfferListError> {
    activate_scoped(active, Partition::Aws, region, wire)
}

fn activate_scoped(
    active: &mut Option<PriceIndex>,
    partition: Partition,
    region: &str,
    wire: &[u8],
) -> Result<(), OfferListError> {
    activate_offer_file(
        active,
        partition,
        Region::parse(region).expect("fixture region"),
        wire,
    )
}

fn assert_raw_index(active: &Option<PriceIndex>) {
    let index = active.as_ref().expect("raw offer is active");
    assert_eq!(index.partition(), Partition::Aws);
    assert_eq!(index.region().as_str(), REGION);
    assert_eq!(
        index.rate_count(),
        index
            .products()
            .iter()
            .map(|product| product.rates().len())
            .sum::<usize>()
    );
    for product in index.products() {
        for (position, rate) in product.rates().iter().enumerate() {
            let metadata = product
                .rate_metadata(position)
                .expect("raw rate metadata exists");
            assert!(
                metadata
                    .term_attributes()
                    .windows(2)
                    .all(|pair| pair[0].0 < pair[1].0)
            );
            assert!(
                metadata
                    .applies_to()
                    .windows(2)
                    .all(|pair| pair[0] < pair[1])
            );
            let instant = rate.effective_interval().starts_at();
            assert!(
                product
                    .rates_at_instant(instant)
                    .any(|active_rate| std::ptr::eq(active_rate, rate))
            );
        }
    }
}

fn exercise_raw_json(bytes: &[u8]) {
    if bytes.len() > MAX_RAW_JSON_BYTES {
        return;
    }
    let (offer, _) = Offer::decode(&[0; 6]).expect("fixed raw JSON baseline");
    let mut wire = Vec::with_capacity(2_048);
    let mut active = None;
    offer.encode(&mut wire, PRIOR, Attempt::Replace);
    assert_eq!(activate(&mut active, REGION, &wire), Ok(()));
    assert_index(&active, &offer, PRIOR, Partition::Aws, REGION, "us-west-2");

    if activate(&mut active, REGION, bytes).is_err() {
        assert_index(&active, &offer, PRIOR, Partition::Aws, REGION, "us-west-2");
    } else {
        assert_raw_index(&active);
    }
}

fn exercise_quantity_projection() {
    for (shared, restricted) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut wire = Vec::with_capacity(1_024);
        wire.extend_from_slice(br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T00:00:00Z","products":{"Q-FUZZ":{"sku":"Q-FUZZ","attributes":{""#);
        if shared {
            wire.extend_from_slice(br#"regionCode":"","location":"Any"}},"R":{"sku":"R","attributes":{"regionCode":"us-west-2"}}},"terms":{"Reserved":{"R":{"R.F":{"sku":"R","offerTermCode":"F","effectiveDate":"2026-12-01","termAttributes":{},"priceDimensions":{"R.F.D":{"rateCode":"R.F.D","description":"Regional","unit":"Quantity","appliesTo":[],"pricePerUnit":{"USD":"2"}}}}},"Q-FUZZ":{"Q-FUZZ.TERM":{"sku":"Q-FUZZ","offerTermCode":"TERM","effectiveDate":"2026-12-15T22:33:19Z","termAttributes":{},"priceDimensions":{"Q-FUZZ.TERM.Upfront":{"rateCode":"Q-FUZZ.TERM.Upfront","description":"Upfront fee","unit":"Quantity","appliesTo":"#);
        } else {
            wire.extend_from_slice(br#"regionCode":"us-east-1"}}},"terms":{"Reserved":{"Q-FUZZ":{"Q-FUZZ.TERM":{"sku":"Q-FUZZ","offerTermCode":"TERM","effectiveDate":"2026-12-15T22:33:19Z","termAttributes":{},"priceDimensions":{"Q-FUZZ.TERM.Upfront":{"rateCode":"Q-FUZZ.TERM.Upfront","description":"Upfront fee","unit":"Quantity","appliesTo":"#);
        }
        wire.extend_from_slice(if restricted {
            br#"["another SKU"]"#
        } else {
            br#"[]"#
        });
        wire.extend_from_slice(br#", "pricePerUnit":{"USD":"1.25"}}}}}}}}"#);
        let mut active = None;
        assert_eq!(activate(&mut active, REGION, &wire), Ok(()));
        let index = active.as_ref().expect("quantity offer is active");
        let sku = if shared {
            index
                .sku("Q-FUZZ", &[("location", "Any"), ("regionCode", "")])
                .expect("shared quantity SKU is indexed")
        } else {
            index
                .sku("Q-FUZZ", &[("regionCode", REGION)])
                .expect("regional quantity SKU is indexed")
        };
        let rate = sku.rates().first().expect("quantity rate is indexed");
        let metadata = sku.rate_metadata(0).expect("quantity metadata is indexed");
        let effective = PriceInstant::parse("2026-12-15T22:33:19Z")
            .expect("quantity effective instant is valid");
        let before =
            PriceInstant::parse("2026-12-15T22:33:18Z").expect("quantity prior instant is valid");
        assert_eq!(rate.effective_interval().starts_at(), effective);
        assert!(sku.rates_at_instant(before).next().is_none());
        assert!(
            sku.rates_at_instant(effective)
                .any(|active| std::ptr::eq(active, rate))
        );
        assert_eq!(rate.unit(), "Quantity");
        assert_eq!(metadata.applies_to().is_empty(), !restricted);
        assert_eq!(
            rate.fixed_fee(),
            (!shared && !restricted).then_some(Money::new(12_500_000_000, Currency::USD))
        );
    }
}

fn exercise_partition_scope() {
    let (offer, _) = Offer::decode(&[0; 6]).expect("fixed partition scope fixture");
    let mut wire = Vec::with_capacity(2_048);
    let mut active = None;

    offer.encode_for_regions(&mut wire, PRIOR, Attempt::Replace, REGION, "us-west-2");
    assert_eq!(
        activate_scoped(&mut active, Partition::Aws, REGION, &wire),
        Ok(())
    );
    assert_index(&active, &offer, PRIOR, Partition::Aws, REGION, "us-west-2");

    offer.encode_for_regions(&mut wire, NEXT, Attempt::Replace, REGION, "us-west-2");
    assert_eq!(
        activate_scoped(&mut active, Partition::Aws, CN_REGION, &wire),
        Err(OfferListError::InvalidScope)
    );
    assert_index(&active, &offer, PRIOR, Partition::Aws, REGION, "us-west-2");

    offer.encode_for_regions(
        &mut wire,
        NEXT,
        Attempt::Replace,
        CN_REGION,
        CN_OTHER_REGION,
    );
    assert_eq!(
        activate_scoped(&mut active, Partition::AwsCn, CN_REGION, &wire),
        Ok(())
    );
    assert_index(
        &active,
        &offer,
        NEXT,
        Partition::AwsCn,
        CN_REGION,
        CN_OTHER_REGION,
    );

    offer.encode_for_regions(
        &mut wire,
        PRIOR,
        Attempt::Replace,
        CN_REGION,
        CN_OTHER_REGION,
    );
    assert_eq!(
        activate_scoped(&mut active, Partition::AwsCn, REGION, &wire),
        Err(OfferListError::InvalidScope)
    );
    assert_index(
        &active,
        &offer,
        NEXT,
        Partition::AwsCn,
        CN_REGION,
        CN_OTHER_REGION,
    );

    offer.encode_for_regions(&mut wire, PRIOR, Attempt::Replace, CN_REGION, "us-west-2");
    assert_eq!(
        activate_scoped(&mut active, Partition::Aws, REGION, &wire),
        Err(OfferListError::InvalidScope)
    );
    assert_index(
        &active,
        &offer,
        NEXT,
        Partition::AwsCn,
        CN_REGION,
        CN_OTHER_REGION,
    );

    offer.encode_for_regions(&mut wire, PRIOR, Attempt::Replace, REGION, CN_OTHER_REGION);
    assert_eq!(
        activate_scoped(&mut active, Partition::AwsCn, CN_REGION, &wire),
        Err(OfferListError::InvalidScope)
    );
    assert_index(
        &active,
        &offer,
        NEXT,
        Partition::AwsCn,
        CN_REGION,
        CN_OTHER_REGION,
    );
}

fuzz_target!(|bytes: &[u8]| {
    static FIXTURES: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    FIXTURES.get_or_init(|| {
        exercise_partition_scope();
        exercise_quantity_projection();
    });
    exercise_raw_json(bytes);
    let Some((offer, attempt)) = Offer::decode(bytes) else {
        return;
    };
    let mut wire = Vec::with_capacity(2_048);
    let mut active = None;
    offer.encode(&mut wire, PRIOR, Attempt::Replace);
    assert_eq!(activate(&mut active, REGION, &wire), Ok(()));
    assert_index(&active, &offer, PRIOR, Partition::Aws, REGION, "us-west-2");
    let mut independent = None;
    assert_eq!(activate(&mut independent, REGION, &wire), Ok(()));
    assert_index_projection(
        active.as_ref().expect("prior offer is active"),
        independent.as_ref().expect("independent offer is active"),
    );

    let prior_index = active.as_ref().expect("prior offer is active").clone();
    offer.encode(&mut wire, NEXT, attempt);
    let expected = attempt.expected();
    let rejected = expected.is_err();
    assert_eq!(
        activate_scoped(&mut active, attempt.partition(), attempt.region(), &wire),
        expected
    );
    if rejected {
        let current = active.as_ref().expect("rejected activation retains index");
        assert_index_projection(current, &prior_index);
        assert_index(&active, &offer, PRIOR, Partition::Aws, REGION, "us-west-2");
        offer.encode(&mut wire, NEXT, Attempt::Replace);
        assert_eq!(activate(&mut active, REGION, &wire), Ok(()));
        assert_index(&active, &offer, NEXT, Partition::Aws, REGION, "us-west-2");
    } else {
        assert_index(
            &active,
            &offer,
            NEXT,
            Partition::Aws,
            attempt.region(),
            "us-west-2",
        );
    }
});
