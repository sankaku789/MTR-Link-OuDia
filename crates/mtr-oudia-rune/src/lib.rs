//! Rune PoC shell for `mtr-link-oudia` (Phase 0).

pub mod carbon;

use std::path::PathBuf;

use rune::tok::type_;
use rune::{AppSpec, Cursor, Cx, El, FileDialogOptions, TextEdit, Tx, col, row, text, text_input};

pub use carbon::{CarbonColors, CarbonSpacing, CarbonTheme, CarbonThemeKind};

pub const MIN_WINDOW_SIZE: (f32, f32) = (800.0, 560.0);
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (960.0, 640.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    MtrConnection,
    OudiaSelection,
    RouteMatching,
    Preview,
    Save,
}

impl Step {
    pub const ALL: [Step; 5] = [
        Step::MtrConnection,
        Step::OudiaSelection,
        Step::RouteMatching,
        Step::Preview,
        Step::Save,
    ];

    pub const fn index(self) -> usize {
        match self {
            Step::MtrConnection => 0,
            Step::OudiaSelection => 1,
            Step::RouteMatching => 2,
            Step::Preview => 3,
            Step::Save => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Step::MtrConnection => "MTR 接続",
            Step::OudiaSelection => "OuDia 選択",
            Step::RouteMatching => "路線・経路照合",
            Step::Preview => "プレビュー",
            Step::Save => "保存",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Step::MtrConnection => "step-mtr",
            Step::OudiaSelection => "step-oudia",
            Step::RouteMatching => "step-route",
            Step::Preview => "step-preview",
            Step::Save => "step-save",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Step::MtrConnection => "MTR API の接続先を入力し、接続を確認します。",
            Step::OudiaSelection => "変換対象の OuDia ファイルを選択します。",
            Step::RouteMatching => "MTR 路線と OuDia の経路を照合します。",
            Step::Preview => "生成される時刻表のプレビューを確認します。",
            Step::Save => "変換結果を安全に保存します。",
        }
    }
}

#[derive(Default)]
pub struct AppState {
    pub step: Step,
    pub theme: CarbonTheme,
    pub endpoint: TextEdit,
    pub last_action: Option<String>,
    pub selected_oudia_path: Option<PathBuf>,
    pub file_dialog_status: Option<String>,
}

impl AppState {
    pub fn select_step(&mut self, step: Step) {
        self.step = step;
    }

    pub fn toggle_theme(&mut self) {
        self.theme.toggle();
    }
}

pub fn app_spec() -> AppSpec<AppState> {
    AppSpec {
        min_size: Some(MIN_WINDOW_SIZE),
        ..AppSpec::new(
            "MTR Link OuDia (Rune PoC)",
            DEFAULT_WINDOW_SIZE,
            AppState::default,
            view,
        )
    }
}

fn button_base(key: &'static str, label: &str, primary: bool, colors: &CarbonColors) -> El {
    let fill = if primary {
        colors.button_primary
    } else {
        colors.layer_02
    };
    let hover = if primary {
        colors.button_primary_hover
    } else {
        colors.layer_hover_01
    };
    let ink = if primary {
        colors.text_on_color
    } else {
        colors.text_primary
    };
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .h(40.0)
        .px(CarbonSpacing::SP_05)
        .center_y()
        .radius(4.0)
        .fill(fill)
        .hover_fill(hover)
        .child(text(label).font(type_::BODY).color(ink))
}

fn step_button(step: Step, active: bool, colors: &CarbonColors) -> El {
    let fill = if active {
        colors.button_primary
    } else {
        colors.layer_01
    };
    let hover = if active {
        colors.button_primary_hover
    } else {
        colors.layer_hover_01
    };
    let ink = if active {
        colors.text_on_color
    } else {
        colors.text_primary
    };
    row()
        .key(step.key())
        .role("button")
        .label(step.label().to_string())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(40.0)
        .px(CarbonSpacing::SP_04)
        .center_y()
        .radius(4.0)
        .fill(fill)
        .hover_fill(hover)
        .on_press(move |state: &mut AppState| state.select_step(step))
        .child(
            text(format!("{}. {}", step.index() + 1, step.label()))
                .font(type_::BODY)
                .color(ink),
        )
}

fn sidebar(state: &AppState, colors: &CarbonColors) -> El {
    let mut panel = col()
        .key("sidebar")
        .w(240.0)
        .h_full()
        .padding(CarbonSpacing::SP_05)
        .gap(CarbonSpacing::SP_03)
        .fill(colors.layer_01)
        .border(1.0, colors.border_subtle)
        .child(
            text("MTR Link OuDia")
                .font(type_::TITLE)
                .color(colors.text_primary),
        )
        .child(
            text("Rune PoC")
                .font(type_::LABEL)
                .color(colors.text_secondary),
        );
    for step in Step::ALL {
        panel = panel.child(step_button(step, state.step == step, colors));
    }
    panel
}

