#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

use super::{ProvenanceError, validate_path, validate_repository_bytes, validate_revision_bytes};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    CloudFormation,
    Cdk,
    Terraform,
    OpenTofu,
    Pulumi,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceKey<'a> {
    pub repository: &'a str,
    pub revision: &'a str,
    pub path: &'a str,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceProvenance<'a> {
    key: SourceKey<'a>,
    kind: SourceKind,
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> SourceProvenance<'a> {
        pub closed spec fn identity(&self) -> (SourceKey<'a>, SourceKind) {
            (self.key, self.kind)
        }
    }

    pub open spec fn repository_error(bytes: Seq<u8>) -> Option<super::ProvenanceError> {
        if bytes.len() == 0 {
            Some(super::ProvenanceError::IncompleteRepository)
        } else if bytes.len() > super::MAX_REPOSITORY_BYTES || !repository_is_admitted(bytes) {
            Some(super::ProvenanceError::InvalidRepository)
        } else {
            None
        }
    }

    pub open spec fn revision_error(bytes: Seq<u8>) -> Option<super::ProvenanceError> {
        if bytes.len() == 0 {
            Some(super::ProvenanceError::IncompleteRevision)
        } else if !revision_is_admitted(bytes) {
            Some(super::ProvenanceError::InvalidRevision)
        } else {
            None
        }
    }

    pub open spec fn path_error(bytes: Seq<u8>) -> Option<super::ProvenanceError> {
        if bytes.len() > super::MAX_ARTIFACT_PATH_BYTES || !path_is_admitted(bytes) {
            Some(super::ProvenanceError::InvalidArtifactPath)
        } else {
            None
        }
    }

    pub open spec fn validation_result(
        error: Option<super::ProvenanceError>,
    ) -> Result<(), super::ProvenanceError> {
        match error {
            Some(value) => Err(value),
            None => Ok(()),
        }
    }

    pub open spec fn input_error(
        repository: Seq<u8>, revision: Seq<u8>, path: Seq<u8>,
    ) -> Option<super::ProvenanceError> {
        if repository_error(repository) is Some {
            repository_error(repository)
        } else if revision_error(revision) is Some {
            revision_error(revision)
        } else {
            path_error(path)
        }
    }

    pub open spec fn scheme_end(bytes: Seq<u8>) -> Option<usize> {
        if bytes.len() >= 8 && bytes[0] == 104 && bytes[1] == 116 && bytes[2] == 116
            && bytes[3] == 112 && bytes[4] == 115 && bytes[5] == 58
            && bytes[6] == 47 && bytes[7] == 47
        {
            Some(8)
        } else if bytes.len() >= 6 && bytes[0] == 115 && bytes[1] == 115 && bytes[2] == 104
            && bytes[3] == 58 && bytes[4] == 47 && bytes[5] == 47
        {
            Some(6)
        } else {
            None
        }
    }

    pub open spec fn first_at(bytes: Seq<u8>, lo: int, hi: int, sep: u8, at: int) -> bool {
        lo <= at <= hi && (at == hi || bytes[at] == sep)
            && forall|i: int| lo <= i < at ==> #[trigger] bytes[i] != sep
    }

    pub closed spec fn separator(bytes: Seq<u8>, lo: int, hi: int, sep: u8) -> int {
        choose|at: int| first_at(bytes, lo, hi, sep, at)
    }

    pub proof fn identify_separator(bytes: Seq<u8>, lo: int, hi: int, sep: u8, at: int)
        requires first_at(bytes, lo, hi, sep, at),
        ensures separator(bytes, lo, hi, sep) == at,
    {
        reveal(separator);
        let selected = separator(bytes, lo, hi, sep);
        assert(first_at(bytes, lo, hi, sep, selected));
        if selected < at {
            assert(bytes[selected] != sep);
        }
        if at < selected {
            assert(bytes[at] != sep);
        }
    }

    pub open spec fn repository_is_admitted(bytes: Seq<u8>) -> bool {
        match scheme_end(bytes) {
            Some(start) => {
                let slash = separator(bytes, start as int, bytes.len() as int, 47);
                start <= slash < bytes.len()
                    && authority_is_admitted(bytes, start as int, slash)
                    && path_range_admitted(bytes, slash + 1, true)
            },
            None => false,
        }
    }

    pub open spec fn authority_is_admitted(bytes: Seq<u8>, lo: int, hi: int) -> bool {
        let colon = separator(bytes, lo, hi, 58);
        lo <= colon <= hi && host_is_admitted(bytes, lo, colon)
            && (colon == hi || port_bytes_admitted(bytes, colon + 1, hi))
    }

    pub open spec fn path_is_admitted(bytes: Seq<u8>) -> bool {
        path_range_admitted(bytes, 0, false)
    }

    pub open spec fn path_segments_admitted(bytes: Seq<u8>) -> bool {
        bytes.len() > 0 && bytes[0] != 47 && bytes[bytes.len() - 1] != 47
            && forall|i: int| 0 <= i < bytes.len()
                && (i == 0 || bytes[i - 1] == 47)
                ==> segment_head_admitted(bytes, i)
    }

    pub open spec fn path_range_admitted(bytes: Seq<u8>, lo: int, location: bool) -> bool {
        0 <= lo < bytes.len() && bytes[bytes.len() - 1] != 47
            && forall|i: int| lo <= i < bytes.len() ==> #[trigger] path_position(bytes, lo, i, location)
    }

    pub open spec fn host_prefix_matches(
        bytes: Seq<u8>, end: int, width: u8, hyphen: bool,
    ) -> bool {
        0 <= end <= bytes.len() && label_suffix(bytes, 0, end, width, hyphen)
    }

    pub open spec fn segment_head_admitted(bytes: Seq<u8>, i: int) -> bool {
        bytes[i] != 47 && (bytes[i] != 46
            || (i + 1 < bytes.len() && bytes[i + 1] != 47
                && (bytes[i + 1] != 46 || (i + 2 < bytes.len() && bytes[i + 2] != 47))))
    }

    pub open spec fn path_position(bytes: Seq<u8>, lo: int, i: int, location: bool) -> bool {
        ((i == lo || bytes[i - 1] == 47) ==> segment_head_admitted(bytes, i))
            && text_byte_admitted(bytes, i, location)
    }

    pub open spec fn ascii_location(byte: u8) -> bool {
        host_edge_admitted(byte)
            || matches!(byte, 45 | 46 | 95 | 126 | 33 | 36 | 38 | 39 | 40 | 41 | 42 | 43
                | 44 | 59 | 61 | 58 | 64 | 47)
    }

    pub open spec fn iri_ucschar(value: u32) -> bool {
        matches!(value, 0x00a0..=0xd7ff | 0xf900..=0xfdcf | 0xfdf0..=0xffef
            | 0x10000..=0x1fffd | 0x20000..=0x2fffd | 0x30000..=0x3fffd
            | 0x40000..=0x4fffd | 0x50000..=0x5fffd | 0x60000..=0x6fffd
            | 0x70000..=0x7fffd | 0x80000..=0x8fffd | 0x90000..=0x9fffd
            | 0xa0000..=0xafffd | 0xb0000..=0xbfffd | 0xc0000..=0xcfffd
            | 0xd0000..=0xdfffd | 0xe1000..=0xefffd)
    }

    pub open spec fn whitespace(value: u32) -> bool {
        matches!(value, 9..=13 | 32 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a
            | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
    }

    pub open spec fn unsafe_path_scalar(value: u32) -> bool {
        matches!(value, 0..=31 | 127..=159 | 92 | 37)
    }

    pub open spec fn continuation(bytes: Seq<u8>, i: int) -> bool {
        0 <= i < bytes.len() && 128 <= bytes[i] <= 191
    }

    pub open spec fn continuation_value(bytes: Seq<u8>, i: int) -> Option<u32> {
        if continuation(bytes, i) { Some((bytes[i] as int - 128) as u32) } else { None }
    }

    pub open spec fn utf8_width(lead: u8) -> int {
        if 194 <= lead <= 223 { 2 }
        else if 224 <= lead <= 239 { 3 }
        else if 240 <= lead <= 244 { 4 }
        else { 0 }
    }

    pub open spec fn scalar_value(bytes: Seq<u8>, i: int, lead: u8) -> Option<u32> {
        if !(0 <= i < bytes.len() && bytes[i] == lead) {
            None
        } else if 194 <= lead <= 223 {
            match continuation_value(bytes, i + 1) {
                Some(a) => Some(((lead as int - 192) * 64 + a as int) as u32),
                None => None,
            }
        } else if 224 <= lead <= 239 {
            if i + 1 >= bytes.len() {
                None
            } else {
                let first = bytes[i + 1];
                let first_ok = if lead == 224 { 160 <= first <= 191 }
                    else if lead == 237 { 128 <= first <= 159 }
                    else { continuation(bytes, i + 1) };
                if first_ok {
                    match (continuation_value(bytes, i + 1), continuation_value(bytes, i + 2)) {
                        (Some(a), Some(b)) => Some(((lead as int - 224) * 4096
                            + a as int * 64 + b as int) as u32),
                        _ => None,
                    }
                } else {
                    None
                }
            }
        } else if 240 <= lead <= 244 {
            if i + 1 >= bytes.len() {
                None
            } else {
                let first = bytes[i + 1];
                let first_ok = if lead == 240 { 144 <= first <= 191 }
                    else if lead == 244 { 128 <= first <= 143 }
                    else { continuation(bytes, i + 1) };
                if first_ok {
                    match (continuation_value(bytes, i + 1), continuation_value(bytes, i + 2),
                        continuation_value(bytes, i + 3)) {
                        (Some(a), Some(b), Some(c)) => Some(((lead as int - 240) * 262144
                            + a as int * 4096 + b as int * 64 + c as int) as u32),
                        _ => None,
                    }
                } else {
                    None
                }
            }
        } else {
            None
        }
    }

    pub open spec fn scalar_is_admitted(value: u32, location: bool) -> bool {
        if location { iri_ucschar(value) && !whitespace(value) }
        else { !unsafe_path_scalar(value) }
    }

    pub open spec fn continuation_is_admitted(
        bytes: Seq<u8>, start: int, i: int, location: bool,
    ) -> bool {
        0 <= start < i < bytes.len()
            && i < start + utf8_width(bytes[start])
            && match scalar_value(bytes, start, bytes[start]) {
                Some(value) => scalar_is_admitted(value, location),
                None => false,
            }
    }

    pub open spec fn text_byte_admitted(bytes: Seq<u8>, i: int, location: bool) -> bool {
        let byte = bytes[i];
        if byte < 128 {
            if location { ascii_location(byte) } else { !unsafe_path_scalar(byte as u32) }
        } else if byte < 192 {
            (i >= 1 && continuation_is_admitted(bytes, i - 1, i, location))
                || (i >= 2 && continuation_is_admitted(bytes, i - 2, i, location))
                || (i >= 3 && continuation_is_admitted(bytes, i - 3, i, location))
        } else {
            match scalar_value(bytes, i, byte) {
                Some(value) => scalar_is_admitted(value, location),
                None => false,
            }
        }
    }

    pub open spec fn non_ascii_scalar(bytes: Seq<u8>, i: int, lead: u8) -> Option<(usize, u32)> {
        match scalar_value(bytes, i, lead) {
            Some(value) => Some((utf8_width(lead) as usize, value)),
            None => None,
        }
    }

    pub open spec fn text_step(bytes: Seq<u8>, i: int, location: bool) -> Option<usize> {
        if !(0 <= i < bytes.len()) {
            None
        } else if bytes[i] < 128 {
            if text_byte_admitted(bytes, i, location) { Some(1) } else { None }
        } else if bytes[i] < 192 {
            None
        } else {
            match non_ascii_scalar(bytes, i, bytes[i]) {
                Some((width, value)) if scalar_is_admitted(value, location) => Some(width),
                _ => None,
            }
        }
    }

    pub open spec fn text_boundary(bytes: Seq<u8>, i: int, location: bool) -> bool {
        0 <= i <= bytes.len()
            && !(i >= 1 && continuation_is_admitted(bytes, i - 1, i, location))
            && !(i >= 2 && continuation_is_admitted(bytes, i - 2, i, location))
            && !(i >= 3 && continuation_is_admitted(bytes, i - 3, i, location))
    }

    pub proof fn initial_text_boundary(bytes: Seq<u8>, lo: int, location: bool)
        requires 0 <= lo <= bytes.len(), lo == 0 || bytes[lo - 1] == 47,
        ensures text_boundary(bytes, lo, location),
    {
        reveal(text_boundary);
        reveal(continuation_is_admitted);
        reveal(scalar_value);
        if lo >= 1 {
            assert(!continuation_is_admitted(bytes, lo - 1, lo, location));
        }
        if lo >= 2 {
            assert(!continuation_is_admitted(bytes, lo - 2, lo, location));
        }
        if lo >= 3 {
            assert(!continuation_is_admitted(bytes, lo - 3, lo, location));
        }
    }

    pub proof fn text_step_matches(bytes: Seq<u8>, i: int, location: bool)
        requires 0 <= i < bytes.len(), text_boundary(bytes, i, location),
        ensures (text_step(bytes, i, location) is Some)
                == text_byte_admitted(bytes, i, location),
            match text_step(bytes, i, location) {
                Some(width) => width == if bytes[i] < 128 { 1 }
                    else { utf8_width(bytes[i]) as usize },
                None => true,
            },
    {
        reveal(text_step);
        reveal(text_byte_admitted);
        reveal(non_ascii_scalar);
        reveal(scalar_is_admitted);
        if bytes[i] < 128 {
            assert((text_step(bytes, i, location) == Some(1))
                == text_byte_admitted(bytes, i, location));
        } else if bytes[i] < 192 {
            assert(!text_byte_admitted(bytes, i, location));
        } else {
            reveal(scalar_value);
        }
    }

    pub proof fn scalar_continuations(bytes: Seq<u8>, i: int, lead: u8)
        requires
            0 <= i < bytes.len(),
            bytes[i] == lead,
            scalar_value(bytes, i, lead) is Some,
        ensures forall|offset: int| 1 <= offset < utf8_width(lead)
            ==> #[trigger] continuation(bytes, i + offset),
    {
        reveal(scalar_value);
        reveal(continuation_value);
        reveal(continuation);
        if 194 <= lead <= 223 {
            assert(continuation(bytes, i + 1));
        } else if 224 <= lead <= 239 {
            assert(continuation(bytes, i + 1));
            assert(continuation(bytes, i + 2));
        } else if 240 <= lead <= 244 {
            assert(continuation(bytes, i + 1));
            assert(continuation(bytes, i + 2));
            assert(continuation(bytes, i + 3));
        }
    }

    pub proof fn advance_text(
        bytes: Seq<u8>, lo: int, i: int, location: bool, width: usize,
    )
        requires
            0 <= lo <= i < bytes.len(),
            text_boundary(bytes, i, location),
            text_step(bytes, i, location) == Some(width),
            path_position(bytes, lo, i, location),
        ensures
            text_boundary(bytes, i + width as int, location),
            forall|j: int| i <= j < i + width as int
                ==> path_position(bytes, lo, j, location),
    {
        reveal(text_step);
        reveal(non_ascii_scalar);
        reveal(scalar_value);
        reveal(scalar_is_admitted);
        reveal(text_byte_admitted);
        if width > 1 {
            scalar_continuations(bytes, i, bytes[i]);
        }
        if width == 1 {
            assert(bytes[i] < 128);
            assert forall|j: int| i <= j < i + width as int
                implies path_position(bytes, lo, j, location) by {
                assert(j == i);
            }
        } else {
            assert(bytes[i] >= 192);
            assert(utf8_width(bytes[i]) as usize == width);
            assert(scalar_value(bytes, i, bytes[i]) is Some);
            assert(scalar_is_admitted(scalar_value(bytes, i, bytes[i])->Some_0, location));
            assert forall|j: int| i <= j < i + width as int
                implies path_position(bytes, lo, j, location) by {
                if j == i {
                    assert(text_byte_admitted(bytes, i, location));
                } else {
                    assert(continuation_is_admitted(bytes, i, j, location));
                    assert(bytes[j] != 47);
                }
            }
        }
        reveal(text_boundary);
        reveal(continuation_is_admitted);
        reveal(scalar_value);
        if i + width as int >= 1 {
            assert(!continuation_is_admitted(bytes, i + width as int - 1,
                i + width as int, location));
        }
        if i + width as int >= 2 {
            assert(!continuation_is_admitted(bytes, i + width as int - 2,
                i + width as int, location));
        }
        if i + width as int >= 3 {
            assert(!continuation_is_admitted(bytes, i + width as int - 3,
                i + width as int, location));
        }
    }

    pub open spec fn revision_width(width: nat) -> bool {
        width == 40 || width == 64
    }

    pub open spec fn revision_digit(byte: u8) -> bool {
        48 <= byte <= 57 || 97 <= byte <= 102
    }

    pub open spec fn nonzero_prefix(bytes: Seq<u8>, end: int) -> bool {
        exists|i: int| 0 <= i < end && #[trigger] bytes[i] != 48
    }

    pub open spec fn revision_is_admitted(bytes: Seq<u8>) -> bool {
        revision_width(bytes.len()) && nonzero_prefix(bytes, bytes.len() as int)
            && forall|i: int| 0 <= i < bytes.len() ==> revision_digit(#[trigger] bytes[i])
    }

    pub proof fn revision_admission_has_exact_width(bytes: Seq<u8>)
        ensures revision_is_admitted(bytes)
            ==> (bytes.len() == 40 || bytes.len() == 64),
    {
        if revision_is_admitted(bytes) {
            reveal(revision_is_admitted);
            reveal(revision_width);
        }
    }

    pub proof fn revision_wrong_width_is_rejected(bytes: Seq<u8>)
        requires bytes.len() != 40 && bytes.len() != 64,
        ensures !revision_is_admitted(bytes),
    {
        reveal(revision_is_admitted);
        reveal(revision_width);
    }

    pub proof fn empty_path_is_rejected(bytes: Seq<u8>)
        requires bytes.len() == 0,
        ensures !path_is_admitted(bytes),
    {
        reveal(path_is_admitted);
        reveal(path_range_admitted);
    }

    pub proof fn empty_repository_is_rejected(bytes: Seq<u8>)
        requires bytes.len() == 0,
        ensures !repository_is_admitted(bytes),
    {
        reveal(repository_is_admitted);
        reveal(scheme_end);
    }

    pub proof fn revision_prefix_step(bytes: Seq<u8>, end: int)
        requires 0 <= end < bytes.len(),
        ensures nonzero_prefix(bytes, end + 1)
            == (nonzero_prefix(bytes, end) || bytes[end] != 48),
    {
        if nonzero_prefix(bytes, end + 1) {
            let i = choose|i: int| 0 <= i < end + 1 && #[trigger] bytes[i] != 48;
            if i < end {
                assert(nonzero_prefix(bytes, end));
            }
        }
        if nonzero_prefix(bytes, end) {
            let i = choose|i: int| 0 <= i < end && #[trigger] bytes[i] != 48;
            assert(0 <= i < end + 1 && bytes[i] != 48);
            assert(nonzero_prefix(bytes, end + 1));
        }
        if bytes[end] != 48 {
            assert(nonzero_prefix(bytes, end + 1));
        }
    }

    pub closed spec fn decimal_value(bytes: Seq<u8>, lo: int, hi: int) -> int
        decreases hi - lo
    {
        if hi <= lo { 0 }
        else { decimal_value(bytes, lo, hi - 1) * 10 + bytes[hi - 1] as int - 48 }
    }

    pub proof fn decimal_start(bytes: Seq<u8>, lo: int)
        ensures decimal_value(bytes, lo, lo) == 0,
    {
        reveal(decimal_value);
    }

    pub proof fn decimal_step(bytes: Seq<u8>, lo: int, i: int)
        requires lo <= i,
        ensures decimal_value(bytes, lo, i + 1)
            == decimal_value(bytes, lo, i) * 10 + bytes[i] as int - 48,
    {
        reveal(decimal_value);
    }

    pub open spec fn decimal_max(digits: int) -> int {
        if digits <= 0 { 0 } else if digits == 1 { 9 } else if digits == 2 { 99 }
        else if digits == 3 { 999 } else if digits == 4 { 9999 } else { 99999 }
    }

    pub proof fn decimal_max_step(digits: int)
        requires 0 <= digits < 5,
        ensures decimal_max(digits + 1) == decimal_max(digits) * 10 + 9,
    {
        reveal(decimal_max);
        if digits == 0 {
            assert(decimal_max(digits) == 0);
            assert(decimal_max(digits + 1) == 9);
        } else if digits == 1 {
            assert(decimal_max(digits) == 9);
            assert(decimal_max(digits + 1) == 99);
        } else if digits == 2 {
            assert(decimal_max(digits) == 99);
            assert(decimal_max(digits + 1) == 999);
        } else if digits == 3 {
            assert(decimal_max(digits) == 999);
            assert(decimal_max(digits + 1) == 9999);
        } else {
            assert(digits == 4);
            assert(decimal_max(digits) == 9999);
            assert(decimal_max(digits + 1) == 99999);
        }
    }

    pub open spec fn port_bytes_admitted(bytes: Seq<u8>, lo: int, hi: int) -> bool {
        1 <= hi - lo <= 5 && bytes[lo] != 48
            && (forall|i: int| lo <= i < hi ==> 48 <= #[trigger] bytes[i] <= 57)
            && 1 <= decimal_value(bytes, lo, hi) <= 65535
    }

    pub open spec fn host_edge_admitted(byte: u8) -> bool {
        48 <= byte <= 57 || 65 <= byte <= 90 || 97 <= byte <= 122
    }

    pub open spec fn host_position(bytes: Seq<u8>, lo: int, i: int) -> bool {
        let byte = bytes[i];
        (host_edge_admitted(byte) || byte == 45 || byte == 46)
            && ((i == lo || bytes[i - 1] == 46) ==> host_edge_admitted(byte))
            && (byte == 46 ==> i > lo && host_edge_admitted(bytes[i - 1]))
            && (i - lo >= 63 ==> exists|dot: int| i - 63 <= dot <= i && #[trigger] bytes[dot] == 46)
    }

    pub open spec fn host_is_admitted(bytes: Seq<u8>, lo: int, hi: int) -> bool {
        1 <= hi - lo <= 253 && host_edge_admitted(bytes[hi - 1])
            && forall|i: int| lo <= i < hi ==> host_position(bytes, lo, i)
    }

    pub open spec fn label_suffix(bytes: Seq<u8>, lo: int, i: int, width: u8, hyphen: bool) -> bool {
        let start = i - width as int;
        lo <= start <= i && width <= 63
            && (start == lo || bytes[start - 1] == 46)
            && (forall|j: int| start <= j < i ==> #[trigger] bytes[j] != 46
                && (host_edge_admitted(bytes[j]) || bytes[j] == 45))
            && hyphen == (width > 0 && bytes[i - 1] == 45)
    }

    pub open spec fn label_step(width: u8, hyphen: bool, byte: u8) -> Option<(u8, bool)> {
        if byte == 46 {
            if 1 <= width <= 63 && !hyphen { Some((0, false)) } else { None }
        } else if width < 63 && (host_edge_admitted(byte) || (byte == 45 && width > 0)) {
            Some(((width as int + 1) as u8, byte == 45))
        } else {
            None
        }
    }

    pub proof fn advance_host(bytes: Seq<u8>, lo: int, i: int, width: u8, hyphen: bool)
        requires 0 <= lo <= i < bytes.len(), label_suffix(bytes, lo, i, width, hyphen),
        ensures
            (label_step(width, hyphen, bytes[i]) is Some) == host_position(bytes, lo, i),
            match label_step(width, hyphen, bytes[i]) {
                Some((w, h)) => label_suffix(bytes, lo, i + 1, w, h),
                None => true,
            },
    {
        let byte = bytes[i];
        let start = i - width as int;
        if width > 0 {
            assert(bytes[i - 1] != 46 && (host_edge_admitted(bytes[i - 1]) || bytes[i - 1] == 45));
        }
        assert((width == 0) == (i == lo || bytes[i - 1] == 46));
        if byte == 46 {
            if i - lo >= 63 {
                assert(exists|dot: int| i - 63 <= dot <= i && #[trigger] bytes[dot] == 46);
            }
        } else if width < 63 {
            if i - lo >= 63 {
                assert(lo < start && i - 63 <= start - 1 <= i && bytes[start - 1] == 46);
                assert(exists|dot: int| i - 63 <= dot <= i && #[trigger] bytes[dot] == 46);
            }
            if host_edge_admitted(byte) || (byte == 45 && width > 0) {
                assert forall|j: int| start <= j < i + 1 implies #[trigger] bytes[j] != 46
                    && (host_edge_admitted(bytes[j]) || bytes[j] == 45) by {
                    if j < i { assert(bytes[j] != 46); }
                }
            }
        } else {
            assert(width == 63 && start == i - 63);
            if exists|dot: int| i - 63 <= dot <= i && #[trigger] bytes[dot] == 46 {
                let dot = choose|dot: int| i - 63 <= dot <= i && #[trigger] bytes[dot] == 46;
                assert(dot < i);
                assert(bytes[dot] != 46);
            }
        }
    }

    pub proof fn complete_host(bytes: Seq<u8>, lo: int, hi: int, width: u8, hyphen: bool)
        requires 0 <= lo < hi <= bytes.len(), label_suffix(bytes, lo, hi, width, hyphen),
        ensures (1 <= width <= 63 && !hyphen) == host_edge_admitted(bytes[hi - 1]),
    {
        if width > 0 {
            assert(hi - width as int <= hi - 1 < hi);
            assert(host_edge_admitted(bytes[hi - 1]) || bytes[hi - 1] == 45);
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> SourceProvenance<'a> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.identity().0,))]
    #[must_use]
    pub fn key(&self) -> SourceKey<'a> {
        self.key
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.identity().1,))]
    #[must_use]
    pub fn kind(&self) -> SourceKind {
        self.kind
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match input_error(repository.spec_bytes(), revision.spec_bytes(), path.spec_bytes()) {
        Some(error) => result == Err(error),
        None => match result {
            Ok(record) => record.identity() == (SourceKey { repository, revision, path }, kind),
            Err(_) => false,
        },
    },
    (result is Ok) ==> (revision.spec_bytes().len() == 40 || revision.spec_bytes().len() == 64),
))]
pub fn parse_source_provenance<'a>(
    repository: &'a str,
    revision: &'a str,
    path: &'a str,
    kind: SourceKind,
) -> Result<SourceProvenance<'a>, ProvenanceError> {
    validate_repository_bytes(repository.as_bytes())?;
    validate_revision_bytes(revision.as_bytes())?;
    validate_path(path.as_bytes())?;
    Ok(SourceProvenance {
        key: SourceKey {
            repository,
            revision,
            path,
        },
        kind,
    })
}

