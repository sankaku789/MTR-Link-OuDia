//! Rune フロントエンドから利用する状態マシンと純粋ロジック。
//!
//! `crates/mtr-oudia-gpui/src/main.rs` の GPUI 非依存な状態遷移・フォーマッタ・
//! バリデーションを移植したもの。

use std::path::{Path, PathBuf};

use mtr_oudia_application::{
    BusinessError, CandidateId, EndpointDto, InspectionDto, OutboundRuntimeSource,
    OutboundStatusDto, PreviewDto, RouteCandidateDto, RouteDto, SaveReceipt, SnapshotDto,
    StationMappingDto, StationSlotDto, TemplateDto,
};
use mtr_oudia_domain::OperationPolicy;

use crate::backend::{RefreshSnapshotOutcome, StartupSettings, format_business_error};
use crate::carbon::{CarbonTheme, CarbonThemeKind, NotificationKind, TagKind};

/// サイドバーと本文で共有する表示順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppStep {
    #[default]
    Step1Mtr,
    Step2Dimension,
    Step3Route,
    Step4Oudia,
    Step5RouteMatch,
    Step6Mapping,
    Step7Preview,
    Step8Operation,
    Step9Save,
}
impl AppStep {
    pub const ALL: [Self; 9] = [
        Self::Step1Mtr,
        Self::Step2Dimension,
        Self::Step3Route,
        Self::Step4Oudia,
        Self::Step5RouteMatch,
        Self::Step6Mapping,
        Self::Step7Preview,
        Self::Step8Operation,
        Self::Step9Save,
    ];
    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::ALL.len() {
            Some(Self::ALL[index])
        } else {
            None
        }
    }
    pub const fn number(self) -> u8 {
        self as u8 + 1
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Step1Mtr => "MTR 接続",
            Self::Step2Dimension => "dimension 選択",
            Self::Step3Route => "MTR 路線選択",
            Self::Step4Oudia => "OuDia ファイル選択",
            Self::Step5RouteMatch => "列車種別・経路選択",
            Self::Step6Mapping => "駅対応確認",
            Self::Step7Preview => "時刻プレビュー",
            Self::Step8Operation => "Operation・出区設定",
            Self::Step9Save => "保存",
        }
    }
    pub const fn description(self) -> &'static str {
        match self {
            Self::Step1Mtr => "MTR API の接続先を指定して路線情報を取得します。",
            Self::Step2Dimension => "路線を取得する dimension を選びます。",
            Self::Step3Route => "路線を検索し、列車番号と出庫時分を必要に応じて設定します。",
            Self::Step4Oudia => "反映先の OuDia (.oud2) ファイルを選択して解析します。",
            Self::Step5RouteMatch => "ダイヤと列車種別を指定し、書き換える列車を選択します。",
            Self::Step6Mapping => "MTR の各駅と OuDia の駅スロットの対応を確認します。",
            Self::Step7Preview => "既存時刻と生成した時刻を比較します。",
            Self::Step8Operation => "既存 Operation の扱いと出区時刻の生成を設定します。",
            Self::Step9Save => "変更内容を確認して上書きまたは別名で保存します。",
        }
    }
    pub const fn key(self) -> &'static str {
        match self {
            Self::Step1Mtr => "step-mtr",
            Self::Step2Dimension => "step-dimension",
            Self::Step3Route => "step-route",
            Self::Step4Oudia => "step-oudia",
            Self::Step5RouteMatch => "step-match",
            Self::Step6Mapping => "step-mapping",
            Self::Step7Preview => "step-preview",
            Self::Step8Operation => "step-operation",
            Self::Step9Save => "step-save",
        }
    }
}

/// 各手順の処理状態と通知内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppStatus {
    InitFailed {
        title: String,
        detail: String,
    },
    Idle,
    Detecting,
    DetectedSingle {
        endpoint: String,
    },
    DetectedMultiple {
        count: usize,
        selected: String,
    },
    DetectionError {
        title: String,
        detail: String,
    },
    Fetching {
        endpoint: String,
        dimension: u32,
    },
    FetchSuccess {
        route_count: usize,
        stop_count: usize,
    },
    FetchError {
        title: String,
        detail: String,
    },
    RefreshingCache {
        endpoint: String,
        dimension: u32,
    },
    RefreshUpdated {
        route_count: usize,
        stop_count: usize,
    },
    RefreshUnchanged,
    InspectingOudia {
        path: String,
    },
    InspectSuccess {
        file_type: String,
        station_count: usize,
        diagram_count: usize,
    },
    InspectError {
        title: String,
        detail: String,
    },
    FindingCandidates,
    CandidatesFound {
        count: usize,
        auto_selected: bool,
    },
    CandidatesError {
        title: String,
        detail: String,
    },
    MeasuringOutbound,
    OutboundMeasured {
        duration_label: String,
        is_manual: bool,
        valid: bool,
    },
    OutboundError {
        title: String,
        detail: String,
    },
    Previewing,
    PreviewSuccess {
        stop_count: usize,
        warning_count: usize,
    },
    PreviewError {
        title: String,
        detail: String,
    },
    Saving {
        path: String,
    },
    SaveSuccess {
        output_path: String,
        bytes: u64,
    },
    SaveError {
        title: String,
        detail: String,
    },
}

impl AppStatus {
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Detecting
                | Self::Fetching { .. }
                | Self::RefreshingCache { .. }
                | Self::InspectingOudia { .. }
                | Self::FindingCandidates
                | Self::MeasuringOutbound
                | Self::Previewing
                | Self::Saving { .. }
        )
    }

    pub fn is_detecting(&self) -> bool {
        matches!(self, Self::Detecting)
    }

    pub fn is_fetching(&self) -> bool {
        matches!(self, Self::Fetching { .. })
    }

    pub fn is_refreshing(&self) -> bool {
        matches!(self, Self::RefreshingCache { .. })
    }

    pub fn is_inspecting(&self) -> bool {
        matches!(self, Self::InspectingOudia { .. })
    }

    pub fn is_finding_candidates(&self) -> bool {
        matches!(self, Self::FindingCandidates)
    }

    pub fn is_measuring_outbound(&self) -> bool {
        matches!(self, Self::MeasuringOutbound)
    }

    pub fn is_previewing(&self) -> bool {
        matches!(self, Self::Previewing)
    }

    pub fn is_saving(&self) -> bool {
        matches!(self, Self::Saving { .. })
    }

    pub fn is_init_failed(&self) -> bool {
        matches!(self, Self::InitFailed { .. })
    }
}

/// [`AppStatus`] を Carbon `InlineNotification` 用の `(種別, タイトル, 詳細)` に変換する。
pub fn status_notification(status: &AppStatus) -> (NotificationKind, String, String) {
    match status {
        AppStatus::InitFailed { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::Idle => (
            NotificationKind::Info,
            "待機中".to_string(),
            "「自動検出」で MTR 接続先を探索し、「スナップショット取得」で路線を取得してください"
                .to_string(),
        ),
        AppStatus::Detecting => (
            NotificationKind::Info,
            "検出中".to_string(),
            "Minecraft ログと待受ポートから MTR API を探索しています...".to_string(),
        ),
        AppStatus::DetectedSingle { endpoint } => (
            NotificationKind::Success,
            "検出完了".to_string(),
            format!("MTR 接続先を検出しました: {endpoint}"),
        ),
        AppStatus::DetectedMultiple { count, selected } => (
            NotificationKind::Info,
            "複数候補を検出".to_string(),
            format!("{count} 件の候補が見つかりました。選択中: {selected}"),
        ),
        AppStatus::DetectionError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::Fetching {
            endpoint,
            dimension,
        } => (
            NotificationKind::Info,
            "取得中".to_string(),
            format!("{endpoint} (dimension={dimension}) から読み込んでいます..."),
        ),
        AppStatus::FetchSuccess {
            route_count,
            stop_count,
        } => (
            NotificationKind::Success,
            "取得完了".to_string(),
            format!("{route_count} 路線 / {stop_count} 駅を取得しました"),
        ),
        AppStatus::FetchError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::RefreshingCache {
            endpoint,
            dimension,
        } => (
            NotificationKind::Info,
            "キャッシュ待機中".to_string(),
            format!(
                "{endpoint} (dimension={dimension}) の MTR API キャッシュ更新を待っています（最大 30 秒）..."
            ),
        ),
        AppStatus::RefreshUpdated {
            route_count,
            stop_count,
        } => (
            NotificationKind::Success,
            "更新完了".to_string(),
            format!("駅・路線データの変化を検出し、{route_count} 路線 / {stop_count} 駅に更新しました"),
        ),
        AppStatus::RefreshUnchanged => (
            NotificationKind::Info,
            "変化なし（キャッシュ未更新）".to_string(),
            "最大 30 秒待機しましたが駅・路線データに変化はありませんでした。既存の取得結果と作業状態を維持しています。"
                .to_string(),
        ),
        AppStatus::InspectingOudia { path } => (
            NotificationKind::Info,
            "解析中".to_string(),
            format!("{path} を読み込んでいます..."),
        ),
        AppStatus::InspectSuccess {
            file_type,
            station_count,
            diagram_count,
        } => (
            NotificationKind::Success,
            "解析完了".to_string(),
            format!("{file_type}: {station_count} 駅 / {diagram_count} ダイヤを読み込みました"),
        ),
        AppStatus::InspectError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::FindingCandidates => (
            NotificationKind::Info,
            "照合中".to_string(),
            "MTR 路線と OuDia の列車テンプレート候補を検索しています...".to_string(),
        ),
        AppStatus::CandidatesFound {
            count,
            auto_selected,
        } => {
            if *count == 0 {
                (
                    NotificationKind::Warning,
                    "候補なし".to_string(),
                    "条件に一致する候補が見つかりませんでした。ダイヤや列車種別を変更してください。"
                        .to_string(),
                )
            } else if *auto_selected {
                (
                    NotificationKind::Success,
                    "照合完了".to_string(),
                    format!("{count} 件の候補が見つかり、一致候補を自動選択しました"),
                )
            } else {
                (
                    NotificationKind::Info,
                    "照合完了".to_string(),
                    format!("{count} 件の候補が見つかりました。一覧から候補を選択してください"),
                )
            }
        }
        AppStatus::CandidatesError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::MeasuringOutbound => (
            NotificationKind::Info,
            "出庫時分を計測中".to_string(),
            "MTR API から試験列車の出庫時分を取得・保存しています...".to_string(),
        ),
        AppStatus::OutboundMeasured {
            duration_label,
            is_manual,
            valid,
        } => {
            if *valid {
                let title = if *is_manual {
                    "出庫時分を手動保存しました"
                } else {
                    "出庫時分を計測しました"
                };
                (
                    NotificationKind::Success,
                    title.to_string(),
                    format!("出庫 → 始発駅所要時間: {duration_label}"),
                )
            } else {
                (
                    NotificationKind::Warning,
                    "出庫時分を保存しました（要確認）".to_string(),
                    format!(
                        "出庫 → 始発駅所要時間: {duration_label}（現在の路線構成と一致するか確認してください）"
                    ),
                )
            }
        }
        AppStatus::OutboundError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::Previewing => (
            NotificationKind::Info,
            "プレビュー生成中".to_string(),
            "選択された照合候補から時刻表プレビューを生成しています...".to_string(),
        ),
        AppStatus::PreviewSuccess {
            stop_count,
            warning_count,
        } => {
            if *warning_count > 0 {
                (
                    NotificationKind::Warning,
                    "プレビュー生成完了（警告あり）".to_string(),
                    format!(
                        "{stop_count} 駅の時刻表を生成しましたが、{warning_count} 件の警告があります"
                    ),
                )
            } else {
                (
                    NotificationKind::Success,
                    "プレビュー生成完了".to_string(),
                    format!("{stop_count} 駅の時刻表プレビューを生成しました"),
                )
            }
        }
        AppStatus::PreviewError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
        AppStatus::Saving { path } => (
            NotificationKind::Info,
            "保存中".to_string(),
            format!("{path} に検証付きで保存しています..."),
        ),
        AppStatus::SaveSuccess { output_path, bytes } => (
            NotificationKind::Success,
            "保存完了".to_string(),
            format!("{output_path} に保存しました ({bytes} bytes)"),
        ),
        AppStatus::SaveError { title, detail } => {
            (NotificationKind::Error, title.clone(), detail.clone())
        }
    }
}

/// アプリケーションのテーマ設定モード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePreference {
    /// OS の外観設定に自動で追従する。
    #[default]
    System,
    /// ライトモードに固定する。
    Light,
    /// ダークモードに固定する。
    Dark,
}

pub fn resolve_theme_kind(preference: ThemePreference, os_dark: bool) -> CarbonThemeKind {
    match preference {
        ThemePreference::System => {
            if os_dark {
                CarbonThemeKind::Gray100
            } else {
                CarbonThemeKind::Gray10
            }
        }
        ThemePreference::Light => CarbonThemeKind::Gray10,
        ThemePreference::Dark => CarbonThemeKind::Gray100,
    }
}

pub fn theme_badge_label(preference: ThemePreference, kind: CarbonThemeKind) -> &'static str {
    match (preference, kind) {
        (ThemePreference::System, CarbonThemeKind::Gray100) => "OS 連動・ダーク",
        (ThemePreference::System, CarbonThemeKind::Gray10) => "OS 連動・ライト",
        (ThemePreference::Dark, _) | (_, CarbonThemeKind::Gray100) => "ダーク",
        (ThemePreference::Light, _) => "ライト",
    }
}

pub fn dark_mode_button_label(kind: CarbonThemeKind) -> &'static str {
    match kind {
        CarbonThemeKind::Gray100 => "ダークモード: ON",
        CarbonThemeKind::Gray10 => "ダークモード: OFF",
    }
}

pub fn discover_button_label(detecting: bool) -> &'static str {
    if detecting {
        "検出中..."
    } else {
        "自動検出"
    }
}

pub fn fetch_button_label(fetching: bool) -> &'static str {
    if fetching {
        "取得中..."
    } else {
        "スナップショット取得"
    }
}

pub fn refresh_button_label(refreshing: bool) -> &'static str {
    if refreshing {
        "キャッシュ待機中..."
    } else {
        "キャッシュ待機して再取得"
    }
}

pub fn inspect_button_label(inspecting: bool) -> &'static str {
    if inspecting {
        "解析中..."
    } else {
        "OuDia ファイルを選択"
    }
}

pub fn reanalyze_button_label(inspecting: bool) -> &'static str {
    if inspecting {
        "解析中..."
    } else {
        "再解析"
    }
}

pub fn find_candidates_button_label(finding: bool) -> &'static str {
    if finding {
        "検索中..."
    } else {
        "候補を検索"
    }
}