fn mtr_content(state: &AppState, colors: &CarbonColors) -> El {
    let endpoint_preview = if state.endpoint.text.is_empty() {
        "入力値: （未入力）".to_string()
    } else {
        format!("入力値: {}", state.endpoint.text)
    };
    col()
        .key("mtr-content")
        .gap(CarbonSpacing::SP_03)
        .child(
            text("接続先 URL")
                .key("endpoint-label")
                .font(type_::LABEL)
                .color(colors.text_secondary),
        )
        .child(
            row()
                .key("endpoint-field")
                .w_full()
                .h(44.0)
                .px(CarbonSpacing::SP_04)
                .center_y()
                .radius(4.0)
                .fill(colors.layer_02)
                .border(1.0, colors.border_subtle)
                .child(
                    text_input(&state.endpoint, type_::BODY)
                        .key("endpoint-input")
                        .w_full()
                        .label("接続先 URL")
                        .color(colors.text_primary)
                        .on_edit(|state: &mut AppState| &mut state.endpoint),
                ),
        )
        .child(
            text(endpoint_preview)
                .key("endpoint-preview")
                .font(type_::LABEL)
                .color(colors.text_secondary),
        )
        .child(
            button_base("connect-button", "接続テスト", true, colors).on_press(
                |state: &mut AppState, _: &mut Tx| {
                    state.last_action = Some(format!("接続テストを実行: {}", state.endpoint.text));
                },
            ),
        )
}

fn oudia_content(state: &AppState, colors: &CarbonColors) -> El {
    let selected = state
        .selected_oudia_path
        .as_ref()
        .map(|path| format!("選択中: {}", path.display()))
        .unwrap_or_else(|| "選択中: なし".to_string());
    let open_button = button_base("open-oudia-button", "OuDia ファイルを選択", true, colors)
        .on_press(|_: &mut AppState, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "OuDia ファイルを選択".to_string(),
                filters: vec![(
                    "OuDia ファイル".to_string(),
                    vec!["oud".to_string(), "oud2".to_string()],
                )],
                ..Default::default()
            };
            tx.open_file(options, |state: &mut AppState, result, _| match result {
                Ok(Some(path)) => {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    state.selected_oudia_path = Some(path);
                    state.file_dialog_status = Some(format!("選択: {name}"));
                }
                Ok(None) => {
                    state.file_dialog_status = Some("選択をキャンセルしました".to_string());
                }
                Err(err) => {
                    state.file_dialog_status = Some(format!("ダイアログエラー: {err}"));
                }
            });
        });
    let mut body = col()
        .key("oudia-content")
        .gap(CarbonSpacing::SP_03)
        .child(
            text(selected)
                .key("selected-oudia-path")
                .font(type_::BODY)
                .color(colors.text_primary),
        )
        .child(open_button);
    if let Some(status) = &state.file_dialog_status {
        body = body.child(
            text(status)
                .key("file-dialog-status")
                .font(type_::LABEL)
                .color(colors.text_secondary),
        );
    }
    body
}

