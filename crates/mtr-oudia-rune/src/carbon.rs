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

    /// Rune では論理ピクセルを表す `f32` をそのまま利用する。
    pub const fn px(value: f32) -> f32 {
        value
    }
}

/// Carbon Design System v11 のタイポグラフィスタイル (フォントサイズ・行高のサブセット)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarbonTypeStyle {
    pub font_size: f32,
    pub line_height: f32,
}

impl CarbonTypeStyle {
    pub const fn new(font_size: f32, line_height: f32) -> Self {
        Self {
            font_size,
            line_height,
        }
    }

    pub const fn font_size_px(self) -> f32 {
        self.font_size
    }

    pub const fn line_height_px(self) -> f32 {
        self.line_height
    }
}

/// Carbon Design System v11 のタイポグラフィスケール (サイズ・行高サブセット)。
pub struct CarbonTypography;

impl CarbonTypography {
    pub const LABEL_01: CarbonTypeStyle = CarbonTypeStyle::new(12.0, 16.0);
    pub const BODY_COMPACT_01: CarbonTypeStyle = CarbonTypeStyle::new(14.0, 18.0);
    pub const BODY_01: CarbonTypeStyle = CarbonTypeStyle::new(14.0, 20.0);
    pub const HEADING_COMPACT_01: CarbonTypeStyle = CarbonTypeStyle::new(14.0, 18.0);
    pub const HEADING_02: CarbonTypeStyle = CarbonTypeStyle::new(16.0, 24.0);
    pub const HEADING_03: CarbonTypeStyle = CarbonTypeStyle::new(20.0, 28.0);
    pub const HEADING_04: CarbonTypeStyle = CarbonTypeStyle::new(28.0, 36.0);

    /// Rune では論理ピクセルを表す `f32` をそのまま利用する。
    pub const fn px(value: f32) -> f32 {
        value
    }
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

/// Carbon Design System v11 のボタン種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Tertiary,
    Ghost,
    Danger,
}

/// [`resolve_button_style`] が返すボタンの解決済みスタイル色。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonStyle {
    pub bg: Color,
    pub hover_bg: Color,
    pub active_bg: Color,
    pub text: Color,
    pub border: Color,
    pub border_width: f32,
}

/// テーマ・ボタン種別・無効状態からボタンの配色を解決する。
pub fn resolve_button_style(theme: &CarbonTheme, kind: ButtonKind, disabled: bool) -> ButtonStyle {
    let c = &theme.colors;

    if disabled {
        return match kind {
            ButtonKind::Primary
            | ButtonKind::Secondary
            | ButtonKind::Tertiary
            | ButtonKind::Danger => ButtonStyle {
                bg: c.button_disabled,
                hover_bg: c.button_disabled,
                active_bg: c.button_disabled,
                text: c.text_on_color_disabled,
                border: Color::TRANSPARENT,
                border_width: 0.0,
            },
            ButtonKind::Ghost => ButtonStyle {
                bg: Color::TRANSPARENT,
                hover_bg: Color::TRANSPARENT,
                active_bg: Color::TRANSPARENT,
                text: c.text_disabled,
                border: Color::TRANSPARENT,
                border_width: 0.0,
            },
        };
    }

    let link_text = match theme.kind {
        CarbonThemeKind::Gray100 => Color::srgb(0x78a9ff),
        CarbonThemeKind::Gray10 => Color::srgb(0x0f62fe),
    };

    match kind {
        ButtonKind::Primary => ButtonStyle {
            bg: c.button_primary,
            hover_bg: c.button_primary_hover,
            active_bg: c.button_primary_active,
            text: c.text_on_color,
            border: Color::TRANSPARENT,
            border_width: 0.0,
        },
        ButtonKind::Secondary => ButtonStyle {
            bg: c.button_secondary,
            hover_bg: c.button_secondary_hover,
            active_bg: c.button_secondary_active,
            text: c.text_on_color,
            border: Color::TRANSPARENT,
            border_width: 0.0,
        },
        ButtonKind::Tertiary => ButtonStyle {
            bg: Color::TRANSPARENT,
            hover_bg: c.layer_hover_01,
            active_bg: match theme.kind {
                CarbonThemeKind::Gray100 => c.layer_02,
                CarbonThemeKind::Gray10 => c.border_subtle,
            },
            text: link_text,
            border: link_text,
            border_width: 1.0,
        },
        ButtonKind::Ghost => {
            // Carbon v11 の Ghost ボタンは透明背景に link-primary 文字色、
            // ホバー・アクティブ時は背景トーンを重ねる。
            let (active_bg, text) = match theme.kind {
                CarbonThemeKind::Gray100 => (c.layer_02, link_text),
                CarbonThemeKind::Gray10 => (c.border_subtle, link_text),
            };
            ButtonStyle {
                bg: Color::TRANSPARENT,
                hover_bg: c.layer_hover_01,
                active_bg,
                text,
                border: Color::TRANSPARENT,
                border_width: 0.0,
            }
        }
        ButtonKind::Danger => ButtonStyle {
            bg: c.support_error,
            hover_bg: c.support_error.alpha(0.9),
            active_bg: c.support_error.alpha(0.8),
            text: c.text_on_color,
            border: Color::TRANSPARENT,
            border_width: 0.0,
        },
    }
}

