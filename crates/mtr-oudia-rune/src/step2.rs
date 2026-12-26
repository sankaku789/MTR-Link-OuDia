//! Step 2（OuDia 選択・解析）の Rune UI とバックエンド操作。

use std::path::PathBuf;

use rune::{El, FileDialogOptions, Tx, col, row, text};

use crate::{
    app::{AppState, carbon_text_style},
    carbon::{ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, TagKind, TileLayer},
    components::{carbon_button, carbon_tag, carbon_tile, info_row},
    state::{AppStatus, inspect_button_label, kijun_status_badge, reanalyze_button_label},
};

impl AppState {
    pub fn start_select_oudia(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let options = FileDialogOptions {
            title: "OuDia ファイルを選択".to_string(),
            ..FileDialogOptions::default()
        }
        .filter("OuDia ファイル", &["oud2"]);
        tx.open_file(options, |state: &mut AppState, result, tx| match result {
            Ok(Some(path)) => {
                state.start_inspect_oudia(path, tx);
            }
            Ok(None) => {}
            Err(error) => {
                state.shell.status = AppStatus::InspectError {
                    title: "ファイル選択ダイアログを開けませんでした".to_string(),
                    detail: error.to_string(),
                };
                tx.instant();
            }
        });
        tx.instant();
    }

    pub fn start_inspect_oudia(&mut self, path: PathBuf, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        self.shell.last_oudia_path = Some(path.clone());
        self.shell.invalidate_startup_settings();
        let Some(backend) = self.backend.clone() else {
            self.shell.status = AppStatus::InspectError {
                title: "バックエンドが利用できません".to_string(),
                detail: "OuDia を解析するにはバックエンドの初期化が必要です。".to_string(),
            };
            tx.instant();
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            self.shell.status = AppStatus::InspectError {
                title: "バックエンドが利用できません".to_string(),
                detail: "変換セッションが作成されていません。".to_string(),
            };
            tx.instant();
            return;
        };
        let display_path = path.display().to_string();
        let generation = self.shell.next_inspection_request();
        self.shell.status = AppStatus::InspectingOudia { path: display_path };
        drop(backend.save_last_oudia_path(path.clone()));
        let rx = backend.inspect_oudia(session_id, path.clone());
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_inspection_result_if_current(generation, path, result);
                }
                Err(_) => {
                    if shell.is_current_inspection_request(generation) {
                        shell.status = AppStatus::InspectError {
                            title: "OuDia 解析が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn start_reanalyze_oudia(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let path = self
            .shell
            .last_oudia_path
            .clone()
            .or_else(|| self.shell.oudia_path.clone());
        if let Some(path) = path {
            self.start_inspect_oudia(path, tx);
        }
    }
}

fn text_style(font_size: f32, line_height: f32, weight: f32) -> rune::TextStyle {
    carbon_text_style(font_size, line_height, weight)
}

pub(crate) fn render(state: &AppState, theme: &CarbonTheme) -> El {
    let shell = &state.shell;
    let colors = &theme.colors;
    let busy = shell.status.is_busy();
    let disabled = busy || shell.status.is_init_failed();
    let inspecting = shell.status.is_inspecting();

    let heading_style = text_style(
        CarbonTypography::HEADING_02.font_size,
        CarbonTypography::HEADING_02.line_height,
        600.0,
    );
    let label_style = text_style(
        CarbonTypography::LABEL_01.font_size,
        CarbonTypography::LABEL_01.line_height,
        400.0,
    );
    let body_style = text_style(
        CarbonTypography::BODY_01.font_size,
        CarbonTypography::BODY_01.line_height,
        400.0,
    );

    let selected_path = shell.oudia_path.as_ref().or(shell.last_oudia_path.as_ref());
    let path_display = selected_path
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "未選択（「OuDia ファイルを選択」を押してください）".to_string());
    let previous_display = shell
        .last_oudia_path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "なし".to_string());
    let (file_tag_label, file_tag_kind) = if shell.inspection.is_some() {
        ("解析済み", TagKind::Green)
    } else if selected_path.is_some() {
        ("未解析", TagKind::WarmGray)
    } else {
        ("未選択", TagKind::CoolGray)
    };
    let reanalyze_disabled = disabled || selected_path.is_none();

