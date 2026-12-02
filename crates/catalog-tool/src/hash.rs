use sha2::{Digest, Sha256};

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    encode_sha256(&Sha256::digest(bytes).into())
}

pub(crate) fn encode_sha256(digest: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for &byte in digest {
        text.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        text.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap_or('0'));
    }
    text
}
