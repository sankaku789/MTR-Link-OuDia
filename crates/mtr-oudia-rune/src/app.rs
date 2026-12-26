//! Rune application shell: header, sidebar, notification banner and five-step panels.

use std::cell::Cell;

use futures::channel::oneshot;
use mtr_oudia_application::SessionId;
use rune::{
    AppSpec, Color, Cursor, Cx, El, ScrollSpec, TextEdit, TextStyle, Tx, Waker, col, row, text,
};

use crate::{
    async_bridge::AsyncTaskQueue,
    backend::AppBackend,
    carbon::{ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, TagKind, TileLayer},
    components::{carbon_button, carbon_inline_notification, carbon_tag, carbon_tile, info_row},
    state::{
        AppStep, MtrShellState, ThemePreference, dark_mode_button_label, operation_policy_label,
        resolve_theme_kind, status_notification, theme_badge_label,
    },
};

const SIDEBAR_WIDTH: f32 = 220.0;

pub struct AppState {
    pub shell: MtrShellState,
    pub backend: Option<AppBackend>,
    pub session_id: Option<SessionId>,
    pub updates: AsyncTaskQueue,
    pub endpoint_input: TextEdit,
    pub train_number_input: TextEdit,
    pub step4_train_number_input: TextEdit,
    pub depot_clock_input: TextEdit,
    pub utc_offset_input: TextEdit,
    pub manual_outbound_seconds_input: TextEdit,
    pub synced_endpoint: Option<String>,
    pub last_endpoint_input: String,
    last_env_dark: Cell<bool>,
    pending_env_dark: Cell<Option<bool>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::from_shell(MtrShellState::new(Ok(())))
    }
}

impl AppState {
    fn from_shell(shell: MtrShellState) -> Self {
        let endpoint_text = shell.selected_endpoint.clone().unwrap_or_default();
        Self {
            synced_endpoint: shell.selected_endpoint.clone(),
            last_endpoint_input: endpoint_text.clone(),
            last_env_dark: Cell::new(shell.os_dark),
            pending_env_dark: Cell::new(None),
            endpoint_input: TextEdit::new(endpoint_text),
            train_number_input: TextEdit::new(String::new()),
            step4_train_number_input: TextEdit::new(String::new()),
            depot_clock_input: TextEdit::new(String::new()),
            utc_offset_input: TextEdit::new(String::new()),
            manual_outbound_seconds_input: TextEdit::new(String::new()),
            shell,
            backend: None,
            session_id: None,
            updates: AsyncTaskQueue::new(),
        }
    }

    pub fn init() -> Self {
        match AppBackend::new() {
            Ok(backend) => Self::from_backend(backend),
            Err(error) => Self::from_shell(MtrShellState::new(Err(error))),
        }
    }

    pub(crate) fn from_backend(backend: AppBackend) -> Self {
        let session_id = backend.create_session();
        let mut state = Self::from_shell(MtrShellState::new(Ok(())));
        state.backend = Some(backend);
        state.session_id = Some(session_id);
        state.start_initial_settings_load();
        state
    }