    let file_tile = carbon_tile("step-oudia-file", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step-oudia-file-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(
                    text("OuDia ファイル")
                        .key("step-oudia-file-title")
                        .font(heading_style)
                        .color(colors.text_primary),
                )
                .child(carbon_tag(
                    "step-oudia-file-status",
                    file_tag_label,
                    file_tag_kind,
                    theme,
                )),
        )
        .child(info_row(
            "step-1-summary-0",
            "選択ファイル:",
            path_display,
            theme,
        ))
        .child(info_row(
            "step-oudia-previous-path",
            "前回のファイル:",
            previous_display,
            theme,
        ))
        .child(
            row()
                .key("step-oudia-actions")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(carbon_button(
                    "select-oudia-file",
                    inspect_button_label(inspecting),
                    ButtonKind::Primary,
                    disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_select_oudia(tx),
                ))
                .child(carbon_button(
                    "reanalyze-oudia",
                    reanalyze_button_label(inspecting),
                    ButtonKind::Secondary,
                    reanalyze_disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_reanalyze_oudia(tx),
                )),
        );

    let mut inspection_tile = carbon_tile("step-oudia-inspection", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step-oudia-inspection-header")
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .child(
                    text("解析結果")
                        .key("step-oudia-inspection-title")
                        .font(heading_style)
                        .color(colors.text_primary),
                ),
        );

    if let Some(inspection) = &shell.inspection {
        let line_name = inspection
            .line_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or("記載なし")
            .to_string();
        let (kijun_label, kijun_kind) = kijun_status_badge(&inspection.kijun_status);

        let tags_row = row()
            .key("step-oudia-inspection-tags")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .center_y()
            .gap(CarbonSpacing::SP_02)
            .child(carbon_tag(
                "step-oudia-tag-format",
                format!("形式: {}", inspection.file_type),
                TagKind::Blue,
                theme,
            ))
            .child(carbon_tag(
                "step-oudia-tag-stations",
                format!("{} 駅", inspection.station_count),
                TagKind::CoolGray,
                theme,
            ))
            .child(carbon_tag(
                "step-oudia-tag-kijun",
                format!("基準ダイヤ: {kijun_label}"),
                kijun_kind,
                theme,
            ));

        let mut inspection_body = inspection_tile
            .child(tags_row)
            .child(info_row(
                "step-oudia-file-type",
                "ファイル形式:",
                inspection.file_type.clone(),
                theme,
            ))
            .child(info_row(
                "step-oudia-line-name",
                "路線名:",
                line_name,
                theme,
            ))
            .child(info_row(
                "step-oudia-station-count",
                "駅数:",
                inspection.station_count.to_string(),
                theme,
            ))
            .child(info_row(
                "step-oudia-diagram-count",
                "ダイヤ数:",
                inspection.diagrams.len().to_string(),
                theme,
            ))
            .child(info_row(
                "step-oudia-template-count",
                "列車テンプレート数:",
                inspection.templates.len().to_string(),
                theme,
            ))
            .child(info_row(
                "step-oudia-kijun-status",
                "基準ダイヤ:",
                kijun_label.to_string(),
                theme,
            ));

        let mut diagrams_section = col()
            .key("step-oudia-diagrams")
            .w_full()
            .min_w(0.0)
            .gap(CarbonSpacing::SP_02)
            .child(
                row()
                    .key("step-oudia-diagrams-header")
                    .w_full()
                    .min_w(0.0)
                    .justify_between()
                    .center_y()
                    .child(
                        text("ダイヤ一覧")
                            .key("step-oudia-diagrams-label")
                            .font(label_style)
                            .color(colors.text_secondary),
                    )
                    .child(carbon_tag(
                        "step-oudia-diagrams-count",
                        format!("{} ダイヤ", inspection.diagrams.len()),
                        TagKind::CoolGray,
                        theme,
                    )),
            );
        if inspection.diagrams.is_empty() {
            diagrams_section = diagrams_section.child(
                text("ダイヤが見つかりませんでした")
                    .key("step-oudia-diagrams-empty")
                    .w_full()
                    .min_w(0.0)
                    .wrap()
                    .font(body_style)
                    .color(colors.text_secondary),
            );
        } else {
            let mut diagram_list = col()
                .key("step-oudia-diagram-list")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02);
            for (position, diagram) in inspection.diagrams.iter().enumerate() {
                diagram_list = diagram_list.child(
                    row()
                        .key(format!("step-oudia-diagram-{position}"))
                        .w_full()
                        .min_w(0.0)
                        .gap(CarbonSpacing::SP_04)
                        .center_y()
                        .justify_between()
                        .px(CarbonSpacing::SP_04)
                        .py(CarbonSpacing::SP_03)
                        .fill(colors.layer_02)
                        .border(1.0, colors.border_subtle)
                        .child(
                            text(format!("ダイヤ #{}", diagram.index))
                                .key(format!("step-oudia-diagram-{position}-label"))
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate()
                                .font(body_style)
                                .color(colors.text_primary),
                        )
                        .child(carbon_tag(
                            format!("step-oudia-diagram-{position}-tag"),
                            format!("{} 列車", diagram.train_count),
                            TagKind::Blue,
                            theme,
                        )),
                );
            }
            diagrams_section = diagrams_section.child(diagram_list);
        }