fn placeholder_content(step: Step, colors: &CarbonColors) -> El {
    col()
        .key("placeholder-content")
        .gap(CarbonSpacing::SP_03)
        .child(
            text(format!(
                "{} の実装は Phase 1 以降で追加します。",
                step.label()
            ))
            .key("placeholder-note")
            .font(type_::BODY)
            .color(colors.text_secondary),
        )
        .child(
            text("PoC ではサイドバーのステップ切替とテーマ切替を確認できます。")
                .key("placeholder-hint")
                .font(type_::LABEL)
                .color(colors.text_secondary),
        )
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let colors = state.theme.colors;
    let theme_label = match state.theme.kind {
        CarbonThemeKind::Gray100 => "テーマ: ダーク",
        CarbonThemeKind::Gray10 => "テーマ: ライト",
    };
    let theme_button = button_base("theme-toggle", theme_label, false, &colors)
        .on_press(|state: &mut AppState| state.toggle_theme());

    let body = match state.step {
        Step::MtrConnection => mtr_content(state, &colors),
        Step::OudiaSelection => oudia_content(state, &colors),
        Step::RouteMatching | Step::Preview | Step::Save => {
            placeholder_content(state.step, &colors)
        }
    };

    let mut main = col()
        .key("main")
        .grow(1.0)
        .h_full()
        .padding(CarbonSpacing::SP_06)
        .gap(CarbonSpacing::SP_05)
        .fill(colors.background)
        .child(
            row()
                .key("header")
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(state.step.label())
                        .key("step-title")
                        .role("heading")
                        .font(type_::TITLE)
                        .color(colors.text_primary),
                )
                .child(theme_button),
        )
        .child(
            text(state.step.description())
                .key("step-description")
                .font(type_::BODY)
                .color(colors.text_secondary),
        )
        .child(body);

    if let Some(action) = &state.last_action {
        main = main.child(
            text(action)
                .key("action-status")
                .role("status")
                .font(type_::LABEL)
                .color(colors.support_success),
        );
    }

    row()
        .key("root")
        .w_full()
        .h_full()
        .fill(colors.background)
        .child(sidebar(state, &colors))
        .child(main)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, FileDialogKind, Key, KeyEvent, Mods, Runtime};

    fn run() -> Runtime<AppState> {
        let mut rt = Runtime::new(
            AppState::default(),
            view,
            DEFAULT_WINDOW_SIZE,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key: {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn state_transitions_select_step_and_toggle_theme() {
        let mut state = AppState::default();
        assert_eq!(state.step, Step::MtrConnection);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray100);

        state.select_step(Step::Preview);
        assert_eq!(state.step, Step::Preview);

        state.toggle_theme();
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray10);
        state.toggle_theme();
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray100);
    }

    #[test]
    fn five_steps_expose_japanese_labels_and_unique_keys() {
        let labels: Vec<&str> = Step::ALL.iter().map(|step| step.label()).collect();
        assert_eq!(
            labels,
            [
                "MTR 接続",
                "OuDia 選択",
                "路線・経路照合",
                "プレビュー",
                "保存"
            ]
        );
        let mut keys: Vec<&str> = Step::ALL.iter().map(|step| step.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Step::ALL.len());
        for (index, step) in Step::ALL.iter().enumerate() {
            assert_eq!(step.index(), index);
        }
    }

    #[test]
    fn app_spec_enforces_minimum_window_size() {
        let spec = app_spec();
        assert_eq!(spec.min_size, Some(MIN_WINDOW_SIZE));
        assert_eq!(MIN_WINDOW_SIZE, (800.0, 560.0));
        assert!(spec.size.0 >= MIN_WINDOW_SIZE.0);
        assert!(spec.size.1 >= MIN_WINDOW_SIZE.1);
    }

    #[test]
    fn headless_sidebar_click_switches_step_and_exposes_japanese_labels() {
        let mut rt = run();
        let tree = rt.accessibility_tree();
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("step-mtr"))
            .expect("MTR step button in accessibility tree");
        assert_eq!(node.label(), Some("MTR 接続"));

        click(&mut rt, "step-preview");
        assert_eq!(rt.state.step, Step::Preview);

        let tree = rt.accessibility_tree();
        let (_, title) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("step-title"))
            .expect("step title in accessibility tree");
        assert_eq!(title.label(), Some("プレビュー"));
    }

    #[test]
    fn headless_text_input_accepts_typing_and_button_reads_value() {
        let mut rt = run();
        rt.update(|_, tx| tx.focus("endpoint-input", false));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Text("東京".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.endpoint.text, "東京");

        click(&mut rt, "connect-button");
        assert_eq!(
            rt.state.last_action.as_deref(),
            Some("接続テストを実行: 東京")
        );
    }

    #[test]
    fn headless_theme_toggle_button_switches_carbon_theme() {
        let mut rt = run();
        click(&mut rt, "theme-toggle");
        assert_eq!(rt.state.theme.kind, CarbonThemeKind::Gray10);
        click(&mut rt, "theme-toggle");
        assert_eq!(rt.state.theme.kind, CarbonThemeKind::Gray100);
    }

    #[test]
    fn headless_frame_snapshot_emits_paint_commands_for_shell() {
        let mut rt = run();
        let snapshot = rt.frame_snapshot(0.0).snapshot;
        assert_eq!(
            snapshot.viewport,
            [DEFAULT_WINDOW_SIZE.0, DEFAULT_WINDOW_SIZE.1]
        );
        assert!(
            snapshot
                .commands
                .iter()
                .any(|command| matches!(command, rune::PaintCommand::Fill { .. })),
            "sidebar and main surfaces should paint filled rectangles"
        );
        assert!(
            snapshot
                .commands
                .iter()
                .any(|command| matches!(command, rune::PaintCommand::Text(_))),
            "Japanese labels should emit text paint commands"
        );
    }

    #[test]
    fn headless_file_dialog_button_opens_and_accepts_selected_path() {
        let mut rt = run();
        click(&mut rt, "step-oudia");
        click(&mut rt, "open-oudia-button");

        let (kind, options) = rt.file_dialog().expect("file dialog request");
        assert_eq!(kind, FileDialogKind::Open);
        assert_eq!(options.title, "OuDia ファイルを選択");
        assert!(
            options
                .filters
                .iter()
                .any(|(name, exts)| name == "OuDia ファイル" && exts.contains(&"oud2".to_string()))
        );

        let path = PathBuf::from("/tmp/sample.oud2");
        rt.resolve_file_dialog(Some(path.clone())).unwrap();
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected_oudia_path, Some(path));
        assert_eq!(
            rt.state.file_dialog_status.as_deref(),
            Some("選択: sample.oud2")
        );
    }
}