    fn start_initial_settings_load(&mut self) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let generation = self.shell.next_startup_settings_request();
        let rx = backend.load_startup_settings();
        self.updates.spawn_oneshot(rx, move |shell, outcome| {
            if let Ok(Ok(settings)) = outcome {
                shell.apply_startup_settings_if_current(generation, settings);
            }
        });
    }

    /// 入力欄の現在値を shell の選択接続先へ反映し、変化があれば true を返す。
    pub fn commit_endpoint_input(&mut self) -> bool {
        self.last_endpoint_input = self.endpoint_input.text.clone();
        let trimmed = self.endpoint_input.text.trim().to_string();
        let changed = if trimmed.is_empty() {
            if self.shell.selected_endpoint.is_some() {
                self.shell.apply_selected_endpoint(String::new());
                true
            } else {
                false
            }
        } else if self.shell.selected_endpoint.as_deref() != Some(trimmed.as_str()) {
            self.shell.apply_selected_endpoint(trimmed);
            true
        } else {
            false
        };
        self.synced_endpoint = self.shell.selected_endpoint.clone();
        changed
    }

    fn sync_endpoint_input(&mut self) -> bool {
        let mut changed = false;
        let shell_endpoint = self.shell.selected_endpoint.clone();
        if self.synced_endpoint != shell_endpoint {
            let text_value = shell_endpoint.clone().unwrap_or_default();
            if self.endpoint_input.text != text_value {
                self.endpoint_input.replace_text(text_value.clone());
                changed = true;
            }
            self.last_endpoint_input = text_value;
            self.synced_endpoint = shell_endpoint;
        } else if self.endpoint_input.text != self.last_endpoint_input {
            self.last_endpoint_input = self.endpoint_input.text.clone();
            let trimmed = self.endpoint_input.text.trim().to_string();
            let differs = if trimmed.is_empty() {
                self.shell.selected_endpoint.is_some()
            } else {
                self.shell.selected_endpoint.as_deref() != Some(trimmed.as_str())
            };
            if differs {
                self.shell.apply_selected_endpoint(trimmed);
                changed = true;
            }
            self.synced_endpoint = self.shell.selected_endpoint.clone();
        }
        changed
    }

    pub fn backend_handle(&self) -> Option<(&AppBackend, SessionId)> {
        self.backend.as_ref().zip(self.session_id.clone())
    }

    pub fn spawn_backend_result<T, F>(&self, rx: oneshot::Receiver<T>, apply: F)
    where
        T: Send + 'static,
        F: FnOnce(&mut MtrShellState, Result<T, oneshot::Canceled>) + Send + 'static,
    {
        self.updates.spawn_oneshot(rx, apply);
    }

    pub fn dispatch_backend<T>(
        &self,
        request: impl FnOnce(&AppBackend, SessionId) -> oneshot::Receiver<T>,
        apply: impl FnOnce(&mut MtrShellState, Result<T, oneshot::Canceled>) + Send + 'static,
    ) -> bool
    where
        T: Send + 'static,
    {
        let Some((backend, session_id)) = self.backend_handle() else {
            return false;
        };
        let rx = request(backend, session_id);
        self.updates.spawn_oneshot(rx, apply);
        true
    }
}

pub fn setup(state: &mut AppState, waker: Waker) {
    state.updates.set_waker(waker);
}

pub fn poll(state: &mut AppState, _seconds: f64, tx: &mut Tx) -> bool {
    let mut changed = state.updates.drain_into(&mut state.shell);
    if let Some(os_dark) = state.pending_env_dark.take()
        && state.shell.os_dark != os_dark
    {
        state.shell.set_os_dark(os_dark);
        changed = true;
    }
    changed |= state.sync_endpoint_input();
    if changed {
        tx.instant();
    }
    changed
}

pub(crate) fn carbon_text_style(font_size: f32, line_height: f32, weight: f32) -> TextStyle {
    TextStyle::new(font_size, weight).lh(line_height)
}

fn header(state: &AppState, theme: &CarbonTheme) -> El {
    let colors = &theme.colors;
    let shell = &state.shell;
    let title_style = carbon_text_style(
        CarbonTypography::HEADING_03.font_size,
        CarbonTypography::HEADING_03.line_height,
        600.0,
    );
    let toggle_kind = if shell.theme_preference == ThemePreference::System {
        ButtonKind::Ghost
    } else {
        ButtonKind::Secondary
    };
    let follow_kind = if shell.theme_preference == ThemePreference::System {
        ButtonKind::Secondary
    } else {
        ButtonKind::Ghost
    };

    row()
        .key("header")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_04)
        .px(CarbonSpacing::SP_05)
        .py(CarbonSpacing::SP_03)
        .center_y()
        .justify_between()
        .fill(colors.layer_01)
        .border_sides([0.0, 0.0, 1.0, 0.0], colors.border_subtle)
        .child(
            row()
                .key("header-title-group")
                .min_w(0.0)
                .gap(CarbonSpacing::SP_03)
                .center_y()
                .child(
                    text("MTR-Link-OuDia")
                        .key("app-title")
                        .role("heading")
                        .font(title_style)
                        .color(colors.text_primary)
                        .nowrap(),
                )
                .child(carbon_tag(
                    "theme-badge",
                    theme_badge_label(shell.theme_preference, theme.kind),
                    TagKind::CoolGray,
                    theme,
                )),
        )
        .child(
            row()
                .key("theme-controls")
                .gap(CarbonSpacing::SP_02)
                .center_y()
                .child(carbon_button(
                    "toggle-dark-mode",
                    dark_mode_button_label(theme.kind),
                    toggle_kind,
                    false,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| {
                        state.shell.toggle_dark_mode();
                        tx.instant();
                    },
                ))
                .child(carbon_button(
                    "follow-os-theme",
                    "OS に合わせる",
                    follow_kind,
                    false,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| {
                        state.shell.set_theme_preference(ThemePreference::System);
                        tx.instant();
                    },
                )),
        )
}

