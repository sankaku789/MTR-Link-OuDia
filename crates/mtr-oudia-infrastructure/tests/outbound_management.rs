use mtr_oudia_application::{
    ApplicationError, ConversionService, ConversionSessionStore, MtrApiClient, MtrEndpoint,
    MtrSnapshotResponse, async_trait,
};
use mtr_oudia_domain::{MtrNetworkSnapshot, MtrRouteSnapshot, MtrStopSnapshot, ServiceTimeMillis};
use mtr_oudia_infrastructure::{
    FileOudiaRepository, JsonSettingsRepository, SafeOudiaWriter, WindowsListeningPortProvider,
};
use std::sync::Mutex;

struct Client(Mutex<(String, String)>);
struct FailingObaClient(Client);
#[async_trait]
impl MtrApiClient for FailingObaClient {
    async fn fetch_snapshot(
        &self,
        endpoint: &MtrEndpoint,
        dimension: u32,
    ) -> Result<MtrSnapshotResponse, ApplicationError> {
        self.0.fetch_snapshot(endpoint, dimension).await
    }
    async fn fetch_arrivals(
        &self,
        endpoint: &MtrEndpoint,
        dimension: u32,
        station_id: &str,
    ) -> Result<mtr_oudia_application::ArrivalsDto, ApplicationError> {
        self.0.fetch_arrivals(endpoint, dimension, station_id).await
    }
    async fn fetch_oba_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        _: &str,
        _: &str,
    ) -> Result<mtr_oudia_application::ObaArrivalsDto, ApplicationError> {
        Err(ApplicationError::InvalidResponse {
            reason: "OBA予定の取得失敗".into(),
        })
    }
}

#[tokio::test]
async fn oba_failure_does_not_overwrite_a_saved_runtime() {
    let directory = tempfile::tempdir().unwrap();
    let settings = JsonSettingsRepository::new(directory.path().join("settings.json"));
    let client = FailingObaClient(Client(Mutex::new(("2".into(), "1".into()))));
    let ports = WindowsListeningPortProvider;
    let repository = FileOudiaRepository;
    let saver = SafeOudiaWriter::new();
    let service = ConversionService::new(
        ConversionSessionStore::new(2),
        &ports,
        &client,
        &repository,
        &settings,
        &saver,
    );
    let session = service.create_session();
    service
        .fetch_mtr_snapshot(
            &session,
            &MtrEndpoint::parse("http://127.0.0.1/").unwrap(),
            0,
        )
        .await
        .unwrap();
    service
        .save_manual_outbound_decimal(&session, "0000000000000001", 43.597)
        .unwrap();
    let before = std::fs::read(directory.path().join("settings.json")).unwrap();
    let error = service
        .measure_and_save_outbound(&session, "0000000000000001", "00:00:00", "+00:00")
        .await
        .unwrap_err();
    assert_eq!(error.detail.as_deref(), Some("OBA予定の取得失敗"));
    assert_eq!(
        std::fs::read(directory.path().join("settings.json")).unwrap(),
        before
    );
}
#[async_trait]
impl MtrApiClient for Client {
    async fn fetch_oba_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        route_id: &str,
        platform_id: &str,
    ) -> Result<mtr_oudia_application::ObaArrivalsDto, ApplicationError> {
        assert_eq!(route_id, "0000000000000001");
        assert_eq!(platform_id, "0000000000000009");
        Ok(mtr_oudia_application::ObaArrivalsDto {
            current_time_millis: 0,
            arrivals: vec![mtr_oudia_application::ObaArrivalDto {
                route_id: mtr_oudia_domain::MtrId::from_java_long(1),
                platform_id: mtr_oudia_domain::MtrId::from_java_long(9),
                stop_sequence: 0,
                block_trip_sequence: 0,
                arrival: 77_000,
                departure: 107_000,
            }],
            route_ambiguous: false,
        })
    }
    async fn fetch_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        station_id: &str,
    ) -> Result<mtr_oudia_application::ArrivalsDto, ApplicationError> {
        assert_eq!(station_id, "0000000000000002");
        Ok(mtr_oudia_application::ArrivalsDto {
            current_time_millis: 1000,
            arrivals: vec![mtr_oudia_application::ArrivalDto {
                route_id: mtr_oudia_domain::MtrId::from_java_long(1),
                platform_id: mtr_oudia_domain::MtrId::from_java_long(9),
                platform_name: "1".into(),
                arrival: 77_000,
                departure: 107_000,
                deviation: 0,
                realtime: false,
                departure_index: 0,
            }],
        })
    }
    async fn fetch_snapshot(
        &self,
        endpoint: &MtrEndpoint,
        dimension: u32,
    ) -> Result<MtrSnapshotResponse, ApplicationError> {
        let (station, platform) = self.0.lock().unwrap().clone();
        let route = MtrRouteSnapshot::new(
            "0000000000000001",
            "中央線",
            vec![station.clone(), "3".into()],
            vec![
                MtrStopSnapshot::new(
                    station,
                    "始発駅",
                    platform,
                    ServiceTimeMillis::new(0).unwrap(),
                    Some(ServiceTimeMillis::new(1000).unwrap()),
                )
                .unwrap(),
                MtrStopSnapshot::new("3", "終点", "2", ServiceTimeMillis::new(0).unwrap(), None)
                    .unwrap(),
            ],
        )
        .unwrap();
        Ok(MtrSnapshotResponse {
            snapshot: MtrNetworkSnapshot::new(
                endpoint.as_url().to_string(),
                dimension,
                0,
                0,
                vec![route],
            )
            .unwrap(),
            available_dimensions: vec![],
        })
    }
}

