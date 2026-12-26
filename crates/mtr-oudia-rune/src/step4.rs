//! Step 4（プレビュー・往路計測・Operation 設定）の Rune UI とバックエンド操作。

use mtr_oudia_application::ManualMappingInput;
use mtr_oudia_domain::OperationPolicy;
use rune::{El, Tx, col, row, text};

use crate::{
    app::{AppState, carbon_text_style},
    backend::format_business_error,
    carbon::{
        ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, NotificationKind, TagKind,
        TileLayer,
    },
    components::{
        carbon_button, carbon_inline_notification, carbon_tag, carbon_text_input, carbon_tile,
        info_row,
    },
    state::{
        AppStatus, direction_label, format_arrival_departure, format_dwell_seconds,
        generate_outbound_button_label, normalize_utc_offset_input, operation_policy_from_choice,
        operation_policy_label, operation_policy_short_label, outbound_measure_button_label,
        outbound_source_label, parse_manual_outbound_seconds, preview_button_label,
    },
};

impl AppState {
    pub fn start_fetch_outbound_status(&mut self, notify_error: bool, tx: &mut Tx) {
        if self.shell.status.is_init_failed() {
            return;
        }
        let Some(route_id) = self.shell.selected_route_id.clone() else {
            return;
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        let generation = self.shell.next_outbound_status_request();
        let rx = backend.get_outbound_status(session_id, route_id);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_outbound_status_loaded_if_current(generation, result, notify_error);
                }
                Err(_) => {
                    if notify_error && shell.is_current_outbound_status_request(generation) {
                        shell.status = AppStatus::OutboundError {
                            title: "出庫時分の取得が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn start_measure_outbound(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(route_id) = self.shell.selected_route_id.clone() else {
            self.shell.status = AppStatus::OutboundError {
                title: "MTR 路線が未選択です".to_string(),
                detail: "Step 3 で対象の MTR 路線を選択してください。".to_string(),
            };
            tx.instant();
            return;
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        let depot_clock = self.depot_clock_input.text.trim().to_string();
        let utc_offset = normalize_utc_offset_input(&self.utc_offset_input.text);
        self.shell.invalidate_outbound_status_request();
        let generation = self.shell.next_outbound_measure_request();
        self.shell.status = AppStatus::MeasuringOutbound;
        let rx = backend.measure_outbound_runtime(session_id, route_id, depot_clock, utc_offset);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_outbound_measure_result_if_current(generation, result);
                }
                Err(_) => {
                    if shell.is_current_outbound_measure_request(generation) {
                        shell.status = AppStatus::OutboundError {
                            title: "出庫時分の計測が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn start_save_manual_outbound(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(route_id) = self.shell.selected_route_id.clone() else {
            self.shell.status = AppStatus::OutboundError {
                title: "MTR 路線が未選択です".to_string(),
                detail: "Step 3 で対象の MTR 路線を選択してください。".to_string(),
            };
            tx.instant();
            return;
        };
        let seconds = match parse_manual_outbound_seconds(&self.manual_outbound_seconds_input.text)
        {
            Ok(seconds) => seconds,
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.shell.status = AppStatus::OutboundError { title, detail };
                tx.instant();
                return;
            }
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        self.shell.invalidate_outbound_status_request();
        let generation = self.shell.next_outbound_manual_request();
        self.shell.status = AppStatus::MeasuringOutbound;
        let rx = backend.save_manual_outbound(session_id, route_id, seconds);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_manual_outbound_saved_if_current(generation, result);
                }
                Err(_) => {
                    if shell.is_current_outbound_manual_request(generation) {
                        shell.status = AppStatus::OutboundError {
                            title: "出庫時分の手動保存が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn start_preview(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(candidate_id) = self.shell.selected_candidate_id.clone() else {
            self.shell.status = AppStatus::PreviewError {
                title: "照合候補が未選択です".to_string(),
                detail: "Step 3 で照合候補を選択してください。".to_string(),
            };
            tx.instant();
            return;
        };
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        let manual = self
            .shell
            .manual_station_mappings
            .clone()
            .map(|station_mappings| ManualMappingInput { station_mappings });
        let operation_policy = self.shell.operation_policy;
        let generate_outbound = self.shell.generate_outbound;
        let generation = self.shell.next_preview_request();
        self.shell.status = AppStatus::Previewing;
        let rx = backend.preview_conversion(
            session_id,
            candidate_id,
            manual,
            operation_policy,
            generate_outbound,
        );
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_preview_result_if_current(generation, result);
                }
                Err(_) => {
                    if shell.is_current_preview_request(generation) {
                        shell.status = AppStatus::PreviewError {
                            title: "プレビュー生成が中断されました".to_string(),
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
    let previewing = shell.status.is_previewing();
    let measuring_outbound = shell.status.is_measuring_outbound();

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
    let compact_style = text_style(
        CarbonTypography::BODY_COMPACT_01.font_size,
        CarbonTypography::BODY_COMPACT_01.line_height,
        400.0,
    );
    let compact_bold_style = text_style(
        CarbonTypography::BODY_COMPACT_01.font_size,
        CarbonTypography::BODY_COMPACT_01.line_height,
        600.0,
    );

    let Some(candidate_id) = &shell.selected_candidate_id else {
        return col()
            .key("step4-layout")
            .w_full()
            .min_w(0.0)
            .child(carbon_inline_notification(
                "step4-missing-prereq",
                NotificationKind::Info,
                "Step 3（路線・経路照合）が未完了です",
                "Step 3 で MTR 路線と OuDia の照合候補を選択してからプレビューを生成してください。",
                theme,
            ));
    };

    let (preview_tag_label, preview_tag_kind) = if shell.preview.is_some() {
        ("生成済み", TagKind::Green)
    } else {
        ("未生成", TagKind::CoolGray)
    };
    let is_precision_active = shell
        .preview
        .as_ref()
        .map(|preview| preview.precision_mode)
        .unwrap_or_else(|| shell.searched_train_number.is_some());

    let mut action_info = col()
        .key("step4-action-info")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_02)
        .child(
            row()
                .key("step4-action-tags")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_02)
                .child(
                    text("時刻表プレビュー生成")
                        .key("step4-action-title")
                        .font(heading_style)
                        .color(colors.text_primary)
                        .nowrap(),
                )
                .child(carbon_tag(
                    "step4-preview-status",
                    preview_tag_label,
                    preview_tag_kind,
                    theme,
                ))
                .child(carbon_tag(
                    "step4-precision-mode-tag",
                    if is_precision_active {
                        "精密入力"
                    } else {
                        "10:00 固定"
                    },
                    if is_precision_active {
                        TagKind::Blue
                    } else {
                        TagKind::CoolGray
                    },
                    theme,
                ))
                .child(carbon_tag(
                    "step4-policy-tag",
                    format!(
                        "Policy: {}",
                        operation_policy_short_label(shell.operation_policy)
                    ),
                    TagKind::CoolGray,
                    theme,
                ))
                .child(carbon_tag(
                    "step4-outbound-badge",
                    if shell.generate_outbound {
                        "出区: ON"
                    } else {
                        "出区: OFF"
                    },
                    if shell.generate_outbound {
                        TagKind::Green
                    } else {
                        TagKind::CoolGray
                    },
                    theme,
                )),
        )
        .child(info_row(
            "step4-candidate-id",
            "選択中候補 ID:",
            candidate_id.0.clone(),
            theme,
        ));
    if let Some(candidate) = shell
        .route_candidates
        .iter()
        .find(|item| &item.id == candidate_id)
    {
        action_info = action_info.child(info_row(
            "step4-target-train",
            "対象列車:",
            format!(
                "{} / ダイヤ #{} ・ 列車 #{}",
                direction_label(&candidate.direction),
                candidate.diagram_index,
                candidate.train_index
            ),
            theme,
        ));
    }

    let action_tile = carbon_tile("step4-action", TileLayer::Layer01, theme)
        .child(action_info)
        .child(
            row()
                .key("step4-action-buttons")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(carbon_button(
                    "generate-preview",
                    preview_button_label(previewing),
                    ButtonKind::Primary,
                    disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_preview(tx),
                )),
        );

    let (precision_badge_label, precision_badge_kind) =
        if let Some(number) = &shell.searched_train_number {
            (format!("有効 (列車番号: {number})"), TagKind::Blue)
        } else if shell
            .preview
            .as_ref()
            .is_some_and(|preview| preview.precision_mode)
        {
            ("有効 (精密入力)".to_string(), TagKind::Blue)
        } else {
            ("通常モード (10:00 固定)".to_string(), TagKind::CoolGray)
        };
    let step4_train_empty = state.step4_train_number_input.text.trim().is_empty();
    let normal_reset_disabled =
        disabled || (shell.searched_train_number.is_none() && step4_train_empty);
    let precision_tile = carbon_tile("step4-precision", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step4-precision-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(CarbonSpacing::SP_03)
                .child(
                    row()
                        .key("step4-precision-heading")
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .gap(CarbonSpacing::SP_03)
                        .child(
                            text("精密入力モード（元発時刻・番線更新）")
                                .key("step4-precision-title")
                                .font(heading_style)
                                .color(colors.text_primary)
                                .nowrap(),
                        )
                        .child(carbon_tag(
                            "step4-precision-badge",
                            precision_badge_label,
                            precision_badge_kind,
                            theme,
                        )),
                ),
        )
        .child(
            text("列車番号を指定して照合すると、元ファイルの始発駅発時刻を基準時刻として採用し、MTR ホーム名と駅番線略称の一致で番線も更新します。空欄に戻すと 10:00 固定・番線保持になります。")
                .key("step4-precision-description")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(label_style)
                .color(colors.text_secondary),
        )
        .child(
            row()
                .key("step4-precision-controls")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(
                    col()
                        .key("step4-precision-field")
                        .grow(1.0)
                        .min_w(220.0)
                        .child(carbon_text_input(
                            "step4-train-number-input",
                            "列車番号（精密入力・再照合）",
                            &state.step4_train_number_input,
                            theme,
                            |state: &mut AppState| &mut state.step4_train_number_input,
                        )),
                )
                .child(carbon_button(
                    "step4-apply-precision",
                    "列車番号で再照合",
                    ButtonKind::Secondary,
                    disabled || shell.selected_route_id.is_none(),
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_find_candidates_from_step4(tx),
                ))
                .child(carbon_button(
                    "step4-reset-normal-mode",
                    "10:00 固定に戻す",
                    ButtonKind::Ghost,
                    normal_reset_disabled || shell.selected_route_id.is_none(),
                    theme,
                    |state: &mut AppState, tx: &mut Tx| {
                        state.switch_to_normal_mode_from_step4(tx);
                    },
                )),
        );

    let mut policy_variants: Vec<OperationPolicy> = shell
        .preview
        .as_ref()
        .map(|preview| {
            preview
                .policy_choices
                .iter()
                .filter_map(|choice| operation_policy_from_choice(choice))
                .collect()
        })
        .unwrap_or_default();
    if policy_variants.is_empty() {
        policy_variants = vec![
            OperationPolicy::Preserve,
            OperationPolicy::RemoveTargetTrain,
        ];
    }
    let mut policy_buttons = row()
        .key("step4-policy-buttons")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(CarbonSpacing::SP_03);
    for policy in policy_variants {
        let is_selected = shell.operation_policy == policy;
        policy_buttons = policy_buttons.child(carbon_button(
            format!("step4-policy-{}", operation_policy_short_label(policy)),
            operation_policy_label(policy),
            if is_selected {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            disabled,
            theme,
            move |state: &mut AppState, tx: &mut Tx| {
                if state.shell.set_operation_policy(policy) {
                    tx.instant();
                }
            },
        ));
    }
    let operation_note = if shell
        .preview
        .as_ref()
        .is_some_and(|preview| !preview.operation_present)
    {
        "この OuDia ファイルには Operation 定義がありません（選択内容は保存時の検証・計画に引き継がれます）。方針切替時は既存の保存状態がクリアされます。"
    } else {
        "既存 Operation の扱いを切り替えます。方針を切り替えると Step 5 の保存状態とプレビューがクリアされるため、再度「プレビュー生成」を実行してください。"
    };
    let operation_tile = carbon_tile("step4-operation", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step4-operation-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(CarbonSpacing::SP_03)
                .child(
                    row()
                        .key("step4-operation-heading")
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .gap(CarbonSpacing::SP_03)
                        .child(
                            text("Operation 方針")
                                .key("step4-operation-title")
                                .font(heading_style)
                                .color(colors.text_primary)
                                .nowrap(),
                        )
                        .child(carbon_tag(
                            "step4-operation-policy-badge",
                            operation_policy_short_label(shell.operation_policy),
                            TagKind::Blue,
                            theme,
                        )),
                ),
        )
        .child(policy_buttons)
        .child(
            text(operation_note)
                .key("step4-operation-note")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(label_style)
                .color(colors.text_secondary),
        );

    let selected_route = shell.selected_route();
    let outbound_valid = shell
        .outbound_status
        .as_ref()
        .is_some_and(|status| status.valid);
    let (outbound_tag_label, outbound_tag_kind) = match &shell.outbound_status {
        Some(status) if status.valid => {
            (format!("有効: {}", status.duration_label), TagKind::Green)
        }
        Some(_) => ("要再計測".to_string(), TagKind::WarmGray),
        None => ("未計測".to_string(), TagKind::CoolGray),
    };
    let first_station_name = shell
        .outbound_status
        .as_ref()
        .map(|status| status.first_station_name.clone())
        .or_else(|| {
            selected_route
                .and_then(|route| route.stations.first())
                .map(|stop| stop.station_name.clone())
        })
        .unwrap_or_else(|| "未取得".to_string());
    let first_platform_name = shell
        .outbound_status
        .as_ref()
        .map(|status| status.first_platform_name.clone())
        .or_else(|| {
            selected_route
                .and_then(|route| route.stations.first())
                .map(|stop| stop.platform_name.clone())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "記載なし".to_string());
    let first_dwell_display = selected_route
        .and_then(|route| route.stations.first())
        .map(|stop| format_dwell_seconds(stop.dwell_millis))
        .unwrap_or_else(|| "-".to_string());
    let outbound_duration_display = shell
        .outbound_status
        .as_ref()
        .map(|status| status.duration_label.clone())
        .unwrap_or_else(|| "未測定".to_string());
    let outbound_source_display = shell
        .outbound_status
        .as_ref()
        .and_then(|status| status.setting.as_ref())
        .map(|setting| outbound_source_label(setting.source).to_string())
        .unwrap_or_else(|| "-".to_string());
    let toggle_outbound_disabled = disabled || (!outbound_valid && !shell.generate_outbound);
    let route_missing = shell.selected_route_id.is_none();

    let mut outbound_tile = carbon_tile("step4-outbound", TileLayer::Layer01, theme)
        .child(
            col()
                .key("step4-outbound-info")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_03)
                .child(
                    row()
                        .key("step4-outbound-header")
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .gap(CarbonSpacing::SP_03)
                        .child(
                            text("出庫時分計測・出区設定")
                                .key("step4-outbound-title")
                                .font(heading_style)
                                .color(colors.text_primary)
                                .nowrap(),
                        )
                        .child(carbon_tag(
                            "step4-outbound-status-tag",
                            outbound_tag_label,
                            outbound_tag_kind,
                            theme,
                        )),
                )
                .child(info_row(
                    "step4-outbound-station",
                    "始発駅 / ホーム:",
                    format!("{first_station_name} / {first_platform_name}"),
                    theme,
                ))
                .child(info_row(
                    "step4-outbound-duration",
                    "出庫 → 始発駅所要時間:",
                    format!(
                        "{outbound_duration_display}（始発駅停車: {first_dwell_display} / 方式: {outbound_source_display}）"
                    ),
                    theme,
                )),
        )
        .child(
            row()
                .key("step4-outbound-toggle-row")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(carbon_button(
                    "step4-toggle-generate-outbound",
                    generate_outbound_button_label(shell.generate_outbound),
                    if shell.generate_outbound {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    toggle_outbound_disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| {
                        if state.shell.toggle_generate_outbound() {
                            tx.instant();
                        }
                    },
                )),
        );

    if let Some(message) = shell
        .outbound_status
        .as_ref()
        .and_then(|status| status.message.clone())
    {
        outbound_tile = outbound_tile.child(carbon_inline_notification(
            "step4-outbound-message",
            NotificationKind::Warning,
            "出庫時分の確認が必要です",
            message,
            theme,
        ));
    }

    outbound_tile = outbound_tile
        .child(
            row()
                .key("step4-outbound-measure-row")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(
                    col()
                        .key("step4-depot-clock-field")
                        .grow(1.0)
                        .min_w(200.0)
                        .child(carbon_text_input(
                            "step4-depot-clock-input",
                            "車庫発時刻 (HH:mm:ss)",
                            &state.depot_clock_input,
                            theme,
                            |state: &mut AppState| &mut state.depot_clock_input,
                        )),
                )
                .child(
                    col()
                        .key("step4-utc-offset-field")
                        .w(140.0)
                        .shrink_by(0.0)
                        .child(carbon_text_input(
                            "step4-utc-offset-input",
                            "UTC オフセット (+09:00)",
                            &state.utc_offset_input,
                            theme,
                            |state: &mut AppState| &mut state.utc_offset_input,
                        )),
                )
                .child(carbon_button(
                    "step4-measure-outbound",
                    outbound_measure_button_label(measuring_outbound),
                    ButtonKind::Secondary,
                    disabled || route_missing,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_measure_outbound(tx),
                ))
                .child(carbon_button(
                    "step4-refresh-outbound-status",
                    "保存済み状態を取得",
                    ButtonKind::Ghost,
                    disabled || route_missing,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| {
                        state.start_fetch_outbound_status(true, tx);
                    },
                )),
        )
        .child(
            row()
                .key("step4-outbound-manual-row")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(
                    col()
                        .key("step4-manual-seconds-field")
                        .grow(1.0)
                        .min_w(200.0)
                        .child(carbon_text_input(
                            "step4-manual-outbound-seconds-input",
                            "出庫 → 始発駅所要時間（秒）",
                            &state.manual_outbound_seconds_input,
                            theme,
                            |state: &mut AppState| &mut state.manual_outbound_seconds_input,
                        )),
                )
                .child(carbon_button(
                    "step4-save-manual-outbound",
                    "手動秒数を保存",
                    ButtonKind::Secondary,
                    disabled || route_missing,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_save_manual_outbound(tx),
                )),
        )
        .child(
            text(if outbound_valid {
                "出区時刻 = 始発駅発 − 始発駅停車時間 − 出庫時分。「出庫時分を含める」を切り替えた後はプレビューを再生成してください。"
            } else {
                "車庫発時刻 (HH:mm:ss) から API 計測するか、秒数を手動保存すると「出庫時分を含める」を ON にできます。"
            })
            .key("step4-outbound-hint")
            .w_full()
            .min_w(0.0)
            .wrap()
            .font(label_style)
            .color(colors.text_secondary),
        );

    let mut result_tile = carbon_tile("step4-result", TileLayer::Layer01, theme);
    if let Some(preview) = &shell.preview {
        let base_time = if preview.fixed_base_time.is_empty() {
            "-".to_string()
        } else {
            format!(
                "{} ({})",
                preview.fixed_base_time,
                if preview.precision_mode {
                    "精密入力"
                } else {
                    "10:00 固定"
                }
            )
        };
        let (midnight_label, midnight_kind) = if preview.crosses_midnight {
            ("日跨ぎあり", TagKind::Red)
        } else {
            ("日跨ぎなし", TagKind::Green)
        };
        let (operation_label, operation_kind) = if preview.operation_present {
            ("運用あり", TagKind::WarmGray)
        } else {
            ("運用なし", TagKind::CoolGray)
        };

        result_tile = result_tile.child(
            row()
                .key("step4-preview-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(CarbonSpacing::SP_03)
                .child(
                    row()
                        .key("step4-preview-heading")
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .gap(CarbonSpacing::SP_03)
                        .child(
                            text("プレビュー結果")
                                .key("step4-preview-result-title")
                                .font(heading_style)
                                .color(colors.text_primary)
                                .nowrap(),
                        )
                        .child(carbon_tag(
                            "step4-preview-base-time",
                            format!("基準時刻: {base_time}"),
                            TagKind::CoolGray,
                            theme,
                        )),
                )
                .child(
                    row()
                        .key("step4-preview-tags")
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .gap(CarbonSpacing::SP_02)
                        .child(carbon_tag(
                            "step4-preview-stop-count",
                            format!("{} 駅", preview.stops.len()),
                            TagKind::Blue,
                            theme,
                        ))
                        .child(carbon_tag(
                            "step4-preview-midnight",
                            midnight_label,
                            midnight_kind,
                            theme,
                        ))
                        .child(carbon_tag(
                            "step4-preview-operation",
                            operation_label,
                            operation_kind,
                            theme,
                        )),
                ),
        );

        if !preview.warnings.is_empty() {
            let mut warnings = col()
                .key("step4-preview-warnings")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02);
            for (index, warning) in preview.warnings.iter().enumerate() {
                warnings = warnings.child(carbon_inline_notification(
                    format!("step4-preview-warning-{index}"),
                    NotificationKind::Warning,
                    "警告",
                    warning.clone(),
                    theme,
                ));
            }
            result_tile = result_tile.child(warnings);
        }

        if let Some(outbound_preview) = &preview.outbound {
            let first_dwell = preview
                .stops
                .first()
                .map(|stop| format_dwell_seconds(stop.dwell_millis))
                .unwrap_or_else(|| "-".to_string());
            result_tile = result_tile.child(
                carbon_tile("step4-outbound-preview", TileLayer::Layer02, theme)
                    .child(
                        row()
                            .key("step4-outbound-preview-header")
                            .w_full()
                            .min_w(0.0)
                            .flex_wrap()
                            .center_y()
                            .gap(CarbonSpacing::SP_03)
                            .child(
                                text("出区プレビュー")
                                    .key("step4-outbound-preview-title")
                                    .font(body_style)
                                    .color(colors.text_primary),
                            )
                            .child(carbon_tag(
                                "step4-outbound-preview-tag",
                                "出区時刻生成あり",
                                TagKind::Green,
                                theme,
                            )),
                    )
                    .child(info_row(
                        "step4-outbound-preview-outbound-time",
                        "出庫時刻:",
                        outbound_preview.outbound_time.clone(),
                        theme,
                    ))
                    .child(info_row(
                        "step4-outbound-preview-first-departure",
                        "初発（始発駅発）:",
                        outbound_preview.first_departure.clone(),
                        theme,
                    ))
                    .child(info_row(
                        "step4-outbound-preview-duration",
                        "所要時間:",
                        format!(
                            "{}（始発駅停車: {first_dwell}）",
                            outbound_preview.duration_label
                        ),
                        theme,
                    )),
            );
        }

        result_tile = result_tile.child(info_row(
            "step4-operation-summary",
            "Operation:",
            format!(
                "{} / Policy: {}",
                if preview.operation_present {
                    "運用あり"
                } else {
                    "運用なし"
                },
                operation_policy_label(shell.operation_policy)
            ),
            theme,
        ));

        let column_header = row()
            .key("step4-preview-columns")
            .w_full()
            .min_w(0.0)
            .gap(CarbonSpacing::SP_04)
            .px(CarbonSpacing::SP_04)
            .py(CarbonSpacing::SP_02)
            .border_sides([0.0, 0.0, 1.0, 0.0], colors.border_subtle)
            .child(
                text("駅名")
                    .key("step4-preview-col-station")
                    .grow(1.0)
                    .min_w(0.0)
                    .font(label_style)
                    .color(colors.text_secondary),
            )
            .child(
                text("既存着発")
                    .key("step4-preview-col-existing")
                    .w(144.0)
                    .shrink_by(0.0)
                    .font(label_style)
                    .color(colors.text_secondary),
            )
            .child(
                text("生成着発")
                    .key("step4-preview-col-generated")
                    .w(144.0)
                    .shrink_by(0.0)
                    .font(label_style)
                    .color(colors.text_secondary),
            )
            .child(
                text("番線")
                    .key("step4-preview-col-platform")
                    .w(88.0)
                    .shrink_by(0.0)
                    .font(label_style)
                    .color(colors.text_secondary),
            )
            .child(
                text("停車秒数")
                    .key("step4-preview-col-dwell")
                    .w(72.0)
                    .shrink_by(0.0)
                    .font(label_style)
                    .color(colors.text_secondary),
            );
        result_tile = result_tile.child(column_header);

        if preview.stops.is_empty() {
            result_tile = result_tile.child(
                text("停車駅データがありません")
                    .key("step4-preview-stops-empty")
                    .w_full()
                    .min_w(0.0)
                    .wrap()
                    .font(body_style)
                    .color(colors.text_secondary),
            );
        } else {
            let mut stops = col()
                .key("step4-preview-stops")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02);
            for (index, stop) in preview.stops.iter().enumerate() {
                let existing = format_arrival_departure(
                    stop.existing_arrival.as_deref(),
                    stop.existing_departure.as_deref(),
                );
                let generated = format_arrival_departure(
                    stop.rounded_arrival.as_deref(),
                    stop.rounded_departure.as_deref(),
                );
                let platform = stop
                    .updated_platform
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or("保持")
                    .to_string();
                let dwell = format_dwell_seconds(stop.dwell_millis);
                let platform_color = if stop.updated_platform.is_some() {
                    colors.text_primary
                } else {
                    colors.text_secondary
                };
                stops = stops.child(
                    row()
                        .key(format!("step4-preview-stop-{index}"))
                        .w_full()
                        .min_w(0.0)
                        .gap(CarbonSpacing::SP_04)
                        .center_y()
                        .px(CarbonSpacing::SP_04)
                        .py(CarbonSpacing::SP_03)
                        .fill(colors.layer_02)
                        .border(1.0, colors.border_subtle)
                        .child(
                            text(format!("{}. {}", index + 1, stop.station))
                                .key(format!("step4-preview-stop-{index}-station"))
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate()
                                .font(body_style)
                                .color(colors.text_primary),
                        )
                        .child(
                            text(existing)
                                .key(format!("step4-preview-stop-{index}-existing"))
                                .w(144.0)
                                .shrink_by(0.0)
                                .truncate()
                                .font(compact_style)
                                .color(colors.text_secondary),
                        )
                        .child(
                            text(generated)
                                .key(format!("step4-preview-stop-{index}-generated"))
                                .w(144.0)
                                .shrink_by(0.0)
                                .truncate()
                                .font(compact_bold_style)
                                .color(colors.text_primary),
                        )
                        .child(
                            text(platform)
                                .key(format!("step4-preview-stop-{index}-platform"))
                                .w(88.0)
                                .shrink_by(0.0)
                                .truncate()
                                .font(compact_style)
                                .color(platform_color),
                        )
                        .child(
                            text(dwell)
                                .key(format!("step4-preview-stop-{index}-dwell"))
                                .w(72.0)
                                .shrink_by(0.0)
                                .font(compact_style)
                                .color(colors.text_secondary),
                        ),
                );
            }
            result_tile = result_tile.child(stops);
        }
    } else {
        result_tile = result_tile
            .child(
                text("プレビュー結果")
                    .key("step4-preview-result-title")
                    .font(heading_style)
                    .color(colors.text_primary),
            )
            .child(
                text(if previewing {
                    "時刻表プレビューを生成しています..."
                } else {
                    "「プレビュー生成」を押すと時刻表プレビューが表示されます"
                })
                .key("step4-preview-empty")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
            );
    }

    col()
        .key("step4-layout")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_05)
        .child(action_tile)
        .child(precision_tile)
        .child(operation_tile)
        .child(outbound_tile)
        .child(result_tile)
}

#[cfg(test)]
mod tests {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    use futures::channel::oneshot;
    use mtr_oudia_application::{
        BusinessError, CandidateId, DiagramDto, InspectionDto, OutboundPreviewDto,
        OutboundRuntimeSetting, OutboundRuntimeSource, OutboundStatusDto, PreviewDto, PreviewId,
        PreviewStopDto, RouteCandidateDto, RouteDto, RouteStationDto, SnapshotDto,
        StationMappingDto, StationSlotDto, TemplateDto,
    };
    use mtr_oudia_domain::{OperationPolicy, OutboundRuntime};
    use rune::{Env, Runtime};

    use crate::{
        app::{AppState, poll, view},
        state::AppStatus,
    };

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

    fn slot(index: usize, name: &str) -> StationSlotDto {
        StationSlotDto {
            index,
            name: name.to_string(),
            handling_code: Some(1),
            previous_name: None,
            next_name: None,
        }
    }

    fn step4_fixture() -> AppState {
        let mut state = AppState::default();
        state.shell.selected_route_id = Some("route-0".to_string());
        state.shell.snapshot = Some(SnapshotDto {
            routes: vec![RouteDto {
                id: "route-0".to_string(),
                name: "山手線".to_string(),
                stations: vec![
                    RouteStationDto {
                        station_name: "東京".to_string(),
                        platform_name: "1番線".to_string(),
                        dwell_millis: 15_000,
                        run_millis_to_next: Some(120_000),
                    },
                    RouteStationDto {
                        station_name: "新宿".to_string(),
                        platform_name: "2番線".to_string(),
                        dwell_millis: 30_000,
                        run_millis_to_next: None,
                    },
                ],
                station_count: 2,
                total_run_millis: 120_000,
                total_dwell_millis: 45_000,
            }],
            dimensions: vec![serde_json::json!("overworld")],
            api_current_time_millis: 1_000,
        });
        state.shell.inspection = Some(InspectionDto {
            file_type: "OuDiaSecond.1.16".to_string(),
            line_name: Some("山手線".to_string()),
            station_count: 2,
            kijun_status: "valid".to_string(),
            diagrams: vec![DiagramDto {
                index: 0,
                train_count: 2,
            }],
            train_types: vec![0],
            train_type_names: vec!["快速".to_string()],
            templates: vec![TemplateDto {
                diagram_index: 0,
                direction: "kudari".to_string(),
                train_index: 1,
                train_type_index: Some(0),
                active_station_slots: vec![slot(0, "東京"), slot(1, "新宿")],
                route_station_slots: Vec::new(),
            }],
        });
        state
            .shell
            .apply_candidates_result(Ok(vec![RouteCandidateDto {
                id: CandidateId("cand-0".to_string()),
                diagram_index: 0,
                train_index: 1,
                direction: "kudari".to_string(),
                station_mappings: vec![
                    StationMappingDto {
                        mtr_station_index: 0,
                        oudia_station_slot: 0,
                    },
                    StationMappingDto {
                        mtr_station_index: 1,
                        oudia_station_slot: 1,
                    },
                ],
                rank: "PrimaryExact".to_string(),
                reasons: vec!["駅順一致".to_string()],
                auto_selected: true,
                manual_only: false,
            }]));
        state
    }

    fn outbound_status(valid: bool, source: OutboundRuntimeSource) -> OutboundStatusDto {
        OutboundStatusDto {
            setting: Some(OutboundRuntimeSetting {
                runtime_basis: Default::default(),
                dimension: 0,
                route_id: "route-0".to_string(),
                first_station_id: "st-0".to_string(),
                first_platform_name: "1番線".to_string(),
                runtime: OutboundRuntime::from_seconds(15).expect("valid outbound runtime"),
                measured_at: 1_700_000_000_000,
                source,
            }),
            valid,
            message: (!valid).then(|| "再測定が必要です".to_string()),
            duration_label: "15秒（0分15秒）".to_string(),
            first_station_name: "東京".to_string(),
            first_platform_name: "1番線".to_string(),
        }
    }

    fn preview_fixture(precision_mode: bool) -> PreviewDto {
        PreviewDto {
            precision_mode,
            outbound: Some(OutboundPreviewDto {
                outbound_time: "09:58:00".to_string(),
                first_departure: "10:00:00".to_string(),
                duration_label: "2分".to_string(),
            }),
            id: PreviewId("preview-0".to_string()),
            fixed_base_time: "10:00:00".to_string(),
            stops: vec![
                PreviewStopDto {
                    updated_platform: Some("1番線".to_string()),
                    station: "東京".to_string(),
                    existing_arrival: None,
                    existing_departure: Some("09:00:00".to_string()),
                    raw_arrival_millis: None,
                    raw_departure_millis: Some(1_000),
                    rounded_arrival: None,
                    rounded_departure: Some("10:00:00".to_string()),
                    run_millis: Some(120_000),
                    dwell_millis: 15_000,
                },
                PreviewStopDto {
                    updated_platform: None,
                    station: "新宿".to_string(),
                    existing_arrival: Some("09:02:00".to_string()),
                    existing_departure: None,
                    raw_arrival_millis: Some(1_000),
                    raw_departure_millis: None,
                    rounded_arrival: Some("10:02:00".to_string()),
                    rounded_departure: None,
                    run_millis: None,
                    dwell_millis: 30_000,
                },
            ],
            warnings: vec!["警告テスト".to_string()],
            crosses_midnight: true,
            operation_present: true,
            policy_choices: vec!["preserve".to_string(), "remove_target_train".to_string()],
        }
    }

    #[test]
    fn headless_step4_missing_candidate_shows_guidance() {
        let mut rt = run(AppState::default());
        assert_eq!(
            find_element(&rt, "step4-missing-prereq-title")
                .text
                .as_deref(),
            Some("Step 3（路線・経路照合）が未完了です")
        );
        assert!(
            find_element(&rt, "step4-missing-prereq-subtitle")
                .text
                .as_deref()
                .is_some_and(|text| text.contains("Step 3"))
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step4_renders_settings_precision_and_outbound_controls() {
        let mut rt = run(step4_fixture());
        assert_eq!(
            find_element(&rt, "generate-preview").label.as_deref(),
            Some("プレビュー生成")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-status-text")
                .text
                .as_deref(),
            Some("未生成")
        );
        assert_eq!(
            find_element(&rt, "step4-precision-mode-tag-text")
                .text
                .as_deref(),
            Some("10:00 固定")
        );
        assert_eq!(
            find_element(&rt, "step4-policy-tag-text").text.as_deref(),
            Some("Policy: Preserve")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-badge-text")
                .text
                .as_deref(),
            Some("出区: OFF")
        );
        assert_eq!(
            find_element(&rt, "step4-candidate-id-value")
                .text
                .as_deref(),
            Some("cand-0")
        );
        assert_eq!(
            find_element(&rt, "step4-target-train-value")
                .text
                .as_deref(),
            Some("下り / ダイヤ #0 ・ 列車 #1")
        );

        assert_eq!(
            find_element(&rt, "step4-precision-badge-text")
                .text
                .as_deref(),
            Some("通常モード (10:00 固定)")
        );
        assert_eq!(
            find_element(&rt, "step4-train-number-input-label")
                .text
                .as_deref(),
            Some("列車番号（精密入力・再照合）")
        );
        assert_eq!(
            find_element(&rt, "step4-apply-precision").label.as_deref(),
            Some("列車番号で再照合")
        );
        assert_eq!(
            find_element(&rt, "step4-reset-normal-mode")
                .label
                .as_deref(),
            Some("10:00 固定に戻す")
        );
        assert!(find_element(&rt, "step4-reset-normal-mode").disabled);

        assert_eq!(
            find_element(&rt, "step4-operation-policy-badge-text")
                .text
                .as_deref(),
            Some("Preserve")
        );
        assert_eq!(
            find_element(&rt, "step4-policy-Preserve").label.as_deref(),
            Some("元のまま保持 (Preserve)")
        );
        assert_eq!(
            find_element(&rt, "step4-policy-RemoveTargetTrain")
                .label
                .as_deref(),
            Some("対象列車から削除 (RemoveTargetTrain)")
        );

        assert_eq!(
            find_element(&rt, "step4-outbound-status-tag-text")
                .text
                .as_deref(),
            Some("未計測")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-station-value")
                .text
                .as_deref(),
            Some("東京 / 1番線")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-duration-value")
                .text
                .as_deref(),
            Some("未測定（始発駅停車: 15 秒 / 方式: -）")
        );
        assert_eq!(
            find_element(&rt, "step4-toggle-generate-outbound")
                .label
                .as_deref(),
            Some("出庫時分を含める: OFF")
        );
        assert!(
            find_element(&rt, "step4-toggle-generate-outbound").disabled,
            "未計測の出庫時分は ON にできない"
        );
        assert_eq!(
            find_element(&rt, "step4-depot-clock-input-label")
                .text
                .as_deref(),
            Some("車庫発時刻 (HH:mm:ss)")
        );
        assert_eq!(
            find_element(&rt, "step4-utc-offset-input-label")
                .text
                .as_deref(),
            Some("UTC オフセット (+09:00)")
        );
        assert_eq!(
            find_element(&rt, "step4-measure-outbound").label.as_deref(),
            Some("出庫時分を計測")
        );
        assert_eq!(
            find_element(&rt, "step4-refresh-outbound-status")
                .label
                .as_deref(),
            Some("保存済み状態を取得")
        );
        assert_eq!(
            find_element(&rt, "step4-manual-outbound-seconds-input-label")
                .text
                .as_deref(),
            Some("出庫 → 始発駅所要時間（秒）")
        );
        assert_eq!(
            find_element(&rt, "step4-save-manual-outbound")
                .label
                .as_deref(),
            Some("手動秒数を保存")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-empty").text.as_deref(),
            Some("「プレビュー生成」を押すと時刻表プレビューが表示されます")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step4_policy_outbound_toggle_and_precision_interactions() {
        let mut rt = run(step4_fixture());
        rt.update(|state, _| {
            state.shell.preview = Some(preview_fixture(false));
            state.shell.outbound_status =
                Some(outbound_status(true, OutboundRuntimeSource::Measured));
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step4-outbound-status-tag-text")
                .text
                .as_deref(),
            Some("有効: 15秒（0分15秒）")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-duration-value")
                .text
                .as_deref(),
            Some("15秒（0分15秒）（始発駅停車: 15 秒 / 方式: API 計測）")
        );
        assert!(!find_element(&rt, "step4-toggle-generate-outbound").disabled);

        click(&mut rt, "step4-policy-RemoveTargetTrain");
        assert_eq!(
            rt.state.shell.operation_policy,
            OperationPolicy::RemoveTargetTrain
        );
        assert!(rt.state.shell.preview.is_none());
        assert_eq!(
            find_element(&rt, "step4-preview-empty").text.as_deref(),
            Some("「プレビュー生成」を押すと時刻表プレビューが表示されます")
        );

        click(&mut rt, "step4-toggle-generate-outbound");
        assert!(rt.state.shell.generate_outbound);
        assert_eq!(
            find_element(&rt, "step4-toggle-generate-outbound")
                .label
                .as_deref(),
            Some("出庫時分を含める: ON")
        );

        // Step 4 の精密入力をトリムして Step 3 入力へ同期する。
        rt.update(|state, _| {
            state.step4_train_number_input.replace_text(" 77M ");
        });
        rt.frame(1.0 / 60.0);
        assert!(!find_element(&rt, "step4-reset-normal-mode").disabled);
        click(&mut rt, "step4-apply-precision");
        assert_eq!(rt.state.train_number_input.text, "77M");

        // 通常モードへ戻すと両方の列車番号入力がクリアされる。
        click(&mut rt, "step4-reset-normal-mode");
        assert!(rt.state.train_number_input.text.is_empty());
        assert!(rt.state.step4_train_number_input.text.is_empty());
        assert!(find_element(&rt, "step4-reset-normal-mode").disabled);
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step4_manual_outbound_validation_and_measure_requires_route() {
        let mut rt = run(step4_fixture());
        click(&mut rt, "step4-save-manual-outbound");
        assert_eq!(
            rt.state.shell.status,
            AppStatus::OutboundError {
                title: "出庫時分（秒数）を入力してください".to_string(),
                detail: String::new(),
            }
        );
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("出庫時分（秒数）を入力してください")
        );

        rt.update(|state, _| {
            state.manual_outbound_seconds_input.replace_text("abc");
        });
        rt.frame(1.0 / 60.0);
        click(&mut rt, "step4-save-manual-outbound");
        assert_eq!(
            rt.state.shell.status,
            AppStatus::OutboundError {
                title: "出庫時分は 0 以上の数値（秒）で入力してください".to_string(),
                detail: "入力値: abc".to_string(),
            }
        );

        rt.update(|state, _| {
            state.shell.selected_route_id = None;
        });
        rt.frame(1.0 / 60.0);
        assert!(find_element(&rt, "step4-measure-outbound").disabled);
        assert!(find_element(&rt, "step4-refresh-outbound-status").disabled);
        assert!(find_element(&rt, "step4-save-manual-outbound").disabled);
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step4_preview_result_renders_stops_operation_summary_and_warnings() {
        let mut rt = run(step4_fixture());
        rt.update(|state, _| {
            state.shell.preview = Some(preview_fixture(true));
        });
        rt.frame(1.0 / 60.0);

        assert_eq!(
            find_element(&rt, "step4-preview-status-text")
                .text
                .as_deref(),
            Some("生成済み")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-base-time-text")
                .text
                .as_deref(),
            Some("基準時刻: 10:00:00 (精密入力)")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-count-text")
                .text
                .as_deref(),
            Some("2 駅")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-midnight-text")
                .text
                .as_deref(),
            Some("日跨ぎあり")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-operation-text")
                .text
                .as_deref(),
            Some("運用あり")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-warning-0-title")
                .text
                .as_deref(),
            Some("警告")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-warning-0-subtitle")
                .text
                .as_deref(),
            Some("警告テスト")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-preview-outbound-time-value")
                .text
                .as_deref(),
            Some("09:58:00")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-preview-first-departure-value")
                .text
                .as_deref(),
            Some("10:00:00")
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-preview-duration-value")
                .text
                .as_deref(),
            Some("2分（始発駅停車: 15 秒）")
        );
        assert_eq!(
            find_element(&rt, "step4-operation-summary-value")
                .text
                .as_deref(),
            Some("運用あり / Policy: 元のまま保持 (Preserve)")
        );

        assert_eq!(
            find_element(&rt, "step4-preview-stop-0-station")
                .text
                .as_deref(),
            Some("1. 東京")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-0-existing")
                .text
                .as_deref(),
            Some("- / 09:00:00")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-0-generated")
                .text
                .as_deref(),
            Some("- / 10:00:00")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-0-platform")
                .text
                .as_deref(),
            Some("1番線")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-0-dwell")
                .text
                .as_deref(),
            Some("15 秒")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-1-existing")
                .text
                .as_deref(),
            Some("09:02:00 / -")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-1-generated")
                .text
                .as_deref(),
            Some("10:02:00 / -")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-1-platform")
                .text
                .as_deref(),
            Some("保持")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-1-dwell")
                .text
                .as_deref(),
            Some("30 秒")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step4_stale_outbound_and_preview_responses_are_ignored() {
        let mut rt = run(step4_fixture());

        let stale_status = rt.state.shell.next_outbound_status_request();
        let (stale_status_tx, stale_status_rx) =
            oneshot::channel::<Result<OutboundStatusDto, BusinessError>>();
        rt.state
            .spawn_backend_result(stale_status_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_outbound_status_loaded_if_current(stale_status, result, true);
                }
            });
        let current_status = rt.state.shell.next_outbound_status_request();
        let (current_status_tx, current_status_rx) =
            oneshot::channel::<Result<OutboundStatusDto, BusinessError>>();
        rt.state
            .spawn_backend_result(current_status_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_outbound_status_loaded_if_current(current_status, result, true);
                }
            });

        let stale_preview = rt.state.shell.next_preview_request();
        let (stale_preview_tx, stale_preview_rx) =
            oneshot::channel::<Result<PreviewDto, BusinessError>>();
        rt.state
            .spawn_backend_result(stale_preview_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_preview_result_if_current(stale_preview, result);
                }
            });
        let current_preview = rt.state.shell.next_preview_request();
        let (current_preview_tx, current_preview_rx) =
            oneshot::channel::<Result<PreviewDto, BusinessError>>();
        rt.state
            .spawn_backend_result(current_preview_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_preview_result_if_current(current_preview, result);
                }
            });

        stale_status_tx
            .send(Ok(outbound_status(false, OutboundRuntimeSource::Measured)))
            .unwrap();
        current_status_tx
            .send(Ok(outbound_status(true, OutboundRuntimeSource::Manual)))
            .unwrap();
        let mut stale_preview_value = preview_fixture(false);
        stale_preview_value.stops[0].station = "古い駅".to_string();
        let mut current_preview_value = preview_fixture(false);
        current_preview_value.stops[0].station = "現在駅".to_string();
        stale_preview_tx.send(Ok(stale_preview_value)).unwrap();
        current_preview_tx.send(Ok(current_preview_value)).unwrap();

        let deadline = Instant::now() + Duration::from_secs(2);
        while rt.state.updates.pending_count() < 4 {
            assert!(Instant::now() < deadline, "timed out queuing responses");
            thread::sleep(Duration::from_millis(5));
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.updates.pending_count(), 0);
        assert!(
            rt.state
                .shell
                .outbound_status
                .as_ref()
                .is_some_and(|status| status.valid)
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-status-tag-text")
                .text
                .as_deref(),
            Some("有効: 15秒（0分15秒）")
        );
        assert_eq!(
            find_element(&rt, "step4-preview-stop-0-station")
                .text
                .as_deref(),
            Some("1. 現在駅")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }
}
