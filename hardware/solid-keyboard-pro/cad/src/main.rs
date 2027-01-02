//! cargo run --release -p solid-keyboard-pro-cad -- prints | joined | check | check-joined | boards | check-boards | web | guide
mod design;

fn main() -> anyhow::Result<()> {
    keyboard_pro::cli::run(&[design::DESIGN])
}
