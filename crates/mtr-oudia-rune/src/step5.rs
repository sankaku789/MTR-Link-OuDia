//! Step 9（安全保存）の Rune UI とバックエンド操作。

use std::path::PathBuf;

use mtr_oudia_application::PreviewId;
use rune::{El, FileDialogOptions, Tx, col, row, text};

use crate::{
    app::{AppState, carbon_text_style},
    carbon::{
        ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, NotificationKind, TagKind,
        TileLayer,
    },
    components::{carbon_button, carbon_inline_notification, carbon_tag, carbon_tile, info_row},
    state::{AppStatus, operation_policy_label, save_button_label, suggest_save_location},
};

impl AppState {
    pub fn start_overwrite_save(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(preview_id) = self
            .shell
            .preview
            .as_ref()
            .map(|preview| preview.id.clone())
        else {
            self.shell.status = AppStatus::SaveError {
                title: "プレビューが未生成です".to_string(),
                detail: "Step 7 で時刻表プレビューを生成してから保存してください。".to_string(),
            };
            tx.instant();
            return;
        };
        let Some(oudia_path) = self.shell.oudia_path.clone() else {
            self.shell.status = AppStatus::SaveError {
                title: "元の OuDia ファイルが未選択です".to_string(),
                detail: "Step 4 で OuDia ファイルを読み込んでから保存してください。".to_string(),
            };
            tx.instant();
            return;
        };
        self.start_save(preview_id, oudia_path, tx);
    }

    pub fn start_select_save_path(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(preview_id) = self
            .shell
            .preview
            .as_ref()
            .map(|preview| preview.id.clone())
        else {
            self.shell.status = AppStatus::SaveError {
                title: "プレビューが未生成です".to_string(),
                detail: "Step 7 で時刻表プレビューを生成してから保存してください。".to_string(),
            };
            tx.instant();
            return;
        };

        let (dir, suggested_name) = suggest_save_location(self.shell.oudia_path.as_deref());
        let options = FileDialogOptions {
            title: "保存先を選択".to_string(),
            directory: Some(dir),
            file_name: suggested_name,
            ..FileDialogOptions::default()
        }
        .filter("OuDia ファイル", &["oud2"]);
        tx.save_file(
            options,
            move |state: &mut AppState, result, tx| match result {
                Ok(Some(path)) => state.start_save(preview_id, path, tx),
                Ok(None) => {}
                Err(error) => {
                    state.shell.status = AppStatus::SaveError {
                        title: "保存先選択ダイアログを開けませんでした".to_string(),
                        detail: error.to_string(),
                    };
                    tx.instant();
                }
            },
        );
        tx.instant();
    }

