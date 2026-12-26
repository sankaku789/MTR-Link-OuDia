//! Entry point for the Rune PoC binary.

#![forbid(unsafe_code)]

fn main() {
    rune::run(mtr_oudia_rune::app_spec());
}