#[cfg_attr(flux, flux::sig(fn(length: usize, maximum: usize) -> bool[length <= maximum]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (length <= maximum),))]
pub(crate) fn byte_length_admitted(length: usize, maximum: usize) -> bool {
    length <= maximum
}

#[cfg_attr(flux, flux::sig(fn(len: usize, nonzero: bool) -> bool[(len == 40 || len == 64) && nonzero]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == ((len == 40 || len == 64) && nonzero),
))]
pub(crate) fn revision_admitted(len: usize, nonzero: bool) -> bool {
    (len == 40 || len == 64) && nonzero
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    (next is Some) == revision_digit(byte),
    (next is Some) ==> next->Some_0 == (nonzero || byte != 48),
))]
pub(crate) fn advance_revision(nonzero: bool, byte: u8) -> Option<bool> {
    match byte {
        b'0'..=b'9' | b'a'..=b'f' => Some(nonzero || byte != b'0'),
        _ => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(width: u8, hyphen: bool) -> bool[1 <= width && width <= 63 && !hyphen]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (1 <= width && width <= 63 && !hyphen),
))]
pub(crate) fn label_complete(width: u8, hyphen: bool) -> bool {
    matches!(width, 1..=63) && !hyphen
}

#[cfg_attr(flux, flux::sig(fn(len: usize) -> bool[1 <= len && len <= 253]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (1 <= len && len <= 253),
))]
pub(crate) fn host_length_admitted(len: usize) -> bool {
    matches!(len, 1..=253)
}

