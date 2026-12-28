use mtr_oudia_application::{
    ApplicationError, MtrApiClient, MtrEndpoint, MtrSnapshotResponse, async_trait,
    measure_outbound_runtime,
};
use mtr_oudia_application::{ArrivalDto, ArrivalsDto, measure_arrivals};
use mtr_oudia_domain::{MtrId, MtrRouteSnapshot, MtrStopSnapshot, ServiceTimeMillis};

struct Client;
#[async_trait]
impl MtrApiClient for Client {
    async fn fetch_oba_arrivals(
        &self,
        _: &MtrEndpoint,
        dimension: u32,
        route_id: &str,
        platform_id: &str,
    ) -> Result<mtr_oudia_application::ObaArrivalsDto, ApplicationError> {
        assert_eq!(dimension, 2);
        assert_eq!(route_id, "FFFFFFFFFFFFFFFF");
        assert_eq!(platform_id, "0000000000000002");
        let a = arrival();
        Ok(mtr_oudia_application::ObaArrivalsDto {
            current_time_millis: 10_800_000,
            arrivals: vec![mtr_oudia_application::ObaArrivalDto {
                route_id: a.route_id,
                platform_id: a.platform_id,
                stop_sequence: 0,
                block_trip_sequence: 0,
                arrival: a.arrival,
                departure: a.departure,
            }],
            route_ambiguous: false,
        })
    }
    async fn fetch_snapshot(
        &self,
        _: &MtrEndpoint,
        _: u32,
    ) -> Result<MtrSnapshotResponse, ApplicationError> {
        panic!("measurement must not fetch or alter OuDia/snapshot")
    }
    async fn fetch_arrivals(
        &self,
        _: &MtrEndpoint,
        dimension: u32,
        station_id: &str,
    ) -> Result<ArrivalsDto, ApplicationError> {
        assert_eq!(dimension, 2);
        assert_eq!(station_id, "0000000000000001");
        // map arrivalsには同一ホームの先頭便と折返し便が両方返る。
        let mut returning = arrival();
        returning.arrival += 600_000;
        returning.departure += 600_000;
        Ok(response(vec![arrival(), returning]))
    }
}

#[tokio::test]
async fn measurement_use_case_needs_no_oudia_file_or_conversion_candidate() {
    let result = measure_outbound_runtime(
        &Client,
        &MtrEndpoint::parse("http://127.0.0.1/").unwrap(),
        2,
        &route(),
        "12:00:00",
        "+09:00",
    )
    .await
    .unwrap();
    assert_eq!(result.runtime.millis(), 77_000);
    assert_eq!(result.dimension, 2);
}

struct AmbiguousObaClient {
    map_arrivals: Vec<ArrivalDto>,
    oba_arrivals: Vec<mtr_oudia_application::ObaArrivalDto>,
}

#[async_trait]
impl MtrApiClient for AmbiguousObaClient {
    async fn fetch_oba_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        _: &str,
        _: &str,
    ) -> Result<mtr_oudia_application::ObaArrivalsDto, ApplicationError> {
        Ok(mtr_oudia_application::ObaArrivalsDto {
            current_time_millis: 10_800_000,
            arrivals: self.oba_arrivals.clone(),
            route_ambiguous: true,
        })
    }
    async fn fetch_snapshot(
        &self,
        _: &MtrEndpoint,
        _: u32,
    ) -> Result<MtrSnapshotResponse, ApplicationError> {
        panic!("measurement must not fetch snapshot")
    }
    async fn fetch_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        _: &str,
    ) -> Result<ArrivalsDto, ApplicationError> {
        Ok(response(self.map_arrivals.clone()))
    }
}