#[tokio::test]
async fn manual_save_and_reload_work_without_any_oudia_file() {
    let directory = tempfile::tempdir().unwrap();
    let settings = JsonSettingsRepository::new(directory.path().join("settings.json"));
    let client = Client(Mutex::new(("2".into(), "1".into())));
    let ports = WindowsListeningPortProvider;
    let repository = FileOudiaRepository;
    let saver = SafeOudiaWriter::new();
    let service = ConversionService::new(
        ConversionSessionStore::new(2),
        &ports,
        &client,
        &repository,
        &settings,
        &saver,
    );
    let session = service.create_session();
    let endpoint = MtrEndpoint::parse("http://127.0.0.1/").unwrap();
    service
        .fetch_mtr_snapshot(&session, &endpoint, 0)
        .await
        .unwrap();
    assert!(
        service
            .outbound_status(&session, "0000000000000001")
            .unwrap()
            .setting
            .is_none()
    );
    assert!(
        service
            .save_manual_outbound(&session, "0000000000000001", -1)
            .is_err()
    );
    let status = service
        .save_manual_outbound(&session, "0000000000000001", 107)
        .unwrap();
    assert!(status.valid);
    assert!(status.duration_label.contains("1分47秒"));
    let new_service = ConversionService::new(
        ConversionSessionStore::new(2),
        &ports,
        &client,
        &repository,
        &settings,
        &saver,
    );
    let new_session = new_service.create_session();
    new_service
        .fetch_mtr_snapshot(&new_session, &endpoint, 0)
        .await
        .unwrap();
    let status = new_service
        .outbound_status(&new_session, "0000000000000001")
        .unwrap();
    assert!(status.valid);
    assert_eq!(status.setting.unwrap().runtime.millis(), 107_000);
    let decimal = new_service
        .save_manual_outbound_decimal(&new_session, "0000000000000001", 13.5)
        .unwrap();
    assert_eq!(decimal.setting.unwrap().runtime.millis(), 13_500);
    assert!(decimal.duration_label.contains("0分13.5秒"));
    for invalid in [-0.1, f64::NAN, f64::INFINITY, f64::MAX] {
        assert!(
            new_service
                .save_manual_outbound_decimal(&new_session, "0000000000000001", invalid)
                .is_err()
        );
    }
    let measured = new_service
        .measure_and_save_outbound(&new_session, "0000000000000001", "00:00:00", "+00:00")
        .await
        .unwrap();
    assert!(measured.valid);
    assert_eq!(
        measured.setting.as_ref().unwrap().source,
        mtr_oudia_application::OutboundRuntimeSource::Measured
    );
    assert_eq!(measured.setting.as_ref().unwrap().runtime.millis(), 77_000);
    assert_eq!(measured.setting.as_ref().unwrap().measured_at, 0);
}

#[tokio::test]
async fn station_or_platform_changes_make_saved_value_stale_without_deleting_it() {
    let directory = tempfile::tempdir().unwrap();
    let settings = JsonSettingsRepository::new(directory.path().join("settings.json"));
    let client = Client(Mutex::new(("2".into(), "1".into())));
    let ports = WindowsListeningPortProvider;
    let repository = FileOudiaRepository;
    let saver = SafeOudiaWriter::new();
    let service = ConversionService::new(
        ConversionSessionStore::new(2),
        &ports,
        &client,
        &repository,
        &settings,
        &saver,
    );
    let session = service.create_session();
    let endpoint = MtrEndpoint::parse("http://127.0.0.1/").unwrap();
    service
        .fetch_mtr_snapshot(&session, &endpoint, 0)
        .await
        .unwrap();
    service
        .save_manual_outbound(&session, "0000000000000001", 107)
        .unwrap();
    // Older records omit the timing basis and contain first-station dwell.
    let settings_path = directory.path().join("settings.json");
    let original = std::fs::read_to_string(&settings_path).unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&original).unwrap();
    legacy["outbound_runtimes"][0]
        .as_object_mut()
        .unwrap()
        .remove("runtime_basis");
    std::fs::write(&settings_path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let old_status = service
        .outbound_status(&session, "0000000000000001")
        .unwrap();
    assert!(!old_status.valid);
    assert!(old_status.setting.is_some());
    assert!(old_status.message.unwrap().contains("停車時間"));
    std::fs::write(&settings_path, original).unwrap();
    for changed in [("4", "1"), ("2", "2")] {
        *client.0.lock().unwrap() = (changed.0.into(), changed.1.into());
        service
            .fetch_mtr_snapshot(&session, &endpoint, 0)
            .await
            .unwrap();
        let status = service
            .outbound_status(&session, "0000000000000001")
            .unwrap();
        assert!(!status.valid);
        assert!(status.setting.is_some());
        assert!(status.message.unwrap().contains("再測定"));
    }
    *client.0.lock().unwrap() = ("2".into(), "1".into());
    service
        .fetch_mtr_snapshot(&session, &endpoint, 0)
        .await
        .unwrap();
    assert!(
        service
            .outbound_status(&session, "0000000000000001")
            .unwrap()
            .valid
    );
    service
        .fetch_mtr_snapshot(&session, &endpoint, 1)
        .await
        .unwrap();
    assert!(
        service
            .outbound_status(&session, "0000000000000001")
            .unwrap()
            .setting
            .is_none()
    );
}
