//! Entry point for the Rune desktop binary.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

fn main() {
    // winresource::set_icon in build.rs embeds the application icon as resource 1.
    #[cfg(windows)]
    rune::set_app_icon_resource(1);

    rune::run(mtr_oudia_rune::app_spec());
}
