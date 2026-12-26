//! Carbon Design System v11 components built with Rune `El`s.

use rune::{Cursor, El, IntoPressHandler, TextEdit, TextStyle, col, row, text, text_input};

use crate::carbon::{
    ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, NotificationKind, TagKind, TileLayer,
    resolve_button_style, resolve_notification_style, resolve_tag_style, resolve_tile_bg,
};

fn carbon_text_style(font_size: f32, line_height: f32, weight: f32) -> TextStyle {
    TextStyle::new(font_size, weight).lh(line_height)
}

pub fn carbon_button<M>(
    key: impl Into<String>,
    label: impl Into<String>,
    kind: ButtonKind,
    disabled: bool,
    theme: &CarbonTheme,
    on_press: impl IntoPressHandler<M>,
) -> El {
    let key = key.into();
    let label = label.into();
    let style = resolve_button_style(theme, kind, disabled);
    let text_style = carbon_text_style(
        CarbonTypography::BODY_COMPACT_01.font_size,
        CarbonTypography::BODY_COMPACT_01.line_height,
        400.0,
    );

    let mut button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .h(40.0)
        .px(CarbonSpacing::SP_05)
        .center_y()
        .justify_center()
        .fill(style.bg)
        .hover_fill(style.hover_bg)
        .press_fill(style.active_bg)
        .child(text(label).font(text_style).color(style.text).nowrap());

    if style.border_width > 0.0 {
        button = button.border(style.border_width, style.border);
    }
    if disabled {
        button.disabled(true).cursor(Cursor::NotAllowed)
    } else {
        button
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(on_press)
    }
}

pub fn carbon_tile(key: impl Into<String>, layer: TileLayer, theme: &CarbonTheme) -> El {
    let key = key.into();
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_04)
        .padding(CarbonSpacing::SP_05)
        .fill(resolve_tile_bg(theme, layer))
        .border(1.0, theme.colors.border_subtle)
}

pub fn carbon_tag(
    key: impl Into<String>,
    label: impl Into<String>,
    kind: TagKind,
    theme: &CarbonTheme,
) -> El {
    let key = key.into();
    let label = label.into();
    let style = resolve_tag_style(theme, kind);
    let text_style = carbon_text_style(
        CarbonTypography::LABEL_01.font_size,
        CarbonTypography::LABEL_01.line_height,
        500.0,
    );
    row()
        .key(key.clone())
        .h(24.0)
        .min_w(32.0)
        .px(CarbonSpacing::SP_03)
        .center_y()
        .justify_center()
        .radius(12.0)
        .fill(style.bg)
        .child(
            text(label)
                .key(format!("{key}-text"))
                .font(text_style)
                .color(style.text)
                .nowrap(),
        )
}