        let mut train_types_section = col()
            .key("step-oudia-train-types")
            .w_full()
            .min_w(0.0)
            .gap(CarbonSpacing::SP_02)
            .child(
                row()
                    .key("step-oudia-train-types-header")
                    .w_full()
                    .min_w(0.0)
                    .justify_between()
                    .center_y()
                    .child(
                        text("列車種別一覧")
                            .key("step-oudia-train-types-label")
                            .font(label_style)
                            .color(colors.text_secondary),
                    )
                    .child(carbon_tag(
                        "step-oudia-train-types-count",
                        format!("{} 種別", inspection.train_type_names.len()),
                        TagKind::CoolGray,
                        theme,
                    )),
            );
        if inspection.train_type_names.is_empty() {
            train_types_section = train_types_section.child(
                text("列車種別はありません")
                    .key("step-oudia-train-types-empty")
                    .w_full()
                    .min_w(0.0)
                    .wrap()
                    .font(body_style)
                    .color(colors.text_secondary),
            );
        } else {
            let mut train_type_list = row()
                .key("step-oudia-train-type-list")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(CarbonSpacing::SP_02);
            for (index, name) in inspection.train_type_names.iter().enumerate() {
                let label = if name.is_empty() {
                    format!("種別 {index}")
                } else {
                    name.clone()
                };
                train_type_list = train_type_list.child(carbon_tag(
                    format!("step-oudia-train-type-{index}"),
                    label,
                    TagKind::WarmGray,
                    theme,
                ));
            }
            train_types_section = train_types_section.child(train_type_list);
        }

