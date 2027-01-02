#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
struct Span<'a> {
    bytes: &'a [u8],
    lo: usize,
    hi: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
enum Alphabet {
    Digit,
    Letter,
    Identifier,
}

#[cfg(inventory_verus)]
verus! {
    impl Alphabet {
        closed spec fn contains(self, byte: u8) -> bool {
            let digit = 48 <= byte <= 57;
            let lower = 97 <= byte <= 122;
            let letter = lower || 65 <= byte <= 90;
            match self {
                Self::Digit => digit,
                Self::Letter => letter,
                Self::Identifier => digit || letter || byte == 45,
            }
        }
    }

    impl<'a> Span<'a> {
        closed spec fn valid(self) -> bool {
            self.lo <= self.hi <= self.bytes@.len()
        }

        closed spec fn width(self) -> int {
            self.hi as int - self.lo as int
        }

        closed spec fn covers(self, alphabet: Alphabet) -> bool {
            forall|i: int| self.lo <= i < self.hi ==> alphabet.contains(#[trigger] self.bytes@[i])
        }

        closed spec fn text_eq(self, text: &str) -> bool {
            let other = text.spec_bytes();
            self.width() == other.len()
                && forall|i: int| self.lo <= i < self.hi ==> #[trigger] self.bytes@[i] == other[i - self.lo]
        }

        closed spec fn first_at(self, sep: u8, at: int) -> bool {
            self.lo <= at <= self.hi && (at == self.hi || self.bytes@[at] == sep)
                && forall|i: int| self.lo <= i < at ==> #[trigger] self.bytes@[i] != sep
        }

        closed spec fn separator(self, sep: u8) -> int {
            choose|at: int| self.first_at(sep, at)
        }

        proof fn identify_separator(self, sep: u8, at: int)
            requires self.first_at(sep, at),
            ensures self.separator(sep) == at,
        {
            reveal(Span::separator);
            reveal(Span::first_at);
            let chosen = self.separator(sep);
            assert(self.first_at(sep, chosen));
            if chosen < at {
                assert(self.bytes@[chosen] != sep);
            }
            if at < chosen {
                assert(self.bytes@[at] != sep);
            }
        }

        closed spec fn split(self, sep: u8) -> Option<(Self, Self)> {
            let at = self.separator(sep);
            if at == self.hi {
                None
            } else {
                Some((Self { hi: at as usize, ..self }, Self { lo: (at + 1) as usize, ..self }))
            }
        }
    }

    closed spec fn resource_grammar(resource: Span) -> bool {
        match resource.split(b'/') {
            Some((kind, rest)) => kind.text_eq("stack") && match rest.split(b'/') {
                Some((name, id)) => 1 <= name.width() <= 128
                    && Alphabet::Letter.contains(name.bytes@[name.lo as int])
                    && name.covers(Alphabet::Identifier)
                    && id.width() > 0 && id.covers(Alphabet::Identifier),
                None => false,
            },
            None => false,
        }
    }

    closed spec fn arn_grammar(arn: Span, expected_region: &str) -> bool {
        match arn.split(b':') {
            Some((prefix, rest)) => prefix.text_eq("arn") && match rest.split(b':') {
                Some((partition, rest)) => match rest.split(b':') {
                    Some((service, rest)) => service.text_eq("cloudformation") && match rest.split(b':') {
                        Some((region, rest)) => region_grammar(partition, region)
                            && (expected_region@.len() == 0 || region.text_eq(expected_region))
                            && match rest.split(b':') {
                                Some((account, resource)) => account.width() == 12
                                    && account.covers(Alphabet::Digit) && resource_grammar(resource),
                                None => false,
                            },
                        None => false,
                    },
                    None => false,
                },
                None => false,
            },
            None => false,
        }
    }

    pub closed spec fn valid_text(value: &str, expected_region: &str) -> bool {
        let bytes = choose|bytes: &[u8]| bytes@ == value.spec_bytes();
        valid_arn(bytes, expected_region)
    }

    pub(crate) closed spec fn valid_arn(bytes: &[u8], expected_region: &str) -> bool {
        0 < bytes@.len() <= 1024
            && arn_grammar(Span { bytes, lo: 0, hi: bytes@.len() as usize }, expected_region)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl Alphabet {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.contains(byte),))]
    fn admits(self, byte: u8) -> bool {
        match byte {
            b'0'..=b'9' => matches!(self, Self::Digit | Self::Identifier),
            b'a'..=b'z' => !matches!(self, Self::Digit),
            b'A'..=b'Z' => matches!(self, Self::Letter | Self::Identifier),
            b'-' => matches!(self, Self::Identifier),
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> Span<'a> {
    #[cfg_attr(inventory_verus, verus_spec(result => requires self.valid(), ensures result == self.width(),))]
    fn len(self) -> usize {
        self.hi.saturating_sub(self.lo)
    }

    #[cfg_attr(inventory_verus, verus_spec(result => requires self.valid(), ensures
        result == (self.width() > 0 && alphabet.contains(self.bytes@[self.lo as int])),
    ))]
    fn starts_with(self, alphabet: Alphabet) -> bool {
        self.lo < self.hi
            && match self.bytes.get(self.lo) {
                Some(&byte) => alphabet.admits(byte),
                None => false,
            }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => requires self.valid(), ensures result == self.covers(alphabet),))]
    fn all(self, alphabet: Alphabet) -> bool {
        let mut i = self.lo;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant self.valid(), self.lo <= i <= self.hi,
                forall|j: int| self.lo <= j < i ==> alphabet.contains(#[trigger] self.bytes@[j]),
            decreases self.hi - i,
        ))]
        while i < self.hi {
            let Some(&byte) = self.bytes.get(i) else {
                return false;
            };
            if !alphabet.admits(byte) {
                return false;
            }
            i = i.saturating_add(1);
        }
        true
    }

    #[cfg_attr(inventory_verus, verus_spec(result => requires self.valid(), ensures result == self.text_eq(text),))]
    fn is(self, text: &str) -> bool {
        let other = text.as_bytes();
        if self.len() != other.len() {
            return false;
        }
        let mut i = self.lo;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant self.valid(), self.lo <= i <= self.hi,
                other@ == text.spec_bytes(), self.width() == other@.len(),
                forall|j: int| self.lo <= j < i ==> #[trigger] self.bytes@[j] == other@[j - self.lo],
            decreases self.hi - i,
        ))]
        while i < self.hi {
            if self.bytes.get(i) != other.get(i.saturating_sub(self.lo)) {
                return false;
            }
            i = i.saturating_add(1);
        }
        true
    }

    #[cfg_attr(inventory_verus, verus_spec(result => requires self.valid(), ensures
        result == self.split(sep),
        (result is Some) ==> result->Some_0.0.valid() && result->Some_0.1.valid(),
    ))]
    fn cut(self, sep: u8) -> Option<(Self, Self)> {
        let mut at = self.lo;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant self.valid(), self.lo <= at <= self.hi,
                forall|j: int| self.lo <= j < at ==> #[trigger] self.bytes@[j] != sep,
            decreases self.hi - at,
        ))]
        while at < self.hi && self.bytes.get(at) != Some(&sep) {
            at = at.saturating_add(1);
        }
        #[cfg(inventory_verus)]
        proof! { self.identify_separator(sep, at as int); }
        if at == self.hi {
            None
        } else {
            Some((
                Self { hi: at, ..self },
                Self {
                    lo: at.saturating_add(1),
                    ..self
                },
            ))
        }
    }
}

