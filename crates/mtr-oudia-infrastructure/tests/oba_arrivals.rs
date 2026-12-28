use mtr_oudia_infrastructure::parse_oba_arrivals_response;

const MAP: &str = r#"{"code":200,"data":{"routes":[
{"id":"F6D1D37EBAB2A77A","name":"進急線北行||快速","number":"快速|RAPID","color":15819777,"stations":[{"id":"A399F8122E7B42B0","name":"1"}]},
{"id":"C2BE3EB9602EC029","name":"進急線南行||快速","number":"快速|RAPID","color":15819777,"stations":[{"id":"A399F8122E7B42B0","name":"1"}]}
]}}"#;
const OBA: &str = r#"{"code":200,"currentTime":1791120803982,"data":{"entry":{
"stopId":"437E2294003812E9","arrivalsAndDepartures":[
{"routeId":"F16401","routeLongName":"進急線北行","routeShortName":"快速 RAPID",
"stopId":"437E2294003812E9","stopSequence":0,"blockTripSequence":0,
"scheduledArrivalTime":1791119023597,"scheduledDepartureTime":1791119063597,
"predictedArrivalTime":1791119999999,"predictedDepartureTime":1791119999999}
]}}}"#;
fn parse(
    map: &str,
    oba: &str,
) -> Result<mtr_oudia_application::ObaArrivalsDto, mtr_oudia_application::ApplicationError> {
    parse_oba_arrivals_response(map, oba, "F6D1D37EBAB2A77A", "437E2294003812E9")
}

#[test]
fn matches_color_and_formatted_names_uses_only_scheduled_integer_milliseconds() {
    let result = parse(MAP, OBA).unwrap();
    assert!(!result.route_ambiguous);
    assert_eq!(result.arrivals.len(), 1);
    assert_eq!(result.arrivals[0].route_id.to_hex(), "F6D1D37EBAB2A77A");
    assert_eq!(result.arrivals[0].arrival, 1791119023597);
    assert_eq!(
        result.arrivals[0].departure - result.arrivals[0].arrival,
        40_000
    );
    assert!(
        parse(MAP, &OBA.replace("進急線北行", "進急線南行"))
            .unwrap()
            .arrivals
            .is_empty()
    );
}

#[test]
fn marks_same_color_and_names_collision_as_ambiguous_instead_of_guessing_route() {
    let result = parse(&MAP.replace("進急線南行", "進急線北行"), OBA).unwrap();
    assert!(result.route_ambiguous);
    assert_eq!(result.arrivals.len(), 1);
}

#[test]
fn distinguishes_names_lost_after_delimiter_using_first_station_platform_and_stop_count() {
    let mut map: serde_json::Value = serde_json::from_str(MAP).unwrap();
    map["data"]["routes"][0]["name"] = "進急線北行||快速||ｶｺﾞ運用".into();
    map["data"]["routes"][1]["name"] = "進急線北行||快速||ｽﾅ運用".into();
    map["data"]["routes"][1]["stations"][0]["name"] = "2".into();
    let result = parse(&map.to_string(), OBA).unwrap();
    assert!(!result.route_ambiguous);
    assert_eq!(result.arrivals.len(), 1);
    assert_eq!(result.arrivals[0].route_id.to_hex(), "F6D1D37EBAB2A77A");

    // 同じホーム名でも始発駅が違う路線は区別できる。
    map["data"]["routes"][1]["stations"][0]["name"] = "1".into();
    map["data"]["routes"][1]["stations"][0]["id"] = "CBA0ACCD099C3808".into();
    let result = parse(&map.to_string(), OBA).unwrap();
    assert!(!result.route_ambiguous);
    assert_eq!(result.arrivals.len(), 1);

    // 始発駅・ホームが同じでも停車駅数(totalStopsInTrip)が違えば区別できる。
    map["data"]["routes"][1]["stations"][0]["id"] = "A399F8122E7B42B0".into();
    map["data"]["routes"][1]["stations"] = serde_json::json!([
        {"id": "A399F8122E7B42B0", "name": "1"},
        {"id": "CBA0ACCD099C3808", "name": "2"}
    ]);
    let oba_with_stops = OBA.replace(
        "\"stopSequence\":0",
        "\"stopSequence\":0,\"totalStopsInTrip\":1",
    );
    let result = parse(&map.to_string(), &oba_with_stops).unwrap();
    assert!(!result.route_ambiguous);
    assert_eq!(result.arrivals.len(), 1);
    let oba_other_stops = OBA.replace(
        "\"stopSequence\":0",
        "\"stopSequence\":0,\"totalStopsInTrip\":2",
    );
    assert!(
        parse(&map.to_string(), &oba_other_stops)
            .unwrap()
            .arrivals
            .is_empty()
    );

    // 始発駅・ホーム・停車駅数まで同じならOBA単体では曖昧フラグを立てる。
    map["data"]["routes"][1]["stations"] = serde_json::json!([
        {"id": "A399F8122E7B42B0", "name": "1"}
    ]);
    let result = parse(&map.to_string(), &oba_with_stops).unwrap();
    assert!(result.route_ambiguous);
    assert_eq!(result.arrivals.len(), 1);
}

#[test]
fn refuses_missing_first_stop_and_does_not_adopt_noninitial_stop_with_same_name() {
    let mut map: serde_json::Value = serde_json::from_str(MAP).unwrap();
    map["data"]["routes"][0]["stations"] = serde_json::json!([]);
    assert!(parse(&map.to_string(), OBA).is_err());
    assert!(
        parse(
            MAP,
            &OBA.replace("\"stopSequence\":0", "\"stopSequence\":14")
        )
        .unwrap()
        .arrivals
        .is_empty()
    );
}

#[test]
fn rejects_bad_status_schema_platform_and_unsafe_timestamps() {
    for bad in [
        OBA.replace("\"code\":200", "\"code\":500"),
        OBA.replace("1791119023597", "1791119023597.5"),
        OBA.replace("1791119023597", "9007199254740992"),
        OBA.replace("1791119063597", "0"),
        OBA.replace("437E2294003812E9", "8000000000000000"),
        OBA.replace("\"blockTripSequence\":0", "\"blockTripSequence\":-1"),
        "{}".into(),
    ] {
        assert!(parse(MAP, &bad).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn http_reads_map_and_oba_with_exact_platform_hex_and_shared_endpoint() {
    use mtr_oudia_application::{MtrApiClient, MtrEndpoint};
    use mtr_oudia_infrastructure::ReqwestMtrApiClient;
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint =
        MtrEndpoint::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let server = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for body in [MAP, OBA] {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                .unwrap();
            let mut request = Vec::new();
            let mut buffer = [0u8; 4096];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut buffer).unwrap();
                assert!(n > 0);
                request.extend_from_slice(&buffer[..n]);
            }
            requests.push(String::from_utf8(request).unwrap());
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
        requests
    });
    let response = ReqwestMtrApiClient::new()
        .unwrap()
        .fetch_oba_arrivals(&endpoint, 2, "F6D1D37EBAB2A77A", "437E2294003812E9")
        .await
        .unwrap();
    assert_eq!(response.arrivals[0].arrival, 1791119023597);
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("GET /mtr/api/map/stations-and-routes?dimension=2 HTTP/1.1"));
    assert!(requests[1].starts_with("GET /oba/api/where/arrivals-and-departures-for-stop/437E2294003812E9?dimension=2&minutesBefore=1440&minutesAfter=2880 HTTP/1.1"));
}
