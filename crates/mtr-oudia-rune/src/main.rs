//! Entry point for the Rune desktop binary.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

fn main() {
    rune::run(mtr_oudia_rune::app_spec());
}
