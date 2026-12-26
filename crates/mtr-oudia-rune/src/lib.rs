//! Rune frontend for `mtr-link-oudia` (Phase 2 shell).

pub mod app;
pub mod async_bridge;
pub mod backend;
pub mod carbon;
pub mod components;
pub mod state;
pub mod step1;
pub mod step2;
pub mod step3;
pub mod step4;
pub mod step5;

pub use app::{AppState, app_spec, poll, setup, view};
pub use carbon::{
    ButtonKind, ButtonStyle, CarbonColors, CarbonSpacing, CarbonTheme, CarbonThemeKind,
    CarbonTypography, NotificationKind, NotificationStyle, TagKind, TagStyle, TileLayer,
    resolve_button_style, resolve_notification_style, resolve_tag_style, resolve_tile_bg,
};
pub use components::{
    carbon_button, carbon_inline_notification, carbon_tag, carbon_text_input, carbon_tile, info_row,
};
pub use state::reanalyze_button_label;
pub use state::{AppStatus, AppStep, MtrShellState, ThemePreference};

pub const MIN_WINDOW_SIZE: (f32, f32) = (800.0, 560.0);
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (960.0, 640.0);