fn sidebar(state: &AppState, theme: &CarbonTheme) -> El {
    let colors = &theme.colors;
    let shell = &state.shell;
    let label_style = carbon_text_style(
        CarbonTypography::BODY_COMPACT_01.font_size,
        CarbonTypography::BODY_COMPACT_01.line_height,
        400.0,
    );
    let active_label_style = carbon_text_style(
        CarbonTypography::BODY_COMPACT_01.font_size,
        CarbonTypography::BODY_COMPACT_01.line_height,
        600.0,
    );

    let mut panel = col()
        .key("sidebar")
        .w(SIDEBAR_WIDTH)
        .shrink_by(0.0)
        .h_full()
        .py(CarbonSpacing::SP_03)
        .fill(colors.layer_01)
        .border_sides([0.0, 1.0, 0.0, 0.0], colors.border_subtle);

    for step in AppStep::ALL {
        let active = shell.current_step == step;
        let completed = shell.is_step_completed(step);
        let accent = if active {
            colors.button_primary
        } else {
            Color::TRANSPARENT
        };
        let bg = if active {
            colors.layer_02
        } else {
            colors.layer_01
        };
        let ink = if active {
            colors.text_primary
        } else {
            colors.text_secondary
        };
        let left_border = if active { 3.0 } else { 0.0 };
        let label_style = if active {
            active_label_style
        } else {
            label_style
        };

        let mut item = row()
            .key(step.key())
            .role("button")
            .label(step.label().to_string())
            .focusable(true)
            .cursor(Cursor::Pointer)
            .w_full()
            .px(CarbonSpacing::SP_04)
            .py(CarbonSpacing::SP_04)
            .gap(CarbonSpacing::SP_02)
            .center_y()
            .justify_between()
            .fill(bg)
            .hover_fill(colors.layer_hover_01)
            .border_sides([0.0, 0.0, 0.0, left_border], accent)
            .on_press(move |state: &mut AppState, tx: &mut Tx| {
                state.shell.select_step(step);
                tx.scroll_key_to(format!("section-{}", step.key()), 0.0);
                tx.instant();
            })
            .child(
                text(format!("{}. {}", step.number(), step.label()))
                    .key(format!("{}-label", step.key()))
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .font(label_style)
                    .color(ink),
            );
        if completed {
            item = item.child(carbon_tag(
                format!("{}-done", step.key()),
                "完了",
                TagKind::Green,
                theme,
            ));
        }
        panel = panel.child(item);
    }
    panel
}

fn step_summary_rows(step: AppStep, shell: &MtrShellState) -> Vec<(&'static str, String)> {
    match step {
        AppStep::Step1Mtr => {
            let endpoint = shell
                .selected_endpoint
                .clone()
                .unwrap_or_else(|| "未選択".to_string());
            let snapshot = match &shell.snapshot {
                Some(snapshot) => {
                    let stop_count: usize = snapshot
                        .routes
                        .iter()
                        .map(|route| route.station_count)
                        .sum();
                    format!("{} 路線 / {stop_count} 駅", snapshot.routes.len())
                }
                None => "未取得".to_string(),
            };
            vec![("接続先:", endpoint), ("取得結果:", snapshot)]
        }
        AppStep::Step2Oudia => {
            let path = shell
                .oudia_path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "未選択".to_string());
            let inspection = match &shell.inspection {
                Some(inspection) => format!(
                    "{} / {} 駅 / {} ダイヤ",
                    inspection.file_type,
                    inspection.station_count,
                    inspection.diagrams.len()
                ),
                None => "未解析".to_string(),
            };
            vec![("OuDia ファイル:", path), ("解析結果:", inspection)]
        }
        AppStep::Step3RouteMatch => {
            let route = shell
                .selected_route()
                .map(|route| route.name.clone())
                .or_else(|| shell.selected_route_id.clone())
                .unwrap_or_else(|| "未選択".to_string());
            let selected = shell
                .selected_candidate_id
                .as_ref()
                .map_or("なし", |id| id.0.as_str());
            let candidates = format!("{} 件 / 選択中: {selected}", shell.route_candidates.len());
            vec![("選択路線:", route), ("候補:", candidates)]
        }
        AppStep::Step4Preview => {
            let preview = match &shell.preview {
                Some(preview) => format!(
                    "{} 駅 / 警告 {} 件",
                    preview.stops.len(),
                    preview.warnings.len()
                ),
                None => "未生成".to_string(),
            };
            let policy = format!(
                "{} / 出庫時分: {}",
                operation_policy_label(shell.operation_policy),
                if shell.generate_outbound { "ON" } else { "OFF" }
            );
            vec![("プレビュー:", preview), ("設定:", policy)]
        }
        AppStep::Step5Save => {
            let receipt = match &shell.save_receipt {
                Some(receipt) => format!("{} ({} bytes)", receipt.output_path, receipt.bytes),
                None => "未保存".to_string(),
            };
            vec![("保存結果:", receipt)]
        }
    }
}

