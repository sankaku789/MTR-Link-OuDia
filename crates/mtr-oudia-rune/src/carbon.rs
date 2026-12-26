//! Carbon Design System v11 colour tokens for the Rune PoC.
//!
//! The palette mirrors `crates/mtr-oudia-gpui/src/carbon/tokens.rs` so the Phase 0 shell uses the
//! same Gray 100 (dark) / Gray 10 (light) policy as the existing GPUI application.

use rune::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CarbonThemeKind {
    /// Carbon Gray 100 (dark).
    #[default]
    Gray100,
    /// Carbon Gray 10 (light).
    Gray10,
}

impl CarbonThemeKind {
    pub const fn toggle(self) -> Self {
        match self {
            Self::Gray100 => Self::Gray10,
            Self::Gray10 => Self::Gray100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarbonColors {
    pub background: Color,
    pub layer_01: Color,
    pub layer_02: Color,
    pub layer_hover_01: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_disabled: Color,
    pub text_on_color: Color,
    pub text_on_color_disabled: Color,
    pub button_primary: Color,
    pub button_primary_hover: Color,
    pub button_primary_active: Color,
    pub button_secondary: Color,
    pub button_secondary_hover: Color,
    pub button_secondary_active: Color,
    pub button_disabled: Color,
    pub support_info: Color,
    pub support_success: Color,
    pub support_warning: Color,
    pub support_error: Color,
    pub focus: Color,
    pub focus_inset: Color,
}

impl CarbonColors {
    pub fn from_kind(kind: CarbonThemeKind) -> Self {
        match kind {
            CarbonThemeKind::Gray100 => Self::gray_100(),
            CarbonThemeKind::Gray10 => Self::gray_10(),
        }
    }

    /// Carbon Gray 100 (dark) tokens.
    pub fn gray_100() -> Self {
        Self {
            background: Color::srgb(0x161616),
            layer_01: Color::srgb(0x262626),
            layer_02: Color::srgb(0x393939),
            layer_hover_01: Color::srgb(0x333333),
            border_subtle: Color::srgb(0x393939),
            border_strong: Color::srgb(0x6f6f6f),
            text_primary: Color::srgb(0xf4f4f4),
            text_secondary: Color::srgb(0xc6c6c6),
            text_disabled: Color::srgb(0xf4f4f4).alpha(0.25),
            text_on_color: Color::srgb(0xffffff),
            text_on_color_disabled: Color::srgb(0xffffff).alpha(0.25),
            button_primary: Color::srgb(0x0f62fe),
            button_primary_hover: Color::srgb(0x0353e9),
            button_primary_active: Color::srgb(0x002d9c),
            button_secondary: Color::srgb(0x6f6f6f),
            button_secondary_hover: Color::srgb(0x606060),
            button_secondary_active: Color::srgb(0x393939),
            button_disabled: Color::srgb(0x525252),
            support_info: Color::srgb(0x4589ff),
            support_success: Color::srgb(0x42be65),
            support_warning: Color::srgb(0xf1c21b),
            support_error: Color::srgb(0xfa4d56),
            focus: Color::srgb(0xffffff),
            focus_inset: Color::srgb(0x161616),
        }
    }

    /// Carbon Gray 10 (light) tokens.
    pub fn gray_10() -> Self {
        Self {
            background: Color::srgb(0xf4f4f4),
            layer_01: Color::srgb(0xffffff),
            layer_02: Color::srgb(0xf4f4f4),
            layer_hover_01: Color::srgb(0xe8e8e8),
            border_subtle: Color::srgb(0xe0e0e0),
            border_strong: Color::srgb(0x8d8d8d),
            text_primary: Color::srgb(0x161616),
            text_secondary: Color::srgb(0x525252),
            text_disabled: Color::srgb(0x161616).alpha(0.25),
            text_on_color: Color::srgb(0xffffff),
            text_on_color_disabled: Color::srgb(0x8d8d8d),
            button_primary: Color::srgb(0x0f62fe),
            button_primary_hover: Color::srgb(0x0353e9),
            button_primary_active: Color::srgb(0x002d9c),
            button_secondary: Color::srgb(0x393939),
            button_secondary_hover: Color::srgb(0x4c4c4c),
            button_secondary_active: Color::srgb(0x6f6f6f),
            button_disabled: Color::srgb(0xc6c6c6),
            support_info: Color::srgb(0x0043ce),
            support_success: Color::srgb(0x198038),
            support_warning: Color::srgb(0xf1c21b),
            support_error: Color::srgb(0xda1e28),
            focus: Color::srgb(0x0f62fe),
            focus_inset: Color::srgb(0xffffff),
        }
    }
}

/// Carbon Design System v11 spacing scale subset (8 px base).
pub struct CarbonSpacing;

impl CarbonSpacing {
    pub const SP_01: f32 = 2.0;
    pub const SP_02: f32 = 4.0;
    pub const SP_03: f32 = 8.0;
    pub const SP_04: f32 = 12.0;
    pub const SP_05: f32 = 16.0;
    pub const SP_06: f32 = 24.0;
    pub const SP_07: f32 = 32.0;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarbonTheme {
    pub kind: CarbonThemeKind,
    pub colors: CarbonColors,
}

impl Default for CarbonTheme {
    fn default() -> Self {
        Self::from_kind(CarbonThemeKind::default())
    }
}

impl CarbonTheme {
    pub fn from_kind(kind: CarbonThemeKind) -> Self {
        Self {
            kind,
            colors: CarbonColors::from_kind(kind),
        }
    }

    pub fn toggle(&mut self) {
        *self = Self::from_kind(self.kind.toggle());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_kind_toggle_switches_between_gray100_and_gray10() {
        assert_eq!(CarbonThemeKind::Gray100.toggle(), CarbonThemeKind::Gray10);
        assert_eq!(CarbonThemeKind::Gray10.toggle(), CarbonThemeKind::Gray100);
    }

    #[test]
    fn carbon_theme_default_is_gray_100() {
        let theme = CarbonTheme::default();
        assert_eq!(theme.kind, CarbonThemeKind::Gray100);
        assert_eq!(theme.colors, CarbonColors::gray_100());
    }

    #[test]
    fn carbon_theme_from_kind_and_toggle_update_colors() {
        let mut theme = CarbonTheme::from_kind(CarbonThemeKind::Gray100);
        theme.toggle();
        assert_eq!(theme.kind, CarbonThemeKind::Gray10);
        assert_eq!(theme.colors, CarbonColors::gray_10());
        theme.toggle();
        assert_eq!(theme.kind, CarbonThemeKind::Gray100);
        assert_eq!(theme.colors, CarbonColors::gray_100());
    }

    #[test]
    fn colors_match_carbon_v11_gray100_and_gray10_spec() {
        let dark = CarbonColors::gray_100();
        assert_eq!(dark.background, Color::srgb(0x161616));
        assert_eq!(dark.layer_01, Color::srgb(0x262626));
        assert_eq!(dark.layer_02, Color::srgb(0x393939));
        assert_eq!(dark.border_subtle, Color::srgb(0x393939));
        assert_eq!(dark.text_primary, Color::srgb(0xf4f4f4));
        assert_eq!(dark.text_secondary, Color::srgb(0xc6c6c6));
        assert_eq!(dark.button_primary, Color::srgb(0x0f62fe));
        assert_eq!(dark.support_error, Color::srgb(0xfa4d56));

        let light = CarbonColors::gray_10();
        assert_eq!(light.background, Color::srgb(0xf4f4f4));
        assert_eq!(light.layer_01, Color::srgb(0xffffff));
        assert_eq!(light.layer_02, Color::srgb(0xf4f4f4));
        assert_eq!(light.border_subtle, Color::srgb(0xe0e0e0));
        assert_eq!(light.text_primary, Color::srgb(0x161616));
        assert_eq!(light.text_secondary, Color::srgb(0x525252));
        assert_eq!(light.button_primary, Color::srgb(0x0f62fe));
        assert_eq!(light.support_error, Color::srgb(0xda1e28));
    }
}