macro_rules! stack_regions {
    ($($partition:tt => [$($region:tt),+ $(,)?]),+ $(,)?) => {
        #[cfg(inventory_verus)]
        verus! {
            closed spec fn region_grammar(partition: Span, region: Span) -> bool {
                $((partition.text_eq($partition) && ($(region.text_eq($region))||+)))||+
            }
        }

        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(result => requires partition.valid(), region.valid(), ensures
            result == region_grammar(partition, region),
        ))]
        fn valid_region(partition: Span<'_>, region: Span<'_>) -> bool {
            $((partition.is($partition) && ($(region.is($region))||+)))||+
        }

        pub(super) fn valid_capture_region(value: &str) -> bool {
            matches!(value, $($($region)|+)|+)
        }

        #[cfg(test)]
        pub(super) const REGIONS: &[(&str, &str)] = &[$($(($partition, $region)),+),+];
    };
}

stack_regions! {
    "aws" => [
        "af-south-1", "ap-east-1", "ap-east-2", "ap-northeast-1", "ap-northeast-2",
        "ap-northeast-3", "ap-south-1", "ap-south-2", "ap-southeast-1", "ap-southeast-2",
        "ap-southeast-3", "ap-southeast-4", "ap-southeast-5", "ap-southeast-6",
        "ap-southeast-7", "ca-central-1", "ca-west-1", "eu-central-1", "eu-central-2",
        "eu-north-1", "eu-south-1", "eu-south-2", "eu-west-1", "eu-west-2", "eu-west-3",
        "il-central-1", "me-central-1", "me-south-1", "mx-central-1", "sa-east-1",
        "us-east-1", "us-east-2", "us-west-1", "us-west-2",
    ],
    "aws-cn" => ["cn-north-1", "cn-northwest-1"],
    "aws-us-gov" => ["us-gov-east-1", "us-gov-west-1"],
    "aws-iso" => ["us-iso-east-1", "us-iso-west-1"],
    "aws-iso-b" => ["us-isob-east-1", "us-isob-west-1"],
    "aws-iso-e" => ["eu-isoe-west-1"],
    "aws-iso-f" => ["us-isof-east-1", "us-isof-south-1"],
    "aws-eusc" => ["eusc-de-east-1"],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires resource.valid(), ensures result == resource_grammar(*resource),))]