    pub fn start_save(&mut self, preview_id: PreviewId, output_path: PathBuf, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        if self.shell.preview.as_ref().map(|preview| &preview.id) != Some(&preview_id) {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            return;
        };

        let operation_policy = self.shell.operation_policy;
        let generation = self.shell.next_save_request();
        self.shell.status = AppStatus::Saving {
            path: output_path.display().to_string(),
        };
        let rx = backend.save_preview(session_id, preview_id, output_path, operation_policy);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_save_result_if_current(generation, result);
                }
                Err(_) => {
                    if shell.is_current_save_request(generation) {
                        shell.status = AppStatus::SaveError {
                            title: "保存処理が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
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
    let saving = shell.status.is_saving();

    let heading_style = text_style(
        CarbonTypography::HEADING_02.font_size,
        CarbonTypography::HEADING_02.line_height,
        600.0,
    );
    let body_style = text_style(
        CarbonTypography::BODY_01.font_size,
        CarbonTypography::BODY_01.line_height,
        400.0,
    );

    let Some(preview) = &shell.preview else {
        return col()
            .key("step5-layout")
            .w_full()
            .min_w(0.0)
            .child(carbon_inline_notification(
                "step5-missing-prereq",
                NotificationKind::Info,
                "Step 7（プレビュー）が未完了です",
                "Step 7 で時刻表プレビューを生成してから安全保存を実行してください。",
                theme,
            ));
    };

    let (save_tag_label, save_tag_kind) = if shell.save_receipt.is_some() {
        ("保存済み", TagKind::Green)
    } else {
        ("未保存", TagKind::CoolGray)
    };
    let oudia_path_display = shell
        .oudia_path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "未選択".to_string());

    let action_tile = carbon_tile("step5-summary", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step5-summary-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(CarbonSpacing::SP_03)
                .child(
                    row()
                        .key("step5-summary-heading")
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .gap(CarbonSpacing::SP_03)
                        .child(
                            text("安全保存")
                                .key("step5-summary-title")
                                .font(heading_style)
                                .color(colors.text_primary)
                                .nowrap(),
                        )
                        .child(carbon_tag(
                            "step5-save-status",
                            save_tag_label,
                            save_tag_kind,
                            theme,
                        )),
                ),
        )
        .child(info_row(
            "step5-summary-preview-id",
            "プレビュー ID:",
            preview.id.0.clone(),
            theme,
        ))
        .child(info_row(
            "step5-summary-oudia-path",
            "元 OuDia パス:",
            oudia_path_display,
            theme,
        ))
        .child(info_row(
            "step5-summary-policy",
            "Operation 方針:",
            operation_policy_label(shell.operation_policy),
            theme,
        ))
        .child(info_row(
            "step5-summary-outbound",
            "出区生成:",
            if preview.outbound.is_some() {
                "有効（出区時刻を含める）"
            } else {
                "無効"
            },
            theme,
        ))
        .child(carbon_inline_notification(
            "overwrite-warning",
            crate::carbon::NotificationKind::Warning,
            "上書き保存は元のファイルを変更します",
            "重要なファイルは事前にバックアップし、保存中は他のアプリで編集しないでください。",
            theme,
        ))
        .child(
            row()
                .key("step5-actions")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(carbon_button(
                    "select-save-path",
                    if saving {
                        "保存中..."
                    } else {
                        "別名で保存..."
                    },
                    ButtonKind::Secondary,
                    disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_select_save_path(tx),
                ))
                .child(carbon_button(
                    "overwrite-save",
                    save_button_label(saving),
                    ButtonKind::Primary,
                    disabled || shell.oudia_path.is_none() || shell.save_receipt.is_some(),
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_overwrite_save(tx),
                )),
        );

    let result_tile = if let Some(receipt) = &shell.save_receipt {
        carbon_tile("step5-result", TileLayer::Layer01, theme)
            .child(
                row()
                    .key("step5-result-header")
                    .w_full()
                    .min_w(0.0)
                    .flex_wrap()
                    .center_y()
                    .justify_between()
                    .gap(CarbonSpacing::SP_03)
                    .child(
                        row()
                            .key("step5-result-heading")
                            .min_w(0.0)
                            .flex_wrap()
                            .center_y()
                            .gap(CarbonSpacing::SP_03)
                            .child(
                                text("保存結果")
                                    .key("step5-result-title")
                                    .font(heading_style)
                                    .color(colors.text_primary)
                                    .nowrap(),
                            )
                            .child(carbon_tag(
                                "step5-receipt-verified",
                                "検証済み",
                                TagKind::Green,
                                theme,
                            )),
                    )
                    .child(carbon_tag(
                        "step5-receipt-bytes",
                        format!("{} bytes", receipt.bytes),
                        TagKind::Blue,
                        theme,
                    )),
            )
            .child(info_row(
                "step5-receipt-output",
                "出力パス:",
                receipt.output_path.clone(),
                theme,
            ))
            .child(info_row(
                "step5-receipt-sha256",
                "SHA-256:",
                receipt.sha256.clone(),
                theme,
            ))
            .child(info_row(
                "step5-receipt-verification",
                "検証結果:",
                "検証済み（保存後再解析 OK）",
                theme,
            ))
            .child(info_row(
                "step5-receipt-backup",
                "バックアップ:",
                "上書き時は一時バックアップ経由で置換（成功後に削除）",
                theme,
            ))
            .child(carbon_button(
                "reload-source",
                "元ファイルを再読み込み",
                ButtonKind::Secondary,
                disabled || shell.oudia_path.is_none(),
                theme,
                |state: &mut AppState, tx: &mut Tx| {
                    if let Some(path) = state.shell.oudia_path.clone() {
                        state.start_inspect_oudia(path, tx);
                        tx.scroll_key_to("section-step-oudia", 0.0);
                    }
                },
            ))
    } else {
        carbon_tile("step5-result", TileLayer::Layer01, theme)
            .child(
                text("保存結果")
                    .key("step5-result-title")
                    .font(heading_style)
                    .color(colors.text_primary),
            )
            .child(
                text(if saving {
                    "変換結果を検証付きで保存しています..."
                } else {
                    "「上書き保存」または「別名で保存...」を押すと検証付きで保存し、結果が表示されます"
                })
                .key("step5-result-empty")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
            )
    };
    col()
        .key("step5-layout")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_05)
        .child(action_tile)
        .child(result_tile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Read, Write},
        net::{SocketAddr, TcpListener},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    use futures::channel::oneshot;
    use mtr_oudia_application::{BusinessError, PreviewDto, PreviewId, SaveReceipt};
    use mtr_oudia_domain::OperationPolicy;
    use rune::{Env, FileDialogKind, Runtime};

    use crate::{
        app::{AppState, poll, view},
        backend::AppBackend,
        state::{AppStatus, operation_policy_label},
    };

    const SNAPSHOT_JSON: &str = r#"{
        "stations": [
            { "id": "s0", "name": "籠岡" },
            { "id": "s1", "name": "小麻森林公園" },
            { "id": "s2", "name": "さつたば" },
            { "id": "s3", "name": "園戸" },
            { "id": "s4", "name": "富田" },
            { "id": "s5", "name": "追見沢" },
            { "id": "s6", "name": "薄別" },
            { "id": "s7", "name": "砂夢" }
        ],
        "routes": [
            {
                "id": "r0",
                "name": "進急線北行||快速",
                "stations": [
                    { "id": "s0", "name": "1", "dwellTime": 15000 },
                    { "id": "s1", "name": "1", "dwellTime": 15000 },
                    { "id": "s2", "name": "1", "dwellTime": 15000 },
                    { "id": "s3", "name": "1", "dwellTime": 15000 },
                    { "id": "s4", "name": "1", "dwellTime": 15000 },
                    { "id": "s5", "name": "1", "dwellTime": 15000 },
                    { "id": "s6", "name": "1", "dwellTime": 15000 },
                    { "id": "s7", "name": "1", "dwellTime": 15000 }
                ],
                "durations": [60000, 60000, 60000, 60000, 60000, 60000, 60000]
            }
        ],
        "dimensions": ["overworld"]
    }"#;