pub fn carbon_inline_notification(
    key: impl Into<String>,
    kind: NotificationKind,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    theme: &CarbonTheme,
) -> El {
    let key = key.into();
    let title = title.into();
    let subtitle = subtitle.into();
    let style = resolve_notification_style(theme, kind);
    let badge = match kind {
        NotificationKind::Info => "[i]",
        NotificationKind::Success => "[OK]",
        NotificationKind::Warning => "[!]",
        NotificationKind::Error => "[X]",
    };
    let accessible_label = if subtitle.is_empty() {
        title.clone()
    } else {
        format!("{title}: {subtitle}")
    };
    let badge_style = carbon_text_style(
        CarbonTypography::LABEL_01.font_size,
        CarbonTypography::LABEL_01.line_height,
        700.0,
    );
    let title_style = carbon_text_style(
        CarbonTypography::HEADING_COMPACT_01.font_size,
        CarbonTypography::HEADING_COMPACT_01.line_height,
        600.0,
    );
    let subtitle_style = carbon_text_style(
        CarbonTypography::BODY_COMPACT_01.font_size,
        CarbonTypography::BODY_COMPACT_01.line_height,
        400.0,
    );

    let mut content = col()
        .key(format!("{key}-content"))
        .grow(1.0)
        .min_w(0.0)
        .gap(CarbonSpacing::SP_01)
        .px(CarbonSpacing::SP_05)
        .py(CarbonSpacing::SP_04)
        .child(
            row()
                .key(format!("{key}-header"))
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_03)
                .center_y()
                .child(
                    text(badge)
                        .key(format!("{key}-badge"))
                        .shrink_by(0.0)
                        .font(badge_style)
                        .color(style.accent)
                        .nowrap(),
                )
                .child(
                    text(title)
                        .key(format!("{key}-title"))
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap()
                        .font(title_style)
                        .color(style.title_text),
                ),
        );
    if !subtitle.is_empty() {
        content = content.child(
            text(subtitle)
                .key(format!("{key}-subtitle"))
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(subtitle_style)
                .color(style.subtitle_text),
        );
    }

    row()
        .key(key.clone())
        .role("status")
        .label(accessible_label)
        .w_full()
        .min_w(0.0)
        .min_h(48.0)
        .fill(style.bg)
        .border(1.0, style.border)
        .child(
            col()
                .key(format!("{key}-accent"))
                .w(3.0)
                .shrink_by(0.0)
                .fill(style.accent),
        )
        .child(content)
}

pub fn carbon_text_input<S: 'static>(
    key: impl Into<String>,
    label: &str,
    edit: &TextEdit,
    theme: &CarbonTheme,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let key = key.into();
    let colors = &theme.colors;
    let label_style = carbon_text_style(
        CarbonTypography::LABEL_01.font_size,
        CarbonTypography::LABEL_01.line_height,
        400.0,
    );
    let input_style = carbon_text_style(
        CarbonTypography::BODY_01.font_size,
        CarbonTypography::BODY_01.line_height,
        400.0,
    );
    col()
        .key(format!("{key}-container"))
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_02)
        .child(
            text(label)
                .key(format!("{key}-label"))
                .font(label_style)
                .color(colors.text_secondary)
                .nowrap(),
        )
        .child(
            row()
                .key(format!("{key}-frame"))
                .w_full()
                .h(40.0)
                .px(CarbonSpacing::SP_04)
                .center_y()
                .fill(colors.layer_02)
                .border(1.0, colors.border_strong)
                .child(
                    text_input(edit, input_style)
                        .key(key)
                        .w_full()
                        .grow(1.0)
                        .min_w(0.0)
                        .single_line()
                        .label(label)
                        .color(colors.text_primary)
                        .placeholder(label, colors.text_secondary.alpha(0.7))
                        .caret(colors.button_primary, colors.button_primary.alpha(0.2))
                        .on_edit(on_edit),
                ),
        )
}