fn valid_resource(resource: &Span<'_>) -> bool {
    let Some((kind, rest)) = resource.cut(b'/') else {
        return false;
    };
    if !kind.is("stack") {
        return false;
    }
    let Some((name, id)) = rest.cut(b'/') else {
        return false;
    };
    name.len() <= 128
        && name.starts_with(Alphabet::Letter)
        && name.all(Alphabet::Identifier)
        && id.len() > 0
        && id.all(Alphabet::Identifier)
}

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length > 0 && length <= 1024]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (0 < length <= 1024),))]
fn admissible_length(length: usize) -> bool {
    length > 0 && length <= 1024
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == valid_text(value, expected_region),))]
pub(super) fn validate(value: &str, expected_region: &str) -> bool {
    let bytes = value.as_bytes();
    #[cfg(inventory_verus)]
    proof! {
        let chosen = choose|s: &[u8]| s@ == value.spec_bytes();
        assert(chosen@ == bytes@);
        assert(chosen == bytes);
    }
    if !admissible_length(bytes.len()) {
        return false;
    }
    let arn = Span {
        bytes,
        lo: 0,
        hi: bytes.len(),
    };
    let Some((prefix, rest)) = arn.cut(b':') else {
        return false;
    };
    if !prefix.is("arn") {
        return false;
    }
    let Some((partition, present_rest)) = rest.cut(b':') else {
        return false;
    };
    let Some((service, present_rest_2)) = present_rest.cut(b':') else {
        return false;
    };
    if !service.is("cloudformation") {
        return false;
    }
    let Some((region, remaining_text)) = present_rest_2.cut(b':') else {
        return false;
    };
    if !valid_region(partition, region)
        || !(expected_region.is_empty() || region.is(expected_region))
    {
        return false;
    }
    let Some((account, resource)) = remaining_text.cut(b':') else {
        return false;
    };
    account.len() == 12 && account.all(Alphabet::Digit) && valid_resource(&resource)
}