fn step_body(state: &AppState, step: AppStep, theme: &CarbonTheme) -> El {
    match step {
        AppStep::Step1Mtr => return crate::step1::render(state, theme),
        AppStep::Step2Oudia => return crate::step2::render(state, theme),
        AppStep::Step3RouteMatch => return crate::step3::render(state, theme),
        AppStep::Step4Preview => return crate::step4::render(state, theme),
        _ => {}
    }
    let shell = &state.shell;
    let colors = &theme.colors;
    let label_style = carbon_text_style(
        CarbonTypography::LABEL_01.font_size,
        CarbonTypography::LABEL_01.line_height,
        400.0,
    );
    let mut body = carbon_tile(
        format!("step-{}-placeholder", step.index()),
        TileLayer::Layer01,
        theme,
    );
    for (index, (label, value)) in step_summary_rows(step, shell).into_iter().enumerate() {
        body = body.child(info_row(
            format!("step-{}-summary-{index}", step.index()),
            label,
            value,
            theme,
        ));
    }
    body.child(
        text(format!(
            "{} の実操作 UI は Phase 3 以降で追加します。",
            step.label()
        ))
        .key(format!("step-{}-placeholder-note", step.index()))
        .w_full()
        .min_w(0.0)
        .wrap()
        .font(label_style)
        .color(colors.text_secondary),
    )
}

fn step_section(state: &AppState, step: AppStep, theme: &CarbonTheme) -> El {
    let shell = &state.shell;
    let colors = &theme.colors;
    let heading_style = carbon_text_style(
        CarbonTypography::HEADING_03.font_size,
        CarbonTypography::HEADING_03.line_height,
        600.0,
    );
    let body_style = carbon_text_style(
        CarbonTypography::BODY_01.font_size,
        CarbonTypography::BODY_01.line_height,
        400.0,
    );
    let section_key = format!("section-{}", step.key());

    let mut title_row = row()
        .key(format!("{section_key}-header"))
        .min_w(0.0)
        .gap(CarbonSpacing::SP_03)
        .center_y()
        .child(
            text(format!("Step {}: {}", step.number(), step.label()))
                .key(format!("{section_key}-title"))
                .role("heading")
                .font(heading_style)
                .color(colors.text_primary),
        );
    if shell.is_step_completed(step) {
        title_row = title_row.child(carbon_tag(
            format!("{section_key}-done"),
            "完了",
            TagKind::Green,
            theme,
        ));
    }

    let mut section = col()
        .key(section_key)
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_04)
        .child(title_row)
        .child(
            text(step.description())
                .key(format!("section-{}-description", step.key()))
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
        );
    if step != AppStep::Step1Mtr {
        section = section
            .pt(CarbonSpacing::SP_06)
            .border_sides([1.0, 0.0, 0.0, 0.0], colors.border_subtle);
    }
    section.child(step_body(state, step, theme))
}

fn main_area(state: &AppState, theme: &CarbonTheme) -> El {
    let shell = &state.shell;
    let (kind, title, subtitle) = status_notification(&shell.status);
    let notification =
        carbon_inline_notification("status-notification", kind, title, subtitle, theme);

    let mut steps = col()
        .key("main-steps")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(CarbonSpacing::SP_06)
        .pr(CarbonSpacing::SP_02)
        .pb(CarbonSpacing::SP_06)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    for step in AppStep::ALL {
        steps = steps.child(step_section(state, step, theme));
    }

    col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(CarbonSpacing::SP_05)
        .padding(CarbonSpacing::SP_05)
        .fill(theme.colors.background)
        .child(notification)
        .child(steps)
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let env_dark = cx.system_dark();
    if env_dark != state.last_env_dark.get() {
        state.last_env_dark.set(env_dark);
        state.pending_env_dark.set(Some(env_dark));
    }
    let os_dark = state.pending_env_dark.get().unwrap_or(state.shell.os_dark);
    let theme = CarbonTheme::from_kind(resolve_theme_kind(state.shell.theme_preference, os_dark));
    col()
        .key("app-root")
        .w_full()
        .h_full()
        .fill(theme.colors.background)
        .child(header(state, &theme))
        .child(
            row()
                .key("content")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .child(sidebar(state, &theme))
                .child(main_area(state, &theme)),
        )
}