pub fn info_row(
    key: impl Into<String>,
    label: &str,
    value: impl Into<String>,
    theme: &CarbonTheme,
) -> El {
    let key = key.into();
    let value = value.into();
    let colors = &theme.colors;
    let label_style = carbon_text_style(
        CarbonTypography::LABEL_01.font_size,
        CarbonTypography::LABEL_01.line_height,
        400.0,
    );
    let value_style = carbon_text_style(
        CarbonTypography::BODY_01.font_size,
        CarbonTypography::BODY_01.line_height,
        400.0,
    );
    row()
        .key(key.clone())
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_03)
        .center_y()
        .child(
            text(label)
                .key(format!("{key}-label"))
                .shrink_by(0.0)
                .font(label_style)
                .color(colors.text_secondary)
                .nowrap(),
        )
        .child(
            text(value)
                .key(format!("{key}-value"))
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .font(value_style)
                .color(colors.text_primary),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    #[derive(Default)]
    struct ClickState {
        clicks: usize,
    }

    fn run<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El, size: (f32, f32)) -> Runtime<S> {
        let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn click<S: 'static>(rt: &mut Runtime<S>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key: {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn find_element<S: 'static>(rt: &Runtime<S>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element: {key}"))
    }

    fn no_selection(_: &ClickState, _: &mut Cx<ClickState>) -> El {
        let theme = CarbonTheme::default();
        col()
            .key("root")
            .w_full()
            .h_full()
            .fill(theme.colors.background)
            .child(carbon_button(
                "btn-primary",
                "実行",
                ButtonKind::Primary,
                false,
                &theme,
                |state: &mut ClickState| {
                    state.clicks += 1;
                },
            ))
    }

    #[test]
    fn carbon_button_invokes_handler_when_enabled_and_has_button_a11y_metadata() {
        let mut rt = run(ClickState::default(), no_selection, (320.0, 200.0));
        let element = find_element(&rt, "btn-primary");
        assert_eq!(element.role, "button");
        assert_eq!(element.label.as_deref(), Some("実行"));
        assert!(!element.disabled);

        click(&mut rt, "btn-primary");
        assert_eq!(rt.state.clicks, 1);
        assert_eq!(find_element(&rt, "btn-primary").rect[3], 40.0);

        let tree = rt.accessibility_tree();
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("btn-primary"))
            .expect("button in accessibility tree");
        assert_eq!(node.label(), Some("実行"));
    }

    #[test]
    fn carbon_button_disabled_ignores_clicks_and_announces_disabled() {
        fn view(_: &ClickState, _: &mut Cx<ClickState>) -> El {
            let theme = CarbonTheme::default();
            col()
                .key("root")
                .w_full()
                .h_full()
                .fill(theme.colors.background)
                .child(carbon_button(
                    "btn-disabled",
                    "実行不可",
                    ButtonKind::Danger,
                    true,
                    &theme,
                    |state: &mut ClickState| {
                        state.clicks += 1;
                    },
                ))
        }

        let mut rt = run(ClickState::default(), view, (320.0, 200.0));
        let element = find_element(&rt, "btn-disabled");
        assert_eq!(element.role, "button");
        assert_eq!(element.label.as_deref(), Some("実行不可"));
        assert!(element.disabled);

        click(&mut rt, "btn-disabled");
        assert_eq!(rt.state.clicks, 0);
    }

    #[test]
    fn carbon_button_renders_all_five_carbon_kinds_with_resolved_styles() {
        fn view(_: &ClickState, _: &mut Cx<ClickState>) -> El {
            let theme = CarbonTheme::default();
            let mut buttons = row()
                .key("root")
                .w_full()
                .h_full()
                .gap(8.0)
                .fill(theme.colors.background);
            for (key, label, kind) in [
                ("kind-primary", "Primary", ButtonKind::Primary),
                ("kind-secondary", "Secondary", ButtonKind::Secondary),
                ("kind-tertiary", "Tertiary", ButtonKind::Tertiary),
                ("kind-ghost", "Ghost", ButtonKind::Ghost),
                ("kind-danger", "Danger", ButtonKind::Danger),
            ] {
                buttons = buttons.child(carbon_button(
                    key,
                    label,
                    kind,
                    false,
                    &theme,
                    |_: &mut ClickState| {},
                ));
            }
            buttons
        }

        let rt = run(ClickState::default(), view, (900.0, 200.0));
        let theme = CarbonTheme::default();
        for (key, kind) in [
            ("kind-primary", ButtonKind::Primary),
            ("kind-secondary", ButtonKind::Secondary),
            ("kind-tertiary", ButtonKind::Tertiary),
            ("kind-ghost", ButtonKind::Ghost),
            ("kind-danger", ButtonKind::Danger),
        ] {
            let style = resolve_button_style(&theme, kind, false);
            let element = find_element(&rt, key);
            assert_eq!(element.role, "button");
            assert_eq!(element.fill, style.bg);
            assert_eq!(element.rect[3], 40.0);
            if style.border_width > 0.0 {
                assert_eq!(element.border_color, Some(style.border));
            }
        }
    }

    #[test]
    fn carbon_tile_fills_width_wraps_text_and_resolves_layers() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let theme = CarbonTheme::default();
            col()
                .key("root")
                .w_full()
                .h_full()
                .fill(theme.colors.background)
                .child(
                    carbon_tile("tile-1", TileLayer::Layer01, &theme).child(
                        text("とても長い説明文をタイルの幅に合わせて折り返し表示できることを確認するための文言です。")
                            .key("tile-1-text")
                            .wrap(),
                    ),
                )
                .child(
                    carbon_tile("tile-2", TileLayer::Layer02, &theme).child(
                        text("短い").key("tile-2-text").wrap(),
                    ),
                )
        }

        let rt = run((), view, (240.0, 400.0));
        let theme = CarbonTheme::default();
        let tile1 = find_element(&rt, "tile-1");
        let tile2 = find_element(&rt, "tile-2");
        assert_eq!(tile1.rect[2], 240.0);
        assert_eq!(tile2.rect[2], 240.0);
        assert_eq!(tile1.fill, resolve_tile_bg(&theme, TileLayer::Layer01));
        assert_eq!(tile2.fill, resolve_tile_bg(&theme, TileLayer::Layer02));
        assert_eq!(tile1.border_color, Some(theme.colors.border_subtle));
        assert_eq!(tile1.inset, [16.0, 16.0, 16.0, 16.0]);

        let long_text = find_element(&rt, "tile-1-text");
        let short_text = find_element(&rt, "tile-2-text");
        assert!(
            long_text.rect[3] > short_text.rect[3],
            "long tile text should wrap onto more lines: long={:?} short={:?}",
            long_text.rect,
            short_text.rect
        );
        assert!(long_text.rect[2] <= 208.0);
    }

    #[test]
    fn carbon_tag_renders_all_kinds_with_pill_metrics_and_theme_colors() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let theme = CarbonTheme::default();
            let mut tags = row()
                .key("root")
                .w_full()
                .h_full()
                .gap(8.0)
                .fill(theme.colors.background);
            for (key, label, kind) in [
                ("tag-gray", "Gray", TagKind::Gray),
                ("tag-blue", "Blue", TagKind::Blue),
                ("tag-green", "Green", TagKind::Green),
                ("tag-red", "Red", TagKind::Red),
                ("tag-warm", "WarmGray", TagKind::WarmGray),
            ] {
                tags = tags.child(carbon_tag(key, label, kind, &theme));
            }
            tags
        }

        let rt = run((), view, (600.0, 120.0));
        let theme = CarbonTheme::default();
        for (key, kind) in [
            ("tag-gray", TagKind::Gray),
            ("tag-blue", TagKind::Blue),
            ("tag-green", TagKind::Green),
            ("tag-red", TagKind::Red),
            ("tag-warm", TagKind::WarmGray),
        ] {
            let style = resolve_tag_style(&theme, kind);
            let tag = find_element(&rt, key);
            assert_eq!(tag.rect[3], 24.0);
            assert!(tag.rect[2] >= 32.0);
            assert_eq!(tag.fill, style.bg);
            assert_eq!(tag.radius, 12.0);
            let label = find_element(&rt, &format!("{key}-text"));
            assert_eq!(label.text_color, Some(style.text));
        }
    }

    #[test]
    fn carbon_inline_notification_shows_title_detail_wraps_and_marks_accent() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let theme = CarbonTheme::default();
            col()
                .key("root")
                .w_full()
                .h_full()
                .gap(8.0)
                .fill(theme.colors.background)
                .child(carbon_inline_notification(
                    "notif-long",
                    NotificationKind::Error,
                    "時刻表を生成できません",
                    "候補が現在のセッションに存在しないため、もう一度照合を実行して候補を選択し直してください。",
                    &theme,
                ))
                .child(carbon_inline_notification(
                    "notif-empty",
                    NotificationKind::Info,
                    "待機中",
                    "",
                    &theme,
                ))
        }

        let rt = run((), view, (320.0, 300.0));
        let theme = CarbonTheme::default();
        let style = resolve_notification_style(&theme, NotificationKind::Error);
        let notif = find_element(&rt, "notif-long");
        assert_eq!(notif.role, "status");
        assert_eq!(notif.fill, style.bg);
        assert_eq!(notif.border_color, Some(style.border));
        assert!(notif.rect[3] >= 48.0);
        assert_eq!(notif.rect[2], 320.0);

        let accent = find_element(&rt, "notif-long-accent");
        assert_eq!(accent.fill, style.accent);
        assert_eq!(accent.rect[2], 3.0);

        let title = find_element(&rt, "notif-long-title");
        assert_eq!(title.text.as_deref(), Some("時刻表を生成できません"));
        assert_eq!(title.text_color, Some(style.title_text));

        let subtitle = find_element(&rt, "notif-long-subtitle");
        assert_eq!(subtitle.text_color, Some(style.subtitle_text));
        assert!(
            subtitle.rect[3] > 18.0,
            "long notification detail should wrap: {:?}",
            subtitle.rect
        );

        let empty = find_element(&rt, "notif-empty");
        assert!(empty.rect[3] >= 48.0);
        assert!(
            rt.elements()
                .iter()
                .all(|element| element.key.as_deref() != Some("notif-empty-subtitle")),
            "empty subtitle should not render a text element"
        );
    }

    #[derive(Default)]
    struct InputState {
        field: TextEdit,
    }

    fn input_view(state: &InputState, _: &mut Cx<InputState>) -> El {
        let theme = CarbonTheme::default();
        col()
            .key("root")
            .w(320.0)
            .padding(8.0)
            .fill(theme.colors.background)
            .child(carbon_text_input(
                "endpoint-input",
                "接続先 URL",
                &state.field,
                &theme,
                |state: &mut InputState| &mut state.field,
            ))
    }

    #[test]
    fn carbon_text_input_wraps_label_carbon_style_and_accepts_typing() {
        let mut rt = run(InputState::default(), input_view, (400.0, 200.0));
        let theme = CarbonTheme::default();
        let label = find_element(&rt, "endpoint-input-label");
        assert_eq!(label.text.as_deref(), Some("接続先 URL"));
        assert_eq!(label.text_color, Some(theme.colors.text_secondary));

        let frame = find_element(&rt, "endpoint-input-frame");
        assert_eq!(frame.fill, theme.colors.layer_02);
        assert_eq!(frame.border_color, Some(theme.colors.border_strong));
        assert_eq!(frame.rect[3], 40.0);

        let input = find_element(&rt, "endpoint-input");
        assert_eq!(input.role, "textbox");
        assert_eq!(input.label.as_deref(), Some("接続先 URL"));

        rt.update(|_, tx| tx.focus("endpoint-input", false));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Text("東京".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.field.text, "東京");
    }

    #[test]
    fn info_row_renders_label_and_value_on_one_line_with_carbon_colors() {
        fn view(_: &(), _: &mut Cx<()>) -> El {
            let theme = CarbonTheme::default();
            col()
                .key("root")
                .w(280.0)
                .padding(8.0)
                .fill(theme.colors.background)
                .child(info_row(
                    "info-1",
                    "接続先:",
                    "http://127.0.0.1:49182/",
                    &theme,
                ))
        }

        let rt = run((), view, (320.0, 120.0));
        let theme = CarbonTheme::default();
        let label = find_element(&rt, "info-1-label");
        let value = find_element(&rt, "info-1-value");
        assert_eq!(label.text.as_deref(), Some("接続先:"));
        assert_eq!(label.text_color, Some(theme.colors.text_secondary));
        assert_eq!(value.text.as_deref(), Some("http://127.0.0.1:49182/"));
        assert_eq!(value.text_color, Some(theme.colors.text_primary));
        assert!((label.rect[1] - value.rect[1]).abs() < 4.0);
        assert!(label.rect[0] < value.rect[0]);
        assert!(value.rect[0] + value.rect[2] <= 320.0);
    }
}
