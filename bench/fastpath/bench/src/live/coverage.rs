//! Optional independent oracle for `bench live resources ITEMS 1 PAGE_CAP RATE REGION --coverage PATH`.
//! UTF-8 TSV starts with `ListResources<TAB>REGION<TAB>unfiltered` followed by
//! unique owning-account, resource-region, ARN triples from the expected inventory.
//! Compare the actual COPY output, including decoded escapes, not the wire JSON.
use std::{collections::HashMap, fs::File, io::Read};

const MAX_BYTES: u64 = 32 << 20;
const MAX_ROWS: usize = 100_000;

pub(super) struct Coverage {
    expected: HashMap<String, bool>,
    pub missing: usize,
    pub duplicates: u64,
    pub unexpected: u64,
    pub terminal: bool,
}

impl Coverage {
    pub fn load(path: &str, region: &str) -> Result<Self, &'static str> {
        let mut text = String::new();
        File::open(path)
            .map_err(|_| "cannot open expected inventory")?
            .take(MAX_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|_| "invalid inventory file")?;
        if text.len() as u64 > MAX_BYTES {
            return Err("inventory exceeds 32 MiB");
        }
        Self::parse(&text, region)
    }

    pub fn parse(text: &str, region: &str) -> Result<Self, &'static str> {
        let mut lines = text.lines();
        let header = format!("ListResources\t{region}\tunfiltered");
        if lines.next() != Some(header.as_str()) {
            return Err("wrong operation, region or filters");
        }
        let mut expected = HashMap::new();
        for line in lines {
            if expected.len() >= MAX_ROWS
                || line.split('\t').count() != 3
                || line.split('\t').any(str::is_empty)
                || expected.insert(line.to_owned(), false).is_some()
            {
                return Err("invalid, duplicate or excessive resource identities");
            }
        }
        Ok(Self {
            missing: expected.len(),
            expected,
            duplicates: 0,
            unexpected: 0,
            terminal: false,
        })
    }

    pub fn observe(&mut self, mut bytes: &[u8], rows: u32) -> Option<()> {
        let mut id = String::new();
        for _ in 0..rows {
            // Two prefix fields followed by eight ListResources fields.
            bytes = bytes.strip_prefix(&10_i16.to_be_bytes())?;
            field(&mut bytes)?;
            field(&mut bytes)?;
            let arn = field(&mut bytes)??;
            let owner = field(&mut bytes)??;
            let region = field(&mut bytes)??;
            id.clear();
            for part in [owner, region, arn] {
                let part = std::str::from_utf8(part).ok()?;
                if part.is_empty() || part.contains(['\t', '\r', '\n']) {
                    return None;
                }
                if !id.is_empty() {
                    id.push('\t');
                }
                id.push_str(part);
            }
            match self.expected.get_mut(&id) {
                Some(true) => self.duplicates += 1,
                Some(seen) => {
                    *seen = true;
                    self.missing -= 1;
                }
                None => self.unexpected += 1,
            }
            for _ in 0..5 {
                field(&mut bytes)?;
            }
        }
        bytes.is_empty().then_some(())
    }

    pub fn verified(&self) -> bool {
        self.terminal && self.missing == 0 && self.duplicates == 0 && self.unexpected == 0
    }
}

fn field<'a>(bytes: &mut &'a [u8]) -> Option<Option<&'a [u8]>> {
    let (len, tail) = bytes.split_first_chunk::<4>()?;
    let len = i32::from_be_bytes(*len);
    if len == -1 {
        *bytes = tail;
        return Some(None);
    }
    let (value, tail) = tail.split_at_checked(usize::try_from(len).ok()?)?;
    *bytes = tail;
    Some(Some(value))
}