pub fn app_spec() -> AppSpec<AppState> {
    AppSpec {
        min_size: Some(crate::MIN_WINDOW_SIZE),
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new(
            "MTR-Link-OuDia",
            crate::DEFAULT_WINDOW_SIZE,
            AppState::init,
            view,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    use futures::channel::oneshot;
    use mtr_oudia_application::{
        BusinessError, CandidateId, EndpointDto, MtrEndpoint, SaveReceipt, SettingsRepository,
    };
    use mtr_oudia_domain::OperationPolicy;
    use mtr_oudia_infrastructure::JsonSettingsRepository;
    use rune::{Env, Runtime};

    use crate::{
        backend::{AppBackend, rune_ui_state_path},
        carbon::{CarbonThemeKind, NotificationKind, TagKind},
        state::{
            AppStatus, AppStep, ThemePreference, dark_mode_button_label, status_notification,
            theme_badge_label,
        },
    };

    fn run_with_state(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, view, crate::DEFAULT_WINDOW_SIZE, Env::new(true, 1.0));
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt
    }

    fn run() -> Runtime<AppState> {
        run_with_state(AppState::default())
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

    fn wait_until(condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !condition() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for asynchronous update"
            );
            std::thread::yield_now();
        }
    }

    fn run_with_env(state: AppState, env_dark: bool) -> Runtime<AppState> {
        let mut rt = Runtime::new(
            state,
            view,
            crate::DEFAULT_WINDOW_SIZE,
            Env::new(env_dark, 1.0),
        );
        rt.poll = Some(poll);
        rt.frame(0.0);
        rt
    }

    fn pump_until(rt: &mut Runtime<AppState>, condition: impl Fn(&AppState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !condition(&rt.state) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for asynchronous UI update"
            );
            rt.frame(1.0 / 60.0);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "mtr-oudia-rune-app-{label}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn app_spec_enforces_minimum_window_size_and_registers_async_hooks() {
        let spec = app_spec();
        assert_eq!(spec.min_size, Some(crate::MIN_WINDOW_SIZE));
        assert_eq!(crate::MIN_WINDOW_SIZE, (800.0, 560.0));
        assert_eq!(spec.title, "MTR-Link-OuDia");
        assert!(spec.size.0 >= crate::MIN_WINDOW_SIZE.0);
        assert!(spec.size.1 >= crate::MIN_WINDOW_SIZE.1);
        assert!(spec.setup.is_some());
        assert!(spec.poll.is_some());
    }

    #[test]
    fn app_state_default_is_headless_idle_without_backend() {
        let state = AppState::default();
        assert!(state.backend.is_none());
        assert!(state.session_id.is_none());
        assert!(state.backend_handle().is_none());
        assert_eq!(state.shell.status, AppStatus::Idle);
        assert_eq!(state.updates.pending_count(), 0);
        assert_eq!(state.shell.current_step, AppStep::Step1Mtr);
    }

    #[test]
    fn dispatch_backend_without_backend_returns_false() {
        let state = AppState::default();
        let dispatched = state.dispatch_backend(
            |_, _| -> oneshot::Receiver<Result<(), BusinessError>> {
                panic!("request builder must not run without a backend")
            },
            |_, _| {},
        );
        assert!(!dispatched);
    }

    #[test]
    fn headless_shell_has_220px_sidebar_and_five_keyed_steps() {
        let mut rt = run();
        let sidebar = find_element(&rt, "sidebar");
        assert_eq!(sidebar.rect[2], 220.0);
        assert!(sidebar.rect[3] > 400.0);
        assert_eq!(
            find_element(&rt, "app-root").fill,
            rt.state.shell.theme.colors.background
        );

        for step in AppStep::ALL {
            let button = find_element(&rt, step.key());
            assert_eq!(button.role, "button");
            assert_eq!(button.label.as_deref(), Some(step.label()));
            assert_eq!(button.rect[2], 220.0);

            let section_key = format!("section-{}", step.key());
            assert!(find_element(&rt, &section_key).rect[2] > 0.0);
            let title = find_element(&rt, &format!("{section_key}-title"));
            assert_eq!(
                title.text.as_deref(),
                Some(format!("Step {}: {}", step.number(), step.label()).as_str())
            );
        }
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_sidebar_click_switches_shell_step_and_active_highlight() {
        let mut rt = run();
        assert_eq!(rt.state.shell.current_step, AppStep::Step1Mtr);
        let theme = rt.state.shell.theme;

        click(&mut rt, "step-preview");
        assert_eq!(rt.state.shell.current_step, AppStep::Step4Preview);
        assert_eq!(
            find_element(&rt, "step-preview").fill,
            theme.colors.layer_02
        );
        assert_eq!(find_element(&rt, "step-mtr").fill, theme.colors.layer_01);

        let tree = rt.accessibility_tree();
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("step-preview"))
            .expect("preview step button in accessibility tree");
        assert_eq!(node.label(), Some("プレビュー"));
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_theme_controls_cycle_light_dark_and_system_with_badge() {
        let mut rt = run();
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("OS 連動・ダーク")
        );
        assert_eq!(
            find_element(&rt, "toggle-dark-mode").label.as_deref(),
            Some("ダークモード: ON")
        );

        click(&mut rt, "toggle-dark-mode");
        assert_eq!(rt.state.shell.theme_preference, ThemePreference::Light);
        assert_eq!(rt.state.shell.theme.kind, CarbonThemeKind::Gray10);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("ライト")
        );
        assert_eq!(
            find_element(&rt, "toggle-dark-mode").label.as_deref(),
            Some("ダークモード: OFF")
        );
        assert_eq!(
            find_element(&rt, "app-root").fill,
            rt.state.shell.theme.colors.background
        );

        click(&mut rt, "toggle-dark-mode");
        assert_eq!(rt.state.shell.theme_preference, ThemePreference::Dark);
        assert_eq!(rt.state.shell.theme.kind, CarbonThemeKind::Gray100);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("ダーク")
        );
        assert_eq!(
            find_element(&rt, "toggle-dark-mode").label.as_deref(),
            Some("ダークモード: ON")
        );

        click(&mut rt, "follow-os-theme");
        assert_eq!(rt.state.shell.theme_preference, ThemePreference::System);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("OS 連動・ダーク")
        );

        rt.update(|state, tx| {
            state.shell.set_os_dark(false);
            tx.instant();
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.theme.kind, CarbonThemeKind::Gray10);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("OS 連動・ライト")
        );
        assert_eq!(
            find_element(&rt, "app-root").fill,
            rt.state.shell.theme.colors.background
        );
        assert_eq!(
            theme_badge_label(rt.state.shell.theme_preference, rt.state.shell.theme.kind),
            "OS 連動・ライト"
        );
        assert_eq!(
            dark_mode_button_label(rt.state.shell.theme.kind),
            "ダークモード: OFF"
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_notification_banner_maps_status_and_updates() {
        let mut rt = run();
        let theme = rt.state.shell.theme;
        let notification = find_element(&rt, "status-notification");
        assert_eq!(notification.role, "status");
        assert_eq!(notification.fill, theme.colors.layer_01);
        assert!(notification.rect[3] >= 48.0);
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("待機中")
        );
        assert!(
            find_element(&rt, "status-notification-subtitle")
                .text
                .as_deref()
                .is_some_and(|text| text.contains("自動検出"))
        );

        rt.update(|state, tx| {
            state.shell.status = AppStatus::DetectionError {
                title: "検出エラー".to_string(),
                detail: "待受ポートが見つかりません".to_string(),
            };
            tx.instant();
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("検出エラー")
        );
        assert_eq!(
            find_element(&rt, "status-notification-subtitle")
                .text
                .as_deref(),
            Some("待受ポートが見つかりません")
        );
        assert_eq!(
            find_element(&rt, "status-notification-accent").fill,
            theme.colors.support_error
        );

        let tree = rt.accessibility_tree();
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some("status-notification"))
            .expect("notification banner in accessibility tree");
        assert_eq!(node.label(), Some("検出エラー: 待受ポートが見つかりません"));

        rt.update(|state, tx| {
            state.shell.status = AppStatus::DetectionError {
                title: "検出エラー".to_string(),
                detail: String::new(),
            };
            tx.instant();
        });
        rt.frame(1.0 / 60.0);
        assert!(
            rt.elements()
                .iter()
                .all(|element| element.key.as_deref() != Some("status-notification-subtitle"))
        );
        assert_eq!(
            status_notification(&rt.state.shell.status).0,
            NotificationKind::Error
        );
    }

    #[test]
    fn headless_step_panels_show_state_summaries_and_completed_tags() {
        let mut rt = run();
        rt.update(|state, _| {
            state.shell.selected_endpoint = Some("http://127.0.0.1:49182/".to_string());
            state.shell.oudia_path = Some(PathBuf::from("/tmp/sample.oud2"));
            state.shell.selected_route_id = Some("route-1".to_string());
            state.shell.selected_candidate_id = Some(CandidateId("cand-1".to_string()));
            state.shell.operation_policy = OperationPolicy::RemoveTargetTrain;
            state.shell.generate_outbound = true;
            state.shell.save_receipt = Some(SaveReceipt {
                output_path: "/tmp/out.oud2".to_string(),
                bytes: 4096,
                sha256: "abcdef".to_string(),
            });
        });
        rt.frame(1.0 / 60.0);

        assert_eq!(
            find_element(&rt, "step-0-summary-0-value").text.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(
            find_element(&rt, "step-1-summary-0-value").text.as_deref(),
            Some("/tmp/sample.oud2")
        );
        assert_eq!(
            find_element(&rt, "step3-missing-prereq-title")
                .text
                .as_deref(),
            Some("Step 1・Step 2 が未完了です")
        );
        let policy = find_element(&rt, "step4-policy-tag-text");
        assert!(
            policy
                .text
                .as_deref()
                .is_some_and(|text| text.contains("RemoveTargetTrain"))
        );
        assert_eq!(
            find_element(&rt, "step4-outbound-badge-text")
                .text
                .as_deref(),
            Some("出区: ON")
        );
        let receipt = find_element(&rt, "step-4-summary-0-value");
        assert!(
            receipt
                .text
                .as_deref()
                .is_some_and(|text| text.contains("/tmp/out.oud2") && text.contains("4096"))
        );

        assert_eq!(
            find_element(&rt, "step-save-done-text").text.as_deref(),
            Some("完了")
        );
        assert_eq!(
            find_element(&rt, "section-step-save-done-text")
                .text
                .as_deref(),
            Some("完了")
        );
        assert_eq!(find_element(&rt, "step-save-done").fill, {
            let theme = rt.state.shell.theme;
            crate::carbon::resolve_tag_style(&theme, TagKind::Green).bg
        });
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_main_area_mounts_five_sections_in_a_vertical_scroll_viewport() {
        let mut rt = run();
        let scroll = find_element(&rt, "main-steps");
        assert!(scroll.rect[3] < crate::DEFAULT_WINDOW_SIZE.1);
        for step in AppStep::ALL {
            assert!(
                rt.elements()
                    .iter()
                    .any(|element| element.key.as_deref()
                        == Some(&format!("section-{}", step.key())))
            );
        }
        let save_before = find_element(&rt, "section-step-save").rect;
        rt.update(|_, tx| tx.scroll_to_y("main-steps", 2000.0));
        rt.frame(1.0 / 60.0);
        let save_after = find_element(&rt, "section-step-save").rect;
        assert!(
            save_after[1] < save_before[1],
            "scrolling main-steps should move later sections up: before={save_before:?} after={save_after:?}"
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_init_failed_state_shows_error_banner() {
        let mut shell = MtrShellState::new(Err("init boom".to_string()));
        shell.set_os_dark(true);
        let state = AppState {
            shell,
            ..AppState::default()
        };
        let rt = run_with_state(state);
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("バックエンドの初期化に失敗しました")
        );
        assert_eq!(
            find_element(&rt, "status-notification-subtitle")
                .text
                .as_deref(),
            Some("init boom")
        );
        assert_eq!(
            find_element(&rt, "status-notification-accent").fill,
            rt.state.shell.theme.colors.support_error
        );
    }

    #[test]
    fn headless_async_oneshot_result_updates_shell_and_banner() {
        let mut rt = run();
        let woken = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woken);
        setup(
            &mut rt.state,
            Arc::new(move || flag.store(true, Ordering::SeqCst)),
        );

        let (tx, rx) = oneshot::channel::<Result<Vec<EndpointDto>, BusinessError>>();
        rt.state
            .spawn_backend_result(rx, |shell, outcome| match outcome {
                Ok(Ok(endpoints)) => shell.apply_detection_result(Ok(endpoints)),
                Ok(Err(error)) => shell.apply_detection_result(Err(error)),
                Err(_) => {
                    shell.status = AppStatus::DetectionError {
                        title: "自動検出が中断されました".to_string(),
                        detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                    };
                }
            });
        tx.send(Ok(vec![EndpointDto {
            url: "http://127.0.0.1:49182/".to_string(),
        }]))
        .unwrap();

        wait_until(|| woken.load(Ordering::SeqCst));
        assert_eq!(rt.state.updates.pending_count(), 1);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.updates.pending_count(), 0);
        assert_eq!(
            rt.state.shell.status,
            AppStatus::DetectedSingle {
                endpoint: "http://127.0.0.1:49182/".to_string(),
            }
        );
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("検出完了")
        );
        assert!(
            find_element(&rt, "status-notification-subtitle")
                .text
                .as_deref()
                .is_some_and(|text| text.contains("http://127.0.0.1:49182/"))
        );
        assert_eq!(
            find_element(&rt, "step-0-summary-0-value").text.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_async_oneshot_cancellation_reflects_error_in_banner() {
        let mut rt = run();
        let woken = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&woken);
        setup(
            &mut rt.state,
            Arc::new(move || flag.store(true, Ordering::SeqCst)),
        );

        let (tx, rx) = oneshot::channel::<Result<Vec<EndpointDto>, BusinessError>>();
        rt.state.spawn_backend_result(rx, |shell, outcome| {
            assert!(outcome.is_err());
            shell.status = AppStatus::DetectionError {
                title: "自動検出が中断されました".to_string(),
                detail: "バックグラウンド処理との通信が終了しました。".to_string(),
            };
        });
        drop(tx);
        wait_until(|| woken.load(Ordering::SeqCst));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("自動検出が中断されました")
        );
        assert_eq!(
            find_element(&rt, "status-notification-subtitle")
                .text
                .as_deref(),
            Some("バックグラウンド処理との通信が終了しました。")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_system_theme_follows_runtime_os_appearance() {
        let mut rt = run_with_env(AppState::default(), false);
        let light_bg = crate::carbon::CarbonTheme::from_kind(CarbonThemeKind::Gray10)
            .colors
            .background;
        let dark_bg = crate::carbon::CarbonTheme::from_kind(CarbonThemeKind::Gray100)
            .colors
            .background;

        // 最初のフレームから Cx::system_dark()=false を反映してライト描画する。
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("OS 連動・ライト")
        );
        assert_eq!(find_element(&rt, "app-root").fill, light_bg);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.shell.os_dark);
        assert_eq!(rt.state.shell.theme.kind, CarbonThemeKind::Gray10);

        rt.set_system_dark(true);
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("OS 連動・ダーク")
        );
        rt.frame(1.0 / 60.0);
        assert!(rt.state.shell.os_dark);
        assert_eq!(rt.state.shell.theme.kind, CarbonThemeKind::Gray100);
        for _ in 0..240 {
            if find_element(&rt, "app-root").fill == dark_bg {
                break;
            }
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(find_element(&rt, "app-root").fill, dark_bg);

        // 手動でライト固定にした場合は OS のダーク外観より優先する。
        rt.update(|state, tx| {
            state.shell.set_theme_preference(ThemePreference::Light);
            tx.instant();
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("ライト")
        );
        assert_eq!(find_element(&rt, "app-root").fill, light_bg);

        rt.update(|state, tx| {
            state.shell.set_theme_preference(ThemePreference::System);
            tx.instant();
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "theme-badge-text").text.as_deref(),
            Some("OS 連動・ダーク")
        );
        for _ in 0..240 {
            if find_element(&rt, "app-root").fill == dark_bg {
                break;
            }
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(find_element(&rt, "app-root").fill, dark_bg);
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_startup_settings_load_populates_shell_and_endpoint_input() {
        let temp = TempDir(unique_temp_dir("startup-load"));
        let settings_path = temp.0.join("settings.json");
        let repository = JsonSettingsRepository::new(&settings_path);
        repository
            .save_last_successful_endpoint(&MtrEndpoint::parse("http://127.0.0.1:49182/").unwrap())
            .unwrap();
        let oudia_path = temp.0.join("previous.oud2");
        std::fs::write(
            rune_ui_state_path(&settings_path),
            serde_json::to_vec(&serde_json::json!({
                "last_oudia_path": oudia_path.to_string_lossy(),
            }))
            .unwrap(),
        )
        .unwrap();

        let backend = AppBackend::new_with_settings_path(settings_path).unwrap();
        let mut rt = run_with_state(AppState::from_backend(backend));
        pump_until(&mut rt, |state| {
            state.shell.selected_endpoint.is_some() && state.shell.last_oudia_path.is_some()
        });
        rt.frame(1.0 / 60.0);

        assert_eq!(
            rt.state.shell.selected_endpoint.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(rt.state.endpoint_input.text, "http://127.0.0.1:49182/");
        assert_eq!(rt.state.shell.last_oudia_path, Some(oudia_path.clone()));
        assert_eq!(rt.state.shell.oudia_path, Some(oudia_path.clone()));
        assert_eq!(
            find_element(&rt, "step-0-summary-0-value").text.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(
            find_element(&rt, "step-1-summary-0-value").text.as_deref(),
            Some(oudia_path.to_string_lossy().as_ref())
        );
        assert_eq!(
            find_element(&rt, "step-oudia-previous-path-value")
                .text
                .as_deref(),
            Some(oudia_path.to_string_lossy().as_ref())
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }
}
