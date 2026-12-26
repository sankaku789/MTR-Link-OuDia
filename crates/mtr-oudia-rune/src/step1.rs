//! Step 1（MTR 接続）の Rune UI とバックエンド操作。

use mtr_oudia_application::MtrEndpoint;
use rune::{El, Tx, col, row, text};

use crate::{
    app::{AppState, carbon_text_style},
    carbon::{ButtonKind, CarbonSpacing, CarbonTheme, CarbonTypography, TagKind, TileLayer},
    components::{carbon_button, carbon_tag, carbon_text_input, carbon_tile, info_row},
    state::{
        AppStatus, discover_button_label, fetch_button_label, format_dimension_label,
        refresh_button_label,
    },
};

impl AppState {
    pub fn start_detect(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        let generation = self.shell.next_detect_request();
        self.shell.status = AppStatus::Detecting;
        let rx = backend.discover_endpoints(session_id);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_detection_result_if_current(generation, result);
                }
                Err(_) => {
                    if shell.is_current_detect_request(generation) {
                        shell.status = AppStatus::DetectionError {
                            title: "自動検出が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn start_fetch(&mut self, tx: &mut Tx) {
        let dimension = self.shell.dimension;
        self.start_fetch_for_dimension(dimension, tx);
    }

    pub fn start_fetch_for_dimension(&mut self, dimension: u32, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        self.commit_endpoint_input();
        let Some(endpoint_str) = self.shell.selected_endpoint.clone() else {
            self.shell.status = AppStatus::FetchError {
                title: "接続先が未選択です".to_string(),
                detail: "先に「自動検出」を実行するか、接続先 URL を入力してください。".to_string(),
            };
            tx.instant();
            return;
        };
        let endpoint = match MtrEndpoint::parse(&endpoint_str) {
            Ok(parsed) => parsed,
            Err(err) => {
                self.shell.status = AppStatus::FetchError {
                    title: "接続先 URL が不正です".to_string(),
                    detail: format!("{endpoint_str}: {err}"),
                };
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
        let generation = self.shell.next_snapshot_request();
        self.shell.status = AppStatus::Fetching {
            endpoint: endpoint_str,
            dimension,
        };
        let rx = backend.fetch_snapshot(session_id, endpoint, dimension);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_snapshot_result_if_current(generation, dimension, result);
                }
                Err(_) => {
                    if shell.is_current_snapshot_request(generation) {
                        shell.status = AppStatus::FetchError {
                            title: "スナップショット取得が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn start_refresh_snapshot(&mut self, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        let Some(previous) = self.shell.snapshot.clone() else {
            return;
        };
        self.commit_endpoint_input();
        let Some(endpoint_str) = self.shell.selected_endpoint.clone() else {
            self.shell.status = AppStatus::FetchError {
                title: "接続先が未選択です".to_string(),
                detail: "先に「自動検出」を実行するか、接続先 URL を入力してください。".to_string(),
            };
            tx.instant();
            return;
        };
        let endpoint = match MtrEndpoint::parse(&endpoint_str) {
            Ok(parsed) => parsed,
            Err(err) => {
                self.shell.status = AppStatus::FetchError {
                    title: "接続先 URL が不正です".to_string(),
                    detail: format!("{endpoint_str}: {err}"),
                };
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
        let dimension = self.shell.dimension;
        let generation = self.shell.next_snapshot_request();
        self.shell.status = AppStatus::RefreshingCache {
            endpoint: endpoint_str,
            dimension,
        };
        let rx = backend.refresh_snapshot_waiting_cache(session_id, endpoint, dimension, previous);
        self.updates
            .spawn_oneshot(rx, move |shell, outcome| match outcome {
                Ok(result) => {
                    shell.apply_refresh_snapshot_result_if_current(generation, dimension, result);
                }
                Err(_) => {
                    if shell.is_current_snapshot_request(generation) {
                        shell.status = AppStatus::FetchError {
                            title: "キャッシュ待機再取得が中断されました".to_string(),
                            detail: "バックグラウンド処理との通信が終了しました。".to_string(),
                        };
                    }
                }
            });
        tx.instant();
    }

    pub fn select_dimension(&mut self, dimension: u32, tx: &mut Tx) {
        if self.shell.status.is_busy() || self.shell.status.is_init_failed() {
            return;
        }
        if self.shell.dimension == dimension {
            return;
        }
        if self.shell.selected_endpoint.is_some() {
            self.start_fetch_for_dimension(dimension, tx);
        } else {
            self.shell.dimension = dimension;
            self.shell.invalidate_snapshot_request();
            tx.instant();
        }
    }

    pub fn select_endpoint_candidate(&mut self, endpoint: String, tx: &mut Tx) {
        if self.shell.select_endpoint(endpoint.clone()) {
            self.endpoint_input.replace_text(endpoint.clone());
            self.last_endpoint_input = endpoint;
            self.synced_endpoint = self.shell.selected_endpoint.clone();
            tx.instant();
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
    let detecting = shell.status.is_detecting();
    let fetching = shell.status.is_fetching();
    let refreshing = shell.status.is_refreshing();
    let refresh_disabled = disabled || shell.snapshot.is_none();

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

    let endpoint_display = shell
        .selected_endpoint
        .as_deref()
        .unwrap_or("未選択（「自動検出」を実行するか、URL を入力してください）");
    let (endpoint_tag_label, endpoint_tag_kind) = if shell.snapshot.is_some() {
        ("取得済み", TagKind::Green)
    } else if shell.selected_endpoint.is_some() {
        ("選択中", TagKind::Blue)
    } else {
        ("未選択", TagKind::CoolGray)
    };

    let mut connection_tile = carbon_tile("step-mtr-connection", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step-mtr-connection-header")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(
                    text("MTR 接続")
                        .key("step-mtr-connection-title")
                        .font(heading_style)
                        .color(colors.text_primary)
                        .nowrap(),
                )
                .child(carbon_tag(
                    "step-mtr-endpoint-status",
                    endpoint_tag_label,
                    endpoint_tag_kind,
                    theme,
                )),
        )
        .child(info_row(
            "step-0-summary-0",
            "接続先:",
            endpoint_display,
            theme,
        ))
        .child(info_row(
            "step-0-summary-1",
            "dimension:",
            shell.dimension.to_string(),
            theme,
        ))
        .child(carbon_text_input(
            "endpoint-input",
            "接続先 URL",
            &state.endpoint_input,
            theme,
            |state: &mut AppState| &mut state.endpoint_input,
        ))
        .child(
            row()
                .key("step-mtr-actions")
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .center_y()
                .gap(CarbonSpacing::SP_03)
                .child(carbon_button(
                    "detect-mtr",
                    discover_button_label(detecting),
                    ButtonKind::Secondary,
                    disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_detect(tx),
                ))
                .child(carbon_button(
                    "fetch-snapshot",
                    fetch_button_label(fetching),
                    ButtonKind::Primary,
                    disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_fetch(tx),
                ))
                .child(carbon_button(
                    "refresh-snapshot",
                    refresh_button_label(refreshing),
                    ButtonKind::Secondary,
                    refresh_disabled,
                    theme,
                    |state: &mut AppState, tx: &mut Tx| state.start_refresh_snapshot(tx),
                )),
        )
        .child(
            text(
                "MTR API は駅・路線情報を最大 30 秒キャッシュします。Minecraft 側で路線や駅を変更した直後に反映されない場合は「キャッシュ待機して再取得」を使ってください。",
            )
            .key("step-mtr-cache-hint")
            .w_full()
            .min_w(0.0)
            .wrap()
            .font(label_style)
            .color(colors.text_secondary),
        );

    if shell.candidates.len() > 1 {
        let active = shell.selected_endpoint.as_deref();
        let mut candidate_list = row()
            .key("step-mtr-candidates-list")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .gap(CarbonSpacing::SP_02);
        for (index, candidate) in shell.candidates.iter().enumerate() {
            let is_selected = active == Some(candidate.as_str());
            let value = candidate.clone();
            candidate_list = candidate_list.child(carbon_button(
                format!("endpoint-candidate-{index}"),
                candidate.clone(),
                if is_selected {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                disabled,
                theme,
                move |state: &mut AppState, tx: &mut Tx| {
                    state.select_endpoint_candidate(value.clone(), tx);
                },
            ));
        }
        connection_tile = connection_tile.child(
            col()
                .key("step-mtr-candidates")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02)
                .child(
                    text("検出候補（クリックで切替・旧スナップショットはクリアされます）:")
                        .key("step-mtr-candidates-label")
                        .font(label_style)
                        .color(colors.text_secondary),
                )
                .child(candidate_list),
        );
    }

    if let Some(snapshot) = &shell.snapshot
        && !snapshot.dimensions.is_empty()
    {
        let mut dimension_list = row()
            .key("step-mtr-dimensions-list")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .gap(CarbonSpacing::SP_02);
        for (index, value) in snapshot.dimensions.iter().enumerate() {
            let Ok(dimension) = u32::try_from(index) else {
                continue;
            };
            let is_selected = shell.dimension == dimension;
            dimension_list = dimension_list.child(carbon_button(
                format!("dimension-select-{index}"),
                format_dimension_label(index, value),
                if is_selected {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                disabled,
                theme,
                move |state: &mut AppState, tx: &mut Tx| {
                    state.select_dimension(dimension, tx);
                },
            ));
        }
        connection_tile = connection_tile.child(
            col()
                .key("step-mtr-dimensions")
                .w_full()
                .min_w(0.0)
                .gap(CarbonSpacing::SP_02)
                .child(
                    text("利用可能な dimension（クリックで切替・再取得）:")
                        .key("step-mtr-dimensions-label")
                        .font(label_style)
                        .color(colors.text_secondary),
                )
                .child(dimension_list),
        );
    }

    let mut snapshot_tile = carbon_tile("step-mtr-snapshot-summary", TileLayer::Layer01, theme)
        .child(
            row()
                .key("step-mtr-snapshot-summary-header")
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .child(
                    text("取得済みスナップショット")
                        .key("step-mtr-snapshot-summary-title")
                        .font(heading_style)
                        .color(colors.text_primary),
                ),
        );
    if let Some(snapshot) = &shell.snapshot {
        let stop_count: usize = snapshot
            .routes
            .iter()
            .map(|route| route.station_count)
            .sum();
        snapshot_tile = snapshot_tile
            .child(info_row(
                "step-mtr-snapshot-routes",
                "路線数:",
                format!("{} 路線", snapshot.routes.len()),
                theme,
            ))
            .child(info_row(
                "step-mtr-snapshot-stops",
                "駅数:",
                format!("{stop_count} 駅"),
                theme,
            ))
            .child(info_row(
                "step-mtr-snapshot-dimension",
                "ディメンション:",
                shell.dimension.to_string(),
                theme,
            ))
            .child(info_row(
                "step-mtr-snapshot-endpoint",
                "接続先:",
                endpoint_display,
                theme,
            ))
            .child(info_row(
                "step-mtr-snapshot-api-time",
                "API 現在時刻:",
                snapshot.api_current_time_millis.to_string(),
                theme,
            ));
    } else {
        snapshot_tile = snapshot_tile.child(
            text("スナップショットは未取得です")
                .key("step-mtr-snapshot-empty")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
        );
    }

    let routes = shell
        .snapshot
        .as_ref()
        .map(|snapshot| snapshot.routes.as_slice())
        .unwrap_or(&[]);
    let mut routes_tile = carbon_tile("step-mtr-routes", TileLayer::Layer01, theme).child(
        row()
            .key("step-mtr-routes-header")
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .child(
                text("路線一覧")
                    .key("step-mtr-routes-title")
                    .font(heading_style)
                    .color(colors.text_primary),
            )
            .child(carbon_tag(
                "step-mtr-routes-count",
                format!("{} 路線", routes.len()),
                TagKind::CoolGray,
                theme,
            )),
    );
    if routes.is_empty() {
        let message = if fetching {
            "路線データを取得しています..."
        } else if refreshing {
            "MTR API キャッシュの更新を待機しています..."
        } else if detecting {
            "接続先を自動検出しています..."
        } else if shell.snapshot.is_some() {
            "変換可能な路線が見つかりませんでした"
        } else {
            "表示できる路線データはありません"
        };
        routes_tile = routes_tile.child(
            text(message)
                .key("step-mtr-routes-empty")
                .w_full()
                .min_w(0.0)
                .wrap()
                .font(body_style)
                .color(colors.text_secondary),
        );
    } else {
        let mut route_list = col()
            .key("step-mtr-routes-list")
            .w_full()
            .min_w(0.0)
            .gap(CarbonSpacing::SP_02);
        for (index, route) in routes.iter().enumerate() {
            route_list = route_list.child(
                row()
                    .key(format!("step-mtr-route-{index}"))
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
                        text(format!("{}. {}", index + 1, route.name))
                            .key(format!("step-mtr-route-{index}-name"))
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .font(body_style)
                            .color(colors.text_primary),
                    )
                    .child(carbon_tag(
                        format!("step-mtr-route-{index}-tag"),
                        format!("{} 駅", route.station_count),
                        TagKind::Blue,
                        theme,
                    )),
            );
        }
        routes_tile = routes_tile.child(route_list);
    }

    col()
        .key("step-mtr-layout")
        .w_full()
        .min_w(0.0)
        .gap(CarbonSpacing::SP_05)
        .child(connection_tile)
        .child(snapshot_tile)
        .child(routes_tile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::{SocketAddr, TcpListener},
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    use futures::channel::oneshot;
    use mtr_oudia_application::{BusinessError, RouteDto, SnapshotDto};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    use crate::carbon::resolve_button_style;
    use crate::{
        app::{AppState, poll, view},
        backend::AppBackend,
        carbon::ButtonKind,
        state::AppStatus,
    };

    const DIM0_JSON: &str = r#"{
        "stations": [
            { "id": "s0", "name": "Zero Station" },
            { "id": "s1", "name": "One Station" }
        ],
        "routes": [
            {
                "id": "r0",
                "name": "Overworld Line",
                "stations": [
                    { "id": "s0", "name": "P0", "dwellTime": 1000 },
                    { "id": "s1", "name": "P1", "dwellTime": 2000 }
                ],
                "durations": [5000]
            }
        ],
        "dimensions": ["overworld", "nether"]
    }"#;

    const DIM1_JSON: &str = r#"{
        "stations": [
            { "id": "n0", "name": "Nether A" },
            { "id": "n1", "name": "Nether B" },
            { "id": "n2", "name": "Nether C" }
        ],
        "routes": [
            {
                "id": "nr0",
                "name": "Nether Line",
                "stations": [
                    { "id": "n0", "name": "Q0", "dwellTime": 1000 },
                    { "id": "n1", "name": "Q1", "dwellTime": 1000 },
                    { "id": "n2", "name": "Q2", "dwellTime": 1000 }
                ],
                "durations": [3000, 4000]
            }
        ],
        "dimensions": ["overworld", "nether"]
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
                            let request = String::from_utf8_lossy(&buf[..read]);
                            let body = if request.contains("dimension=1") {
                                DIM1_JSON
                            } else {
                                DIM0_JSON
                            };
                            let response = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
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
                "mtr-oudia-rune-step1-{label}-{}-{nonce}",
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

    fn dummy_snapshot(route_name: &str, stop_count: usize) -> SnapshotDto {
        SnapshotDto {
            routes: vec![RouteDto {
                id: "r-test".to_string(),
                name: route_name.to_string(),
                station_count: stop_count,
                stations: Vec::new(),
                total_run_millis: 0,
                total_dwell_millis: 0,
            }],
            dimensions: Vec::new(),
            api_current_time_millis: 1_000,
        }
    }

    #[test]
    fn headless_step1_renders_controls_and_syncs_manual_url_input() {
        let mut rt = run(AppState::default());
        assert_eq!(
            find_element(&rt, "endpoint-input-label").text.as_deref(),
            Some("接続先 URL")
        );
        assert_eq!(
            find_element(&rt, "detect-mtr").label.as_deref(),
            Some("自動検出")
        );
        assert_eq!(
            find_element(&rt, "fetch-snapshot").label.as_deref(),
            Some("スナップショット取得")
        );
        assert_eq!(
            find_element(&rt, "refresh-snapshot").label.as_deref(),
            Some("キャッシュ待機して再取得")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-endpoint-status-text")
                .text
                .as_deref(),
            Some("未選択")
        );

        rt.update(|_, tx| tx.focus("endpoint-input", false));
        rt.frame(0.0);
        rt.key(KeyEvent {
            key: Key::Text("http://127.0.0.1:49182/".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        pump_until(&mut rt, |state| {
            state.shell.selected_endpoint.as_deref() == Some("http://127.0.0.1:49182/")
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.endpoint_input.text, "http://127.0.0.1:49182/");
        assert_eq!(
            find_element(&rt, "step-0-summary-0-value").text.as_deref(),
            Some("http://127.0.0.1:49182/")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-endpoint-status-text")
                .text
                .as_deref(),
            Some("選択中")
        );

        // 不正な URL はバックエンド呼び出し前に検証エラーとして通知される。
        rt.update(|state, _| {
            state.endpoint_input.replace_text("not a url");
        });
        rt.frame(1.0 / 60.0);
        click(&mut rt, "fetch-snapshot");
        assert_eq!(
            rt.state.shell.status,
            AppStatus::FetchError {
                title: "接続先 URL が不正です".to_string(),
                detail: rt
                    .state
                    .shell
                    .selected_endpoint
                    .clone()
                    .map(|endpoint| format!(
                        "{endpoint}: {}",
                        MtrEndpoint::parse(&endpoint).unwrap_err()
                    ))
                    .unwrap_or_default(),
            }
        );
        assert_eq!(
            find_element(&rt, "status-notification-title")
                .text
                .as_deref(),
            Some("接続先 URL が不正です")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step1_button_labels_snapshot_summary_and_dimension_buttons() {
        let mut rt = run(AppState::default());
        let endpoint = "http://127.0.0.1:49182/";
        rt.update(|state, _| {
            state.shell.status = AppStatus::Detecting;
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "detect-mtr").label.as_deref(),
            Some("検出中...")
        );
        assert!(find_element(&rt, "detect-mtr").disabled);
        assert!(find_element(&rt, "fetch-snapshot").disabled);
        assert!(find_element(&rt, "refresh-snapshot").disabled);

        rt.update(|state, _| {
            state.shell.status = AppStatus::Fetching {
                endpoint: endpoint.to_string(),
                dimension: 1,
            };
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "fetch-snapshot").label.as_deref(),
            Some("取得中...")
        );
        assert!(find_element(&rt, "fetch-snapshot").disabled);

        rt.update(|state, _| {
            state.shell.status = AppStatus::RefreshingCache {
                endpoint: endpoint.to_string(),
                dimension: 1,
            };
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "refresh-snapshot").label.as_deref(),
            Some("キャッシュ待機中...")
        );
        assert!(find_element(&rt, "refresh-snapshot").disabled);

        rt.update(|state, _| {
            state.shell.candidates = vec![endpoint.to_string()];
            state.shell.selected_endpoint = Some(endpoint.to_string());
            let mut snapshot = dummy_snapshot("Yamanote", 30);
            snapshot.routes.push(RouteDto {
                id: "r2".to_string(),
                name: "Chuo".to_string(),
                station_count: 24,
                stations: Vec::new(),
                total_run_millis: 0,
                total_dwell_millis: 0,
            });
            snapshot.dimensions = vec![serde_json::json!("overworld"), serde_json::json!("nether")];
            state.shell.apply_snapshot_result(1, Ok(snapshot));
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-routes-value")
                .text
                .as_deref(),
            Some("2 路線")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-stops-value")
                .text
                .as_deref(),
            Some("54 駅")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-dimension-value")
                .text
                .as_deref(),
            Some("1")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-endpoint-value")
                .text
                .as_deref(),
            Some(endpoint)
        );
        assert_eq!(
            find_element(&rt, "step-mtr-route-0-name").text.as_deref(),
            Some("1. Yamanote")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-route-1-tag-text")
                .text
                .as_deref(),
            Some("24 駅")
        );
        assert_eq!(
            find_element(&rt, "dimension-select-0").label.as_deref(),
            Some("0: overworld")
        );
        assert_eq!(
            find_element(&rt, "dimension-select-1").label.as_deref(),
            Some("1: nether")
        );
        assert_eq!(
            find_element(&rt, "dimension-select-1").fill,
            resolve_button_style(&rt.state.shell.theme, ButtonKind::Primary, false).bg
        );
        assert_eq!(
            find_element(&rt, "refresh-snapshot").label.as_deref(),
            Some("キャッシュ待機して再取得")
        );
        assert!(!find_element(&rt, "refresh-snapshot").disabled);
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step1_candidate_click_switches_endpoint_and_clears_snapshot() {
        let mut rt = run(AppState::default());
        let first = "http://127.0.0.1:49182/";
        let second = "http://127.0.0.1:49183/";
        rt.update(|state, _| {
            state.shell.candidates = vec![first.to_string(), second.to_string()];
            state.shell.selected_endpoint = Some(first.to_string());
            state
                .shell
                .apply_snapshot_result(0, Ok(dummy_snapshot("Old", 10)));
            state.shell.status = AppStatus::DetectedMultiple {
                count: 2,
                selected: first.to_string(),
            };
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "endpoint-candidate-0").label.as_deref(),
            Some(first)
        );
        assert_eq!(
            find_element(&rt, "endpoint-candidate-1").label.as_deref(),
            Some(second)
        );
        click(&mut rt, "endpoint-candidate-1");
        assert_eq!(rt.state.shell.selected_endpoint.as_deref(), Some(second));
        assert!(rt.state.shell.snapshot.is_none());
        assert_eq!(rt.state.endpoint_input.text, second);
        assert_eq!(
            rt.state.shell.status,
            AppStatus::DetectedMultiple {
                count: 2,
                selected: second.to_string(),
            }
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step1_fetch_and_dimension_switch_work_against_backend() {
        let temp = TempDir::new("fetch");
        let server = MockMtrServer::start();
        let backend = AppBackend::new_with_settings_path(temp.0.join("settings.json")).unwrap();
        let mut rt = run(AppState::from_backend(backend));
        let url = server.url();
        rt.update(|state, _| {
            state.endpoint_input.replace_text(url.clone());
        });
        rt.frame(1.0 / 60.0);
        pump_until(&mut rt, |state| {
            state.shell.selected_endpoint.as_deref() == Some(url.as_str())
        });
        rt.frame(1.0 / 60.0);
        click(&mut rt, "fetch-snapshot");
        assert!(rt.state.shell.status.is_fetching());
        pump_until(&mut rt, |state| {
            matches!(state.shell.status, AppStatus::FetchSuccess { .. })
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.shell.dimension, 0);
        assert_eq!(
            find_element(&rt, "step-mtr-route-0-name").text.as_deref(),
            Some("1. Overworld Line")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-routes-value")
                .text
                .as_deref(),
            Some("1 路線")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-stops-value")
                .text
                .as_deref(),
            Some("2 駅")
        );
        assert_eq!(
            find_element(&rt, "dimension-select-0").label.as_deref(),
            Some("0: overworld")
        );
        assert_eq!(
            find_element(&rt, "dimension-select-1").label.as_deref(),
            Some("1: nether")
        );

        click(&mut rt, "dimension-select-1");
        pump_until(&mut rt, |state| {
            state.shell.dimension == 1
                && matches!(state.shell.status, AppStatus::FetchSuccess { .. })
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step-mtr-route-0-name").text.as_deref(),
            Some("1. Nether Line")
        );
        assert_eq!(
            find_element(&rt, "step-mtr-snapshot-stops-value")
                .text
                .as_deref(),
            Some("3 駅")
        );
        assert_eq!(
            find_element(&rt, "step-0-summary-1-value").text.as_deref(),
            Some("1")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }

    #[test]
    fn headless_step1_stale_snapshot_response_is_ignored() {
        let mut rt = run(AppState::default());
        let stale_generation = rt.state.shell.next_snapshot_request();
        let (stale_tx, stale_rx) = oneshot::channel::<Result<SnapshotDto, BusinessError>>();
        rt.state
            .spawn_backend_result(stale_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_snapshot_result_if_current(stale_generation, 0, result);
                }
            });
        let current_generation = rt.state.shell.next_snapshot_request();
        let (current_tx, current_rx) = oneshot::channel::<Result<SnapshotDto, BusinessError>>();
        rt.state
            .spawn_backend_result(current_rx, move |shell, outcome| {
                if let Ok(result) = outcome {
                    shell.apply_snapshot_result_if_current(current_generation, 1, result);
                }
            });

        stale_tx
            .send(Ok(dummy_snapshot("Stale Route", 99)))
            .unwrap();
        current_tx
            .send(Ok(dummy_snapshot("Current Route", 2)))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while rt.state.updates.pending_count() < 2 {
            assert!(Instant::now() < deadline, "timed out queuing responses");
            thread::sleep(Duration::from_millis(5));
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.updates.pending_count(), 0);
        assert_eq!(rt.state.shell.dimension, 1);
        assert_eq!(
            rt.state.shell.snapshot.as_ref().unwrap().routes[0].name,
            "Current Route"
        );
        assert!(matches!(
            rt.state.shell.status,
            AppStatus::FetchSuccess {
                route_count: 1,
                stop_count: 2
            }
        ));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            find_element(&rt, "step-mtr-route-0-name").text.as_deref(),
            Some("1. Current Route")
        );
        assert!(rt.take_duplicate_keys().is_empty());
    }
}
