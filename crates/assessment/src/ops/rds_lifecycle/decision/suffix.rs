use super::super::grammar::valid_compact_calendar_date;
use super::{KeyError, MAX_ENGINE_VERSION_BYTES, numeric_part_bytes_valid, validate_mysql_release};

#[cfg(inventory_verus)]
use super::super::grammar::spec_compact_calendar_date;
#[cfg(inventory_verus)]
use super::release::{lemma_mysql_six_byte_release, spec_canonical_shape};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    spec fn first_mysql_marker(bytes: Seq<u8>, marker: int) -> bool {
        &&& 0 <= marker <= bytes.len()
        &&& (marker == bytes.len() || bytes[marker] == b'-' || bytes[marker] == b'R')
        &&& forall|i: int| 0 <= i < marker ==>
            (#[trigger] bytes[i]) != b'-' && bytes[i] != b'R'
    }

    spec fn spec_mysql_marker(bytes: Seq<u8>) -> int {
        choose|marker: int| first_mysql_marker(bytes, marker)
    }

    proof fn identify_mysql_marker(bytes: Seq<u8>, marker: int)
        requires first_mysql_marker(bytes, marker),
        ensures marker == spec_mysql_marker(bytes),
    {
        assert(exists|i: int| #[trigger] first_mysql_marker(bytes, i));
        let selected = spec_mysql_marker(bytes);
        assert(first_mysql_marker(bytes, selected));
        if marker < selected {
            assert(bytes[marker] == b'-' || bytes[marker] == b'R');
            assert(bytes[marker] != b'-' && bytes[marker] != b'R');
        } else if selected < marker {
            assert(bytes[selected] == b'-' || bytes[selected] == b'R');
            assert(bytes[selected] != b'-' && bytes[selected] != b'R');
        }
    }

    spec fn decimal_digits(bytes: Seq<u8>) -> bool {
        forall|i: int| 0 <= i < bytes.len() ==> b'0' <= (#[trigger] bytes[i]) <= b'9'
    }

    spec fn revision_digits(bytes: Seq<u8>) -> bool {
        if 0 < bytes.len() && bytes.len() <= MAX_ENGINE_VERSION_BYTES {
            decimal_digits(bytes) && b'1' <= bytes[0] <= b'9'
        } else {
            false
        }
    }

    spec fn spec_mysql_rds_tail(tail: Seq<u8>) -> bool {
        let end = tail.len() as int;
        &&& end >= 12
        &&& tail[0] == b'R' && tail[1] == b'D' && tail[2] == b'S' && tail[3] == b'.'
        &&& spec_compact_calendar_date(tail.subrange(4, 12))
        &&& (end == 12 || (end >= 14 && tail[12] == b'.' && tail[13] == b'R'
            && revision_digits(tail.subrange(14, end))))
    }

    spec fn mysql_release_valid(bytes: Seq<u8>, has_revision: bool) -> bool {
        let (count, canonical) = spec_canonical_shape(bytes);
        canonical && 2 <= count <= 3 && (!has_revision || count == 3)
    }

    pub(crate) closed spec fn spec_mysql_version_result(bytes: Seq<u8>) -> Result<(), KeyError> {
        let end = bytes.len() as int;
        let marker = spec_mysql_marker(bytes);
        let valid = if end > MAX_ENGINE_VERSION_BYTES {
            false
        } else if marker == end {
            mysql_release_valid(bytes, false)
        } else if 0 <= marker < end {
            let tail = bytes.subrange(marker + 1, end);
            if bytes[marker] == b'R' {
                marker > 0 && bytes[marker - 1] == b'.' && revision_digits(tail)
                    && mysql_release_valid(bytes.subrange(0, marker - 1), true)
            } else {
                bytes[marker] == b'-' && spec_mysql_rds_tail(tail)
                    && mysql_release_valid(bytes.subrange(0, marker), true)
            }
        } else {
            false
        };
        if valid { Ok(()) } else { Err(KeyError::InvalidEngineVersion) }
    }

    proof fn lemma_mysql_release_result(
        bytes: Seq<u8>,
        has_revision: bool,
        result: Result<(), KeyError>,
    )
        requires
            result.is_ok() == (spec_canonical_shape(bytes).1
                && 2 <= spec_canonical_shape(bytes).0 <= 3
                && (!has_revision || spec_canonical_shape(bytes).0 == 3)),
            result.is_ok() ==> result == Ok(()),
            result.is_err() ==> result == Err(KeyError::InvalidEngineVersion),
        ensures result == if mysql_release_valid(bytes, has_revision) {
            Ok(())
        } else {
            Err(KeyError::InvalidEngineVersion)
        },
    {
        assert(mysql_release_valid(bytes, has_revision) == result.is_ok());
        if mysql_release_valid(bytes, has_revision) {
            assert(result == Ok(()));
        } else {
            assert(result.is_err());
            assert(result == Err(KeyError::InvalidEngineVersion));
        }
    }

    proof fn lemma_short_revision(revision: Seq<u8>)
        requires
            1 <= revision.len() <= 2,
            b'0' <= revision[0] <= b'9',
            revision.len() == 2 ==> b'0' <= revision[1] <= b'9',
        ensures revision_digits(revision) == (revision[0] != b'0'),
    {
        assert forall|i: int| 0 <= i < revision.len() implies
            b'0' <= (#[trigger] revision[i]) <= b'9' by {
            assert(i == 0 || i == 1);
        }
        assert(decimal_digits(revision));
    }

    pub(crate) closed spec fn inline_case(revision: Seq<u8>) -> Seq<u8> {
        seq![b'8', b'.', b'4', b'.', b'1', b'3', b'.', b'R'] + revision
    }

    pub(crate) closed spec fn dated_case(revision: Seq<u8>) -> Seq<u8> {
        seq![b'5', b'.', b'7', b'.', b'4', b'4', b'-', b'R', b'D', b'S', b'.',
            b'2', b'0', b'2', b'4', b'0', b'2', b'0', b'8', b'.', b'R'] + revision
    }

    proof fn lemma_mysql_inline_revision(bytes: Seq<u8>)
        requires bytes == inline_case(seq![b'2']) || bytes == inline_case(seq![b'1', b'0'])
            || bytes == inline_case(seq![b'0']) || bytes == inline_case(seq![b'0', b'2']),
        ensures
            bytes == inline_case(seq![b'2']) || bytes == inline_case(seq![b'1', b'0'])
                ==> spec_mysql_version_result(bytes) == Ok(()),
            bytes == inline_case(seq![b'0']) || bytes == inline_case(seq![b'0', b'2'])
                ==> spec_mysql_version_result(bytes) == Err(KeyError::InvalidEngineVersion),
    {
        let end = bytes.len() as int;
        assert(9 <= end <= 10);
        assert(bytes[6] == b'.' && bytes[7] == b'R');
        assert(first_mysql_marker(bytes, 7)) by {
            assert forall|i: int| 0 <= i < 7 implies
                (#[trigger] bytes[i]) != b'-' && bytes[i] != b'R' by {
                assert(i == 0 || i == 1 || i == 2 || i == 3 || i == 4 || i == 5 || i == 6);
            }
        }
        identify_mysql_marker(bytes, 7);

        let release = bytes.subrange(0, 6);
        assert(release =~= seq![b'8', b'.', b'4', b'.', b'1', b'3']);
        lemma_mysql_six_byte_release(release);
        assert(mysql_release_valid(release, true));

        let revision = bytes.subrange(8, end);
        lemma_short_revision(revision);
        assert(revision_digits(revision) == (bytes[8] != b'0'));
        assert(spec_mysql_version_result(bytes) == if bytes[8] != b'0' {
            Ok(())
        } else {
            Err(KeyError::InvalidEngineVersion)
        });
    }

    proof fn lemma_mysql_rds_revision(bytes: Seq<u8>)
        requires bytes == dated_case(seq![b'2']) || bytes == dated_case(seq![b'1', b'0'])
            || bytes == dated_case(seq![b'0']) || bytes == dated_case(seq![b'0', b'2']),
        ensures
            bytes == dated_case(seq![b'2']) || bytes == dated_case(seq![b'1', b'0'])
                ==> spec_mysql_version_result(bytes) == Ok(()),
            bytes == dated_case(seq![b'0']) || bytes == dated_case(seq![b'0', b'2'])
                ==> spec_mysql_version_result(bytes) == Err(KeyError::InvalidEngineVersion),
    {
        let end = bytes.len() as int;
        assert(22 <= end <= 23);
        assert(bytes[6] == b'-');
        assert(first_mysql_marker(bytes, 6)) by {
            assert forall|i: int| 0 <= i < 6 implies
                (#[trigger] bytes[i]) != b'-' && bytes[i] != b'R' by {
                assert(i == 0 || i == 1 || i == 2 || i == 3 || i == 4 || i == 5);
            }
        }
        identify_mysql_marker(bytes, 6);

        let release = bytes.subrange(0, 6);
        assert(release =~= seq![b'5', b'.', b'7', b'.', b'4', b'4']);
        lemma_mysql_six_byte_release(release);
        assert(mysql_release_valid(release, true));

        let tail = bytes.subrange(7, end);
        assert(15 <= tail.len() <= 16);
        assert(tail.subrange(4, 12) =~= seq![b'2', b'0', b'2', b'4', b'0', b'2', b'0', b'8']);
        super::super::grammar::lemma_revision_stamp();
        assert(tail[0] == b'R' && tail[1] == b'D' && tail[2] == b'S' && tail[3] == b'.');
        assert(tail[12] == b'.' && tail[13] == b'R');

        let revision = tail.subrange(14, tail.len() as int);
        assert(revision =~= bytes.subrange(21, end));
        lemma_short_revision(revision);
        assert(revision_digits(revision) == (bytes[21] != b'0'));
        assert(spec_mysql_rds_tail(tail) == (bytes[21] != b'0'));
        assert(spec_mysql_version_result(bytes) == if bytes[21] != b'0' {
            Ok(())
        } else {
            Err(KeyError::InvalidEngineVersion)
        });
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(marker => ensures
    first_mysql_marker(bytes@, marker as int),
))]
fn mysql_marker(bytes: &[u8]) -> usize {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            forall|i: int| 0 <= i < index ==>
                (#[trigger] bytes@[i]) != b'-' && bytes@[i] != b'R',
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(&byte) = bytes.get(index) else {
            return bytes.len();
        };
        #[cfg(inventory_verus)]
        proof! { assert(byte == bytes@[index as int]); }
        if byte == b'-' || byte == b'R' {
            return index;
        }
        index = index.saturating_add(1);
    }
    index
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (
    length > 0 && length <= MAX_ENGINE_VERSION_BYTES
        && b'1' <= first && first <= b'9'
),))]
#[cfg_attr(flux, flux::sig(fn(first: u8, length: usize) -> bool[
    length > 0 && length <= 256 && first >= 49 && first <= 57
]))]
const fn mysql_revision_prefix_valid(first: u8, length: usize) -> bool {
    length > 0 && length <= MAX_ENGINE_VERSION_BYTES && b'1' <= first && first <= b'9'
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == revision_digits(revision@),))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => 0 < n && n <= 256}))]
fn mysql_revision_valid(revision: &[u8]) -> bool {
    if !numeric_part_bytes_valid(revision) {
        return false;
    }
    let Some(first) = revision.first() else {
        return false;
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(revision@.len() > 0);
        assert(*first == revision@[0]);
    }
    mysql_revision_prefix_valid(*first, revision.len())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec_mysql_rds_tail(tail@),))]
