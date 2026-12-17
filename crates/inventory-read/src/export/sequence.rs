use serde::de::DeserializeOwned;
use std::io::{self, BufRead, Read};

const MAX_ITEM_BYTES: u64 = 67_108_864 + 65_536;

pub fn read_export_item<T: DeserializeOwned>(
    input: &mut impl BufRead,
    capture: Option<&mut Vec<u8>>,
) -> io::Result<Option<T>> {
    read_bounded(input, capture, MAX_ITEM_BYTES)
}

fn read_bounded<T: DeserializeOwned>(
    input: &mut impl BufRead,
    mut capture: Option<&mut Vec<u8>>,
    limit: u64,
) -> io::Result<Option<T>> {
    if let Some(bytes) = &mut capture {
        bytes.clear();
    }
    match input.fill_buf()?.first() {
        None => return Ok(None),
        Some(first) if first >> 5 == 5 => {}
        Some(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "expected export map",
            ));
        }
    }
    let mut bounded = input.take(limit);
    let decoded = match capture {
        Some(bytes) => ciborium::de::from_reader(Capture {
            input: &mut bounded,
            bytes,
        }),
        None => ciborium::de::from_reader(&mut bounded),
    };
    match decoded {
        Ok(value) => Ok(Some(value)),
        Err(ciborium::de::Error::Io(error)) if bounded.limit() != 0 => Err(error),
        Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
    }
}

struct Capture<'a, R> {
    input: R,
    bytes: &'a mut Vec<u8>,
}

impl<R: Read> Read for Capture<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.input.read(buffer)?;
        self.bytes.try_reserve(read).map_err(io::Error::other)?;
        self.bytes
            .extend_from_slice(buffer.get(..read).ok_or(io::ErrorKind::InvalidData)?);
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn item_boundary_does_not_swallow_the_next_row_or_treat_truncation_as_eof() -> io::Result<()> {
        type Item = BTreeMap<u8, u8>;
        let mut source = [0xa1, 1, 2, 0xa0, 0xa1, 3].as_slice();
        let mut raw = Vec::new();
        assert_eq!(
            read_bounded(&mut source, Some(&mut raw), 3)?,
            Some(Item::from([(1, 2)]))
        );
        assert_eq!(raw, [0xa1, 1, 2]);
        assert_eq!(
            read_bounded(&mut source, Some(&mut raw), 1)?,
            Some(Item::new())
        );
        assert_eq!(raw, [0xa0]);
        assert!(read_bounded::<Item>(&mut source, None, 3).is_err());
        for capture in [None, Some(&mut raw)] {
            let mut full = [0xa1, 1, 2].as_slice();
            assert!(read_bounded::<Item>(&mut full, capture, 2).is_err());
            assert_eq!(full, [2]);
        }
        Ok(())
    }
}
