//! Cursor-level checks of the end-tag rule (`XmlCursor::close_tag`): the fixed-width
//! name compare must agree with a plain byte comparison for every name length.

use fastpath::json::DecodeError;
use fastpath::xml::XmlCursor;

/// `<open>` then `close` then `<z/>`. Returns the result of closing `open` with `close`.
fn close_with(open: &[u8], close: &[u8]) -> Result<(), DecodeError> {
    let doc = [b"<", open, b">", close, b"<z/>"].concat();
    let mut c: XmlCursor<'_, false> = XmlCursor::new(&doc);
    let lt = c.lt()?;
    let t = c.open(lt)?;
    let lt = c.lt()?;
    c.close_tag(lt, t)?;
    // The next element must be the one after the close tag.
    let lt = c.lt()?;
    let z = c.open(lt)?;
    assert_eq!(c.name(z), b"z", "cursor resumes after the end tag");
    Ok(())
}

fn name(len: usize, fill: u8) -> Vec<u8> {
    (0..len).map(|i| fill + (i % 7) as u8).collect()
}

#[test]
fn every_name_length_matches_itself_and_nothing_else() {
    for len in 1..=40 {
        let open = name(len, b'a');
        let close = [b"</", open.as_slice(), b">"].concat();
        assert!(close_with(&open, &close).is_ok(), "len {len} matches");
        // Flip one byte at each position: every such close must be rejected.
        for k in 0..len {
            let mut wrong = open.clone();
            wrong[k] = if wrong[k] == b'z' { b'y' } else { b'z' };
            let close = [b"</", wrong.as_slice(), b">"].concat();
            assert!(
                matches!(close_with(&open, &close), Err(DecodeError::Type(_))),
                "len {len}, byte {k} differs"
            );
        }
        // Same length, shifted: a prefix of the name followed by a different tail.
        let mut shifted = open.clone();
        shifted.rotate_left(1);
        if shifted != open {
            let close = [b"</", shifted.as_slice(), b">"].concat();
            assert!(close_with(&open, &close).is_err(), "len {len} rotated");
        }
        let close = [b"</", &open[..len - 1], b">"].concat();
        assert!(close_with(&open, &close).is_err(), "len {len} one short");
        let close = [b"</", open.as_slice(), b"x>"].concat();
        assert!(close_with(&open, &close).is_err(), "len {len} one long");
    }
}

#[test]
fn trailing_xml_whitespace_before_gt_is_accepted() {
    assert!(close_with(b"Id", b"</Id >").is_ok());
    assert!(close_with(b"Id", b"</Id\t>").is_ok());
    assert!(close_with(b"Id", b"</Id\r>").is_ok());
    assert!(close_with(b"Id", b"</Id\n>").is_ok());
}

#[test]
fn trailing_junk_and_non_xml_whitespace_are_rejected() {
    for close in [
        b"</Id x=\"1\">".as_slice(),
        b"</Id/>",
        b"</Id\x0b>",
        b"</Id\x0c>",
        b"</Id\0>",
        b"</Id",
    ] {
        assert!(close_with(b"Id", close).is_err(), "{close:?}");
    }
    let doc = b"<Id>v</I";
    let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
    let lt = c.lt().expect("start tag");
    let t = c.open(lt).expect("open");
    assert!(matches!(c.text(t), Err(DecodeError::Eof)));
}

#[test]
fn scalar_text_checks_the_complete_end_tag_name() {
    // Wrong length: rejected.
    let doc = b"<Name>value</Nme><z/>";
    let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
    let lt = c.lt().expect("start tag");
    let t = c.open(lt).expect("open");
    assert!(matches!(c.text(t), Err(DecodeError::Type(_))));
    // Same length, other name: scalar values use the same name validation as containers.
    let doc = b"<Name>value</Namx><z/>";
    let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
    let lt = c.lt().expect("start tag");
    let t = c.open(lt).expect("open");
    assert!(matches!(c.text(t), Err(DecodeError::Type(_))));

    let doc = b"<Name>value</Name\n><z/>";
    let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
    let lt = c.lt().expect("start tag");
    let t = c.open(lt).expect("open");
    assert_eq!(c.text(t).map(|s| (s.start, s.end)).ok(), Some((6, 11)));
    let lt = c.lt().expect("next element");
    let z = c.open(lt).expect("z");
    assert_eq!(c.name(z), b"z");
}

#[test]
fn bytes_past_the_end_are_an_error_not_a_panic() {
    for doc in [
        &b"<Name>v</Name"[..],
        b"<Name>v</Na",
        b"<Name>v</",
        b"<Name>v<",
    ] {
        let mut c: XmlCursor<'_, false> = XmlCursor::new(doc);
        let lt = c.lt().expect("start tag");
        let t = c.open(lt).expect("open");
        assert!(c.text(t).is_err(), "{:?}", String::from_utf8_lossy(doc));
    }
}