fn mysql_rds_tail_valid(tail: &[u8]) -> bool {
    if tail.first() != Some(&b'R')
        || tail.get(1) != Some(&b'D')
        || tail.get(2) != Some(&b'S')
        || tail.get(3) != Some(&b'.')
    {
        return false;
    }
    let Some(stamp) = tail.get(4..12) else {
        return false;
    };
    if !valid_compact_calendar_date(stamp) {
        return false;
    }
    if tail.len() == 12 {
        return true;
    }
    if tail.get(12) != Some(&b'.') || tail.get(13) != Some(&b'R') {
        return false;
    }
    let Some(revision) = tail.get(14..) else {
        return false;
    };
    mysql_revision_valid(revision)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_mysql_version_result(bytes@),
    bytes@ == inline_case(seq![b'2']) ==> result == Ok(()),
    bytes@ == inline_case(seq![b'1', b'0']) ==> result == Ok(()),
    bytes@ == inline_case(seq![b'0']) ==> result == Err(KeyError::InvalidEngineVersion),
    bytes@ == inline_case(seq![b'0', b'2']) ==> result == Err(KeyError::InvalidEngineVersion),
    bytes@ == dated_case(seq![b'2']) ==> result == Ok(()),
    bytes@ == dated_case(seq![b'1', b'0']) ==> result == Ok(()),
    bytes@ == dated_case(seq![b'0']) ==> result == Err(KeyError::InvalidEngineVersion),
    bytes@ == dated_case(seq![b'0', b'2']) ==> result == Err(KeyError::InvalidEngineVersion),
))]
pub(crate) fn validate_mysql_version(bytes: &[u8]) -> Result<(), KeyError> {
    #[cfg(inventory_verus)]
    proof! {
        if bytes@ == inline_case(seq![b'2']) || bytes@ == inline_case(seq![b'1', b'0'])
            || bytes@ == inline_case(seq![b'0']) || bytes@ == inline_case(seq![b'0', b'2']) {
            lemma_mysql_inline_revision(bytes@);
        }
        if bytes@ == dated_case(seq![b'2']) || bytes@ == dated_case(seq![b'1', b'0'])
            || bytes@ == dated_case(seq![b'0']) || bytes@ == dated_case(seq![b'0', b'2']) {
            lemma_mysql_rds_revision(bytes@);
        }
    }
    if bytes.len() > MAX_ENGINE_VERSION_BYTES {
        return Err(KeyError::InvalidEngineVersion);
    }
    let marker = mysql_marker(bytes);
    #[cfg(inventory_verus)]
    proof! { identify_mysql_marker(bytes@, marker as int); }
    if marker == bytes.len() {
        let result = validate_mysql_release(bytes, false);
        #[cfg(inventory_verus)]
        proof! {
            lemma_mysql_release_result(bytes@, false, result);
            assert(result == spec_mysql_version_result(bytes@));
        }
        return result;
    }
    let Some(tail) = bytes.get(marker.saturating_add(1)..) else {
        return Err(KeyError::InvalidEngineVersion);
    };
    #[cfg(inventory_verus)]
    proof! { assert(tail@ == bytes@.subrange(marker as int + 1, bytes@.len() as int)); }
    let end = if bytes.get(marker) == Some(&b'R') {
        let end = marker.saturating_sub(1);
        if marker == 0 || bytes.get(end) != Some(&b'.') || !mysql_revision_valid(tail) {
            return Err(KeyError::InvalidEngineVersion);
        }
        end
    } else {
        if !mysql_rds_tail_valid(tail) {
            return Err(KeyError::InvalidEngineVersion);
        }
        marker
    };
    let Some(release) = bytes.get(..end) else {
        return Err(KeyError::InvalidEngineVersion);
    };
    let result = validate_mysql_release(release, true);
    #[cfg(inventory_verus)]
    proof! {
        assert(release@ == bytes@.subrange(0, end as int));
        lemma_mysql_release_result(release@, true, result);
        assert(result == spec_mysql_version_result(bytes@));
    }
    result
}
