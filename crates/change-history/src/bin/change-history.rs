use change_history::diff::diff_snapshots;
use change_history::fixtures::{fixture_current, fixture_previous};
use change_history::panel::render_panel;

fn main() {
    println!(
        "{}",
        render_panel(&diff_snapshots(&fixture_previous(), &fixture_current()))
    );
}