    struct MockMtrServer {
        addr: SocketAddr,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl MockMtrServer {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
            let addr = listener.local_addr().expect("local addr");
            listener.set_nonblocking(true).expect("nonblocking");
            let stop = Arc::new(AtomicBool::new(false));
            let stop_flag = Arc::clone(&stop);
            let handle = thread::spawn(move || {
                while !stop_flag.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                            let mut buf = [0_u8; 4096];
                            let read = stream.read(&mut buf).unwrap_or(0);
                            let _ = String::from_utf8_lossy(&buf[..read]);
                            let response = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{SNAPSHOT_JSON}",
                                SNAPSHOT_JSON.len()
                            );
                            let _ = stream.write_all(response.as_bytes());
                            let _ = stream.flush();
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                stop,
                handle: Some(handle),
            }
        }

        fn url(&self) -> String {
            format!("http://{}/", self.addr)
        }
    }

    impl Drop for MockMtrServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = std::net::TcpStream::connect(self.addr);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "mtr-oudia-rune-step5-{label}-{}-{nonce}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/oudia/train-number-selection.oud2")
    }

    fn run(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, view, crate::DEFAULT_WINDOW_SIZE, Env::new(true, 1.0));
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt
    }

    fn scroll_to(rt: &mut Runtime<AppState>, key: &str) {
        rt.update(|_, tx| tx.scroll_key_to(key, 0.0));
        rt.frame(1.0 / 60.0);
    }

    fn click(rt: &mut Runtime<AppState>, key: &str) {
        scroll_to(rt, key);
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
        let deadline = Instant::now() + Duration::from_secs(5);
        while !condition(&rt.state) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for asynchronous UI update; status={:?}",
                rt.state.shell.status
            );
            rt.frame(1.0 / 60.0);
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn preview_fixture() -> PreviewDto {
        PreviewDto {
            precision_mode: false,
            outbound: None,
            id: PreviewId("preview-0".to_string()),
            fixed_base_time: "10:00:00".to_string(),
            stops: Vec::new(),
            warnings: Vec::new(),
            crosses_midnight: false,
            operation_present: true,
            policy_choices: vec!["preserve".to_string(), "remove_target_train".to_string()],
        }
    }

    fn step5_fixture() -> AppState {
        let mut state = AppState::default();
        state.shell.oudia_path = Some(PathBuf::from("/tmp/source.oud2"));
        state.shell.preview = Some(preview_fixture());
        state
    }

    fn run_with_preview(label: &str) -> (TempDir, MockMtrServer, Runtime<AppState>, PathBuf) {
        let temp = TempDir::new(label);
        let server = MockMtrServer::start();
        let backend = AppBackend::new_with_settings_path(temp.0.join("settings.json")).unwrap();
        let mut rt = run(AppState::from_backend(backend));
        let source = temp.0.join("source.oud2");
        fs::copy(fixture_path(), &source).expect("copy fixture");
        let url = server.url();
        rt.update(|state, _| {
            state.endpoint_input.replace_text(url.clone());
        });
        rt.frame(1.0 / 60.0);
        pump_until(&mut rt, |state| {
            state.shell.selected_endpoint.as_deref() == Some(url.as_str())
        });
        click(&mut rt, "fetch-snapshot");
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::FetchSuccess { .. })
        });
        rt.update(|state, tx| state.start_inspect_oudia(source.clone(), tx));
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::InspectSuccess { .. })
        });
        rt.update(|state, tx| {
            state.shell.select_route("r0".to_string());
            state.shell.select_train_type(Some(0));
            state.start_find_candidates_with_train_number(None, tx);
        });
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::CandidatesFound { .. })
        });
        assert!(
            !rt.state.shell.route_candidates.is_empty(),
            "route search should return candidates"
        );
        if rt.state.shell.selected_candidate_id.is_none() {
            rt.update(|state, _| {
                let candidate_id = state.shell.route_candidates[0].id.clone();
                assert!(state.shell.select_candidate(candidate_id));
            });
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.shell.selected_candidate_id.is_some());
        click(&mut rt, "generate-preview");
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::PreviewSuccess { .. })
        });
        (temp, server, rt, source)
    }

    #[test]
    fn headless_step5_missing_preview_shows_guidance() {
        let mut rt = run(AppState::default());
        assert_eq!(
            find_element(&rt, "step5-missing-prereq-title")
                .text
                .as_deref(),
            Some("Step 7（プレビュー）が未完了です")
        );
        assert!(
            find_element(&rt, "step5-missing-prereq-subtitle")
                .text
                .as_deref()
                .is_some_and(|text| text.contains("Step 7"))
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step5_renders_save_summary_controls_and_busy_state() {
        let mut rt = run(step5_fixture());
        assert_eq!(
            find_element(&rt, "step5-save-status-text").text.as_deref(),
            Some("未保存")
        );
        assert_eq!(
            find_element(&rt, "step5-summary-preview-id-value")
                .text
                .as_deref(),
            Some("preview-0")
        );
        assert_eq!(
            find_element(&rt, "step5-summary-oudia-path-value")
                .text
                .as_deref(),
            Some("/tmp/source.oud2")
        );
        assert_eq!(
            find_element(&rt, "step5-summary-policy-value")
                .text
                .as_deref(),
            Some(operation_policy_label(OperationPolicy::Preserve))
        );
        assert_eq!(
            find_element(&rt, "step5-summary-outbound-value")
                .text
                .as_deref(),
            Some("無効")
        );
        assert_eq!(
            find_element(&rt, "select-save-path").label.as_deref(),
            Some("別名で保存...")
        );
        assert_eq!(
            find_element(&rt, "overwrite-save").label.as_deref(),
            Some("上書き保存")
        );
        assert!(!find_element(&rt, "select-save-path").disabled);
        assert!(!find_element(&rt, "overwrite-save").disabled);
        assert_eq!(
            find_element(&rt, "step5-result-empty").text.as_deref(),
            Some(
                "「上書き保存」または「別名で保存...」を押すと検証付きで保存し、結果が表示されます"
            )
        );

        rt.update(|state, _| {
            state.shell.status = AppStatus::Saving {
                path: "/tmp/source.oud2".to_string(),
            };
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "select-save-path").label.as_deref(),
            Some("保存中...")
        );
        assert_eq!(
            find_element(&rt, "overwrite-save").label.as_deref(),
            Some("保存中...")
        );
        assert!(find_element(&rt, "select-save-path").disabled);
        assert!(find_element(&rt, "overwrite-save").disabled);
        assert_eq!(
            find_element(&rt, "step5-result-empty").text.as_deref(),
            Some("変換結果を検証付きで保存しています...")
        );

        rt.update(|state, _| {
            state.shell.status = AppStatus::Idle;
            state.shell.oudia_path = None;
        });
        rt.frame(1.0 / 60.0);
        assert!(!find_element(&rt, "select-save-path").disabled);
        assert!(find_element(&rt, "overwrite-save").disabled);
        assert_eq!(
            find_element(&rt, "step5-summary-oudia-path-value")
                .text
                .as_deref(),
            Some("未選択")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step5_receipt_details_render() {
        let mut rt = run(step5_fixture());
        rt.update(|state, _| {
            state.shell.save_receipt = Some(SaveReceipt {
                output_path: "/tmp/out.oud2".to_string(),
                bytes: 4096,
                sha256: "abcdef0123456789".to_string(),
            });
            state.shell.status = AppStatus::SaveSuccess {
                output_path: "/tmp/out.oud2".to_string(),
                bytes: 4096,
            };
        });
        rt.frame(1.0 / 60.0);

        assert_eq!(
            find_element(&rt, "step5-save-status-text").text.as_deref(),
            Some("保存済み")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-verified-text")
                .text
                .as_deref(),
            Some("検証済み")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-bytes-text")
                .text
                .as_deref(),
            Some("4096 bytes")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-output-value")
                .text
                .as_deref(),
            Some("/tmp/out.oud2")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-sha256-value")
                .text
                .as_deref(),
            Some("abcdef0123456789")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-verification-value")
                .text
                .as_deref(),
            Some("検証済み（保存後再解析 OK）")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-backup-value")
                .text
                .as_deref(),
            Some("上書き時は一時バックアップ経由で置換（成功後に削除）")
        );
        assert!(
            rt.elements()
                .iter()
                .all(|element| element.key.as_deref() != Some("step5-result-empty"))
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step5_validation_errors_when_preview_or_source_missing() {
        let mut rt = run(AppState::default());
        rt.update(|state, tx| state.start_overwrite_save(tx));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.shell.status,
            AppStatus::SaveError {
                title: "プレビューが未生成です".to_string(),
                detail: "Step 7 で時刻表プレビューを生成してから保存してください。".to_string(),
            }
        );
        rt.update(|state, tx| state.start_select_save_path(tx));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.shell.status,
            AppStatus::SaveError {
                title: "プレビューが未生成です".to_string(),
                detail: "Step 7 で時刻表プレビューを生成してから保存してください。".to_string(),
            }
        );

        rt.update(|state, _| {
            state.shell.preview = Some(preview_fixture());
            state.shell.oudia_path = None;
            state.shell.status = AppStatus::Idle;
        });
        rt.frame(1.0 / 60.0);
        rt.update(|state, tx| state.start_overwrite_save(tx));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.shell.status,
            AppStatus::SaveError {
                title: "元の OuDia ファイルが未選択です".to_string(),
                detail: "Step 4 で OuDia ファイルを読み込んでから保存してください。".to_string(),
            }
        );
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("元の OuDia ファイルが未選択です")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step5_overwrite_save_writes_source_and_shows_receipt() {
        let (_temp, _server, mut rt, source) = run_with_preview("overwrite");
        let before = fs::read(&source).expect("read source before save");
        click(&mut rt, "overwrite-save");
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::SaveSuccess { .. })
        });
        rt.frame(1.0 / 60.0);

        let after = fs::read(&source).expect("read source after save");
        assert_ne!(before, after);
        let receipt = rt.state.shell.save_receipt.as_ref().expect("save receipt");
        assert_eq!(receipt.output_path, source.display().to_string());
        assert_eq!(receipt.bytes, after.len() as u64);
        assert!(!receipt.sha256.is_empty());
        assert_eq!(
            rt.state.shell.status,
            AppStatus::SaveSuccess {
                output_path: source.display().to_string(),
                bytes: after.len() as u64,
            }
        );
        assert_eq!(
            find_element(&rt, "step5-save-status-text").text.as_deref(),
            Some("保存済み")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-output-value")
                .text
                .as_deref(),
            Some(source.display().to_string().as_str())
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-bytes-text")
                .text
                .as_deref(),
            Some(format!("{} bytes", after.len()).as_str())
        );
        assert_eq!(
            find_element(&rt, "step-save-done-text").text.as_deref(),
            Some("完了")
        );
        assert!(rt.take_duplicate_keys().is_empty());
        assert!(find_element(&rt, "overwrite-save").disabled);
        click(&mut rt, "reload-source");
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::InspectSuccess { .. })
        });
        assert!(rt.state.shell.preview.is_none());
        assert!(rt.state.shell.save_receipt.is_none());
    }

    #[test]
    fn headless_step5_save_as_dialog_cancel_and_save_to_selected_path() {
        let (temp, _server, mut rt, source) = run_with_preview("save-as");
        let source_before = fs::read(&source).expect("read source before save");

        click(&mut rt, "select-save-path");
        let (kind, options) = rt.file_dialog().expect("pending save dialog");
        assert_eq!(kind, FileDialogKind::Save);
        assert_eq!(options.title, "保存先を選択");
        assert_eq!(options.directory, Some(temp.0.clone()));
        assert_eq!(options.file_name.as_deref(), Some("source_converted.oud2"));
        assert!(
            options
                .filters
                .iter()
                .any(|(_, extensions)| extensions.iter().any(|ext| ext == "oud2"))
        );
        rt.resolve_file_dialog(None).unwrap();
        rt.frame(1.0 / 60.0);
        assert!(rt.state.shell.save_receipt.is_none());
        assert!(matches!(
            rt.state.shell.status,
            AppStatus::PreviewSuccess { .. }
        ));

        let target = temp.0.join("converted.oud2");
        click(&mut rt, "select-save-path");
        assert!(rt.file_dialog().is_some());
        rt.resolve_file_dialog(Some(target.clone())).unwrap();
        rt.frame(1.0 / 60.0);
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::SaveSuccess { .. })
        });
        rt.frame(1.0 / 60.0);

        assert!(target.exists());
        assert_eq!(
            fs::read(&source).expect("read source after save-as"),
            source_before
        );
        let receipt = rt.state.shell.save_receipt.as_ref().expect("save receipt");
        assert_eq!(receipt.output_path, target.display().to_string());
        assert_eq!(
            find_element(&rt, "step5-receipt-output-value")
                .text
                .as_deref(),
            Some(target.display().to_string().as_str())
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step5_stale_save_response_is_ignored() {
        let mut rt = run(step5_fixture());

        let stale_generation = rt.state.shell.next_save_request();
        let (stale_tx, stale_rx) = oneshot::channel::<Result<SaveReceipt, BusinessError>>();
        rt.state
            .spawn_backend_result(stale_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_save_result_if_current(stale_generation, result);
                }
            });
        let current_generation = rt.state.shell.next_save_request();
        let (current_tx, current_rx) = oneshot::channel::<Result<SaveReceipt, BusinessError>>();
        rt.state
            .spawn_backend_result(current_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_save_result_if_current(current_generation, result);
                }
            });

        stale_tx
            .send(Ok(SaveReceipt {
                output_path: "/tmp/stale.oud2".to_string(),
                bytes: 1,
                sha256: "old".to_string(),
            }))
            .unwrap();
        current_tx
            .send(Ok(SaveReceipt {
                output_path: "/tmp/current.oud2".to_string(),
                bytes: 4096,
                sha256: "new".to_string(),
            }))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while rt.state.updates.pending_count() < 2 {
            assert!(Instant::now() < deadline, "timed out queuing responses");
            thread::sleep(Duration::from_millis(5));
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.updates.pending_count(), 0);
        assert_eq!(
            rt.state
                .shell
                .save_receipt
                .as_ref()
                .map(|receipt| receipt.output_path.as_str()),
            Some("/tmp/current.oud2")
        );
        assert_eq!(
            find_element(&rt, "step5-receipt-output-value")
                .text
                .as_deref(),
            Some("/tmp/current.oud2")
        );

        // 上流変更で保存世代が無効化されると、遅れて届いた保存応答は反映されない。
        let invalidated_generation = rt.state.shell.next_save_request();
        let (invalidated_tx, invalidated_rx) =
            oneshot::channel::<Result<SaveReceipt, BusinessError>>();
        rt.state
            .spawn_backend_result(invalidated_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_save_result_if_current(invalidated_generation, result);
                }
            });
        rt.update(|state, _| {
            assert!(
                state
                    .shell
                    .set_operation_policy(OperationPolicy::RemoveTargetTrain)
            );
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.shell.preview.is_none());
        assert!(rt.state.shell.save_receipt.is_none());
        invalidated_tx
            .send(Ok(SaveReceipt {
                output_path: "/tmp/invalidated.oud2".to_string(),
                bytes: 2048,
                sha256: "stale".to_string(),
            }))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while rt.state.updates.pending_count() < 1 {
            assert!(Instant::now() < deadline, "timed out queuing response");
            thread::sleep(Duration::from_millis(5));
        }
        rt.frame(1.0 / 60.0);
        assert!(rt.state.shell.save_receipt.is_none());
        assert!(rt.take_duplicate_keys().is_empty());
    }
}
