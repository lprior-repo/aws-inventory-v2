use std::error::Error;

pub fn extract_text_from_mem(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    let mut text = String::new();
    let mut index = 0usize;
    while let Some(open) = bytes[index..].iter().position(|byte| *byte == b'(') {
        let start = index + open + 1;
        let mut depth = 1usize;
        let mut buffer: Vec<u8> = Vec::new();
        let mut cursor = start;
        while cursor < bytes.len() && depth > 0 {
            let byte = bytes[cursor];
            if byte == b'\\' && cursor + 1 < bytes.len() {
                let next = bytes[cursor + 1];
                if (b'0'..=b'7').contains(&next) {
                    let mut value: u8 = 0;
                    let mut digits = 0usize;
                    while digits < 3 && cursor + 1 + digits < bytes.len() {
                        let digit = bytes[cursor + 1 + digits];
                        if !(b'0'..=b'7').contains(&digit) {
                            break;
                        }
                        value = value * 8 + (digit - b'0');
                        digits += 1;
                    }
                    buffer.push(value);
                    cursor += 1 + digits;
                } else {
                    buffer.push(match next {
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'b' => 0x08,
                        b'f' => 0x0C,
                        other => other,
                    });
                    cursor += 2;
                }
            } else if byte == b'(' {
                depth += 1;
                buffer.push(byte);
                cursor += 1;
            } else if byte == b')' {
                depth -= 1;
                if depth == 0 { cursor += 1; break; }
                buffer.push(byte);
                cursor += 1;
            } else {
                buffer.push(byte);
                cursor += 1;
            }
        }
        if depth != 0 {
            break;
        }
        text.push_str(&String::from_utf8_lossy(&buffer));
        text.push('\n');
        index = cursor;
        if index >= bytes.len() {
            break;
        }
    }
    if text.is_empty() {
        return Err("no PDF text literals found".into());
    }
    Ok(text)
}