/// Carbon Design System v11 の Tile レイヤー種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileLayer {
    Layer01,
    Layer02,
}

/// Tile レイヤーに対応する背景色を解決する。
pub fn resolve_tile_bg(theme: &CarbonTheme, layer: TileLayer) -> Color {
    match layer {
        TileLayer::Layer01 => theme.colors.layer_01,
        TileLayer::Layer02 => theme.colors.layer_02,
    }
}

/// Carbon Design System v11 の Tag 種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagKind {
    Gray,
    Blue,
    Green,
    Red,
    WarmGray,
    CoolGray,
}

/// [`resolve_tag_style`] が返す Tag の解決済みスタイル色。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagStyle {
    pub bg: Color,
    pub text: Color,
}

/// Carbon v11 の Tag 専用配色（`support_*` とは独立した 20/70・70/20 トーン）を解決する。
pub fn resolve_tag_style(theme: &CarbonTheme, kind: TagKind) -> TagStyle {
    match (theme.kind, kind) {
        (CarbonThemeKind::Gray100, TagKind::Blue) => TagStyle {
            bg: Color::srgb(0x0043ce),
            text: Color::srgb(0xd0e2ff),
        },
        (CarbonThemeKind::Gray100, TagKind::Green) => TagStyle {
            bg: Color::srgb(0x0e6027),
            text: Color::srgb(0xa7f0ba),
        },
        (CarbonThemeKind::Gray100, TagKind::Red) => TagStyle {
            bg: Color::srgb(0xa2191f),
            text: Color::srgb(0xffd7d9),
        },
        (CarbonThemeKind::Gray100, TagKind::WarmGray) => TagStyle {
            bg: Color::srgb(0x565151),
            text: Color::srgb(0xe5e0df),
        },
        (CarbonThemeKind::Gray100, TagKind::Gray | TagKind::CoolGray) => TagStyle {
            bg: Color::srgb(0x4d5358),
            text: Color::srgb(0xdde1e6),
        },
        (CarbonThemeKind::Gray10, TagKind::Blue) => TagStyle {
            bg: Color::srgb(0xd0e2ff),
            text: Color::srgb(0x0043ce),
        },
        (CarbonThemeKind::Gray10, TagKind::Green) => TagStyle {
            bg: Color::srgb(0xa7f0ba),
            text: Color::srgb(0x0e6027),
        },
        (CarbonThemeKind::Gray10, TagKind::Red) => TagStyle {
            bg: Color::srgb(0xffd7d9),
            text: Color::srgb(0xa2191f),
        },
        (CarbonThemeKind::Gray10, TagKind::WarmGray) => TagStyle {
            bg: Color::srgb(0xe5e0df),
            text: Color::srgb(0x3c3838),
        },
        (CarbonThemeKind::Gray10, TagKind::Gray | TagKind::CoolGray) => TagStyle {
            bg: Color::srgb(0xdde1e6),
            text: Color::srgb(0x343a3f),
        },
    }
}

/// Carbon Design System v11 の InlineNotification 種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationKind {
    Info,
    Success,
    Warning,
    Error,
}

/// [`resolve_notification_style`] が返す通知の解決済みスタイル色。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotificationStyle {
    pub accent: Color,
    pub bg: Color,
    pub border: Color,
    pub title_text: Color,
    pub subtitle_text: Color,
}