        inspection_body = inspection_body
            .child(diagrams_section)
            .child(train_types_section);
        inspection_tile = inspection_body;
    } else {
        let message = if inspecting {
            "OuDia ファイルを解析しています..."
        } else {
            "OuDia ファイルを選択すると解析結果が表示されます"
        };
        inspection_tile = inspection_tile.child(
            text(message)
                .key("step-oudia-inspection-empty")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
        );
    }

    col()
        .key("step-oudia-layout")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_05)
        .child(file_tile)
        .child(inspection_tile)
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };

    use futures::channel::oneshot;
    use mtr_oudia_application::{BusinessError, DiagramDto, InspectionDto};
    use rune::{Env, FileDialogKind, Runtime};

    use crate::{
        app::{AppState, poll, view},
        backend::AppBackend,
        state::AppStatus,
    };

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "mtr-oudia-rune-step2-{label}-{}-{nonce}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/oudia")
            .join(name)
    }

    fn run(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, view, crate::DEFAULT_WINDOW_SIZE, Env::new(true, 1.0));
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key: {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn find_element(rt: &Runtime<AppState>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element: {key}"))
    }

    fn pump_until(rt: &mut Runtime<AppState>, condition: impl Fn(&AppState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(4);
        while !condition(&rt.state) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for asynchronous update; status={:?}",
                rt.state.shell.status
            );
            rt.frame(1.0 / 60.0);
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn dummy_inspection(line_name: &str) -> InspectionDto {
        InspectionDto {
            file_type: "OuDiaSecond.1.16".to_string(),
            line_name: Some(line_name.to_string()),
            station_count: 3,
            kijun_status: "valid".to_string(),
            diagrams: vec![DiagramDto {
                index: 0,
                train_count: 1,
            }],
            train_types: vec![0],
            train_type_names: vec!["普通".to_string()],
            templates: Vec::new(),
        }
    }

    #[test]
    fn headless_step2_renders_file_controls_empty_state_and_busy_labels() {
        let mut rt = run(AppState::default());
        assert_eq!(
            find_element(&rt, "select-oudia-file").label.as_deref(),
            Some("OuDia ファイルを選択")
        );
        assert_eq!(
            find_element(&rt, "reanalyze-oudia").label.as_deref(),
            Some("再解析")
        );
        assert!(find_element(&rt, "reanalyze-oudia").disabled);
        assert_eq!(
            find_element(&rt, "step-1-summary-0-value").text.as_deref(),
            Some("未選択（「OuDia ファイルを選択」を押してください）")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-inspection-empty")
                .text
                .as_deref(),
            Some("OuDia ファイルを選択すると解析結果が表示されます")
        );

        rt.update(|state, _| {
            state.shell.last_oudia_path = Some(PathBuf::from("/tmp/previous.oud2"));
            state.shell.status = AppStatus::InspectingOudia {
                path: "/tmp/previous.oud2".to_string(),
            };
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "select-oudia-file").label.as_deref(),
            Some("解析中...")
        );
        assert!(find_element(&rt, "select-oudia-file").disabled);
        assert_eq!(
            find_element(&rt, "reanalyze-oudia").label.as_deref(),
            Some("解析中...")
        );
        assert!(find_element(&rt, "reanalyze-oudia").disabled);
        assert_eq!(
            find_element(&rt, "step-oudia-inspection-empty")
                .text
                .as_deref(),
            Some("OuDia ファイルを解析しています...")
        );
        assert_eq!(
            find_element(&rt, "step-1-summary-0-value").text.as_deref(),
            Some("/tmp/previous.oud2")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-previous-path-value")
                .text
                .as_deref(),
            Some("/tmp/previous.oud2")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step2_file_dialog_filter_cancel_and_inspect_result() {
        let temp = TempDir::new("inspect");
        let backend = AppBackend::new_with_settings_path(temp.0.join("settings.json")).unwrap();
        let mut rt = run(AppState::from_backend(backend));

        // Step 2 は縦スクロール内にあるため、サイドバーから表示位置へ移動する。
        click(&mut rt, "step-oudia");
        // キャンセル時はパス未確定のままダイアログが閉じる。
        click(&mut rt, "select-oudia-file");
        rt.frame(1.0 / 60.0);
        let (kind, options) = rt.file_dialog().expect("pending open dialog");
        assert_eq!(kind, FileDialogKind::Open);
        assert_eq!(options.title, "OuDia ファイルを選択");
        assert!(
            options
                .filters
                .iter()
                .any(|(_, extensions)| extensions.iter().any(|ext| ext == "oud2"))
        );
        rt.resolve_file_dialog(None).unwrap();
        rt.frame(1.0 / 60.0);
        assert!(rt.state.shell.oudia_path.is_none());
        assert!(rt.state.shell.last_oudia_path.is_none());
        assert_eq!(rt.state.shell.status, AppStatus::Idle);

        let path = fixture_path("train-number-selection.oud2");
        click(&mut rt, "select-oudia-file");
        rt.frame(1.0 / 60.0);
        assert!(rt.file_dialog().is_some());
        rt.resolve_file_dialog(Some(path.clone())).unwrap();
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.last_oudia_path, Some(path.clone()));
        assert!(rt.state.shell.status.is_inspecting());
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::InspectSuccess { .. })
        });
        rt.frame(1.0 / 60.0);

        assert_eq!(rt.state.shell.oudia_path, Some(path.clone()));
        let inspection = rt.state.shell.inspection.as_ref().expect("inspection");
        assert_eq!(inspection.station_count, 8);
        assert_eq!(inspection.diagrams.len(), 1);
        assert_eq!(inspection.templates.len(), 3);
        assert_eq!(inspection.kijun_status, "valid");

        assert_eq!(
            find_element(&rt, "step-1-summary-0-value").text.as_deref(),
            Some(path.to_string_lossy().as_ref())
        );
        assert_eq!(
            find_element(&rt, "step-oudia-file-type-value")
                .text
                .as_deref(),
            Some("OuDiaSecond.1.16")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-line-name-value")
                .text
                .as_deref(),
            Some("列車番号指定テスト・進急線北行快速")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-station-count-value")
                .text
                .as_deref(),
            Some("8")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-diagram-count-value")
                .text
                .as_deref(),
            Some("1")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-template-count-value")
                .text
                .as_deref(),
            Some("3")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-kijun-status-value")
                .text
                .as_deref(),
            Some("valid")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-diagram-0-label")
                .text
                .as_deref(),
            Some("ダイヤ #0")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-diagram-0-tag-text")
                .text
                .as_deref(),
            Some("3 列車")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-train-type-0-text")
                .text
                .as_deref(),
            Some("快速")
        );
        assert_eq!(
            find_element(&rt, "step-oudia-file-status-text")
                .text
                .as_deref(),
            Some("解析済み")
        );
        assert!(!find_element(&rt, "reanalyze-oudia").disabled);
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step2_reanalyze_button_starts_new_inspection_request() {
        let temp = TempDir::new("reanalyze");
        let backend = AppBackend::new_with_settings_path(temp.0.join("settings.json")).unwrap();
        let mut rt = run(AppState::from_backend(backend));
        let path = fixture_path("train-number-selection.oud2");
        rt.update(|state, tx| {
            state.start_inspect_oudia(path.clone(), tx);
        });
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::InspectSuccess { .. })
        });
        rt.frame(1.0 / 60.0);
        let before = rt.state.shell.inspection_generation;
        click(&mut rt, "step-oudia");
        click(&mut rt, "reanalyze-oudia");
        assert!(
            rt.state.shell.status.is_inspecting() || rt.state.shell.inspection_generation > before
        );
        pump_until(&mut rt, |state| {
            state.shell.inspection_generation > before
                && matches!(state.shell.status, AppStatus::InspectSuccess { .. })
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step-oudia-line-name-value")
                .text
                .as_deref(),
            Some("列車番号指定テスト・進急線北行快速")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step2_stale_inspection_response_is_ignored() {
        let mut rt = run(AppState::default());
        let stale_generation = rt.state.shell.next_inspection_request();
        let (stale_tx, stale_rx) = oneshot::channel::<Result<InspectionDto, BusinessError>>();
        rt.state
            .spawn_backend_result(stale_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_inspection_result_if_current(
                        stale_generation,
                        PathBuf::from("/tmp/stale.oud2"),
                        result,
                    );
                }
            });
        let current_generation = rt.state.shell.next_inspection_request();
        let (current_tx, current_rx) = oneshot::channel::<Result<InspectionDto, BusinessError>>();
        rt.state
            .spawn_backend_result(current_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_inspection_result_if_current(
                        current_generation,
                        PathBuf::from("/tmp/current.oud2"),
                        result,
                    );
                }
            });

        stale_tx.send(Ok(dummy_inspection("古い路線"))).unwrap();
        current_tx.send(Ok(dummy_inspection("現在の路線"))).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while rt.state.updates.pending_count() < 2 {
            assert!(Instant::now() < deadline, "timed out queuing responses");
            thread::sleep(Duration::from_millis(5));
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.updates.pending_count(), 0);
        assert_eq!(
            rt.state.shell.oudia_path,
            Some(PathBuf::from("/tmp/current.oud2"))
        );
        assert_eq!(
            rt.state
                .shell
                .inspection
                .as_ref()
                .and_then(|item| item.line_name.as_deref()),
            Some("現在の路線")
        );
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step-oudia-line-name-value")
                .text
                .as_deref(),
            Some("現在の路線")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step2_analysis_error_is_shown_in_notification() {
        let temp = TempDir::new("inspect-error");
        let backend = AppBackend::new_with_settings_path(temp.0.join("settings.json")).unwrap();
        let mut rt = run(AppState::from_backend(backend));
        let missing = temp.0.join("missing.oud2");
        rt.update(|state, tx| {
            state.start_inspect_oudia(missing, tx);
        });
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::InspectError { .. })
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("ファイル操作に失敗しました")
        );
        assert_eq!(
            find_element(&rt, "status-notification-accent").fill,
            rt.state.shell.theme.colors.support_error
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }
}
