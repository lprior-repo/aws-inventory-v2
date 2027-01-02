use std::error::Error;

pub fn extract_text_lopdf(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    let doc = lopdf::Document::load_mem(bytes)?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    let text = doc.extract_text(&pages)?;
    Ok(text)
}