/// テーマと通知種別から InlineNotification の配色を解決する。
pub fn resolve_notification_style(
    theme: &CarbonTheme,
    kind: NotificationKind,
) -> NotificationStyle {
    let c = &theme.colors;
    let accent = match kind {
        NotificationKind::Info => c.support_info,
        NotificationKind::Success => c.support_success,
        NotificationKind::Warning => c.support_warning,
        NotificationKind::Error => c.support_error,
    };

    NotificationStyle {
        accent,
        bg: c.layer_01,
        border: c.border_subtle,
        title_text: c.text_primary,
        subtitle_text: c.text_secondary,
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

    #[test]
    fn spacing_constants_and_px_helper_match_spec() {
        assert_eq!(CarbonSpacing::SP_01, 2.0);
        assert_eq!(CarbonSpacing::SP_02, 4.0);
        assert_eq!(CarbonSpacing::SP_03, 8.0);
        assert_eq!(CarbonSpacing::SP_04, 12.0);
        assert_eq!(CarbonSpacing::SP_05, 16.0);
        assert_eq!(CarbonSpacing::SP_06, 24.0);
        assert_eq!(CarbonSpacing::SP_07, 32.0);

        assert_eq!(CarbonSpacing::px(CarbonSpacing::SP_01), 2.0);
        assert_eq!(CarbonSpacing::px(CarbonSpacing::SP_03), 8.0);
        assert_eq!(CarbonSpacing::px(CarbonSpacing::SP_07), 32.0);
    }

    #[test]
    fn typography_constants_and_px_helper_match_spec() {
        assert_eq!(CarbonTypography::LABEL_01, CarbonTypeStyle::new(12.0, 16.0));
        assert_eq!(
            CarbonTypography::BODY_COMPACT_01,
            CarbonTypeStyle::new(14.0, 18.0)
        );
        assert_eq!(CarbonTypography::BODY_01, CarbonTypeStyle::new(14.0, 20.0));
        assert_eq!(
            CarbonTypography::HEADING_COMPACT_01,
            CarbonTypeStyle::new(14.0, 18.0)
        );
        assert_eq!(
            CarbonTypography::HEADING_02,
            CarbonTypeStyle::new(16.0, 24.0)
        );
        assert_eq!(
            CarbonTypography::HEADING_03,
            CarbonTypeStyle::new(20.0, 28.0)
        );
        assert_eq!(
            CarbonTypography::HEADING_04,
            CarbonTypeStyle::new(28.0, 36.0)
        );

        assert_eq!(CarbonTypography::LABEL_01.font_size_px(), 12.0);
        assert_eq!(CarbonTypography::LABEL_01.line_height_px(), 16.0);
        assert_eq!(CarbonTypography::HEADING_04.font_size_px(), 28.0);
        assert_eq!(CarbonTypography::px(14.0), 14.0);
    }

    const ALL_BUTTON_KINDS: [ButtonKind; 5] = [
        ButtonKind::Primary,
        ButtonKind::Secondary,
        ButtonKind::Tertiary,
        ButtonKind::Ghost,
        ButtonKind::Danger,
    ];
    const ALL_TAG_KINDS: [TagKind; 6] = [
        TagKind::Gray,
        TagKind::Blue,
        TagKind::Green,
        TagKind::Red,
        TagKind::WarmGray,
        TagKind::CoolGray,
    ];
    const ALL_NOTIFICATION_KINDS: [NotificationKind; 4] = [
        NotificationKind::Info,
        NotificationKind::Success,
        NotificationKind::Warning,
        NotificationKind::Error,
    ];
    const ALL_THEME_KINDS: [CarbonThemeKind; 2] =
        [CarbonThemeKind::Gray100, CarbonThemeKind::Gray10];

    #[test]
    fn button_style_resolves_all_kinds_states_and_themes() {
        for theme_kind in ALL_THEME_KINDS {
            let theme = CarbonTheme::from_kind(theme_kind);
            let c = &theme.colors;

            let primary_enabled = resolve_button_style(&theme, ButtonKind::Primary, false);
            assert_eq!(primary_enabled.bg, c.button_primary);
            assert_eq!(primary_enabled.hover_bg, c.button_primary_hover);
            assert_eq!(primary_enabled.active_bg, c.button_primary_active);
            assert_eq!(primary_enabled.text, c.text_on_color);
            assert_ne!(primary_enabled.bg, primary_enabled.text);

            let secondary_enabled = resolve_button_style(&theme, ButtonKind::Secondary, false);
            assert_eq!(secondary_enabled.bg, c.button_secondary);
            assert_eq!(secondary_enabled.hover_bg, c.button_secondary_hover);
            assert_eq!(secondary_enabled.active_bg, c.button_secondary_active);
            assert_eq!(secondary_enabled.text, c.text_on_color);
            assert_ne!(secondary_enabled.bg, secondary_enabled.text);

            let ghost_enabled = resolve_button_style(&theme, ButtonKind::Ghost, false);
            assert_eq!(ghost_enabled.bg.a, 0.0);
            assert_eq!(ghost_enabled.hover_bg, c.layer_hover_01);
            assert_ne!(ghost_enabled.bg, ghost_enabled.text);
            assert_ne!(ghost_enabled.hover_bg, ghost_enabled.text);
            assert_ne!(ghost_enabled.active_bg, ghost_enabled.text);

            let tertiary_enabled = resolve_button_style(&theme, ButtonKind::Tertiary, false);
            assert_eq!(tertiary_enabled.bg.a, 0.0);
            assert_eq!(tertiary_enabled.border_width, 1.0);
            assert_ne!(tertiary_enabled.border, Color::TRANSPARENT);
            assert_ne!(tertiary_enabled.bg, tertiary_enabled.text);
            assert_ne!(tertiary_enabled.hover_bg, tertiary_enabled.text);
            assert_ne!(tertiary_enabled.active_bg, tertiary_enabled.text);

            let danger_enabled = resolve_button_style(&theme, ButtonKind::Danger, false);
            assert_eq!(danger_enabled.bg, c.support_error);
            assert_ne!(danger_enabled.bg, danger_enabled.text);
            assert_ne!(danger_enabled.hover_bg, danger_enabled.text);
            assert_ne!(danger_enabled.active_bg, danger_enabled.text);

            for kind in ALL_BUTTON_KINDS {
                let disabled_style = resolve_button_style(&theme, kind, true);
                assert_ne!(
                    disabled_style.bg, disabled_style.text,
                    "disabled button bg and text must differ for {kind:?} in {theme_kind:?}"
                );
                assert_eq!(disabled_style.bg, disabled_style.hover_bg);
                assert_eq!(disabled_style.bg, disabled_style.active_bg);

                match kind {
                    ButtonKind::Primary
                    | ButtonKind::Secondary
                    | ButtonKind::Tertiary
                    | ButtonKind::Danger => {
                        assert_eq!(disabled_style.bg, c.button_disabled);
                        assert_eq!(disabled_style.text, c.text_on_color_disabled);
                    }
                    ButtonKind::Ghost => {
                        assert_eq!(disabled_style.bg.a, 0.0);
                        assert_eq!(disabled_style.text, c.text_disabled);
                    }
                }
            }
        }
    }

    #[test]
    fn tile_bg_resolves_layer_01_and_layer_02() {
        for theme_kind in ALL_THEME_KINDS {
            let theme = CarbonTheme::from_kind(theme_kind);
            assert_eq!(
                resolve_tile_bg(&theme, TileLayer::Layer01),
                theme.colors.layer_01
            );
            assert_eq!(
                resolve_tile_bg(&theme, TileLayer::Layer02),
                theme.colors.layer_02
            );
            assert_ne!(
                resolve_tile_bg(&theme, TileLayer::Layer01),
                resolve_tile_bg(&theme, TileLayer::Layer02)
            );
        }
    }

    #[test]
    fn tag_style_has_distinct_bg_and_text_without_reusing_support_tokens() {
        for theme_kind in ALL_THEME_KINDS {
            let theme = CarbonTheme::from_kind(theme_kind);
            let c = &theme.colors;
            let support_colors = [
                c.support_info,
                c.support_success,
                c.support_warning,
                c.support_error,
            ];

            for kind in ALL_TAG_KINDS {
                let style = resolve_tag_style(&theme, kind);
                assert_ne!(
                    style.bg, style.text,
                    "tag bg and text must differ for {kind:?} in {theme_kind:?}"
                );
                assert!(
                    !support_colors.contains(&style.bg),
                    "tag bg must not reuse support_* tokens for {kind:?} in {theme_kind:?}"
                );
            }
        }

        let dark = CarbonTheme::from_kind(CarbonThemeKind::Gray100);
        assert_eq!(
            resolve_tag_style(&dark, TagKind::WarmGray).text,
            Color::srgb(0xe5e0df)
        );
        assert_eq!(
            resolve_tag_style(&dark, TagKind::Gray).text,
            Color::srgb(0xdde1e6)
        );
        assert_eq!(
            resolve_tag_style(&dark, TagKind::CoolGray).text,
            Color::srgb(0xdde1e6)
        );
    }

    #[test]
    fn notification_style_resolves_support_accents_and_surface_colors() {
        for theme_kind in ALL_THEME_KINDS {
            let theme = CarbonTheme::from_kind(theme_kind);
            let c = &theme.colors;

            for kind in ALL_NOTIFICATION_KINDS {
                let style = resolve_notification_style(&theme, kind);
                let expected_accent = match kind {
                    NotificationKind::Info => c.support_info,
                    NotificationKind::Success => c.support_success,
                    NotificationKind::Warning => c.support_warning,
                    NotificationKind::Error => c.support_error,
                };

                assert_eq!(style.accent, expected_accent);
                assert_eq!(style.bg, c.layer_01);
                assert_eq!(style.border, c.border_subtle);
                assert_eq!(style.title_text, c.text_primary);
                assert_eq!(style.subtitle_text, c.text_secondary);
                assert_ne!(style.bg, style.title_text);
                assert_ne!(style.bg, style.subtitle_text);
            }
        }
    }
}