pub fn preview_button_label(previewing: bool) -> &'static str {
    if previewing {
        "生成中..."
    } else {
        "プレビュー生成"
    }
}

pub fn outbound_measure_button_label(measuring: bool) -> &'static str {
    if measuring {
        "計測中..."
    } else {
        "出庫時分を計測"
    }
}

pub fn generate_outbound_button_label(enabled: bool) -> &'static str {
    if enabled {
        "出庫時分を含める: ON"
    } else {
        "出庫時分を含める: OFF"
    }
}

/// `PreviewDto.policy_choices` の文字列を [`OperationPolicy`] へ変換する。
pub fn operation_policy_from_choice(choice: &str) -> Option<OperationPolicy> {
    match choice {
        "preserve" => Some(OperationPolicy::Preserve),
        "remove_target_train" => Some(OperationPolicy::RemoveTargetTrain),
        _ => None,
    }
}

/// [`OperationPolicy`] の画面表示ラベルを返す。
pub fn operation_policy_label(policy: OperationPolicy) -> &'static str {
    match policy {
        OperationPolicy::Preserve => "元のまま保持 (Preserve)",
        OperationPolicy::RemoveTargetTrain => "対象列車から削除 (RemoveTargetTrain)",
        OperationPolicy::Unselected => "未選択 (Unselected)",
    }
}

pub fn operation_policy_short_label(policy: OperationPolicy) -> &'static str {
    match policy {
        OperationPolicy::Preserve => "Preserve",
        OperationPolicy::RemoveTargetTrain => "RemoveTargetTrain",
        OperationPolicy::Unselected => "Unselected",
    }
}

pub fn outbound_source_label(source: OutboundRuntimeSource) -> &'static str {
    match source {
        OutboundRuntimeSource::Measured => "API 計測",
        OutboundRuntimeSource::Manual => "手動入力",
    }
}

/// 手動入力の出庫時分（秒・小数対応）を検証して `f64` へ変換する。
pub fn parse_manual_outbound_seconds(raw: &str) -> Result<f64, BusinessError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BusinessError {
            kind: mtr_oudia_application::BusinessErrorKind::Validation,
            message: "出庫時分（秒数）を入力してください".to_string(),
            detail: None,
        });
    }
    let seconds: f64 = trimmed.parse().map_err(|_| BusinessError {
        kind: mtr_oudia_application::BusinessErrorKind::Validation,
        message: "出庫時分は 0 以上の数値（秒）で入力してください".to_string(),
        detail: Some(format!("入力値: {trimmed}")),
    })?;
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(BusinessError {
            kind: mtr_oudia_application::BusinessErrorKind::Validation,
            message: "出庫時分は 0 以上の有限な数値（秒）で入力してください".to_string(),
            detail: Some(format!("入力値: {trimmed}")),
        });
    }
    Ok(seconds)
}

pub fn normalize_utc_offset_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "+09:00".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn save_button_label(saving: bool) -> &'static str {
    if saving {
        "保存中..."
    } else {
        "上書き保存"
    }
}

/// 元 OuDia パスから保存先ダイアログの初期ディレクトリと既定ファイル名を生成する。
pub fn suggest_save_location(oudia_path: Option<&Path>) -> (PathBuf, Option<String>) {
    let Some(path) = oudia_path else {
        return (PathBuf::from("."), None);
    };
    let dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let suggested_name = path.file_stem().map(|stem| {
        let stem = stem.to_string_lossy();
        match path.extension() {
            Some(ext) if !ext.is_empty() => format!("{stem}_converted.{}", ext.to_string_lossy()),
            _ => format!("{stem}_converted"),
        }
    });
    (dir, suggested_name)
}

pub fn format_arrival_departure(arrival: Option<&str>, departure: Option<&str>) -> String {
    match (arrival, departure) {
        (Some(arr), Some(dep)) => format!("{arr} / {dep}"),
        (Some(arr), None) => format!("{arr} / -"),
        (None, Some(dep)) => format!("- / {dep}"),
        (None, None) => "-".to_string(),
    }
}

pub fn format_dwell_seconds(dwell_millis: i64) -> String {
    if dwell_millis % 1000 == 0 {
        format!("{} 秒", dwell_millis / 1000)
    } else {
        let sign = if dwell_millis < 0 { "-" } else { "" };
        let abs = dwell_millis.unsigned_abs();
        let whole = abs / 1000;
        let frac = abs % 1000;
        let formatted = format!("{sign}{whole}.{frac:03}");
        let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed} 秒")
    }
}

pub fn direction_label(direction: &str) -> &str {
    match direction {
        "kudari" => "下り",
        "nobori" => "上り",
        other => other,
    }
}

pub fn candidate_rank_badge(rank: &str) -> (&str, TagKind) {
    match rank {
        "PrimaryExact" => ("完全一致", TagKind::Green),
        "MultilingualExact" => ("多言語一致", TagKind::Green),
        "AliasExact" => ("別名一致", TagKind::Blue),
        "CollapsedDuplicateExact" => ("重複統合一致", TagKind::Blue),
        "Partial" => ("部分一致", TagKind::WarmGray),
        "manual" => ("手動対応", TagKind::CoolGray),
        other => (other, TagKind::CoolGray),
    }
}

pub fn kijun_status_badge(kijun_status: &str) -> (&str, TagKind) {
    match kijun_status {
        "valid" => ("valid", TagKind::Green),
        "missing" => ("missing", TagKind::WarmGray),
        other => (other, TagKind::Red),
    }
}

pub fn format_dimension_label(index: usize, value: &impl std::fmt::Display) -> String {
    let raw = value.to_string();
    let display = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(&raw);
    format!("{index}: {display}")
}