#[cfg_attr(flux, flux::sig(fn(digits: usize, leading_zero: bool, value: u32) -> bool[1 <= digits && digits <= 5 && !leading_zero && 1 <= value && value <= 65535]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (1 <= digits && digits <= 5 && !leading_zero && 1 <= value && value <= 65535),
))]
pub(crate) fn port_admitted(digits: usize, leading_zero: bool, value: u32) -> bool {
    matches!(digits, 1..=5) && !leading_zero && matches!(value, 1..=65535)
}

#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[(byte >= 48 && byte <= 57) || (byte >= 65 && byte <= 90) || (byte >= 97 && byte <= 122) || byte == 45 || byte == 46 || byte == 95 || byte == 126 || byte == 33 || byte == 36 || byte == 38 || byte == 39 || byte == 40 || byte == 41 || byte == 42 || byte == 43 || byte == 44 || byte == 59 || byte == 61 || byte == 58 || byte == 64 || byte == 47]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == ascii_location(byte),))]
pub(crate) fn repository_location_ascii_byte_admitted(byte: u8) -> bool {
    matches!(
        byte,
        b'0'..=b'9'
            | b'A'..=b'Z'
            | b'a'..=b'z'
            | b'-' | b'.' | b'_' | b'~' | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*'
            | b'+' | b',' | b';' | b'=' | b':' | b'@' | b'/'
    )
}
