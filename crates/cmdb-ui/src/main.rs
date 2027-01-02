#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        clippy::string_slice,
        clippy::panic,
        clippy::let_underscore_must_use,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

pub use makepad_widgets;

use cmdb_ui::{dag, data, explore, frame_harness, investigate, operations, output};
use makepad_widgets::{AppMain, Cx, CxOsApi, Event, app_main};

mod app;
mod chrome;
mod cli;
mod cost;
mod cost_runners;
mod frame_time;
mod graph_view;
#[cfg(test)]
mod handtest;
mod map_filter;
mod ontology;
mod overview;
mod question_library;
mod palette;
mod symmetry;
mod table;
mod tags;
mod templates;
mod tips;
mod topology_impact;
mod topology_path;
mod topology_worker;
mod tsv_budget;
mod ui;
mod worker;
mod workflows;

use crate::app::App;
use crate::cli::Command;

app_main!(App, configure: configure_startup);

fn configure_startup(cx: &mut Cx) {
    match cli::from_process_args() {
        Ok(Command::Run(config)) => {
            use makepad_widgets::makepad_draw::text::fonts::{GlyphRendering, set_glyph_rendering};
            set_glyph_rendering(cx, GlyphRendering::Hybrid);
            data::configure_native_workspace();
            cli::set_startup_config(config);
        }
        Ok(Command::Help) => {
            if let Err(error) = cmdb_ui::output::stdout(format_args!("{}", cli::USAGE)) {
                cmdb_ui::output::stderr(format_args!("cmdb-ui: output failed: {error}\n"));
                std::process::exit(1);
            }
            std::process::exit(0);
        }
        Err(error) => {
            cmdb_ui::output::stderr(format_args!("cmdb-ui: {error}\n\n{}", cli::USAGE));
            std::process::exit(2);
        }
    }
}