#[tokio::test]
async fn ambiguous_oba_route_is_disambiguated_by_map_arrivals_with_deviation() {
    let mut other_map = arrival();
    other_map.route_id = MtrId::from_java_long(99);
    other_map.arrival = 10_830_000;
    other_map.departure = 10_860_000;

    // リアルタイム遅延があっても arrival - deviation で予定時刻と一致させる。
    let mut target_map = arrival();
    target_map.deviation = 5_000;
    target_map.arrival += 5_000;
    target_map.departure += 5_000;

    let other_oba = mtr_oudia_application::ObaArrivalDto {
        route_id: arrival().route_id,
        platform_id: arrival().platform_id,
        stop_sequence: 0,
        block_trip_sequence: 0,
        arrival: 10_830_000,
        departure: 10_860_000,
    };
    let target_oba = mtr_oudia_application::ObaArrivalDto {
        route_id: arrival().route_id,
        platform_id: arrival().platform_id,
        stop_sequence: 0,
        block_trip_sequence: 0,
        arrival: arrival().arrival,
        departure: arrival().departure,
    };

    let client = AmbiguousObaClient {
        map_arrivals: vec![other_map, target_map],
        oba_arrivals: vec![other_oba, target_oba],
    };
    let result = measure_outbound_runtime(
        &client,
        &MtrEndpoint::parse("http://127.0.0.1/").unwrap(),
        2,
        &route(),
        "12:00:00",
        "+09:00",
    )
    .await
    .unwrap();
    assert_eq!(result.runtime.millis(), 77_000);
}

#[tokio::test]
async fn ambiguous_oba_route_rejects_same_scheduled_time_collision_with_other_route() {
    let mut other_map = arrival();
    other_map.route_id = MtrId::from_java_long(99);
    let target_oba = mtr_oudia_application::ObaArrivalDto {
        route_id: arrival().route_id,
        platform_id: arrival().platform_id,
        stop_sequence: 0,
        block_trip_sequence: 0,
        arrival: arrival().arrival,
        departure: arrival().departure,
    };
    let client = AmbiguousObaClient {
        map_arrivals: vec![other_map, arrival()],
        oba_arrivals: vec![target_oba],
    };
    let error = measure_outbound_runtime(
        &client,
        &MtrEndpoint::parse("http://127.0.0.1/").unwrap(),
        2,
        &route(),
        "12:00:00",
        "+09:00",
    )
    .await
    .unwrap_err();
    assert!(error.message.contains("別路線"));
}

struct NextDayFallbackClient {
    route_ambiguous: bool,
}

#[async_trait]
impl MtrApiClient for NextDayFallbackClient {
    async fn fetch_oba_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        _: &str,
        _: &str,
    ) -> Result<mtr_oudia_application::ObaArrivalsDto, ApplicationError> {
        let mut next_day = arrival();
        next_day.arrival += 86_400_000;
        next_day.departure += 86_400_000;
        Ok(mtr_oudia_application::ObaArrivalsDto {
            // 12:00:30 JST (現在時刻が12:00:00を過ぎているため翌日12:00:00発を探す)
            current_time_millis: 10_830_000,
            arrivals: vec![mtr_oudia_application::ObaArrivalDto {
                route_id: next_day.route_id,
                platform_id: next_day.platform_id,
                stop_sequence: 0,
                block_trip_sequence: 0,
                arrival: next_day.arrival,
                departure: next_day.departure,
            }],
            route_ambiguous: self.route_ambiguous,
        })
    }
    async fn fetch_snapshot(
        &self,
        _: &MtrEndpoint,
        _: u32,
    ) -> Result<MtrSnapshotResponse, ApplicationError> {
        panic!("measurement must not fetch snapshot")
    }
    async fn fetch_arrivals(
        &self,
        _: &MtrEndpoint,
        _: u32,
        _: &str,
    ) -> Result<ArrivalsDto, ApplicationError> {
        // 翌日着(24時間+47秒先)はmap arrivalsの24時間範囲外のため当日便のみ返す。
        Ok(ArrivalsDto {
            current_time_millis: 10_830_000,
            arrivals: vec![arrival()],
        })
    }
}

#[tokio::test]
async fn falls_back_to_oba_for_beyond_24h_only_when_route_is_unique_in_oba() {
    let ok = measure_outbound_runtime(
        &NextDayFallbackClient {
            route_ambiguous: false,
        },
        &MtrEndpoint::parse("http://127.0.0.1/").unwrap(),
        2,
        &route(),
        "12:00:00",
        "+09:00",
    )
    .await
    .unwrap();
    assert_eq!(ok.runtime.millis(), 77_000);

    let err = measure_outbound_runtime(
        &NextDayFallbackClient {
            route_ambiguous: true,
        },
        &MtrEndpoint::parse("http://127.0.0.1/").unwrap(),
        2,
        &route(),
        "12:00:00",
        "+09:00",
    )
    .await
    .unwrap_err();
    assert!(err.message.contains("発車候補がありません"));
}