/// 列車番号入力文字列をトリムし、空文字なら `None` に正規化する。
pub fn normalize_train_number_input(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn format_station_slot_label(slot: &StationSlotDto) -> String {
    let name = if slot.name.is_empty() {
        "名称なし"
    } else {
        slot.name.as_str()
    };
    let kind = match slot.handling_code {
        Some(1) => "停車",
        Some(2) => "通過",
        Some(3) => "経由なし",
        _ => "未指定",
    };
    format!("#{} {name} ({kind})", slot.index)
}

pub fn station_mapping_issues(
    route: &RouteDto,
    template: &TemplateDto,
    mappings: &[StationMappingDto],
) -> Vec<String> {
    let mut issues = Vec::new();
    let mut slot_to_stations: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();

    for (mtr_idx, station) in route.stations.iter().enumerate() {
        let assigned: Vec<usize> = mappings
            .iter()
            .filter(|m| m.mtr_station_index == mtr_idx)
            .map(|m| m.oudia_station_slot)
            .collect();
        if assigned.is_empty() {
            issues.push(format!("MTR 駅「{}」が未割当です", station.station_name));
        }
        for slot in assigned {
            slot_to_stations.entry(slot).or_default().push(mtr_idx);
        }
    }

    for slot in &template.active_station_slots {
        match slot_to_stations.get(&slot.index) {
            None => {
                let name = if slot.name.is_empty() {
                    "名称なし"
                } else {
                    slot.name.as_str()
                };
                issues.push(format!(
                    "OuDia 駅スロット #{}「{name}」が未割当です",
                    slot.index
                ));
            }
            Some(stations) if stations.len() > 1 => {
                issues.push(format!(
                    "OuDia 駅スロット #{} が複数の MTR 駅に重複割当されています",
                    slot.index
                ));
            }
            _ => {}
        }
    }

    issues
}

/// スクロール位置から現在表示中のステップを判定する。
///
/// 末尾付近までスクロールされている場合は最後のステップ (`Step9Save`) を優先する。
pub fn step_for_scroll_position(top_item: usize, offset_y: f32, max_offset_height: f32) -> AppStep {
    if max_offset_height > 0.0 && -offset_y >= max_offset_height - 4.0 {
        return AppStep::Step9Save;
    }
    AppStep::from_index(top_item).unwrap_or(AppStep::Step1Mtr)
}

/// UI から独立してテスト可能なアプリケーション状態。
#[derive(Debug)]
pub struct MtrShellState {
    pub theme_preference: ThemePreference,
    pub os_dark: bool,
    pub theme: CarbonTheme,
    pub current_step: AppStep,
    pub candidates: Vec<String>,
    pub selected_endpoint: Option<String>,
    pub dimension: u32,
    pub snapshot: Option<SnapshotDto>,
    pub oudia_path: Option<PathBuf>,
    pub last_oudia_path: Option<PathBuf>,
    pub inspection: Option<InspectionDto>,
    pub selected_route_id: Option<String>,
    pub selected_diagram_index: Option<usize>,
    pub selected_train_type: Option<usize>,
    pub route_candidates: Vec<RouteCandidateDto>,
    pub selected_candidate_id: Option<CandidateId>,
    pub searched_train_number: Option<String>,
    pub manual_station_mappings: Option<Vec<StationMappingDto>>,
    pub outbound_status: Option<OutboundStatusDto>,
    pub generate_outbound: bool,
    pub operation_policy: OperationPolicy,
    pub preview: Option<PreviewDto>,
    pub save_receipt: Option<SaveReceipt>,
    pub status: AppStatus,
    pub detect_generation: u64,
    pub snapshot_generation: u64,
    pub inspection_generation: u64,
    pub settings_generation: u64,
    pub candidates_generation: u64,
    pub outbound_status_generation: u64,
    pub outbound_measure_generation: u64,
    pub outbound_manual_generation: u64,
    pub preview_generation: u64,
    pub save_generation: u64,
}

impl MtrShellState {
    pub fn new(init_result: Result<(), String>) -> Self {
        let status = match init_result {
            Ok(()) => AppStatus::Idle,
            Err(detail) => AppStatus::InitFailed {
                title: "バックエンドの初期化に失敗しました".to_string(),
                detail,
            },
        };
        let theme_preference = ThemePreference::default();
        let os_dark = true;
        Self {
            theme_preference,
            os_dark,
            theme: CarbonTheme::from_kind(resolve_theme_kind(theme_preference, os_dark)),
            current_step: AppStep::Step1Mtr,
            candidates: Vec::new(),
            selected_endpoint: None,
            dimension: 0,
            snapshot: None,
            oudia_path: None,
            last_oudia_path: None,
            inspection: None,
            selected_route_id: None,
            selected_diagram_index: None,
            selected_train_type: None,
            route_candidates: Vec::new(),
            selected_candidate_id: None,
            searched_train_number: None,
            manual_station_mappings: None,
            outbound_status: None,
            generate_outbound: false,
            operation_policy: OperationPolicy::Preserve,
            preview: None,
            save_receipt: None,
            status,
            detect_generation: 0,
            snapshot_generation: 0,
            inspection_generation: 0,
            settings_generation: 0,
            candidates_generation: 0,
            outbound_status_generation: 0,
            outbound_measure_generation: 0,
            outbound_manual_generation: 0,
            preview_generation: 0,
            save_generation: 0,
        }
    }

    pub fn next_detect_request(&mut self) -> u64 {
        self.detect_generation = self.detect_generation.wrapping_add(1);
        self.detect_generation
    }

    pub fn is_current_detect_request(&self, generation: u64) -> bool {
        self.detect_generation == generation
    }

    pub fn next_snapshot_request(&mut self) -> u64 {
        self.snapshot_generation = self.snapshot_generation.wrapping_add(1);
        self.snapshot_generation
    }

    pub fn is_current_snapshot_request(&self, generation: u64) -> bool {
        self.snapshot_generation == generation
    }

    pub fn invalidate_snapshot_request(&mut self) {
        self.snapshot_generation = self.snapshot_generation.wrapping_add(1);
    }

    pub fn next_inspection_request(&mut self) -> u64 {
        self.inspection_generation = self.inspection_generation.wrapping_add(1);
        self.inspection_generation
    }

    pub fn is_current_inspection_request(&self, generation: u64) -> bool {
        self.inspection_generation == generation
    }

    pub fn next_startup_settings_request(&mut self) -> u64 {
        self.settings_generation = self.settings_generation.wrapping_add(1);
        self.settings_generation
    }

    pub fn invalidate_startup_settings(&mut self) {
        self.settings_generation = self.settings_generation.wrapping_add(1);
    }

    pub fn is_current_startup_settings_request(&self, generation: u64) -> bool {
        self.settings_generation == generation
    }

    pub fn next_candidates_request(&mut self) -> u64 {
        self.candidates_generation = self.candidates_generation.wrapping_add(1);
        self.candidates_generation
    }

    pub fn is_current_candidates_request(&self, generation: u64) -> bool {
        self.candidates_generation == generation
    }

    pub fn invalidate_candidates_request(&mut self) {
        self.candidates_generation = self.candidates_generation.wrapping_add(1);
    }

    pub fn next_outbound_status_request(&mut self) -> u64 {
        self.outbound_status_generation = self.outbound_status_generation.wrapping_add(1);
        self.outbound_status_generation
    }

    pub fn is_current_outbound_status_request(&self, generation: u64) -> bool {
        self.outbound_status_generation == generation
    }

    pub fn invalidate_outbound_status_request(&mut self) {
        self.outbound_status_generation = self.outbound_status_generation.wrapping_add(1);
    }

    pub fn next_outbound_measure_request(&mut self) -> u64 {
        self.outbound_measure_generation = self.outbound_measure_generation.wrapping_add(1);
        self.outbound_measure_generation
    }

    pub fn is_current_outbound_measure_request(&self, generation: u64) -> bool {
        self.outbound_measure_generation == generation
    }

    pub fn invalidate_outbound_measure_request(&mut self) {
        self.outbound_measure_generation = self.outbound_measure_generation.wrapping_add(1);
    }

    pub fn next_outbound_manual_request(&mut self) -> u64 {
        self.outbound_manual_generation = self.outbound_manual_generation.wrapping_add(1);
        self.outbound_manual_generation
    }

    pub fn is_current_outbound_manual_request(&self, generation: u64) -> bool {
        self.outbound_manual_generation == generation
    }

    pub fn invalidate_outbound_manual_request(&mut self) {
        self.outbound_manual_generation = self.outbound_manual_generation.wrapping_add(1);
    }

    pub fn next_preview_request(&mut self) -> u64 {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.preview_generation
    }

    pub fn is_current_preview_request(&self, generation: u64) -> bool {
        self.preview_generation == generation
    }

    pub fn invalidate_preview_request(&mut self) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.invalidate_save_request();
    }

    pub fn next_save_request(&mut self) -> u64 {
        self.save_generation = self.save_generation.wrapping_add(1);
        self.save_generation
    }

    pub fn is_current_save_request(&self, generation: u64) -> bool {
        self.save_generation == generation
    }

    pub fn invalidate_save_request(&mut self) {
        self.save_generation = self.save_generation.wrapping_add(1);
    }

    pub fn apply_save_result_if_current(
        &mut self,
        generation: u64,
        result: Result<SaveReceipt, BusinessError>,
    ) -> bool {
        if !self.is_current_save_request(generation) {
            return false;
        }
        self.apply_save_result(result);
        true
    }

    pub fn sync_theme(&mut self) {
        self.theme =
            CarbonTheme::from_kind(resolve_theme_kind(self.theme_preference, self.os_dark));
    }

    pub fn set_os_dark(&mut self, os_dark: bool) {
        self.os_dark = os_dark;
        self.sync_theme();
    }

    pub fn set_theme_preference(&mut self, preference: ThemePreference) {
        self.theme_preference = preference;
        self.sync_theme();
    }

    pub fn toggle_dark_mode(&mut self) {
        let next = match self.theme.kind {
            CarbonThemeKind::Gray100 => ThemePreference::Light,
            CarbonThemeKind::Gray10 => ThemePreference::Dark,
        };
        self.set_theme_preference(next);
    }

    pub fn mapping_ready(&self) -> bool {
        match (
            self.selected_route(),
            self.selected_template(),
            self.effective_station_mappings(),
        ) {
            (Some(route), Some(template), Some(mappings)) => {
                !route.stations.is_empty()
                    && station_mapping_issues(route, template, mappings).is_empty()
            }
            _ => false,
        }
    }
    pub fn is_step_completed(&self, step: AppStep) -> bool {
        match step {
            AppStep::Step1Mtr | AppStep::Step2Dimension => self.snapshot.is_some(),
            AppStep::Step3Route => self.selected_route().is_some(),
            AppStep::Step4Oudia => self.inspection.is_some(),
            AppStep::Step5RouteMatch => self.selected_candidate_id.is_some(),
            AppStep::Step6Mapping => self.mapping_ready(),
            AppStep::Step7Preview | AppStep::Step8Operation => self.preview.is_some(),
            AppStep::Step9Save => self.save_receipt.is_some(),
        }
    }

    pub fn select_step(&mut self, step: AppStep) {
        self.current_step = step;
    }

    pub fn clear_candidate_selection(&mut self) {
        self.route_candidates.clear();
        self.selected_candidate_id = None;
        self.searched_train_number = None;
        self.manual_station_mappings = None;
        self.preview = None;
        self.save_receipt = None;
        self.invalidate_candidates_request();
        self.invalidate_preview_request();
    }

    pub fn clear_step3_for_snapshot_change(&mut self) {
        self.selected_route_id = None;
        self.outbound_status = None;
        self.generate_outbound = false;
        self.operation_policy = OperationPolicy::Preserve;
        self.invalidate_outbound_status_request();
        self.invalidate_outbound_measure_request();
        self.invalidate_outbound_manual_request();
        self.clear_candidate_selection();
    }

    pub fn clear_step3_for_inspection_change(&mut self) {
        self.selected_diagram_index = None;
        self.selected_train_type = None;
        self.operation_policy = OperationPolicy::Preserve;
        self.clear_candidate_selection();
    }

    /// 接続先を選択し、異なる接続先へ切り替わった場合は旧 `snapshot` と下流状態をクリアする。
    pub fn select_endpoint(&mut self, endpoint: String) -> bool {
        if self.status.is_busy() {
            return false;
        }
        self.apply_selected_endpoint(endpoint.clone());
        self.status = if self.candidates.len() > 1 {
            AppStatus::DetectedMultiple {
                count: self.candidates.len(),
                selected: endpoint,
            }
        } else {
            AppStatus::DetectedSingle { endpoint }
        };
        true
    }

    pub fn apply_selected_endpoint(&mut self, endpoint: String) {
        let endpoint = if endpoint.trim().is_empty() {
            None
        } else {
            Some(endpoint)
        };
        if self.selected_endpoint != endpoint {
            self.snapshot = None;
            self.dimension = 0;
            self.clear_step3_for_snapshot_change();
            self.invalidate_snapshot_request();
            self.invalidate_startup_settings();
        }
        self.selected_endpoint = endpoint;
    }

    pub fn apply_detection_result(&mut self, result: Result<Vec<EndpointDto>, BusinessError>) {
        match result {
            Ok(endpoints) => {
                let urls: Vec<String> = endpoints.into_iter().map(|item| item.url).collect();
                if urls.is_empty() {
                    self.candidates.clear();
                    self.status = AppStatus::DetectionError {
                        title: "接続先が見つかりませんでした".to_string(),
                        detail: "MTR API の待受ポートを検出できませんでした。".to_string(),
                    };
                } else if urls.len() == 1 {
                    let endpoint = urls[0].clone();
                    self.candidates = urls;
                    self.apply_selected_endpoint(endpoint.clone());
                    self.clear_candidate_selection();
                    self.status = AppStatus::DetectedSingle { endpoint };
                } else {
                    let selected = urls[0].clone();
                    let count = urls.len();
                    self.candidates = urls;
                    self.apply_selected_endpoint(selected.clone());
                    self.clear_candidate_selection();
                    self.status = AppStatus::DetectedMultiple { count, selected };
                }
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::DetectionError { title, detail };
            }
        }
    }

    pub fn apply_detection_result_if_current(
        &mut self,
        generation: u64,
        result: Result<Vec<EndpointDto>, BusinessError>,
    ) -> bool {
        if !self.is_current_detect_request(generation) {
            return false;
        }
        self.apply_detection_result(result);
        true
    }

    pub fn apply_startup_settings_if_current(
        &mut self,
        generation: u64,
        settings: StartupSettings,
    ) -> bool {
        if !self.is_current_startup_settings_request(generation) {
            return false;
        }
        if let Some(endpoint) = settings
            .last_endpoint
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            self.apply_selected_endpoint(endpoint.to_string());
        }
        if let Some(path) = settings
            .last_oudia_path
            .filter(|path| !path.as_os_str().is_empty())
        {
            self.last_oudia_path = Some(path.clone());
            if self.oudia_path.is_none() {
                self.oudia_path = Some(path);
            }
        }
        true
    }

    pub fn apply_snapshot_result(
        &mut self,
        dimension: u32,
        result: Result<SnapshotDto, BusinessError>,
    ) {
        match result {
            Ok(dto) => {
                let route_count = dto.routes.len();
                let stop_count: usize = dto.routes.iter().map(|route| route.station_count).sum();
                self.dimension = dimension;
                self.snapshot = Some(dto);
                self.clear_step3_for_snapshot_change();
                self.status = AppStatus::FetchSuccess {
                    route_count,
                    stop_count,
                };
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::FetchError { title, detail };
            }
        }
    }

    pub fn apply_snapshot_result_if_current(
        &mut self,
        generation: u64,
        dimension: u32,
        result: Result<SnapshotDto, BusinessError>,
    ) -> bool {
        if !self.is_current_snapshot_request(generation) {
            return false;
        }
        self.apply_snapshot_result(dimension, result);
        true
    }

    pub fn apply_refresh_snapshot_result(
        &mut self,
        dimension: u32,
        result: Result<RefreshSnapshotOutcome, BusinessError>,
    ) {
        match result {
            Ok(RefreshSnapshotOutcome::Updated(dto)) => {
                // 本セッション側は commit 時点で invalidate 済みのため、UI 側も必ず同期して下流をクリアする。
                let route_count = dto.routes.len();
                let stop_count: usize = dto.routes.iter().map(|route| route.station_count).sum();
                self.dimension = dimension;
                self.snapshot = Some(dto);
                self.clear_step3_for_snapshot_change();
                self.status = AppStatus::RefreshUpdated {
                    route_count,
                    stop_count,
                };
            }
            Ok(RefreshSnapshotOutcome::Unchanged) => {
                self.status = AppStatus::RefreshUnchanged;
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::FetchError { title, detail };
            }
        }
    }

    pub fn apply_refresh_snapshot_result_if_current(
        &mut self,
        generation: u64,
        dimension: u32,
        result: Result<RefreshSnapshotOutcome, BusinessError>,
    ) -> bool {
        if !self.is_current_snapshot_request(generation) {
            return false;
        }
        self.apply_refresh_snapshot_result(dimension, result);
        true
    }

    pub fn apply_inspection_result(
        &mut self,
        path: PathBuf,
        result: Result<InspectionDto, BusinessError>,
    ) {
        match result {
            Ok(dto) => {
                let file_type = dto.file_type.clone();
                let station_count = dto.station_count;
                let diagram_count = dto.diagrams.len();
                self.last_oudia_path = Some(path.clone());
                self.oudia_path = Some(path);
                self.inspection = Some(dto);
                self.clear_step3_for_inspection_change();
                self.status = AppStatus::InspectSuccess {
                    file_type,
                    station_count,
                    diagram_count,
                };
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::InspectError { title, detail };
            }
        }
    }

    pub fn apply_inspection_result_if_current(
        &mut self,
        generation: u64,
        path: PathBuf,
        result: Result<InspectionDto, BusinessError>,
    ) -> bool {
        if !self.is_current_inspection_request(generation) {
            return false;
        }
        self.apply_inspection_result(path, result);
        true
    }

    pub fn select_route(&mut self, route_id: String) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.selected_route_id.as_deref() != Some(route_id.as_str()) {
            self.selected_route_id = Some(route_id);
            self.outbound_status = None;
            self.generate_outbound = false;
            self.operation_policy = OperationPolicy::Preserve;
            self.invalidate_outbound_status_request();
            self.invalidate_outbound_measure_request();
            self.invalidate_outbound_manual_request();
            self.clear_candidate_selection();
        }
        true
    }

    pub fn select_diagram_index(&mut self, diagram_index: Option<usize>) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.selected_diagram_index != diagram_index {
            self.selected_diagram_index = diagram_index;
            self.clear_candidate_selection();
        }
        true
    }

    pub fn select_train_type(&mut self, train_type: Option<usize>) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.selected_train_type != train_type {
            self.selected_train_type = train_type;
            self.clear_candidate_selection();
        }
        true
    }

    pub fn select_candidate(&mut self, candidate_id: CandidateId) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.route_candidates.iter().any(|c| c.id == candidate_id) {
            if self.selected_candidate_id.as_ref() != Some(&candidate_id) {
                self.selected_candidate_id = Some(candidate_id);
                self.manual_station_mappings = None;
                self.preview = None;
                self.save_receipt = None;
                self.invalidate_preview_request();
            }
            true
        } else {
            false
        }
    }

    pub fn selected_route(&self) -> Option<&RouteDto> {
        let route_id = self.selected_route_id.as_deref()?;
        self.snapshot
            .as_ref()?
            .routes
            .iter()
            .find(|route| route.id == route_id)
    }

    pub fn selected_candidate(&self) -> Option<&RouteCandidateDto> {
        let candidate_id = self.selected_candidate_id.as_ref()?;
        self.route_candidates
            .iter()
            .find(|candidate| &candidate.id == candidate_id)
    }

    pub fn selected_template(&self) -> Option<&TemplateDto> {
        let candidate = self.selected_candidate()?;
        self.inspection.as_ref()?.templates.iter().find(|template| {
            template.diagram_index == candidate.diagram_index
                && template.train_index == candidate.train_index
                && template.direction == candidate.direction
        })
    }

    pub fn effective_station_mappings(&self) -> Option<&[StationMappingDto]> {
        if let Some(manual) = self.manual_station_mappings.as_deref() {
            Some(manual)
        } else {
            self.selected_candidate()
                .map(|candidate| candidate.station_mappings.as_slice())
        }
    }

    pub fn set_manual_station_slot(
        &mut self,
        mtr_station_index: usize,
        oudia_station_slot: usize,
    ) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        let Some(candidate) = self.selected_candidate() else {
            return false;
        };
        let mut mappings = self
            .manual_station_mappings
            .clone()
            .unwrap_or_else(|| candidate.station_mappings.clone());

        let already_assigned = mappings.iter().any(|m| {
            m.mtr_station_index == mtr_station_index && m.oudia_station_slot == oudia_station_slot
        });
        if already_assigned {
            mappings.retain(|m| {
                !(m.mtr_station_index == mtr_station_index
                    && m.oudia_station_slot == oudia_station_slot)
            });
        } else {
            mappings.retain(|m| m.oudia_station_slot != oudia_station_slot);
            mappings.push(StationMappingDto {
                mtr_station_index,
                oudia_station_slot,
            });
        }
        mappings.sort_by_key(|m| (m.mtr_station_index, m.oudia_station_slot));

        self.manual_station_mappings = Some(mappings);
        self.preview = None;
        self.save_receipt = None;
        self.invalidate_preview_request();
        true
    }

    pub fn reset_manual_station_mappings(&mut self) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.manual_station_mappings.take().is_some() {
            self.preview = None;
            self.save_receipt = None;
            self.invalidate_preview_request();
            true
        } else {
            false
        }
    }

    pub fn apply_candidates_result_with_train_number(
        &mut self,
        train_number: Option<String>,
        result: Result<Vec<RouteCandidateDto>, BusinessError>,
    ) {
        let succeeded = result.is_ok();
        self.apply_candidates_result(result);
        if succeeded {
            self.searched_train_number = train_number;
        }
    }

    pub fn apply_candidates_result_with_train_number_if_current(
        &mut self,
        generation: u64,
        train_number: Option<String>,
        result: Result<Vec<RouteCandidateDto>, BusinessError>,
    ) -> bool {
        if !self.is_current_candidates_request(generation) {
            return false;
        }
        self.apply_candidates_result_with_train_number(train_number, result);
        true
    }

    pub fn apply_candidates_result(
        &mut self,
        result: Result<Vec<RouteCandidateDto>, BusinessError>,
    ) {
        match result {
            Ok(candidates) => {
                let count = candidates.len();
                let auto_selected_id = candidates
                    .iter()
                    .find(|candidate| candidate.auto_selected)
                    .map(|candidate| candidate.id.clone());
                let auto_selected = auto_selected_id.is_some();
                self.route_candidates = candidates;
                self.selected_candidate_id = auto_selected_id;
                self.manual_station_mappings = None;
                self.preview = None;
                self.save_receipt = None;
                self.invalidate_preview_request();
                self.status = AppStatus::CandidatesFound {
                    count,
                    auto_selected,
                };
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::CandidatesError { title, detail };
            }
        }
    }

    pub fn set_operation_policy(&mut self, policy: OperationPolicy) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.operation_policy != policy {
            self.operation_policy = policy;
            self.preview = None;
            self.save_receipt = None;
            self.invalidate_preview_request();
            true
        } else {
            false
        }
    }

    pub fn set_generate_outbound(&mut self, enabled: bool) -> bool {
        if self.status.is_busy() || self.status.is_init_failed() {
            return false;
        }
        if self.generate_outbound != enabled {
            self.generate_outbound = enabled;
            self.preview = None;
            self.save_receipt = None;
            self.invalidate_preview_request();
            true
        } else {
            false
        }
    }

    pub fn toggle_generate_outbound(&mut self) -> bool {
        self.set_generate_outbound(!self.generate_outbound)
    }

    pub fn apply_outbound_status_loaded(
        &mut self,
        result: Result<OutboundStatusDto, BusinessError>,
        notify_error: bool,
    ) {
        match result {
            Ok(dto) => {
                let changed = self.outbound_status.as_ref().is_some_and(|prev| {
                    prev.valid != dto.valid
                        || prev.setting != dto.setting
                        || prev.duration_label != dto.duration_label
                        || prev.message != dto.message
                }) || (!dto.valid && self.generate_outbound);
                if !dto.valid {
                    self.generate_outbound = false;
                }
                if changed {
                    self.preview = None;
                    self.save_receipt = None;
                    self.invalidate_preview_request();
                }
                self.outbound_status = Some(dto);
            }
            Err(err) if notify_error => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::OutboundError { title, detail };
            }
            Err(_) => {}
        }
    }

    pub fn apply_outbound_status_loaded_if_current(
        &mut self,
        generation: u64,
        result: Result<OutboundStatusDto, BusinessError>,
        notify_error: bool,
    ) -> bool {
        if !self.is_current_outbound_status_request(generation) {
            return false;
        }
        self.apply_outbound_status_loaded(result, notify_error);
        true
    }

    pub fn apply_outbound_result(
        &mut self,
        result: Result<OutboundStatusDto, BusinessError>,
        is_manual: bool,
    ) {
        match result {
            Ok(dto) => {
                let duration_label = dto.duration_label.clone();
                let valid = dto.valid;
                if !valid {
                    self.generate_outbound = false;
                }
                self.outbound_status = Some(dto);
                self.preview = None;
                self.save_receipt = None;
                self.invalidate_preview_request();
                self.status = AppStatus::OutboundMeasured {
                    duration_label,
                    is_manual,
                    valid,
                };
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::OutboundError { title, detail };
            }
        }
    }

    pub fn apply_outbound_measure_result_if_current(
        &mut self,
        generation: u64,
        result: Result<OutboundStatusDto, BusinessError>,
    ) -> bool {
        if !self.is_current_outbound_measure_request(generation) {
            return false;
        }
        self.apply_outbound_result(result, false);
        true
    }

    pub fn apply_manual_outbound_saved_if_current(
        &mut self,
        generation: u64,
        result: Result<OutboundStatusDto, BusinessError>,
    ) -> bool {
        if !self.is_current_outbound_manual_request(generation) {
            return false;
        }
        self.apply_outbound_result(result, true);
        true
    }

    pub fn apply_preview_result(&mut self, result: Result<PreviewDto, BusinessError>) {
        match result {
            Ok(dto) => {
                let stop_count = dto.stops.len();
                let warning_count = dto.warnings.len();
                self.preview = Some(dto);
                self.save_receipt = None;
                self.invalidate_save_request();
                self.status = AppStatus::PreviewSuccess {
                    stop_count,
                    warning_count,
                };
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::PreviewError { title, detail };
            }
        }
    }

    pub fn apply_preview_result_if_current(
        &mut self,
        generation: u64,
        result: Result<PreviewDto, BusinessError>,
    ) -> bool {
        if !self.is_current_preview_request(generation) {
            return false;
        }
        self.apply_preview_result(result);
        true
    }

    pub fn apply_save_result(&mut self, result: Result<SaveReceipt, BusinessError>) {
        match result {
            Ok(receipt) => {
                let output_path = receipt.output_path.clone();
                let bytes = receipt.bytes;
                self.save_receipt = Some(receipt);
                self.status = AppStatus::SaveSuccess { output_path, bytes };
            }
            Err(err) => {
                let (title, detail) = format_business_error(&err);
                self.status = AppStatus::SaveError { title, detail };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::snapshot_routes_changed;
    use mtr_oudia_application::{BusinessErrorKind, DiagramDto, RouteDto};

    fn dummy_snapshot(routes: Vec<(&str, usize)>) -> SnapshotDto {
        SnapshotDto {
            routes: routes
                .into_iter()
                .enumerate()
                .map(|(idx, (name, station_count))| RouteDto {
                    id: format!("route-{idx}"),
                    name: name.to_string(),
                    stations: Vec::new(),
                    station_count,
                    total_run_millis: 0,
                    total_dwell_millis: 0,
                })
                .collect(),
            dimensions: Vec::new(),
            api_current_time_millis: 1_000,
        }
    }

    fn dummy_inspection(
        file_type: &str,
        line_name: Option<&str>,
        station_count: usize,
    ) -> InspectionDto {
        InspectionDto {
            file_type: file_type.to_string(),
            line_name: line_name.map(str::to_string),
            station_count,
            kijun_status: "valid".to_string(),
            diagrams: vec![
                DiagramDto {
                    index: 0,
                    train_count: 12,
                },
                DiagramDto {
                    index: 1,
                    train_count: 8,
                },
            ],
            train_types: vec![0, 1],
            train_type_names: vec!["普通".to_string(), "急行".to_string()],
            templates: Vec::new(),
        }
    }

    #[test]
    fn app_step_metadata_covers_all_nine_steps() {
        let expected = [
            "MTR 接続",
            "dimension 選択",
            "MTR 路線選択",
            "OuDia ファイル選択",
            "列車種別・経路選択",
            "駅対応確認",
            "時刻プレビュー",
            "Operation・出区設定",
            "保存",
        ];
        assert_eq!(AppStep::ALL.map(AppStep::label), expected);
        for (i, step) in AppStep::ALL.iter().enumerate() {
            assert_eq!(step.number() as usize, i + 1);
            assert!(!step.description().is_empty());
        }
    }

    #[test]
    fn select_endpoint_clears_old_snapshot_only_when_endpoint_changes() {
        let mut state = MtrShellState::new(Ok(()));
        state.candidates = vec![
            "http://127.0.0.1:49182/".to_string(),
            "http://127.0.0.1:49183/".to_string(),
        ];
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        state.dimension = 2;
        state.apply_snapshot_result(2, Ok(dummy_snapshot(vec![("山手線", 30)])));
        assert!(state.snapshot.is_some());
        assert!(state.is_step_completed(AppStep::Step1Mtr));

        // 同一接続先の再選択では既存のスナップショットを保持する。
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        assert!(state.snapshot.is_some());
        assert_eq!(state.dimension, 2);

        // 別の接続先へ切り替えると旧スナップショットと dimension をクリアし、完了状態を戻す。
        assert!(state.select_endpoint("http://127.0.0.1:49183/".to_string()));
        assert!(state.snapshot.is_none());
        assert_eq!(state.dimension, 0);
        assert!(!state.is_step_completed(AppStep::Step1Mtr));
        assert_eq!(
            state.status,
            AppStatus::DetectedMultiple {
                count: 2,
                selected: "http://127.0.0.1:49183/".to_string(),
            }
        );
    }

    #[test]
    fn apply_detection_result_handles_single_multiple_and_error() {
        let mut state = MtrShellState::new(Ok(()));

        state.apply_detection_result(Ok(vec![EndpointDto {
            url: "http://127.0.0.1:49182/".to_string(),
        }]));
        assert_eq!(
            state.selected_endpoint.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(
            state.status,
            AppStatus::DetectedSingle {
                endpoint: "http://127.0.0.1:49182/".to_string(),
            }
        );

        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("中央線", 24)])));
        assert!(state.snapshot.is_some());

        // 異なる接続先が検出された場合は旧スナップショットをクリアする。
        state.apply_detection_result(Ok(vec![
            EndpointDto {
                url: "http://127.0.0.1:49183/".to_string(),
            },
            EndpointDto {
                url: "http://127.0.0.1:49184/".to_string(),
            },
        ]));
        assert!(state.snapshot.is_none());
        assert_eq!(state.candidates.len(), 2);
        assert_eq!(
            state.status,
            AppStatus::DetectedMultiple {
                count: 2,
                selected: "http://127.0.0.1:49183/".to_string(),
            }
        );

        state.apply_detection_result(Err(BusinessError {
            kind: BusinessErrorKind::NoEndpoints,
            message: "待受ポートが見つかりません".to_string(),
            detail: Some("Minecraft ログが見つかりません".to_string()),
        }));
        assert_eq!(
            state.status,
            AppStatus::DetectionError {
                title: "待受ポートが見つかりません".to_string(),
                detail: "Minecraft ログが見つかりません".to_string(),
            }
        );
    }

    #[test]
    fn status_notification_maps_statuses_and_business_errors() {
        let init_err = MtrShellState::new(Err("runtime init error".to_string()));
        assert!(init_err.status.is_init_failed());
        assert_eq!(
            status_notification(&init_err.status),
            (
                NotificationKind::Error,
                "バックエンドの初期化に失敗しました".to_string(),
                "runtime init error".to_string(),
            )
        );

        let idle = status_notification(&AppStatus::Idle);
        assert_eq!(idle.0, NotificationKind::Info);
        assert_eq!(idle.1, "待機中");

        let detecting = status_notification(&AppStatus::Detecting);
        assert_eq!(detecting.0, NotificationKind::Info);
        assert_eq!(detecting.1, "検出中");

        let fetching = status_notification(&AppStatus::Fetching {
            endpoint: "http://127.0.0.1:49182/".to_string(),
            dimension: 1,
        });
        assert_eq!(fetching.0, NotificationKind::Info);
        assert_eq!(fetching.1, "取得中");
        assert!(fetching.2.contains("dimension=1"));

        let success = status_notification(&AppStatus::FetchSuccess {
            route_count: 3,
            stop_count: 45,
        });
        assert_eq!(
            success,
            (
                NotificationKind::Success,
                "取得完了".to_string(),
                "3 路線 / 45 駅を取得しました".to_string(),
            )
        );

        let mut state = MtrShellState::new(Ok(()));
        state.apply_snapshot_result(
            1,
            Err(BusinessError {
                kind: BusinessErrorKind::Connection,
                message: "MTR API へ接続できません".to_string(),
                detail: None,
            }),
        );
        assert_eq!(
            status_notification(&state.status),
            (
                NotificationKind::Error,
                "MTR API へ接続できません".to_string(),
                String::new(),
            )
        );
    }

    #[test]
    fn format_dimension_label_handles_string_and_number_values() {
        assert_eq!(format_dimension_label(0, &"\"overworld\""), "0: overworld");
        assert_eq!(format_dimension_label(1, &1), "1: 1");
    }

    #[test]
    fn apply_inspection_result_updates_state_and_preserves_consistency_on_error() {
        let mut state = MtrShellState::new(Ok(()));
        assert!(state.oudia_path.is_none());
        assert!(state.inspection.is_none());
        assert!(!state.is_step_completed(AppStep::Step4Oudia));

        // 初期状態での失敗時は oudia_path / inspection ともに未設定のまま。
        state.apply_inspection_result(
            PathBuf::from("/tmp/broken.oud2"),
            Err(BusinessError {
                kind: BusinessErrorKind::Io,
                message: "OuDia ファイルを開けません".to_string(),
                detail: Some("No such file".to_string()),
            }),
        );
        assert!(state.oudia_path.is_none());
        assert!(state.inspection.is_none());
        assert!(!state.is_step_completed(AppStep::Step4Oudia));
        assert_eq!(
            state.status,
            AppStatus::InspectError {
                title: "OuDia ファイルを開けません".to_string(),
                detail: "No such file".to_string(),
            }
        );

        // 成功時に oudia_path・inspection が確定し、Step4Oudia が完了になる。
        let first_path = PathBuf::from("/tmp/yamanote.oud2");
        state.apply_inspection_result(
            first_path.clone(),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 30)),
        );
        assert_eq!(state.oudia_path.as_ref(), Some(&first_path));
        assert_eq!(
            state
                .inspection
                .as_ref()
                .and_then(|dto| dto.line_name.as_deref()),
            Some("山手線")
        );
        assert!(state.is_step_completed(AppStep::Step4Oudia));
        assert_eq!(
            state.status,
            AppStatus::InspectSuccess {
                file_type: "OuDiaSecond.1.04".to_string(),
                station_count: 30,
                diagram_count: 2,
            }
        );

        // 別ファイルでの失敗時はエラー状態になりつつ、既存の oudia_path / inspection と矛盾しない。
        state.apply_inspection_result(
            PathBuf::from("/tmp/invalid.oud2"),
            Err(BusinessError {
                kind: BusinessErrorKind::ParseUnsupported,
                message: "OuDia ファイルの解析に失敗しました".to_string(),
                detail: None,
            }),
        );
        assert_eq!(state.oudia_path.as_ref(), Some(&first_path));
        assert_eq!(
            state
                .inspection
                .as_ref()
                .and_then(|dto| dto.line_name.as_deref()),
            Some("山手線")
        );
        assert!(state.is_step_completed(AppStep::Step4Oudia));
        assert_eq!(
            state.status,
            AppStatus::InspectError {
                title: "OuDia ファイルの解析に失敗しました".to_string(),
                detail: String::new(),
            }
        );
    }

    #[test]
    fn status_notification_maps_step2_statuses() {
        let inspecting = AppStatus::InspectingOudia {
            path: "/tmp/line.oud2".to_string(),
        };
        assert!(inspecting.is_busy());
        assert!(inspecting.is_inspecting());
        assert_eq!(
            status_notification(&inspecting),
            (
                NotificationKind::Info,
                "解析中".to_string(),
                "/tmp/line.oud2 を読み込んでいます...".to_string(),
            )
        );

        let success = AppStatus::InspectSuccess {
            file_type: "OuDiaSecond.1.04".to_string(),
            station_count: 24,
            diagram_count: 2,
        };
        assert!(!success.is_busy());
        assert_eq!(
            status_notification(&success),
            (
                NotificationKind::Success,
                "解析完了".to_string(),
                "OuDiaSecond.1.04: 24 駅 / 2 ダイヤを読み込みました".to_string(),
            )
        );

        let err = AppStatus::InspectError {
            title: "OuDia ファイルの解析に失敗しました".to_string(),
            detail: "Rosenmei が見つかりません".to_string(),
        };
        assert!(!err.is_busy());
        assert_eq!(
            status_notification(&err),
            (
                NotificationKind::Error,
                "OuDia ファイルの解析に失敗しました".to_string(),
                "Rosenmei が見つかりません".to_string(),
            )
        );
    }

    fn dummy_candidate(
        id: &str,
        diagram_index: usize,
        train_index: usize,
        rank: &str,
        auto_selected: bool,
        matched_stations: usize,
    ) -> RouteCandidateDto {
        use mtr_oudia_application::StationMappingDto;
        RouteCandidateDto {
            id: CandidateId(id.to_string()),
            diagram_index,
            train_index,
            direction: "kudari".to_string(),
            station_mappings: (0..matched_stations)
                .map(|idx| StationMappingDto {
                    mtr_station_index: idx,
                    oudia_station_slot: idx,
                })
                .collect(),
            rank: rank.to_string(),
            reasons: vec!["station sequence matched".to_string()],
            auto_selected,
            manual_only: rank == "manual",
        }
    }

    #[test]
    fn apply_candidates_result_handles_auto_manual_empty_and_error() {
        let mut state = MtrShellState::new(Ok(()));
        assert!(!state.is_step_completed(AppStep::Step5RouteMatch));

        // 1. 自動選択あり
        state.apply_candidates_result(Ok(vec![
            dummy_candidate("cand-1", 0, 2, "PrimaryExact", true, 10),
            dummy_candidate("cand-2", 0, 5, "Partial", false, 6),
        ]));
        assert_eq!(state.route_candidates.len(), 2);
        assert_eq!(
            state.selected_candidate_id,
            Some(CandidateId("cand-1".to_string()))
        );
        assert!(state.is_step_completed(AppStep::Step5RouteMatch));
        assert_eq!(
            state.status,
            AppStatus::CandidatesFound {
                count: 2,
                auto_selected: true,
            }
        );

        // 2. 複数手動候補（auto_selected == false のみ）
        state.apply_candidates_result(Ok(vec![
            dummy_candidate("cand-3", 1, 0, "Partial", false, 5),
            dummy_candidate("cand-4", 1, 1, "Partial", false, 4),
        ]));
        assert_eq!(state.route_candidates.len(), 2);
        assert!(state.selected_candidate_id.is_none());
        assert!(!state.is_step_completed(AppStep::Step5RouteMatch));
        assert_eq!(
            state.status,
            AppStatus::CandidatesFound {
                count: 2,
                auto_selected: false,
            }
        );

        // 手動選択で Step5RouteMatch が完了になる
        assert!(state.select_candidate(CandidateId("cand-4".to_string())));
        assert!(state.is_step_completed(AppStep::Step5RouteMatch));

        // 3. 0件
        state.apply_candidates_result(Ok(Vec::new()));
        assert!(state.route_candidates.is_empty());
        assert!(state.selected_candidate_id.is_none());
        assert!(!state.is_step_completed(AppStep::Step5RouteMatch));
        assert_eq!(
            state.status,
            AppStatus::CandidatesFound {
                count: 0,
                auto_selected: false,
            }
        );

        // 4. エラー
        state.apply_candidates_result(Err(BusinessError {
            kind: BusinessErrorKind::Validation,
            message: "路線が見つかりません".to_string(),
            detail: Some("route-missing".to_string()),
        }));
        assert_eq!(
            state.status,
            AppStatus::CandidatesError {
                title: "路線が見つかりません".to_string(),
                detail: "route-missing".to_string(),
            }
        );
    }

    #[test]
    fn upstream_updates_clear_downstream_step3_state() {
        let mut state = MtrShellState::new(Ok(()));
        state.candidates = vec![
            "http://127.0.0.1:49182/".to_string(),
            "http://127.0.0.1:49183/".to_string(),
        ];
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("山手線", 30)])));
        state.apply_inspection_result(
            PathBuf::from("/tmp/yamanote.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 30)),
        );

        assert!(state.select_route("route-0".to_string()));
        assert!(state.select_diagram_index(Some(1)));
        assert!(state.select_train_type(Some(0)));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-1",
            1,
            0,
            "PrimaryExact",
            true,
            30,
        )]));
        assert!(state.selected_route_id.is_some());
        assert_eq!(state.selected_diagram_index, Some(1));
        assert_eq!(state.selected_train_type, Some(0));
        assert!(!state.route_candidates.is_empty());
        assert!(state.selected_candidate_id.is_some());

        // Step 1 スナップショット更新で selected_route_id / route_candidates / selected_candidate_id がクリアされる
        state.apply_snapshot_result(1, Ok(dummy_snapshot(vec![("京浜東北線", 35)])));
        assert!(state.selected_route_id.is_none());
        assert!(state.route_candidates.is_empty());
        assert!(state.selected_candidate_id.is_none());
        assert_eq!(state.selected_diagram_index, Some(1));
        assert_eq!(state.selected_train_type, Some(0));

        // 再度選択して、Step 1 接続先変更時もクリアされることを確認
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-2",
            1,
            2,
            "PrimaryExact",
            true,
            35,
        )]));
        assert!(state.select_endpoint("http://127.0.0.1:49183/".to_string()));
        assert!(state.selected_route_id.is_none());
        assert!(state.route_candidates.is_empty());
        assert!(state.selected_candidate_id.is_none());

        // Step 2 OuDia 更新で selected_diagram_index / selected_train_type / route_candidates / selected_candidate_id がクリアされる
        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("山手線", 30)])));
        assert!(state.select_route("route-0".to_string()));
        assert!(state.select_diagram_index(Some(0)));
        assert!(state.select_train_type(Some(1)));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-3",
            0,
            1,
            "PrimaryExact",
            true,
            30,
        )]));
        state.apply_inspection_result(
            PathBuf::from("/tmp/chuo.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("中央線"), 24)),
        );
        assert_eq!(state.selected_route_id.as_deref(), Some("route-0"));
        assert!(state.selected_diagram_index.is_none());
        assert!(state.selected_train_type.is_none());
        assert!(state.route_candidates.is_empty());
        assert!(state.selected_candidate_id.is_none());
    }

    #[test]
    fn status_notification_maps_step3_statuses() {
        let finding = AppStatus::FindingCandidates;
        assert!(finding.is_busy());
        assert!(finding.is_finding_candidates());
        assert_eq!(status_notification(&finding).0, NotificationKind::Info);

        let auto = AppStatus::CandidatesFound {
            count: 1,
            auto_selected: true,
        };
        assert!(!auto.is_busy());
        assert_eq!(status_notification(&auto).0, NotificationKind::Success);

        let manual = AppStatus::CandidatesFound {
            count: 3,
            auto_selected: false,
        };
        assert_eq!(status_notification(&manual).0, NotificationKind::Info);

        let empty = AppStatus::CandidatesFound {
            count: 0,
            auto_selected: false,
        };
        assert_eq!(status_notification(&empty).0, NotificationKind::Warning);

        let err = AppStatus::CandidatesError {
            title: "路線が見つかりません".to_string(),
            detail: "route-0".to_string(),
        };
        assert_eq!(
            status_notification(&err),
            (
                NotificationKind::Error,
                "路線が見つかりません".to_string(),
                "route-0".to_string(),
            )
        );
    }

    fn dummy_preview(
        id: &str,
        stop_count: usize,
        crosses_midnight: bool,
        operation_present: bool,
        warnings: Vec<&str>,
    ) -> PreviewDto {
        use mtr_oudia_application::{PreviewId, PreviewStopDto};
        PreviewDto {
            precision_mode: false,
            outbound: None,
            id: PreviewId(id.to_string()),
            fixed_base_time: "10:00:00".to_string(),
            stops: (0..stop_count)
                .map(|idx| PreviewStopDto {
                    updated_platform: None,
                    station: format!("駅{idx}"),
                    existing_arrival: (idx > 0).then(|| format!("09:{:02}:00", idx * 2)),
                    existing_departure: (idx + 1 < stop_count)
                        .then(|| format!("09:{:02}:30", idx * 2)),
                    raw_arrival_millis: (idx > 0).then_some(36_000_000 + (idx as i64) * 120_000),
                    raw_departure_millis: (idx + 1 < stop_count)
                        .then_some(36_030_000 + (idx as i64) * 120_000),
                    rounded_arrival: (idx > 0).then(|| format!("10:{:02}:00", idx * 2)),
                    rounded_departure: (idx + 1 < stop_count)
                        .then(|| format!("10:{:02}:30", idx * 2)),
                    run_millis: (idx + 1 < stop_count).then_some(90_000),
                    dwell_millis: 30_000,
                })
                .collect(),
            warnings: warnings.into_iter().map(str::to_string).collect(),
            crosses_midnight,
            operation_present,
            policy_choices: if operation_present {
                vec!["preserve".to_string(), "remove_target_train".to_string()]
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn apply_preview_result_updates_state_and_preserves_consistency_on_error() {
        let mut state = MtrShellState::new(Ok(()));
        assert!(state.preview.is_none());
        assert!(!state.is_step_completed(AppStep::Step7Preview));

        // 初期状態での失敗時は preview 未設定のままエラー状態になる。
        state.apply_preview_result(Err(BusinessError {
            kind: BusinessErrorKind::StaleState,
            message: "候補が現在のセッションにありません".to_string(),
            detail: None,
        }));
        assert!(state.preview.is_none());
        assert!(!state.is_step_completed(AppStep::Step7Preview));
        assert_eq!(
            state.status,
            AppStatus::PreviewError {
                title: "候補が現在のセッションにありません".to_string(),
                detail: String::new(),
            }
        );

        // 成功時は preview が確定し、Step7Preview が完了になる。
        state.apply_preview_result(Ok(dummy_preview("preview-1", 4, false, false, Vec::new())));
        assert_eq!(
            state.preview.as_ref().map(|dto| dto.id.0.as_str()),
            Some("preview-1")
        );
        assert!(state.is_step_completed(AppStep::Step7Preview));
        assert_eq!(
            state.status,
            AppStatus::PreviewSuccess {
                stop_count: 4,
                warning_count: 0,
            }
        );

        // 以降の生成失敗時もエラー状態になりつつ、既存の preview と矛盾しない。
        state.apply_preview_result(Err(BusinessError {
            kind: BusinessErrorKind::Validation,
            message: "時刻表を生成できません".to_string(),
            detail: Some("station mismatch".to_string()),
        }));
        assert_eq!(
            state.preview.as_ref().map(|dto| dto.id.0.as_str()),
            Some("preview-1")
        );
        assert!(state.is_step_completed(AppStep::Step7Preview));
        assert_eq!(
            state.status,
            AppStatus::PreviewError {
                title: "時刻表を生成できません".to_string(),
                detail: "station mismatch".to_string(),
            }
        );
    }

    #[test]
    fn upstream_updates_clear_downstream_step4_preview() {
        let mut state = MtrShellState::new(Ok(()));
        state.candidates = vec![
            "http://127.0.0.1:49182/".to_string(),
            "http://127.0.0.1:49183/".to_string(),
        ];
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("山手線", 30)])));
        state.apply_inspection_result(
            PathBuf::from("/tmp/yamanote.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 30)),
        );
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![
            dummy_candidate("cand-1", 0, 0, "PrimaryExact", true, 30),
            dummy_candidate("cand-2", 0, 1, "Partial", false, 20),
        ]));
        state.apply_preview_result(Ok(dummy_preview("preview-1", 30, false, false, Vec::new())));
        assert!(state.preview.is_some());
        assert!(state.is_step_completed(AppStep::Step7Preview));

        // Step 3 同一候補の再選択では preview を保持する。
        assert!(state.select_candidate(CandidateId("cand-1".to_string())));
        assert!(state.preview.is_some());

        // Step 3 別候補への変更で preview がクリアされる。
        assert!(state.select_candidate(CandidateId("cand-2".to_string())));
        assert!(state.preview.is_none());
        assert!(!state.is_step_completed(AppStep::Step7Preview));

        // Step 3 候補再検索で preview がクリアされる。
        state.apply_preview_result(Ok(dummy_preview("preview-2", 30, false, false, Vec::new())));
        assert!(state.preview.is_some());
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-3",
            0,
            2,
            "PrimaryExact",
            true,
            30,
        )]));
        assert!(state.preview.is_none());

        // Step 2 OuDia 更新で preview がクリアされる。
        state.apply_preview_result(Ok(dummy_preview("preview-3", 30, false, false, Vec::new())));
        assert!(state.preview.is_some());
        state.apply_inspection_result(
            PathBuf::from("/tmp/chuo.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("中央線"), 24)),
        );
        assert!(state.preview.is_none());

        // Step 1 スナップショット変更で preview がクリアされる。
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-4",
            0,
            0,
            "PrimaryExact",
            true,
            24,
        )]));
        state.apply_preview_result(Ok(dummy_preview("preview-4", 24, false, false, Vec::new())));
        assert!(state.preview.is_some());
        state.apply_snapshot_result(1, Ok(dummy_snapshot(vec![("京浜東北線", 35)])));
        assert!(state.preview.is_none());

        // Step 1 検出成功で preview がクリアされる。
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-5",
            0,
            0,
            "PrimaryExact",
            true,
            35,
        )]));
        state.apply_preview_result(Ok(dummy_preview("preview-5", 35, false, false, Vec::new())));
        assert!(state.preview.is_some());
        state.apply_detection_result(Ok(vec![EndpointDto {
            url: "http://127.0.0.1:49182/".to_string(),
        }]));
        assert!(state.preview.is_none());
    }

    #[test]
    fn status_notification_maps_step4_statuses() {
        let previewing = AppStatus::Previewing;
        assert!(previewing.is_busy());
        assert!(previewing.is_previewing());
        assert_eq!(status_notification(&previewing).0, NotificationKind::Info);

        let success = AppStatus::PreviewSuccess {
            stop_count: 10,
            warning_count: 0,
        };
        assert!(!success.is_busy());
        assert_eq!(
            status_notification(&success),
            (
                NotificationKind::Success,
                "プレビュー生成完了".to_string(),
                "10 駅の時刻表プレビューを生成しました".to_string(),
            )
        );

        let warned = AppStatus::PreviewSuccess {
            stop_count: 10,
            warning_count: 1,
        };
        assert!(!warned.is_busy());
        assert_eq!(
            status_notification(&warned),
            (
                NotificationKind::Warning,
                "プレビュー生成完了（警告あり）".to_string(),
                "10 駅の時刻表を生成しましたが、1 件の警告があります".to_string(),
            )
        );

        let err = AppStatus::PreviewError {
            title: "時刻表を生成できません".to_string(),
            detail: "candidate expired".to_string(),
        };
        assert!(!err.is_busy());
        assert_eq!(
            status_notification(&err),
            (
                NotificationKind::Error,
                "時刻表を生成できません".to_string(),
                "candidate expired".to_string(),
            )
        );
    }

    #[test]
    fn preview_formatting_helpers_format_times_and_dwell_seconds() {
        assert_eq!(
            format_arrival_departure(Some("10:02:00"), Some("10:02:30")),
            "10:02:00 / 10:02:30"
        );
        assert_eq!(
            format_arrival_departure(None, Some("10:00:00")),
            "- / 10:00:00"
        );
        assert_eq!(
            format_arrival_departure(Some("10:05:00"), None),
            "10:05:00 / -"
        );
        assert_eq!(format_arrival_departure(None, None), "-");

        assert_eq!(format_dwell_seconds(0), "0 秒");
        assert_eq!(format_dwell_seconds(30_000), "30 秒");
        assert_eq!(format_dwell_seconds(15_500), "15.5 秒");
        assert_eq!(format_dwell_seconds(12_340), "12.34 秒");
    }

    fn dummy_save_receipt(output_path: &str, bytes: u64, sha256: &str) -> SaveReceipt {
        SaveReceipt {
            output_path: output_path.to_string(),
            bytes,
            sha256: sha256.to_string(),
        }
    }

    #[test]
    fn apply_save_result_updates_state_and_preserves_consistency_on_error() {
        let mut state = MtrShellState::new(Ok(()));
        assert!(state.save_receipt.is_none());
        assert!(!state.is_step_completed(AppStep::Step9Save));

        // 初期状態での保存失敗時は save_receipt 未設定のままエラー状態になる。
        state.apply_save_result(Err(BusinessError {
            kind: BusinessErrorKind::SaveVerification,
            message: "安全な保存計画を作成できません".to_string(),
            detail: Some("hash mismatch".to_string()),
        }));
        assert!(state.save_receipt.is_none());
        assert!(!state.is_step_completed(AppStep::Step9Save));
        assert_eq!(
            state.status,
            AppStatus::SaveError {
                title: "安全な保存計画を作成できません".to_string(),
                detail: "hash mismatch".to_string(),
            }
        );

        // 保存成功時は save_receipt が確定し、Step9Save が完了になる。
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            4096,
            "abcdef0123456789",
        )));
        assert_eq!(
            state.save_receipt.as_ref().map(|r| r.output_path.as_str()),
            Some("/tmp/yamanote_converted.oud2")
        );
        assert_eq!(state.save_receipt.as_ref().map(|r| r.bytes), Some(4096));
        assert!(state.is_step_completed(AppStep::Step9Save));
        assert_eq!(
            state.status,
            AppStatus::SaveSuccess {
                output_path: "/tmp/yamanote_converted.oud2".to_string(),
                bytes: 4096,
            }
        );

        // 以降の保存失敗時はエラー状態になりつつ、既存の save_receipt と矛盾しない。
        state.apply_save_result(Err(BusinessError {
            kind: BusinessErrorKind::Io,
            message: "保存先へ書き込めません".to_string(),
            detail: None,
        }));
        assert_eq!(
            state.save_receipt.as_ref().map(|r| r.output_path.as_str()),
            Some("/tmp/yamanote_converted.oud2")
        );
        assert!(state.is_step_completed(AppStep::Step9Save));
        assert_eq!(
            state.status,
            AppStatus::SaveError {
                title: "保存先へ書き込めません".to_string(),
                detail: String::new(),
            }
        );
    }

    #[test]
    fn upstream_updates_clear_downstream_step5_save_receipt() {
        let mut state = MtrShellState::new(Ok(()));
        state.candidates = vec![
            "http://127.0.0.1:49182/".to_string(),
            "http://127.0.0.1:49183/".to_string(),
        ];
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("山手線", 30)])));
        state.apply_inspection_result(
            PathBuf::from("/tmp/yamanote.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 30)),
        );
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![
            dummy_candidate("cand-1", 0, 0, "PrimaryExact", true, 30),
            dummy_candidate("cand-2", 0, 1, "Partial", false, 20),
        ]));
        state.apply_preview_result(Ok(dummy_preview("preview-1", 30, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            2048,
            "sha-1",
        )));
        assert!(state.save_receipt.is_some());
        assert!(state.is_step_completed(AppStep::Step9Save));

        // Step 4 プレビュー再生成で save_receipt がクリアされる。
        state.apply_preview_result(Ok(dummy_preview("preview-2", 30, false, false, Vec::new())));
        assert!(state.save_receipt.is_none());
        assert!(!state.is_step_completed(AppStep::Step9Save));

        // Step 3 別候補への変更で save_receipt がクリアされる。
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            2048,
            "sha-2",
        )));
        assert!(state.save_receipt.is_some());
        assert!(state.select_candidate(CandidateId("cand-2".to_string())));
        assert!(state.save_receipt.is_none());

        // Step 3 候補再検索で save_receipt がクリアされる。
        state.apply_preview_result(Ok(dummy_preview("preview-3", 20, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            2048,
            "sha-3",
        )));
        assert!(state.save_receipt.is_some());
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-3",
            0,
            2,
            "PrimaryExact",
            true,
            30,
        )]));
        assert!(state.save_receipt.is_none());

        // Step 2 OuDia 更新で save_receipt がクリアされる。
        state.apply_preview_result(Ok(dummy_preview("preview-4", 30, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            2048,
            "sha-4",
        )));
        assert!(state.save_receipt.is_some());
        state.apply_inspection_result(
            PathBuf::from("/tmp/chuo.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("中央線"), 24)),
        );
        assert!(state.save_receipt.is_none());

        // Step 1 スナップショット変更で save_receipt がクリアされる。
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-4",
            0,
            0,
            "PrimaryExact",
            true,
            24,
        )]));
        state.apply_preview_result(Ok(dummy_preview("preview-5", 24, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/chuo_converted.oud2",
            2048,
            "sha-5",
        )));
        assert!(state.save_receipt.is_some());
        state.apply_snapshot_result(1, Ok(dummy_snapshot(vec![("京浜東北線", 35)])));
        assert!(state.save_receipt.is_none());
    }

    #[test]
    fn suggest_save_location_generates_expected_directory_and_filename() {
        assert_eq!(
            suggest_save_location(Some(Path::new("/tmp/routes/sample.oud"))),
            (
                PathBuf::from("/tmp/routes"),
                Some("sample_converted.oud".to_string()),
            )
        );
        assert_eq!(
            suggest_save_location(Some(Path::new("/tmp/routes/sample.oud2"))),
            (
                PathBuf::from("/tmp/routes"),
                Some("sample_converted.oud2".to_string()),
            )
        );
        assert_eq!(
            suggest_save_location(Some(Path::new("/tmp/routes/sample"))),
            (
                PathBuf::from("/tmp/routes"),
                Some("sample_converted".to_string()),
            )
        );
        assert_eq!(
            suggest_save_location(Some(Path::new("relative.oud2"))),
            (
                PathBuf::from("."),
                Some("relative_converted.oud2".to_string()),
            )
        );
        assert_eq!(suggest_save_location(None), (PathBuf::from("."), None));
    }

    #[test]
    fn status_notification_maps_step5_statuses() {
        let saving = AppStatus::Saving {
            path: "/tmp/out.oud2".to_string(),
        };
        assert!(saving.is_busy());
        assert!(saving.is_saving());
        assert_eq!(
            status_notification(&saving),
            (
                NotificationKind::Info,
                "保存中".to_string(),
                "/tmp/out.oud2 に検証付きで保存しています...".to_string(),
            )
        );

        let success = AppStatus::SaveSuccess {
            output_path: "/tmp/out.oud2".to_string(),
            bytes: 1234,
        };
        assert!(!success.is_busy());
        assert!(!success.is_saving());
        assert_eq!(
            status_notification(&success),
            (
                NotificationKind::Success,
                "保存完了".to_string(),
                "/tmp/out.oud2 に保存しました (1234 bytes)".to_string(),
            )
        );

        let err = AppStatus::SaveError {
            title: "安全な保存計画を作成できません".to_string(),
            detail: "expected hash mismatch".to_string(),
        };
        assert!(!err.is_busy());
        assert_eq!(
            status_notification(&err),
            (
                NotificationKind::Error,
                "安全な保存計画を作成できません".to_string(),
                "expected hash mismatch".to_string(),
            )
        );
    }

    #[test]
    fn app_step_index_round_trips_for_all_steps() {
        for (expected_idx, step) in AppStep::ALL.into_iter().enumerate() {
            assert_eq!(step.index(), expected_idx);
            assert_eq!(AppStep::from_index(expected_idx), Some(step));
        }
        assert_eq!(AppStep::from_index(9), None);
    }

    #[test]
    fn step_for_scroll_position_tracks_top_item_and_bottom_clamp() {
        assert_eq!(step_for_scroll_position(0, 0.0, 500.0), AppStep::Step1Mtr);
        assert_eq!(
            step_for_scroll_position(2, -240.0, 500.0),
            AppStep::Step3Route
        );
        assert_eq!(
            step_for_scroll_position(3, -498.0, 500.0),
            AppStep::Step9Save
        );
        // max_offset_height が 0（スクロール不要）のときは top_item を尊重する。
        assert_eq!(
            step_for_scroll_position(1, 0.0, 0.0),
            AppStep::Step2Dimension
        );
        assert_eq!(step_for_scroll_position(99, 0.0, 500.0), AppStep::Step1Mtr);
    }

    #[test]
    fn theme_preference_supports_dark_mode_toggle_and_os_sync() {
        assert_eq!(
            resolve_theme_kind(ThemePreference::System, true),
            CarbonThemeKind::Gray100
        );
        assert_eq!(
            resolve_theme_kind(ThemePreference::System, false),
            CarbonThemeKind::Gray10
        );
        assert_eq!(
            resolve_theme_kind(ThemePreference::Light, true),
            CarbonThemeKind::Gray10
        );
        assert_eq!(
            resolve_theme_kind(ThemePreference::Dark, false),
            CarbonThemeKind::Gray100
        );

        let mut state = MtrShellState::new(Ok(()));
        assert_eq!(state.theme_preference, ThemePreference::System);

        // OS に合わせるモードでは OS 側の変更に追従する。
        state.set_os_dark(false);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray10);
        assert_eq!(
            theme_badge_label(state.theme_preference, state.theme.kind),
            "OS 連動・ライト"
        );
        assert_eq!(
            dark_mode_button_label(state.theme.kind),
            "ダークモード: OFF"
        );

        state.set_os_dark(true);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray100);
        assert_eq!(
            theme_badge_label(state.theme_preference, state.theme.kind),
            "OS 連動・ダーク"
        );
        assert_eq!(dark_mode_button_label(state.theme.kind), "ダークモード: ON");

        // ダークモード ON/OFF を押すと手動モードに切り替わり、OS 変更に上書きされない。
        state.toggle_dark_mode();
        assert_eq!(state.theme_preference, ThemePreference::Light);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray10);
        assert_eq!(
            theme_badge_label(state.theme_preference, state.theme.kind),
            "ライト"
        );

        state.set_os_dark(true);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray10);

        state.toggle_dark_mode();
        assert_eq!(state.theme_preference, ThemePreference::Dark);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray100);
        assert_eq!(
            theme_badge_label(state.theme_preference, state.theme.kind),
            "ダーク"
        );

        // 「OS に合わせる」に戻すと現在の OS 設定を反映する。
        state.set_os_dark(false);
        state.set_theme_preference(ThemePreference::System);
        assert_eq!(state.theme.kind, CarbonThemeKind::Gray10);
    }

    #[allow(clippy::type_complexity)]
    fn dummy_detailed_snapshot(
        routes: Vec<(&str, &str, Vec<(&str, &str, i64, Option<i64>)>)>,
        api_current_time_millis: i64,
    ) -> SnapshotDto {
        use mtr_oudia_application::RouteStationDto;
        SnapshotDto {
            routes: routes
                .into_iter()
                .map(|(id, name, stations)| {
                    let station_count = stations.len();
                    let stations = stations
                        .into_iter()
                        .map(
                            |(station_name, platform_name, dwell_millis, run_millis_to_next)| {
                                RouteStationDto {
                                    station_name: station_name.to_string(),
                                    platform_name: platform_name.to_string(),
                                    dwell_millis,
                                    run_millis_to_next,
                                }
                            },
                        )
                        .collect();
                    RouteDto {
                        id: id.to_string(),
                        name: name.to_string(),
                        stations,
                        station_count,
                        total_run_millis: 120_000,
                        total_dwell_millis: 15_000,
                    }
                })
                .collect(),
            dimensions: Vec::new(),
            api_current_time_millis,
        }
    }

    #[test]
    fn snapshot_routes_changed_detects_route_and_station_differences() {
        let base = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線",
                vec![
                    ("東京", "1番線", 15_000, Some(120_000)),
                    ("神田", "2番線", 10_000, None),
                ],
            )],
            1_000,
        );

        // api_current_time_millis のみが異なる同一データは false
        let same_routes_later = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線",
                vec![
                    ("東京", "1番線", 15_000, Some(120_000)),
                    ("神田", "2番線", 10_000, None),
                ],
            )],
            99_999,
        );
        assert!(!snapshot_routes_changed(&base, &same_routes_later));

        // 路線数の変化で true
        let added_route = dummy_detailed_snapshot(
            vec![
                (
                    "r1",
                    "山手線",
                    vec![
                        ("東京", "1番線", 15_000, Some(120_000)),
                        ("神田", "2番線", 10_000, None),
                    ],
                ),
                ("r2", "京浜東北線", vec![("東京", "3番線", 10_000, None)]),
            ],
            2_000,
        );
        assert!(snapshot_routes_changed(&base, &added_route));

        // 路線名の変化で true
        let renamed_route = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線（内回り）",
                vec![
                    ("東京", "1番線", 15_000, Some(120_000)),
                    ("神田", "2番線", 10_000, None),
                ],
            )],
            2_000,
        );
        assert!(snapshot_routes_changed(&base, &renamed_route));

        // 駅構成（駅名・ホーム・駅数・時分）の変化で true
        let changed_station = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線",
                vec![
                    ("東京", "1番線", 15_000, Some(120_000)),
                    ("秋葉原", "2番線", 10_000, None),
                ],
            )],
            2_000,
        );
        assert!(snapshot_routes_changed(&base, &changed_station));

        let changed_station_count = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線",
                vec![
                    ("東京", "1番線", 15_000, Some(120_000)),
                    ("神田", "2番線", 10_000, Some(90_000)),
                    ("秋葉原", "1番線", 10_000, None),
                ],
            )],
            2_000,
        );
        assert!(snapshot_routes_changed(&base, &changed_station_count));
    }

    #[test]
    fn apply_refresh_snapshot_result_preserves_downstream_when_unchanged_and_clears_when_updated() {
        let mut state = MtrShellState::new(Ok(()));
        state.candidates = vec!["http://127.0.0.1:49182/".to_string()];
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        let initial_snapshot = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線",
                vec![
                    ("東京", "1", 10_000, Some(120_000)),
                    ("神田", "2", 10_000, None),
                ],
            )],
            1_000,
        );
        state.apply_snapshot_result(0, Ok(initial_snapshot));
        state.apply_inspection_result(
            PathBuf::from("/tmp/yamanote.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 30)),
        );
        assert!(state.select_route("r1".to_string()));
        assert!(state.select_diagram_index(Some(1)));
        assert!(state.select_train_type(Some(0)));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-1",
            1,
            0,
            "PrimaryExact",
            true,
            2,
        )]));
        state.apply_preview_result(Ok(dummy_preview("preview-1", 2, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            2048,
            "sha-1",
        )));

        // 1. 変化なし適用時は既存スナップショットおよび Step 3/4/5 の状態がすべて維持される
        state.apply_refresh_snapshot_result(0, Ok(RefreshSnapshotOutcome::Unchanged));
        assert_eq!(state.status, AppStatus::RefreshUnchanged);
        assert_eq!(
            state.snapshot.as_ref().map(|s| s.api_current_time_millis),
            Some(1_000)
        );
        assert_eq!(state.selected_route_id.as_deref(), Some("r1"));
        assert_eq!(state.selected_diagram_index, Some(1));
        assert_eq!(state.selected_train_type, Some(0));
        assert_eq!(state.route_candidates.len(), 1);
        assert_eq!(
            state.selected_candidate_id,
            Some(CandidateId("cand-1".to_string()))
        );
        assert!(state.preview.is_some());
        assert!(state.save_receipt.is_some());

        // 2. エラー時も既存スナップショットおよび Step 3/4/5 の状態は維持される
        state.apply_refresh_snapshot_result(
            0,
            Err(BusinessError {
                kind: BusinessErrorKind::Connection,
                message: "MTR API へ接続できません".to_string(),
                detail: None,
            }),
        );
        assert!(matches!(state.status, AppStatus::FetchError { .. }));
        assert_eq!(state.selected_route_id.as_deref(), Some("r1"));
        assert!(state.preview.is_some());
        assert!(state.save_receipt.is_some());

        // 3. 変化ありの更新時は snapshot を更新し、Step 3〜5 の下流状態をクリアする
        let updated_snapshot = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線（外回り）",
                vec![
                    ("東京", "1", 10_000, Some(120_000)),
                    ("神田", "2", 10_000, Some(90_000)),
                    ("秋葉原", "1", 10_000, None),
                ],
            )],
            32_000,
        );
        state.apply_refresh_snapshot_result(
            0,
            Ok(RefreshSnapshotOutcome::Updated(updated_snapshot)),
        );
        assert_eq!(
            state.status,
            AppStatus::RefreshUpdated {
                route_count: 1,
                stop_count: 3,
            }
        );
        assert_eq!(
            state.snapshot.as_ref().map(|s| s.routes[0].name.as_str()),
            Some("山手線（外回り）")
        );
        assert!(state.selected_route_id.is_none());
        assert!(state.route_candidates.is_empty());
        assert!(state.selected_candidate_id.is_none());
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());
        assert_eq!(state.selected_diagram_index, Some(1));
        assert_eq!(state.selected_train_type, Some(0));
    }

    #[test]
    fn status_notification_and_busy_cover_refresh_statuses() {
        let refreshing = AppStatus::RefreshingCache {
            endpoint: "http://127.0.0.1:49182/".to_string(),
            dimension: 0,
        };
        assert!(refreshing.is_busy());
        assert!(refreshing.is_refreshing());
        assert_eq!(refresh_button_label(true), "キャッシュ待機中...");
        assert_eq!(refresh_button_label(false), "キャッシュ待機して再取得");
        let notif_refreshing = status_notification(&refreshing);
        assert_eq!(notif_refreshing.0, NotificationKind::Info);
        assert_eq!(notif_refreshing.1, "キャッシュ待機中");
        assert!(notif_refreshing.2.contains("最大 30 秒"));

        let updated = AppStatus::RefreshUpdated {
            route_count: 2,
            stop_count: 18,
        };
        assert!(!updated.is_busy());
        assert!(!updated.is_refreshing());
        assert_eq!(
            status_notification(&updated),
            (
                NotificationKind::Success,
                "更新完了".to_string(),
                "駅・路線データの変化を検出し、2 路線 / 18 駅に更新しました".to_string(),
            )
        );

        let unchanged = AppStatus::RefreshUnchanged;
        assert!(!unchanged.is_busy());
        assert!(!unchanged.is_refreshing());
        let notif_unchanged = status_notification(&unchanged);
        assert_eq!(notif_unchanged.0, NotificationKind::Info);
        assert_eq!(notif_unchanged.1, "変化なし（キャッシュ未更新）");
    }

    #[test]
    fn normalize_train_number_input_trims_and_handles_empty() {
        assert_eq!(normalize_train_number_input(""), None);
        assert_eq!(normalize_train_number_input("   \t\n "), None);
        assert_eq!(
            normalize_train_number_input("101M"),
            Some("101M".to_string())
        );
        assert_eq!(
            normalize_train_number_input("  101M \t"),
            Some("101M".to_string())
        );
    }

    fn mapping_pairs(mappings: Option<&[StationMappingDto]>) -> Vec<(usize, usize)> {
        mappings
            .unwrap_or(&[])
            .iter()
            .map(|m| (m.mtr_station_index, m.oudia_station_slot))
            .collect()
    }

    #[test]
    fn manual_station_mapping_updates_resets_and_clears_downstream() {
        let mut state = MtrShellState::new(Ok(()));
        // 候補未選択時は編集・リセットとも無効
        assert!(!state.set_manual_station_slot(0, 1));
        assert!(!state.reset_manual_station_mappings());
        assert!(state.manual_station_mappings.is_none());

        state.apply_snapshot_result(
            0,
            Ok(dummy_detailed_snapshot(
                vec![(
                    "r1",
                    "山手線",
                    vec![
                        ("東京", "1", 10_000, Some(120_000)),
                        ("神田", "2", 10_000, None),
                    ],
                )],
                1_000,
            )),
        );
        state.apply_inspection_result(
            PathBuf::from("/tmp/yamanote.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 3)),
        );
        assert!(state.select_route("r1".to_string()));
        state.apply_candidates_result(Ok(vec![
            dummy_candidate("cand-1", 0, 0, "PrimaryExact", true, 2),
            dummy_candidate("cand-2", 0, 1, "manual", false, 0),
        ]));
        assert!(state.manual_station_mappings.is_none());
        assert_eq!(
            mapping_pairs(state.effective_station_mappings()),
            vec![(0, 0), (1, 1)]
        );

        // Step 4 / Step 5 完了状態を構築
        state.apply_preview_result(Ok(dummy_preview("preview-1", 2, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            1024,
            "sha-1",
        )));

        // 別スロットを追加すると 1 対多で手動マッピングが保持され、Step 4/5 がクリアされる
        assert!(state.set_manual_station_slot(0, 2));
        assert_eq!(
            mapping_pairs(state.manual_station_mappings.as_deref()),
            vec![(0, 0), (0, 2), (1, 1)]
        );
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());

        // 割当済みスロットを再指定するとトグル解除される
        assert!(state.set_manual_station_slot(0, 0));
        assert_eq!(
            mapping_pairs(state.manual_station_mappings.as_deref()),
            vec![(0, 2), (1, 1)]
        );
        assert_eq!(
            mapping_pairs(state.effective_station_mappings()),
            vec![(0, 2), (1, 1)]
        );

        // Step 4/5 を再度埋めた後、「自動マッピングに戻す」で手動編集と下流がクリアされる
        state.apply_preview_result(Ok(dummy_preview("preview-2", 2, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt(
            "/tmp/yamanote_converted.oud2",
            1024,
            "sha-2",
        )));
        assert!(state.reset_manual_station_mappings());
        assert!(state.manual_station_mappings.is_none());
        assert_eq!(
            mapping_pairs(state.effective_station_mappings()),
            vec![(0, 0), (1, 1)]
        );
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());
        assert!(!state.reset_manual_station_mappings());

        // manual_only 候補（初期マッピング空）への手動割当も機能する
        assert!(state.select_candidate(CandidateId("cand-2".to_string())));
        assert!(mapping_pairs(state.effective_station_mappings()).is_empty());
        assert!(state.set_manual_station_slot(1, 2));
        assert_eq!(
            mapping_pairs(state.manual_station_mappings.as_deref()),
            vec![(1, 2)]
        );
    }

    #[test]
    fn manual_station_mapping_clears_on_candidate_and_upstream_changes() {
        let mut state = MtrShellState::new(Ok(()));
        state.candidates = vec![
            "http://127.0.0.1:49182/".to_string(),
            "http://127.0.0.1:49183/".to_string(),
        ];
        assert!(state.select_endpoint("http://127.0.0.1:49182/".to_string()));
        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("山手線", 2), ("中央線", 2)])));
        state.apply_inspection_result(
            PathBuf::from("/tmp/yamanote.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("山手線"), 3)),
        );
        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![
            dummy_candidate("cand-1", 0, 0, "PrimaryExact", true, 2),
            dummy_candidate("cand-2", 0, 1, "Partial", false, 2),
        ]));

        // 1. 同一候補再選択は維持、別候補選択でクリア
        assert!(state.set_manual_station_slot(0, 2));
        assert!(state.select_candidate(CandidateId("cand-1".to_string())));
        assert!(state.manual_station_mappings.is_some());
        assert!(state.select_candidate(CandidateId("cand-2".to_string())));
        assert!(state.manual_station_mappings.is_none());

        // 2. 候補再検索でクリア
        assert!(state.set_manual_station_slot(0, 2));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-3",
            0,
            2,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(state.manual_station_mappings.is_none());

        // 3. 路線・ダイヤ・種別変更でクリア
        assert!(state.set_manual_station_slot(0, 2));
        assert!(state.select_diagram_index(Some(1)));
        assert!(state.manual_station_mappings.is_none());

        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-4",
            1,
            0,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(state.set_manual_station_slot(0, 2));
        assert!(state.select_train_type(Some(1)));
        assert!(state.manual_station_mappings.is_none());

        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-5",
            1,
            1,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(state.set_manual_station_slot(0, 2));
        assert!(state.select_route("route-1".to_string()));
        assert!(state.manual_station_mappings.is_none());

        // 4. Step 2 OuDia 再解析・Step 1 スナップショット更新・接続先変更でクリア
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-6",
            1,
            2,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(state.set_manual_station_slot(0, 2));
        state.apply_inspection_result(
            PathBuf::from("/tmp/chuo.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.04", Some("中央線"), 2)),
        );
        assert!(state.manual_station_mappings.is_none());

        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-7",
            0,
            0,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(state.set_manual_station_slot(0, 2));
        state.apply_snapshot_result(1, Ok(dummy_snapshot(vec![("京浜東北線", 2)])));
        assert!(state.manual_station_mappings.is_none());

        assert!(state.select_route("route-0".to_string()));
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-8",
            0,
            0,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(state.set_manual_station_slot(0, 2));
        assert!(state.select_endpoint("http://127.0.0.1:49183/".to_string()));
        assert!(state.manual_station_mappings.is_none());
    }

    #[test]
    fn station_mapping_issues_detects_missing_and_duplicate_slots() {
        let snapshot = dummy_detailed_snapshot(
            vec![(
                "r1",
                "山手線",
                vec![
                    ("東京", "1", 10_000, Some(120_000)),
                    ("神田", "2", 10_000, None),
                ],
            )],
            1_000,
        );
        let route = &snapshot.routes[0];
        let template = TemplateDto {
            diagram_index: 0,
            direction: "kudari".to_string(),
            train_index: 0,
            train_type_index: Some(0),
            active_station_slots: vec![
                StationSlotDto {
                    index: 0,
                    name: "東京".to_string(),
                    handling_code: Some(1),
                    previous_name: None,
                    next_name: Some("神田".to_string()),
                },
                StationSlotDto {
                    index: 1,
                    name: "神田".to_string(),
                    handling_code: Some(1),
                    previous_name: Some("東京".to_string()),
                    next_name: None,
                },
            ],
            route_station_slots: Vec::new(),
        };

        let valid = vec![
            StationMappingDto {
                mtr_station_index: 0,
                oudia_station_slot: 0,
            },
            StationMappingDto {
                mtr_station_index: 1,
                oudia_station_slot: 1,
            },
        ];
        assert!(station_mapping_issues(route, &template, &valid).is_empty());

        let invalid = vec![
            StationMappingDto {
                mtr_station_index: 0,
                oudia_station_slot: 0,
            },
            StationMappingDto {
                mtr_station_index: 1,
                oudia_station_slot: 0,
            },
        ];
        let issues = station_mapping_issues(route, &template, &invalid);
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().any(|issue| issue.contains("未割当")));
        assert!(issues.iter().any(|issue| issue.contains("重複割当")));
    }

    fn dummy_outbound_status(valid: bool, source: OutboundRuntimeSource) -> OutboundStatusDto {
        use mtr_oudia_application::OutboundRuntimeSetting;
        use mtr_oudia_domain::OutboundRuntime;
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

    #[test]
    fn operation_policy_and_generate_outbound_toggle_clear_downstream() {
        let mut state = MtrShellState::new(Ok(()));
        assert_eq!(state.operation_policy, OperationPolicy::Preserve);
        assert!(!state.generate_outbound);

        state.apply_preview_result(Ok(dummy_preview("preview-1", 3, false, true, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt("/tmp/out.oud2", 1024, "sha-initial")));

        // 同一 OperationPolicy の再選択は no-op として下流を保持する。
        assert!(!state.set_operation_policy(OperationPolicy::Preserve));
        assert!(state.preview.is_some());
        assert!(state.save_receipt.is_some());

        // OperationPolicy を切り替えると Step 4 プレビューと Step 5 save_receipt がクリアされる。
        assert!(state.set_operation_policy(OperationPolicy::RemoveTargetTrain));
        assert_eq!(state.operation_policy, OperationPolicy::RemoveTargetTrain);
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());

        // 再度プレビュー・保存済み状態を作り、generate_outbound のトグルを検証する。
        state.apply_preview_result(Ok(dummy_preview("preview-2", 3, false, true, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt("/tmp/out.oud2", 1024, "sha-2")));

        // 同一値の指定は no-op。
        assert!(!state.set_generate_outbound(false));
        assert!(state.preview.is_some());
        assert!(state.save_receipt.is_some());

        // generate_outbound を ON にすると下流がクリアされる。
        assert!(state.toggle_generate_outbound());
        assert!(state.generate_outbound);
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());

        // 再びプレビュー・保存済み状態を作って OFF にしても下流がクリアされる。
        state.apply_preview_result(Ok(dummy_preview("preview-3", 3, false, true, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt("/tmp/out.oud2", 1024, "sha-3")));
        assert!(state.toggle_generate_outbound());
        assert!(!state.generate_outbound);
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());
    }

    #[test]
    fn apply_outbound_result_updates_state_clears_downstream_and_maps_notifications() {
        let mut state = MtrShellState::new(Ok(()));
        state.apply_preview_result(Ok(dummy_preview("preview-1", 3, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt("/tmp/out.oud2", 512, "sha-1")));
        assert!(state.set_generate_outbound(true));
        state.apply_preview_result(Ok(dummy_preview("preview-2", 3, false, false, Vec::new())));
        state.apply_save_result(Ok(dummy_save_receipt("/tmp/out.oud2", 512, "sha-2")));

        // 1. 計測中の通知変換と busy 判定
        let measuring = AppStatus::MeasuringOutbound;
        assert!(measuring.is_busy());
        assert!(measuring.is_measuring_outbound());
        let notif_measuring = status_notification(&measuring);
        assert_eq!(notif_measuring.0, NotificationKind::Info);
        assert_eq!(notif_measuring.1, "出庫時分を計測中");

        // 2. 有効な出庫計測結果の適用で preview / save_receipt がクリアされ、Success 通知になる。
        state.apply_outbound_result(
            Ok(dummy_outbound_status(true, OutboundRuntimeSource::Measured)),
            false,
        );
        assert!(state.outbound_status.as_ref().is_some_and(|s| s.valid));
        assert!(state.preview.is_none());
        assert!(state.save_receipt.is_none());
        assert!(state.generate_outbound);
        assert!(!state.status.is_busy());
        let notif_measured = status_notification(&state.status);
        assert_eq!(notif_measured.0, NotificationKind::Success);
        assert_eq!(notif_measured.1, "出庫時分を計測しました");
        assert!(notif_measured.2.contains("15秒（0分15秒）"));

        // 3. invalid な結果（構成不一致など）の適用時は generate_outbound を自動で OFF にし Warning 通知になる。
        state.apply_outbound_result(
            Ok(dummy_outbound_status(false, OutboundRuntimeSource::Manual)),
            true,
        );
        assert!(!state.generate_outbound);
        let notif_warning = status_notification(&state.status);
        assert_eq!(notif_warning.0, NotificationKind::Warning);
        assert_eq!(notif_warning.1, "出庫時分を保存しました（要確認）");

        // 4. 計測エラー時は既存の outbound_status を維持しつつ Error 通知になる。
        state.apply_outbound_result(
            Err(BusinessError {
                kind: BusinessErrorKind::Validation,
                message: "車庫発はHH:mm:ssで入力してください".to_string(),
                detail: Some("bad clock".to_string()),
            }),
            false,
        );
        assert!(state.outbound_status.is_some());
        assert_eq!(
            status_notification(&state.status),
            (
                NotificationKind::Error,
                "車庫発はHH:mm:ssで入力してください".to_string(),
                "bad clock".to_string(),
            )
        );
    }

    #[test]
    fn precision_train_number_and_policy_helpers_work() {
        assert_eq!(
            operation_policy_from_choice("preserve"),
            Some(OperationPolicy::Preserve)
        );
        assert_eq!(
            operation_policy_from_choice("remove_target_train"),
            Some(OperationPolicy::RemoveTargetTrain)
        );
        assert_eq!(operation_policy_from_choice("unknown"), None);
        assert_eq!(
            operation_policy_label(OperationPolicy::Preserve),
            "元のまま保持 (Preserve)"
        );
        assert_eq!(
            operation_policy_label(OperationPolicy::RemoveTargetTrain),
            "対象列車から削除 (RemoveTargetTrain)"
        );

        assert_eq!(parse_manual_outbound_seconds("13.5").unwrap(), 13.5);
        assert_eq!(parse_manual_outbound_seconds(" 0 ").unwrap(), 0.0);
        assert!(parse_manual_outbound_seconds("").is_err());
        assert!(parse_manual_outbound_seconds("-1").is_err());
        assert!(parse_manual_outbound_seconds("NaN").is_err());
        assert!(parse_manual_outbound_seconds("abc").is_err());

        assert_eq!(normalize_utc_offset_input(""), "+09:00");
        assert_eq!(normalize_utc_offset_input("  "), "+09:00");
        assert_eq!(normalize_utc_offset_input(" +00:00 "), "+00:00");
        assert_eq!(
            outbound_source_label(OutboundRuntimeSource::Measured),
            "API 計測"
        );
        assert_eq!(
            outbound_source_label(OutboundRuntimeSource::Manual),
            "手動入力"
        );

        let mut state = MtrShellState::new(Ok(()));
        state.apply_candidates_result_with_train_number(
            Some("001M".to_string()),
            Ok(vec![dummy_candidate(
                "cand-1",
                0,
                0,
                "PrimaryExact",
                true,
                2,
            )]),
        );
        assert_eq!(state.searched_train_number.as_deref(), Some("001M"));
        state.clear_candidate_selection();
        assert!(state.searched_train_number.is_none());
    }

    #[test]
    fn request_generation_guards_drop_stale_detection_snapshot_and_inspection_results() {
        let mut state = MtrShellState::new(Ok(()));

        let stale_detect = state.next_detect_request();
        let current_detect = state.next_detect_request();
        assert!(!state.apply_detection_result_if_current(
            stale_detect,
            Ok(vec![EndpointDto {
                url: "http://127.0.0.1:49182/".to_string(),
            }]),
        ));
        assert!(state.selected_endpoint.is_none());
        assert!(state.apply_detection_result_if_current(
            current_detect,
            Ok(vec![EndpointDto {
                url: "http://127.0.0.1:49183/".to_string(),
            }]),
        ));
        assert_eq!(
            state.selected_endpoint.as_deref(),
            Some("http://127.0.0.1:49183/")
        );

        let stale_snapshot = state.next_snapshot_request();
        let current_snapshot = state.next_snapshot_request();
        assert!(!state.apply_snapshot_result_if_current(
            stale_snapshot,
            0,
            Ok(dummy_snapshot(vec![("古い路線", 5)])),
        ));
        assert!(state.snapshot.is_none());
        assert!(state.apply_snapshot_result_if_current(
            current_snapshot,
            2,
            Ok(dummy_snapshot(vec![("新しい路線", 7)])),
        ));
        assert_eq!(state.dimension, 2);
        assert_eq!(
            state.snapshot.as_ref().unwrap().routes[0].name,
            "新しい路線"
        );

        let stale_refresh = state.next_snapshot_request();
        let current_refresh = state.next_snapshot_request();
        assert!(!state.apply_refresh_snapshot_result_if_current(
            stale_refresh,
            0,
            Ok(RefreshSnapshotOutcome::Unchanged),
        ));
        assert_ne!(state.status, AppStatus::RefreshUnchanged);
        assert!(state.apply_refresh_snapshot_result_if_current(
            current_refresh,
            2,
            Ok(RefreshSnapshotOutcome::Unchanged),
        ));
        assert_eq!(state.status, AppStatus::RefreshUnchanged);

        let stale_inspect = state.next_inspection_request();
        let current_inspect = state.next_inspection_request();
        assert!(!state.apply_inspection_result_if_current(
            stale_inspect,
            PathBuf::from("/tmp/old.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.16", Some("古い線"), 2)),
        ));
        assert!(state.inspection.is_none());
        assert!(state.apply_inspection_result_if_current(
            current_inspect,
            PathBuf::from("/tmp/new.oud2"),
            Ok(dummy_inspection("OuDiaSecond.1.16", Some("新しい線"), 4)),
        ));
        assert_eq!(state.oudia_path, Some(PathBuf::from("/tmp/new.oud2")));
        assert_eq!(state.last_oudia_path, Some(PathBuf::from("/tmp/new.oud2")));
        assert_eq!(state.inspection.as_ref().unwrap().station_count, 4);
    }

    #[test]
    fn startup_settings_apply_reflects_endpoint_and_last_oudia_path_once() {
        let mut state = MtrShellState::new(Ok(()));
        let generation = state.next_startup_settings_request();
        assert!(state.apply_startup_settings_if_current(
            generation,
            StartupSettings {
                last_endpoint: Some(" http://127.0.0.1:49182/ ".to_string()),
                last_oudia_path: Some(PathBuf::from("/tmp/previous.oud2")),
                diagnostics: Vec::new(),
            },
        ));
        assert_eq!(
            state.selected_endpoint.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(
            state.last_oudia_path,
            Some(PathBuf::from("/tmp/previous.oud2"))
        );
        assert_eq!(state.oudia_path, Some(PathBuf::from("/tmp/previous.oud2")));
        assert_eq!(state.status, AppStatus::Idle);

        // ユーザー操作などで世代が進んだ後は古い起動時設定を適用しない。
        state.invalidate_startup_settings();
        assert!(!state.apply_startup_settings_if_current(
            generation,
            StartupSettings {
                last_endpoint: Some("http://127.0.0.1:49199/".to_string()),
                last_oudia_path: Some(PathBuf::from("/tmp/stale.oud2")),
                diagnostics: Vec::new(),
            },
        ));
        assert_eq!(
            state.selected_endpoint.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(
            state.last_oudia_path,
            Some(PathBuf::from("/tmp/previous.oud2"))
        );
    }

    #[test]
    fn applying_empty_endpoint_clears_selection_snapshot_and_invalidates_requests() {
        let mut state = MtrShellState::new(Ok(()));
        state.selected_endpoint = Some("http://127.0.0.1:49182/".to_string());
        state.apply_snapshot_result(0, Ok(dummy_snapshot(vec![("山手線", 30)])));
        let generation = state.snapshot_generation;
        state.apply_selected_endpoint(String::new());
        assert!(state.selected_endpoint.is_none());
        assert!(state.snapshot.is_none());
        assert_eq!(state.dimension, 0);
        assert!(state.snapshot_generation > generation);
    }

    #[test]
    fn step3_and_step4_generation_guards_drop_stale_results() {
        let mut state = MtrShellState::new(Ok(()));

        // 候補検索: 最新世代のみ採用し、古い結果は課金状態も含めて無視する。
        let stale_candidates = state.next_candidates_request();
        let current_candidates = state.next_candidates_request();
        assert!(!state.apply_candidates_result_with_train_number_if_current(
            stale_candidates,
            Some("OLD".to_string()),
            Ok(vec![dummy_candidate(
                "stale",
                0,
                0,
                "PrimaryExact",
                true,
                1,
            )]),
        ));
        assert!(state.route_candidates.is_empty());
        assert!(state.searched_train_number.is_none());
        assert!(state.apply_candidates_result_with_train_number_if_current(
            current_candidates,
            Some("001M".to_string()),
            Ok(vec![dummy_candidate(
                "current",
                0,
                1,
                "PrimaryExact",
                true,
                2,
            )]),
        ));
        assert_eq!(state.route_candidates.len(), 1);
        assert_eq!(
            state.selected_candidate_id,
            Some(CandidateId("current".to_string()))
        );
        assert_eq!(state.searched_train_number.as_deref(), Some("001M"));

        // 往路ステータス取得: 古い状態は適用しない。
        let stale_status = state.next_outbound_status_request();
        let current_status = state.next_outbound_status_request();
        assert!(!state.apply_outbound_status_loaded_if_current(
            stale_status,
            Ok(dummy_outbound_status(
                false,
                OutboundRuntimeSource::Measured
            )),
            true,
        ));
        assert!(state.outbound_status.is_none());
        assert!(state.apply_outbound_status_loaded_if_current(
            current_status,
            Ok(dummy_outbound_status(true, OutboundRuntimeSource::Measured)),
            true,
        ));
        assert!(state.outbound_status.as_ref().is_some_and(|s| s.valid));

        // 往路自動計測: 古い結果やエラーは状態を書き換えない。
        let stale_measure = state.next_outbound_measure_request();
        let current_measure = state.next_outbound_measure_request();
        assert!(!state.apply_outbound_measure_result_if_current(
            stale_measure,
            Err(BusinessError {
                kind: BusinessErrorKind::Connection,
                message: "古い計測エラー".to_string(),
                detail: None,
            }),
        ));
        assert!(state.outbound_status.as_ref().is_some_and(|s| s.valid));
        assert_eq!(
            state.status,
            AppStatus::CandidatesFound {
                count: 1,
                auto_selected: true,
            }
        );
        assert!(state.apply_outbound_measure_result_if_current(
            current_measure,
            Ok(dummy_outbound_status(true, OutboundRuntimeSource::Measured)),
        ));
        assert_eq!(
            status_notification(&state.status).1,
            "出庫時分を計測しました"
        );

        // 手動保存: 古い結果は無視し、最新結果のみ通知と状態へ反映する。
        let stale_manual = state.next_outbound_manual_request();
        let current_manual = state.next_outbound_manual_request();
        assert!(!state.apply_manual_outbound_saved_if_current(
            stale_manual,
            Err(BusinessError {
                kind: BusinessErrorKind::Validation,
                message: "古い手動保存エラー".to_string(),
                detail: None,
            }),
        ));
        assert!(!matches!(state.status, AppStatus::OutboundError { .. }));
        assert!(state.apply_manual_outbound_saved_if_current(
            current_manual,
            Ok(dummy_outbound_status(true, OutboundRuntimeSource::Manual)),
        ));
        assert_eq!(
            status_notification(&state.status).1,
            "出庫時分を手動保存しました"
        );

        // プレビュー生成: 古い結果は採用しない。
        let stale_preview = state.next_preview_request();
        let current_preview = state.next_preview_request();
        assert!(!state.apply_preview_result_if_current(
            stale_preview,
            Ok(dummy_preview("preview-stale", 1, false, false, Vec::new())),
        ));
        assert!(state.preview.is_none());
        assert!(state.apply_preview_result_if_current(
            current_preview,
            Ok(dummy_preview(
                "preview-current",
                2,
                false,
                false,
                Vec::new()
            )),
        ));
        assert_eq!(
            state.preview.as_ref().map(|preview| preview.id.0.as_str()),
            Some("preview-current")
        );
    }

    #[test]
    fn route_and_selection_changes_invalidate_in_flight_generations() {
        let mut state = MtrShellState::new(Ok(()));
        state.selected_route_id = Some("route-0".to_string());
        let candidates = state.next_candidates_request();
        let preview = state.next_preview_request();
        let status = state.next_outbound_status_request();
        let measure = state.next_outbound_measure_request();
        let manual = state.next_outbound_manual_request();

        assert!(state.select_route("route-1".to_string()));
        assert!(!state.is_current_candidates_request(candidates));
        assert!(!state.is_current_preview_request(preview));
        assert!(!state.is_current_outbound_status_request(status));
        assert!(!state.is_current_outbound_measure_request(measure));
        assert!(!state.is_current_outbound_manual_request(manual));

        let preview_after_candidate = state.next_preview_request();
        state.apply_candidates_result(Ok(vec![dummy_candidate(
            "cand-1",
            0,
            0,
            "PrimaryExact",
            true,
            2,
        )]));
        assert!(!state.is_current_preview_request(preview_after_candidate));

        let preview_after_policy = state.next_preview_request();
        assert!(state.set_operation_policy(OperationPolicy::RemoveTargetTrain));
        assert!(!state.is_current_preview_request(preview_after_policy));
    }
}
