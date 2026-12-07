//! Opens the PianoRoll on its own with demo state.

#[path = "support/demo.rs"]
mod support;

fn main() {
    support::run(support::Demo::PianoRoll);
}
