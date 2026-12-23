#[path = "../../crates/assessment/src/report/html/decision.rs"]
mod production_standalone_html_decision;

#[cfg_attr(flux, flux::sig(fn(code: u32) -> u8[if code == 38 { 1 } else if code == 60 { 2 } else if code == 62 { 3 } else if code == 34 { 4 } else if code == 39 { 5 } else { 0 }]))]
fn markup_escape_code_is_exact(code: u32) -> u8 {
    production_standalone_html_decision::escape_code(code)
}

#[cfg_attr(flux, flux::sig(fn(entries: usize, rendered: usize) -> bool[entries == rendered]))]
fn every_action_window_entry_is_emitted(entries: usize, rendered: usize) -> bool {
    production_standalone_html_decision::window_entries_rendered(entries, rendered)
}

#[cfg_attr(flux, flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit]))]
fn rendered_document_respects_byte_limit(actual: usize, limit: usize) -> bool {
    production_standalone_html_decision::within_render_limit(actual, limit)
}

#[cfg_attr(flux, flux::sig(fn(src: bool, href_network: bool) -> bool[!src && !href_network]))]
fn external_assets_are_absent(src: bool, href_network: bool) -> bool {
    production_standalone_html_decision::external_assets_absent(src, href_network)
}
