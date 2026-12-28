//! 路線選択、経路検索、駅対応確認。

use mtr_oudia_application::{InspectionDto, RouteCandidateDto};
use rune::{Cursor, El, Tx, col, row, text};

use crate::{
    app::{AppState, carbon_text_style},
    carbon::{ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, TagKind, TileLayer},
    components::{
        carbon_button, carbon_inline_notification, carbon_tag, carbon_text_input, carbon_tile,
        info_row,
    },
    state::{
        AppStatus, candidate_rank_badge, direction_label, find_candidates_button_label,
        format_station_slot_label, normalize_train_number_input, station_mapping_issues,
    },
};

impl AppState {
    pub fn start_find_candidates(&mut self, tx: &mut Tx) {
        let number = normalize_train_number_input(&self.train_number_input.text);
        self.train_number_input
            .replace_text(number.clone().unwrap_or_default());
        self.start_find_candidates_with_train_number(number, tx);
    }
    pub fn start_find_candidates_with_train_number(
        &mut self,
        train_number: Option<String>,
        tx: &mut Tx,
    ) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(route_id) = self.shell.selected_route_id.clone() else {
            self.shell.status = AppStatus::CandidatesError {
                title: "MTR 路線が未選択です".to_string(),
                detail: "Step 3 で照合対象の MTR 路線を選択してください。".to_string(),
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
        let diagram_index = self.shell.selected_diagram_index;
        let train_type = self.shell.selected_train_type;
        let searched_number = train_number.clone();
        let generation = self.shell.next_candidates_request();
        self.shell.status = AppStatus::FindingCandidates;
        let rx = backend.find_route_candidates(
            session_id,
            route_id,
            diagram_index,
            train_type,
            train_number,
        );
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_candidates_result_with_train_number_if_current(
                        generation,
                        searched_number,
                        result,
                    );
                }
                Err(_) => {
                    if shell.is_current_candidates_request(generation) {
                        shell.status = AppStatus::CandidatesError {
                            title: "候補検索が中断されました".to_string(),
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

fn template_display_label(inspection: &InspectionDto, candidate: &RouteCandidateDto) -> String {
    let train_type_name = inspection
        .templates
        .iter()
        .find(|template| {
            template.diagram_index == candidate.diagram_index
                && template.train_index == candidate.train_index
                && template.direction == candidate.direction
        })
        .and_then(|template| template.train_type_index)
        .and_then(|index| inspection.train_type_names.get(index))
        .filter(|name| !name.is_empty());
    match train_type_name {
        Some(name) => format!(
            "{name} / ダイヤ #{} ・ 列車 #{}",
            candidate.diagram_index, candidate.train_index
        ),
        None => format!(
            "ダイヤ #{} ・ 列車 #{}",
            candidate.diagram_index, candidate.train_index
        ),
    }
}

pub(crate) fn render(state: &AppState, theme: &CarbonTheme) -> El {
    let shell = &state.shell;
    let colors = &theme.colors;
    let busy = shell.status.is_busy();
    let disabled = busy || shell.status.is_init_failed();
    let finding = shell.status.is_finding_candidates();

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

    let (Some(_), Some(inspection)) = (shell.selected_route(), &shell.inspection) else {
        let (title, subtitle) = match (&shell.snapshot, &shell.inspection) {
            (None, None) => (
                "Step 3・Step 4 が未完了です",
                "Step 1 で接続し、Step 3 で路線、Step 4 で OuDia ファイルを選択してください。",
            ),
            (_, None) => (
                "Step 4（OuDia ファイル選択）が未完了です",
                "Step 4 で OuDia ファイルを選択してください。",
            ),
            _ => ("MTR 路線が未選択です", "Step 3 で路線を選択してください。"),
        };
        return col()
            .key("step3-layout")
            .w_full()
            .min_w(0.0)
            .child(carbon_inline_notification(
                "step3-missing-prereq",
                crate::carbon::NotificationKind::Info,
                title,
                subtitle,
                theme,
            ));
    };

    let selected_route_name = shell
        .selected_route()
        .map(|route| route.name.clone())
        .or_else(|| shell.selected_route_id.clone())
        .unwrap_or_else(|| "未選択".to_string());
    let selected_candidate = shell
        .selected_candidate_id
        .as_ref()
        .map_or("なし", |id| id.0.as_str());
    let summary_tile = carbon_tile("step3-summary", TileLayer::Layer01, theme)
        .child(info_row(
            "step-2-summary-0",
            "選択路線:",
            selected_route_name.clone(),
            theme,
        ))
        .child(info_row(
            "step-2-summary-1",
            "候補:",
            format!(
                "{} 件 / 選択中: {selected_candidate}",
                shell.route_candidates.len()
            ),
            theme,
        ));

    let search_disabled = disabled || shell.selected_route_id.is_none();
    let mut diagram_buttons = row()
        .key("step3-diagram-buttons")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(CarbonSpacing::SP_02)
        .child(carbon_button(
            "step3-diagram-kijun",
            "基準ダイヤ",
            if shell.selected_diagram_index.is_none() {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            disabled,
            theme,
            |state: &mut AppState, tx: &mut Tx| {
                if state.shell.select_diagram_index(None) {
                    tx.instant();
                }
            },
        ));
    for diagram in &inspection.diagrams {
        let diagram_index = diagram.index;
        let is_selected = shell.selected_diagram_index == Some(diagram_index);
        diagram_buttons = diagram_buttons.child(carbon_button(
            format!("step3-diagram-{diagram_index}"),
            format!("ダイヤ #{diagram_index} ({} 本)", diagram.train_count),
            if is_selected {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            disabled,
            theme,
            move |state: &mut AppState, tx: &mut Tx| {
                if state.shell.select_diagram_index(Some(diagram_index)) {
                    tx.instant();
                }
            },
        ));
    }

    let mut train_type_buttons = row()
        .key("step3-train-type-buttons")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(CarbonSpacing::SP_02)
        .child(carbon_button(
            "step3-train-type-all",
            "すべて",
            if shell.selected_train_type.is_none() {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            disabled,
            theme,
            |state: &mut AppState, tx: &mut Tx| {
                if state.shell.select_train_type(None) {
                    tx.instant();
                }
            },
        ));
    for (index, name) in inspection.train_type_names.iter().enumerate() {
        let is_selected = shell.selected_train_type == Some(index);
        let label = if name.is_empty() {
            format!("種別 {index}")
        } else {
            name.clone()
        };
        train_type_buttons = train_type_buttons.child(carbon_button(
            format!("step3-train-type-{index}"),
            label,
            if is_selected {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            disabled,
            theme,
            move |state: &mut AppState, tx: &mut Tx| {
                if state.shell.select_train_type(Some(index)) {
                    tx.instant();
                }
            },
        ));
    }

    let filter_tile = carbon_tile("step3-filter", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step3-filter-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(CarbonSpacing::SP_03)
                .child(
                    text("ダイヤ・種別フィルタ")
                        .key("step3-filter-title")
                        .font(heading_style)
                        .color(colors.text_primary)
                        .nowrap(),
                ),
        )
        .child(
            col()
                .key("step3-diagram-section")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02)
                .child(
                    text("ダイヤ")
                        .key("step3-diagram-label")
                        .font(label_style)
                        .color(colors.text_secondary),
                )
                .child(diagram_buttons),
        )
        .child(
            col()
                .key("step3-train-type-section")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02)
                .child(
                    text("列車種別")
                        .key("step3-train-type-label")
                        .font(label_style)
                        .color(colors.text_secondary),
                )
                .child(train_type_buttons),
        )
        .child(carbon_button(
            "step3-find-candidates",
            find_candidates_button_label(finding),
            ButtonKind::Primary,
            search_disabled,
            theme,
            |state: &mut AppState, tx: &mut Tx| state.start_find_candidates(tx),
        ));

    let route_display_name = shell
        .selected_route()
        .map(|route| route.name.clone())
        .unwrap_or_else(|| selected_route_name.clone());
    let candidate_list_content = if shell.route_candidates.is_empty() {
        let message = if finding {
            "候補を検索しています..."
        } else if shell.selected_route_id.is_none() {
            "Step 3 で MTR 路線を選択し、「候補を検索」を押してください"
        } else if matches!(shell.status, AppStatus::CandidatesFound { count: 0, .. }) {
            "条件に一致する候補はありませんでした"
        } else {
            "「候補を検索」を押すと照合候補が表示されます"
        };
        text(message)
            .key("step3-candidates-empty")
            .w_full()
            .min_w(0.0)
            .wrap()
            .font(body_style)
            .color(colors.text_secondary)
    } else {
        let mut candidate_list = col()
            .key("step3-candidates-list")
            .w_full()
            .min_w(0.0)
            .gap(CarbonSpacing::SP_02);
        for (index, candidate) in shell.route_candidates.iter().enumerate() {
            let is_selected = shell.selected_candidate_id.as_ref() == Some(&candidate.id);
            let candidate_id = candidate.id.clone();
            let (rank_label, rank_kind) = candidate_rank_badge(&candidate.rank);
            let direction = direction_label(&candidate.direction);
            let template_label = template_display_label(inspection, candidate);
            let path = inspection
                .templates
                .iter()
                .find(|t| {
                    t.diagram_index == candidate.diagram_index
                        && t.train_index == candidate.train_index
                        && t.direction == candidate.direction
                })
                .map(|t| {
                    let slots = if t.route_station_slots.is_empty() {
                        &t.active_station_slots
                    } else {
                        &t.route_station_slots
                    };
                    slots
                        .iter()
                        .map(|s| {
                            format!(
                                "{} {}",
                                if s.handling_code == Some(2) {
                                    "◇"
                                } else {
                                    "●"
                                },
                                s.name
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" → ")
                })
                .unwrap_or_default();
            let reason = candidate
                .reasons
                .first()
                .cloned()
                .unwrap_or_else(|| "照合詳細なし".to_string());
            let fill = if is_selected {
                colors.layer_hover_01
            } else {
                colors.layer_02
            };
            let border = if is_selected {
                colors.button_primary
            } else {
                colors.border_subtle
            };

            let mut tags = row()
                .key(format!("step3-candidate-{index}-tags"))
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_02)
                .child(carbon_tag(
                    format!("step3-candidate-{index}-rank"),
                    rank_label.to_string(),
                    rank_kind,
                    theme,
                ));
            if candidate.auto_selected {
                tags = tags.child(carbon_tag(
                    format!("step3-candidate-{index}-auto"),
                    "自動選択",
                    TagKind::Blue,
                    theme,
                ));
            }
            if is_selected {
                tags = tags.child(carbon_tag(
                    format!("step3-candidate-{index}-selected"),
                    "選択中",
                    TagKind::Green,
                    theme,
                ));
            }
            tags = tags.child(carbon_tag(
                format!("step3-candidate-{index}-matches"),
                format!("{} 駅一致", candidate.station_mappings.len()),
                TagKind::CoolGray,
                theme,
            ));

            let mut card = col()
                .key(format!("step3-candidate-{index}"))
                .role("button")
                .label(format!(
                    "{} / {} / ダイヤ #{} ・ 列車 #{}",
                    route_display_name, direction, candidate.diagram_index, candidate.train_index
                ))
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02)
                .px(CarbonSpacing::SP_04)
                .py(CarbonSpacing::SP_03)
                .fill(fill)
                .border(1.0, border)
                .child(
                    row()
                        .key(format!("step3-candidate-{index}-header"))
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .center_y()
                        .justify_between()
                        .gap(CarbonSpacing::SP_03)
                        .child(
                            text(format!(
                                "{direction} / ダイヤ #{} ・ 列車 #{}",
                                candidate.diagram_index, candidate.train_index
                            ))
                            .key(format!("step3-candidate-{index}-title"))
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .font(body_style)
                            .color(colors.text_primary),
                        )
                        .child(tags),
                )
                .child(info_row(
                    format!("step3-candidate-{index}-route"),
                    "MTR 路線:",
                    route_display_name.clone(),
                    theme,
                ))
                .child(info_row(
                    format!("step3-candidate-{index}-template"),
                    "テンプレート:",
                    template_label,
                    theme,
                ))
                .child(info_row(
                    format!("step3-candidate-{index}-direction"),
                    "方向:",
                    direction.to_string(),
                    theme,
                ))
                .child(
                    text(path)
                        .key(format!("candidate-path-{index}"))
                        .w_full()
                        .wrap()
                        .font(body_style)
                        .color(colors.text_primary),
                )
                .child(
                    text(reason)
                        .key(format!("step3-candidate-{index}-reason"))
                        .w_full()
                        .min_w(0.0)
                        .wrap()
                        .font(label_style)
                        .color(colors.text_secondary),
                );
            if disabled {
                card = card.cursor(Cursor::NotAllowed);
            } else {
                card = card
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .hover_fill(colors.layer_hover_01)
                    .on_press(move |state: &mut AppState, tx: &mut Tx| {
                        if state.shell.select_candidate(candidate_id.clone()) {
                            tx.instant();
                        }
                    });
            }
            candidate_list = candidate_list.child(card);
        }
        candidate_list
    };

    let candidates_tile = carbon_tile("step3-candidates", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step3-candidates-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .justify_between()
                .gap(CarbonSpacing::SP_03)
                .child(
                    text("照合候補一覧")
                        .key("step3-candidates-title")
                        .font(heading_style)
                        .color(colors.text_primary)
                        .nowrap(),
                )
                .child(carbon_tag(
                    "step3-candidates-count",
                    format!("{} 件", shell.route_candidates.len()),
                    TagKind::CoolGray,
                    theme,
                )),
        )
        .child(
            text("● 停車　◇ 通過")
                .font(body_style)
                .color(colors.text_secondary),
        )
        .child(candidate_list_content);
    col()
        .key("step3-layout")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_05)
        .child(summary_tile)
        .child(filter_tile)
        .child(candidates_tile)
}
pub(crate) fn routes(state: &AppState, theme: &CarbonTheme) -> El {
    let shell = &state.shell;
    let colors = &theme.colors;
    let busy = shell.status.is_busy();
    let disabled = busy || shell.status.is_init_failed();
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
    let Some(snapshot) = &shell.snapshot else {
        return text("接続後に路線を選択できます。").color(colors.text_secondary);
    };
    let query = state.route_query.text.trim().to_lowercase();
    let matches =
        |route: &mtr_oudia_application::RouteDto| route.name.to_lowercase().contains(&query);
    let count = snapshot.routes.iter().filter(|r| matches(r)).count();
    let mut routes_tile = carbon_tile("step3-routes", TileLayer::Layer01, theme).child(
        row()
            .key("step3-routes-header")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .center_y()
            .justify_between()
            .gap(CarbonSpacing::SP_03)
            .child(
                text("MTR 路線選択")
                    .key("step3-routes-title")
                    .font(heading_style)
                    .color(colors.text_primary)
                    .nowrap(),
            )
            .child(carbon_tag(
                "route-count",
                format!("{} 路線", count),
                TagKind::CoolGray,
                theme,
            )),
    );
    routes_tile = routes_tile.child(carbon_text_input(
        "route-query",
        "路線名で検索",
        &state.route_query,
        theme,
        |state: &mut AppState| &mut state.route_query,
    ));
    if count == 0 {
        routes_tile =
            routes_tile.child(text("一致する路線がありません。").color(colors.text_secondary));
    }
    let mut route_list = col()
        .key("step3-routes-list")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_02);
    for (index, route) in snapshot.routes.iter().enumerate() {
        let is_selected = shell.selected_route_id.as_deref() == Some(route.id.as_str());
        if !matches(route) && !is_selected {
            continue;
        }
        let route_id = route.id.clone();
        let fill = if is_selected {
            colors.layer_hover_01
        } else {
            colors.layer_02
        };
        let border = if is_selected {
            colors.button_primary
        } else {
            colors.border_subtle
        };
        let mut item = row()
            .key(format!("step3-route-{index}"))
            .role("button")
            .label(route.name.clone())
            .w_full()
            .min_w(0.0)
            .gap(CarbonSpacing::SP_03)
            .center_y()
            .justify_between()
            .px(CarbonSpacing::SP_04)
            .py(CarbonSpacing::SP_03)
            .fill(fill)
            .border(1.0, border)
            .child(
                text(format!("{}. {}", index + 1, route.name))
                    .key(format!("step3-route-{index}-name"))
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .font(body_style)
                    .color(colors.text_primary),
            )
            .child(carbon_tag(
                format!("step3-route-{index}-tag"),
                format!("{} 駅", route.station_count),
                TagKind::CoolGray,
                theme,
            ));
        if is_selected {
            item = item.child(carbon_tag(
                format!("step3-route-{index}-selected"),
                "選択中",
                TagKind::Blue,
                theme,
            ));
        }
        if disabled {
            item = item.cursor(Cursor::NotAllowed);
        } else {
            item = item
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover_fill(colors.layer_hover_01)
                .on_press(move |state: &mut AppState, tx: &mut Tx| {
                    if state.shell.select_route(route_id.clone()) {
                        state.outbound_mode = None;
                        state.start_fetch_outbound_status(false, tx);
                    }
                    tx.instant();
                });
        }
        route_list = route_list.child(item);
    }
    routes_tile = routes_tile.child(route_list);
    let Some(route) = shell.selected_route() else {
        return routes_tile;
    };
    let clear_train_number_disabled = disabled || state.train_number_input.text.is_empty();
    routes_tile=routes_tile.child(text("精密入力モード（任意）").font(heading_style).color(colors.text_primary))
        .child(
            col()
                .key("step3-train-number-section")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02)
                .child(carbon_text_input(
                    "step3-train-number-input",
                    "列車番号",
                    &state.train_number_input,
                    theme,
                    |state: &mut AppState| &mut state.train_number_input,
                ))
                .child(
                    row()
                        .key("step3-train-number-actions")
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .gap(CarbonSpacing::SP_02)
                        .child(carbon_button(
                            "step3-clear-train-number",
                            "クリア",
                            ButtonKind::Ghost,
                            clear_train_number_disabled,
                            theme,
                            |state: &mut AppState, tx: &mut Tx| {
                                state.train_number_input.replace_text(String::new());
                                tx.instant();
                            },
                        )),
                ),
        )
.child(text("列車番号を指定すると元の始発時刻を使い、ホーム名と一致する番線を更新します。空欄なら 10:00 固定・番線保持です。").w_full().wrap().font(body_style).color(colors.text_secondary))
.child(text(format!("{} 駅 / 総運転時分: {} ms / 総停車時分: {} ms",route.station_count,route.total_run_millis,route.total_dwell_millis)).font(body_style).color(colors.text_primary));
    for (i, s) in route.stations.iter().enumerate() {
        routes_tile = routes_tile.child(
            text(format!(
                "{}. {}（ホーム: {} / 停車: {} ms / 次駅まで: {}）",
                i + 1,
                s.station_name,
                s.platform_name,
                s.dwell_millis,
                s.run_millis_to_next
                    .map_or_else(|| "—".into(), |ms| format!("{ms} ms"))
            ))
            .key(format!("route-station-{i}"))
            .w_full()
            .wrap()
            .font(body_style)
            .color(colors.text_primary),
        );
    }
    col()
        .w_full()
        .gap(CarbonSpacing::SP_05)
        .child(routes_tile)
        .child(crate::step4::outbound(state, theme))
}

pub(crate) fn mapping(state: &AppState, theme: &CarbonTheme) -> El {
    let shell = &state.shell;
    let disabled = shell.status.is_busy() || shell.status.is_init_failed();
    let colors = &theme.colors;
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
    let has_manual_edits = shell.manual_station_mappings.is_some();

    let (status_label, status_kind) = if let Some(candidate) = shell.selected_candidate() {
        if has_manual_edits {
            ("手動編集あり", TagKind::Blue)
        } else if candidate.manual_only {
            ("手動対応が必要", TagKind::WarmGray)
        } else {
            ("自動マッピング", TagKind::Green)
        }
    } else {
        ("候補未選択", TagKind::CoolGray)
    };

    let mut tile = carbon_tile("step3-mapping", TileLayer::Layer01, theme).child(
        row()
            .key("step3-mapping-header")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .center_y()
            .justify_between()
            .gap(CarbonSpacing::SP_03)
            .child(
                row()
                    .key("step3-mapping-heading")
                    .min_w(0.0)
                    .flex_wrap()
                    .center_y()
                    .gap(CarbonSpacing::SP_03)
                    .child(
                        text("駅マッピング編集")
                            .key("step3-mapping-title")
                            .font(heading_style)
                            .color(colors.text_primary)
                            .nowrap(),
                    )
                    .child(carbon_tag(
                        "step3-mapping-status",
                        status_label,
                        status_kind,
                        theme,
                    )),
            )
            .child(carbon_button(
                "step3-reset-manual-mapping",
                "自動マッピングに戻す",
                ButtonKind::Ghost,
                disabled || !has_manual_edits,
                theme,
                |state: &mut AppState, tx: &mut Tx| {
                    if state.shell.reset_manual_station_mappings() {
                        tx.instant();
                    }
                },
            )),
    );

    let (Some(candidate), Some(route)) = (shell.selected_candidate(), shell.selected_route())
    else {
        return tile.child(
            text("照合候補を選択すると、MTR 駅と OuDia 駅スロットの対応を確認・編集できます")
                .key("step3-mapping-empty-candidate")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
        );
    };

    let Some(template) = shell.selected_template() else {
        return tile.child(
            text(format!(
                "対象テンプレート（{} / ダイヤ #{} ・ 列車 #{}）の駅スロット情報が見つかりません",
                direction_label(&candidate.direction),
                candidate.diagram_index,
                candidate.train_index
            ))
            .key("step3-mapping-missing-template")
            .w_full()
            .min_w(0.0)
            .wrap()
            .font(body_style)
            .color(colors.text_secondary),
        );
    };

    let effective = shell.effective_station_mappings().unwrap_or(&[]);
    if !candidate.manual_only && !has_manual_edits {
        tile = tile.child(carbon_button(
            "edit-mapping",
            "手動で修正する",
            ButtonKind::Secondary,
            disabled,
            theme,
            |state: &mut AppState, tx: &mut Tx| {
                state.shell.manual_station_mappings =
                    state.shell.effective_station_mappings().map(|m| m.to_vec());
                tx.instant();
            },
        ));
    }
    tile = tile.child(info_row(
        "step3-mapping-target",
        "対象テンプレート:",
        format!(
            "{} / ダイヤ #{} ・ 列車 #{}（有効スロット {} 件）",
            direction_label(&candidate.direction),
            candidate.diagram_index,
            candidate.train_index,
            template.active_station_slots.len()
        ),
        theme,
    ));

    let issues = station_mapping_issues(route, template, effective);
    if !issues.is_empty() {
        tile = tile.child(carbon_inline_notification(
            "step3-mapping-issues",
            crate::carbon::NotificationKind::Warning,
            "駅対応の確認が必要です",
            issues.join(" / "),
            theme,
        ));
    }

    if route.stations.is_empty() || template.active_station_slots.is_empty() {
        return tile.child(
            text("対応付け可能な駅または OuDia 駅スロットがありません")
                .key("step3-mapping-empty-slots")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
        );
    }

    let mut rows = col()
        .key("step3-station-mappings")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_02);
    let cell = |label: String| {
        text(label)
            .w(125.0)
            .min_w(0.0)
            .wrap()
            .font(body_style)
            .color(colors.text_primary)
    };
    rows = rows.child(
        row()
            .w_full()
            .px(CarbonSpacing::SP_04)
            .gap(CarbonSpacing::SP_03)
            .child(cell("MTR 駅".into()))
            .child(cell("MTR ホーム".into()))
            .child(cell("OuDia スロット".into())),
    );
    for (mtr_idx, station) in route.stations.iter().enumerate() {
        let mapped_slots: Vec<usize> = effective
            .iter()
            .filter(|mapping| mapping.mtr_station_index == mtr_idx)
            .map(|mapping| mapping.oudia_station_slot)
            .collect();

        let mut header_tags = row()
            .key(format!("step3-map-{mtr_idx}-tags"))
            .min_w(0.0)
            .flex_wrap()
            .center_y()
            .gap(CarbonSpacing::SP_02);

        if mapped_slots.is_empty() {
            header_tags = header_tags.child(carbon_tag(
                format!("step3-map-{mtr_idx}-unassigned"),
                "未割当",
                TagKind::Red,
                theme,
            ));
        } else {
            for slot_idx in &mapped_slots {
                let slot_label = template
                    .active_station_slots
                    .iter()
                    .find(|slot| slot.index == *slot_idx)
                    .map(format_station_slot_label)
                    .unwrap_or_else(|| format!("スロット #{slot_idx}"));
                header_tags = header_tags.child(carbon_tag(
                    format!("step3-map-{mtr_idx}-assigned-{slot_idx}"),
                    format!("→ {slot_label}"),
                    TagKind::Blue,
                    theme,
                ));
            }
        }

        let mut slots = col().grow(1.0).min_w(0.0).child(header_tags);
        if has_manual_edits || candidate.manual_only {
            let mut slot_buttons = row()
                .key(format!("step3-map-{mtr_idx}-slots"))
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(CarbonSpacing::SP_02);
            for slot in &template.active_station_slots {
                let slot_idx = slot.index;
                let is_assigned = mapped_slots.contains(&slot_idx);
                slot_buttons = slot_buttons.child(carbon_button(
                    format!("step3-map-{mtr_idx}-slot-{slot_idx}"),
                    format_station_slot_label(slot),
                    if is_assigned {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    disabled,
                    theme,
                    move |state: &mut AppState, tx: &mut Tx| {
                        if state.shell.set_manual_station_slot(mtr_idx, slot_idx) {
                            tx.instant();
                        }
                    },
                ));
            }

            slots = slots.child(slot_buttons);
        }
        rows = rows.child(
            row()
                .key(format!("step3-map-row-{mtr_idx}"))
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_03)
                .px(CarbonSpacing::SP_04)
                .py(CarbonSpacing::SP_03)
                .fill(colors.layer_02)
                .border(1.0, colors.border_subtle)
                .child(
                    cell(station.station_name.clone()).key(format!("step3-map-{mtr_idx}-station")),
                )
                .child(
                    cell(station.platform_name.clone())
                        .key(format!("step3-map-{mtr_idx}-platform")),
                )
                .child(slots),
        );
    }
    tile.child(rows).child(carbon_button(
        "generate-preview",
        "全駅対応を確認してプレビューへ",
        ButtonKind::Primary,
        disabled || !shell.mapping_ready(),
        theme,
        |state: &mut AppState, tx: &mut Tx| {
            state.start_preview(tx);
            tx.scroll_key_to("section-step-preview", 0.0);
        },
    ))
}

#[cfg(test)]
mod tests {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    use futures::channel::oneshot;
    use mtr_oudia_application::{
        BusinessError, CandidateId, DiagramDto, InspectionDto, RouteCandidateDto, RouteDto,
        RouteStationDto, SnapshotDto, StationMappingDto, StationSlotDto, TemplateDto,
    };
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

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

    fn candidate(
        id: &str,
        train_index: usize,
        mappings: &[(usize, usize)],
        reason: &str,
    ) -> RouteCandidateDto {
        RouteCandidateDto {
            id: CandidateId(id.to_string()),
            diagram_index: 0,
            train_index,
            direction: "kudari".to_string(),
            station_mappings: mappings
                .iter()
                .map(
                    |&(mtr_station_index, oudia_station_slot)| StationMappingDto {
                        mtr_station_index,
                        oudia_station_slot,
                    },
                )
                .collect(),
            rank: if id == "cand-1" {
                "Partial".to_string()
            } else {
                "PrimaryExact".to_string()
            },
            reasons: vec![reason.to_string()],
            auto_selected: id == "cand-0",
            manual_only: false,
        }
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

    fn step3_fixture() -> AppState {
        let mut state = AppState::default();
        state.shell.selected_route_id = Some("route-0".to_string());
        state.shell.selected_diagram_index = None;
        state.shell.selected_train_type = None;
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
        state.shell.apply_candidates_result(Ok(vec![
            candidate("cand-0", 1, &[(0, 0)], "駅順一致"),
            candidate("cand-1", 1, &[(0, 0), (1, 1)], "部分一致"),
        ]));
        state
    }

    #[test]
    fn route_selection_precedes_oudia_and_filter_keeps_selection() {
        let mut state = step3_fixture();
        state.shell.inspection = None;
        state.shell.clear_step3_for_snapshot_change();
        let mut rt = run(state);
        click(&mut rt, "step3-route-0");
        assert_eq!(rt.state.shell.selected_route_id.as_deref(), Some("route-0"));
        rt.update(|state, _| state.route_query.replace_text("中央"));
        rt.frame(1.0 / 60.0);
        assert!(
            find_element(&rt, "route-count-text")
                .text
                .as_ref()
                .unwrap()
                .starts_with("0 ")
        );
        let keys = [
            "section-step-route",
            "step3-train-number-input",
            "route-station-0",
            "step4-outbound",
            "section-step-oudia",
        ];
        let ys = keys.map(|key| find_element(&rt, key).rect[1]);
        assert!(ys.windows(2).all(|pair| pair[0] < pair[1]), "{ys:?}");
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step3_missing_prerequisites_shows_guidance() {
        let mut rt = run(AppState::default());
        assert_eq!(
            find_element(&rt, "step3-missing-prereq-title")
                .text
                .as_deref(),
            Some("Step 3・Step 4 が未完了です")
        );
        assert!(
            find_element(&rt, "step3-missing-prereq-subtitle")
                .text
                .as_deref()
                .is_some_and(|text| text.contains("Step 1") && text.contains("Step 4"))
        );

        rt.update(|state, _| {
            state.shell.snapshot = Some(SnapshotDto {
                routes: vec![RouteDto {
                    id: "route-0".to_string(),
                    name: "山手線".to_string(),
                    stations: Vec::new(),
                    station_count: 2,
                    total_run_millis: 0,
                    total_dwell_millis: 0,
                }],
                dimensions: Vec::new(),
                api_current_time_millis: 1_000,
            });
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step3-missing-prereq-title")
                .text
                .as_deref(),
            Some("Step 4（OuDia ファイル選択）が未完了です")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step3_renders_routes_filters_candidates_and_selects_candidate() {
        let mut rt = run(step3_fixture());

        assert_eq!(
            find_element(&rt, "step3-route-0-name").text.as_deref(),
            Some("1. 山手線")
        );
        assert_eq!(
            find_element(&rt, "step3-route-0-tag-text").text.as_deref(),
            Some("2 駅")
        );
        assert_eq!(
            find_element(&rt, "step3-diagram-kijun").label.as_deref(),
            Some("基準ダイヤ")
        );
        assert_eq!(
            find_element(&rt, "step3-diagram-0").label.as_deref(),
            Some("ダイヤ #0 (2 本)")
        );
        assert_eq!(
            find_element(&rt, "step3-train-type-all").label.as_deref(),
            Some("すべて")
        );
        assert_eq!(
            find_element(&rt, "step3-train-type-0").label.as_deref(),
            Some("快速")
        );
        assert_eq!(
            find_element(&rt, "step3-train-number-input-label")
                .text
                .as_deref(),
            Some("列車番号")
        );
        assert_eq!(
            find_element(&rt, "step3-find-candidates").label.as_deref(),
            Some("候補を検索")
        );

        assert_eq!(
            find_element(&rt, "step3-candidate-0-rank-text")
                .text
                .as_deref(),
            Some("完全一致")
        );
        assert_eq!(
            find_element(&rt, "step3-candidate-0-route-value")
                .text
                .as_deref(),
            Some("山手線")
        );
        assert_eq!(
            find_element(&rt, "step3-candidate-0-template-value")
                .text
                .as_deref(),
            Some("快速 / ダイヤ #0 ・ 列車 #1")
        );
        assert_eq!(
            find_element(&rt, "step3-candidate-0-direction-value")
                .text
                .as_deref(),
            Some("下り")
        );
        assert_eq!(
            find_element(&rt, "step3-candidate-0-selected-text")
                .text
                .as_deref(),
            Some("選択中")
        );
        assert_eq!(
            find_element(&rt, "step3-candidate-0-reason")
                .text
                .as_deref(),
            Some("駅順一致")
        );
        assert!(
            rt.elements()
                .iter()
                .all(|element| element.key.as_deref() != Some("step3-candidate-1-selected-text"))
        );

        // 候補をクリックすると選択が切り替わり、完全マッピング候補では警告が消える。
        assert_eq!(
            find_element(&rt, "step3-mapping-issues-title")
                .text
                .as_deref(),
            Some("駅対応の確認が必要です")
        );
        click(&mut rt, "step3-candidate-1");
        assert_eq!(
            rt.state.shell.selected_candidate_id,
            Some(CandidateId("cand-1".to_string()))
        );
        assert_eq!(
            find_element(&rt, "step3-candidate-1-selected-text")
                .text
                .as_deref(),
            Some("選択中")
        );
        assert!(
            rt.elements()
                .iter()
                .all(|element| element.key.as_deref() != Some("step3-mapping-issues"))
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step3_manual_mapping_toggle_and_reset_update_issues() {
        let mut rt = run(step3_fixture());
        assert_eq!(
            find_element(&rt, "step3-mapping-status-text")
                .text
                .as_deref(),
            Some("自動マッピング")
        );
        assert!(find_element(&rt, "step3-reset-manual-mapping").disabled);
        click(&mut rt, "edit-mapping");

        click(&mut rt, "step3-map-1-slot-1");
        assert_eq!(
            rt.state
                .shell
                .manual_station_mappings
                .as_ref()
                .map(|mappings| mappings
                    .iter()
                    .map(|m| (m.mtr_station_index, m.oudia_station_slot))
                    .collect::<Vec<_>>()),
            Some(vec![(0, 0), (1, 1)])
        );
        assert_eq!(
            find_element(&rt, "step3-mapping-status-text")
                .text
                .as_deref(),
            Some("手動編集あり")
        );
        assert!(
            rt.elements()
                .iter()
                .all(|element| element.key.as_deref() != Some("step3-mapping-issues"))
        );
        assert!(!find_element(&rt, "step3-reset-manual-mapping").disabled);

        // 割当済みボタンの再クリックでトグル解除され、不整合警告が再表示される。
        click(&mut rt, "step3-map-1-slot-1");
        assert_eq!(
            rt.state
                .shell
                .manual_station_mappings
                .as_ref()
                .map(|mappings| mappings
                    .iter()
                    .map(|m| (m.mtr_station_index, m.oudia_station_slot))
                    .collect::<Vec<_>>()),
            Some(vec![(0, 0)])
        );
        assert_eq!(
            find_element(&rt, "step3-mapping-issues-title")
                .text
                .as_deref(),
            Some("駅対応の確認が必要です")
        );

        click(&mut rt, "step3-reset-manual-mapping");
        assert!(rt.state.shell.manual_station_mappings.is_none());
        assert_eq!(
            find_element(&rt, "step3-mapping-status-text")
                .text
                .as_deref(),
            Some("自動マッピング")
        );
        assert!(find_element(&rt, "step3-reset-manual-mapping").disabled);
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step3_train_number_input_normalizes_and_clears() {
        let mut rt = run(step3_fixture());
        scroll_to(&mut rt, "step3-train-number-input");
        rt.update(|_, tx| tx.focus("step3-train-number-input", false));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Text(" 001M ".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.train_number_input.text, " 001M ");
        assert!(rt.state.shell.route_candidates.is_empty());

        click(&mut rt, "step3-find-candidates");
        assert_eq!(rt.state.train_number_input.text, "001M");

        click(&mut rt, "step3-clear-train-number");
        assert!(rt.state.train_number_input.text.is_empty());
        assert!(find_element(&rt, "step3-clear-train-number").disabled);
        click(&mut rt, "step3-find-candidates");
        assert!(rt.state.train_number_input.text.is_empty());

        rt.update(|state, tx| {
            state.shell.clear_step3_for_snapshot_change();
            tx.instant();
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step3-missing-prereq-title")
                .text
                .as_deref(),
            Some("MTR 路線が未選択です")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step3_stale_candidate_response_is_ignored() {
        let mut rt = run(step3_fixture());
        rt.update(|state, _| {
            state.train_number_input.replace_text("NOW");
            state.shell.route_candidates.clear();
            state.shell.selected_candidate_id = None;
            state.shell.manual_station_mappings = None;
        });
        rt.frame(1.0 / 60.0);

        let stale_generation = rt.state.shell.next_candidates_request();
        let (stale_tx, stale_rx) =
            oneshot::channel::<Result<Vec<RouteCandidateDto>, BusinessError>>();
        rt.state
            .spawn_backend_result(stale_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_candidates_result_with_train_number_if_current(
                        stale_generation,
                        Some("OLD".to_string()),
                        result,
                    );
                }
            });
        let current_generation = rt.state.shell.next_candidates_request();
        let (current_tx, current_rx) =
            oneshot::channel::<Result<Vec<RouteCandidateDto>, BusinessError>>();
        rt.state
            .spawn_backend_result(current_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_candidates_result_with_train_number_if_current(
                        current_generation,
                        Some("NOW".to_string()),
                        result,
                    );
                }
            });

        stale_tx
            .send(Ok(vec![candidate("stale", 1, &[(0, 0)], "古い候補")]))
            .unwrap();
        current_tx
            .send(Ok(vec![candidate(
                "current",
                1,
                &[(0, 0), (1, 1)],
                "現在の候補",
            )]))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while rt.state.updates.pending_count() < 2 {
            assert!(Instant::now() < deadline, "timed out queuing responses");
            thread::sleep(Duration::from_millis(5));
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.updates.pending_count(), 0);
        assert_eq!(rt.state.shell.route_candidates.len(), 1);
        assert_eq!(rt.state.shell.searched_train_number.as_deref(), Some("NOW"));
        assert_eq!(
            find_element(&rt, "step3-candidate-0-reason")
                .text
                .as_deref(),
            Some("現在の候補")
        );
        assert_eq!(
            rt.state.shell.status,
            AppStatus::CandidatesFound {
                count: 1,
                auto_selected: false,
            }
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }
}