fn route() -> MtrRouteSnapshot {
    MtrRouteSnapshot {
        route_id: "FFFFFFFFFFFFFFFF".into(),
        display_name: "中央線".into(),
        stations_signature: vec![],
        stops: vec![MtrStopSnapshot {
            station_id: "0000000000000001".into(),
            station_name: "始発".into(),
            platform_name: "1".into(),
            dwell_millis: ServiceTimeMillis::new(30_000).unwrap(),
            run_millis_to_next: None,
        }],
    }
}
fn arrival() -> ArrivalDto {
    ArrivalDto {
        route_id: MtrId::from_java_long(-1),
        platform_id: MtrId::from_java_long(2),
        platform_name: "1".into(),
        arrival: 10_877_000,
        departure: 10_907_000,
        realtime: false,
        deviation: 0,
        departure_index: 0,
    }
}
fn response(arrivals: Vec<ArrivalDto>) -> ArrivalsDto {
    ArrivalsDto {
        current_time_millis: 10_800_000,
        arrivals,
    }
}

#[test]
fn measures_first_arrival_in_minecraft_timezone_excluding_station_dwell() {
    let measured = measure_arrivals(
        0,
        &route(),
        "12:00:00",
        "+09:00",
        &response(vec![arrival()]),
    )
    .unwrap();
    assert_eq!(measured.runtime.millis(), 77_000);
    assert_eq!(measured.measured_at, 10_800_000);
}

#[test]
fn wraps_midnight_and_supports_non_jst_timezone() {
    let mut a = arrival();
    a.arrival = 30_000;
    a.departure = 40_000;
    assert_eq!(
        measure_arrivals(
            0,
            &route(),
            "23:59:10",
            "+00:00",
            &response(vec![a.clone()])
        )
        .unwrap()
        .runtime
        .millis(),
        80_000
    );
    assert_eq!(
        measure_arrivals(0, &route(), "18:59:10", "-05:00", &response(vec![a]))
            .unwrap()
            .runtime
            .millis(),
        80_000
    );
}

#[test]
fn uses_earliest_candidate_and_rejects_same_time_duplicates() {
    assert!(measure_arrivals(0, &route(), "12:00:00", "+09:00", &response(vec![])).is_err());

    let mut later = arrival();
    later.arrival += 60_000;
    later.departure += 60_000;
    assert_eq!(
        measure_arrivals(
            0,
            &route(),
            "12:00:00",
            "+09:00",
            &response(vec![later, arrival()])
        )
        .unwrap()
        .runtime
        .millis(),
        77_000
    );

    let mut same_time = arrival();
    same_time.departure += 1_000;
    assert!(
        measure_arrivals(
            0,
            &route(),
            "12:00:00",
            "+09:00",
            &response(vec![arrival(), same_time])
        )
        .is_err()
    );
}

#[test]
fn filters_selected_route_and_first_platform() {
    let mut other_route = arrival();
    other_route.route_id = MtrId::from_java_long(3);
    let mut other_platform = arrival();
    other_platform.platform_name = "2".into();
    assert_eq!(
        measure_arrivals(
            0,
            &route(),
            "12:00:00",
            "+09:00",
            &response(vec![other_route, other_platform, arrival()])
        )
        .unwrap()
        .runtime
        .millis(),
        77_000
    );
}

#[test]
fn rejects_invalid_clock_offset_and_missing_first_platform() {
    for clock in ["24:00:00", "12:60:00", "12:00:60", "-1:00:00", "12:00"] {
        assert!(
            measure_arrivals(0, &route(), clock, "+00:00", &response(vec![arrival()])).is_err()
        );
    }
    for offset in ["JST", "+24:00", "+09:60", "09:00"] {
        assert!(
            measure_arrivals(0, &route(), "12:00:00", offset, &response(vec![arrival()])).is_err()
        );
    }
    let mut r = route();
    r.stops[0].platform_name.clear();
    assert!(measure_arrivals(0, &r, "12:00:00", "+09:00", &response(vec![arrival()])).is_err());
}
