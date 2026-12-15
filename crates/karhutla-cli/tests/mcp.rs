use serde_json::{json, Value};
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const HEADER: &str = "latitude,longitude,bright_ti4,scan,track,acq_date,acq_time,satellite,instrument,confidence,version,bright_ti5,frp,daynight,type\n";
const AREA: &str = r#"{"type":"Feature","properties":{"name":"Blok A"},"geometry":
{"type":"Polygon","coordinates":[[[110.0,-2.1],[110.1,-2.1],[110.1,-2.0],[110.0,-2.0],[110.0,-2.1]]]}}"#;

fn row(lat: f64, lon: f64, date: &str, satellite: &str, confidence: &str) -> String {
    format!(
        "{lat:.4},{lon:.4},330,0.4,0.4,{date},0600,{satellite},VIIRS,{confidence},2,290,2.0,D,0\n"
    )
}

fn files(name: &str) -> (PathBuf, PathBuf) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = HEADER.to_string();
    a += &row(-9.5, 100.5, "2014-03-01", "N", "l");
    a += &row(-2.05, 110.05, "2015-09-01", "N", "n");
    a += &row(-2.052, 110.052, "2015-09-02", "N", "n");
    let mut b = HEADER.to_string();
    b += &row(-2.02, 110.02, "2017-08-10", "N", "n");
    b += &row(-9.5, 100.5, "2018-03-01", "N", "l");
    std::fs::write(dir.join("a.csv"), a).unwrap();
    std::fs::write(dir.join("b.csv"), b).unwrap();
    (dir.join("a.csv"), dir.join("b.csv"))
}

/// Sends the lines, closes stdin, and returns every line the server wrote.
fn session(input: &[PathBuf], lines: &[String]) -> Vec<Value> {
    let mut args = vec!["mcp".to_string(), "--input".into()];
    args.extend(input.iter().map(|p| p.to_str().unwrap().to_string()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for l in lines {
        writeln!(stdin, "{l}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("not JSON: {l}: {e}")))
        .collect()
}

fn call(id: i64, name: &str, arguments: Value) -> String {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":arguments}})
        .to_string()
}

#[test]
fn speaks_the_protocol_and_lists_its_tools() {
    let (a, b) = files("protocol");
    let out = session(
        &[a, b],
        &[
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}).to_string(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}).to_string(),
            json!({"jsonrpc":"2.0","id":3,"method":"ping"}).to_string(),
            json!({"jsonrpc":"2.0","id":4,"method":"nope"}).to_string(),
            "this is not json".to_string(),
        ],
    );
    // The notification gets no answer: five lines for six inputs.
    assert_eq!(out.len(), 5, "{out:?}");
    assert_eq!(out[0]["id"], 1);
    assert_eq!(out[0]["result"]["serverInfo"]["name"], "karhutla");
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-03-26");
    assert!(out[0]["result"]["capabilities"]["tools"].is_object());
    let tools: Vec<&str> = out[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(tools, ["data_info", "area_report"]);
    for t in out[1]["result"]["tools"].as_array().unwrap() {
        assert_eq!(t["inputSchema"]["type"], "object");
        assert!(t["description"].as_str().unwrap().len() > 40);
    }
    assert_eq!(out[2]["result"], json!({}));
    assert_eq!(out[3]["error"]["code"], -32601);
    assert_eq!(out[4]["error"]["code"], -32700);
    assert!(out[4]["id"].is_null());
}

#[test]
fn reports_an_area_and_the_data_it_rests_on() {
    let (a, b) = files("report");
    let out = session(
        &[a, b],
        &[
            call(1, "data_info", json!({})),
            call(
                2,
                "area_report",
                json!({ "area": serde_json::from_str::<Value>(AREA).unwrap() }),
            ),
            // The area may also be given as GeoJSON text.
            call(
                3,
                "area_report",
                json!({ "area": AREA, "periods": [2, 10] }),
            ),
        ],
    );
    let text = |v: &Value| -> Value {
        assert_eq!(v["result"]["isError"], false, "{v}");
        serde_json::from_str(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    let info = text(&out[0]);
    assert_eq!(info["satellite"], "S-NPP");
    assert_eq!(info["record"]["first_year"], 2014);
    assert_eq!(info["record"]["last_year"], 2018);
    assert_eq!(info["inputs"].as_array().unwrap().len(), 2);
    assert!(info["data_gaps"].is_array());
    let r = text(&out[1]);
    assert_eq!(r["schema"], "karhutla.area-report/1");
    assert_eq!(r["satellite"], "S-NPP");
    assert_eq!(r["area"]["name"], "Blok A");
    assert_eq!(r["summary"]["years_with_fire"], 2);
    assert!(r["years"][1]["days_without_data"].as_u64().is_some());
    assert_eq!(r["run"]["inputs"].as_array().unwrap().len(), 2);
    let r2 = text(&out[2]);
    assert_eq!(r2["return_periods"].as_array().unwrap().len(), 2);
}

#[test]
fn mistakes_are_tool_errors_the_agent_can_read() {
    let (a, b) = files("errors");
    let out = session(
        &[a, b],
        &[
            call(
                1,
                "area_report",
                json!({ "area": {"type":"Point","coordinates":[110.0,-2.0]} }),
            ),
            call(2, "area_report", json!({})),
            call(3, "area_report", json!({ "area": AREA, "periods": [0.5] })),
            call(4, "no_such_tool", json!({})),
        ],
    );
    for (i, needle) in [(0, "Polygon"), (1, "area"), (2, "period")] {
        assert_eq!(out[i]["result"]["isError"], true, "{}", out[i]);
        let msg = out[i]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(msg.contains(needle), "{msg}");
    }
    assert_eq!(out[3]["error"]["code"], -32602);
}

#[test]
fn refuses_to_start_on_bad_input() {
    let (a, _) = files("bad");
    let run = Command::new(env!("CARGO_BIN_EXE_karhutla"))
        .args(["mcp", "--input", a.to_str().unwrap(), "/nonexistent.csv"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&run.stderr).contains("nonexistent"));
}

#[test]
fn serves_one_noaa_20_record_and_refuses_a_mix() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-noaa20");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut j = HEADER.to_string();
    j += &row(-2.05, 110.05, "2019-09-01", "N20", "n");
    let mut n = HEADER.to_string();
    n += &row(-2.05, 110.05, "2019-09-01", "N", "n");
    std::fs::write(dir.join("j.csv"), j).unwrap();
    std::fs::write(dir.join("n.csv"), n).unwrap();
    let out = session(
        &[dir.join("j.csv")],
        &[
            call(1, "data_info", json!({})),
            call(2, "area_report", json!({ "area": AREA })),
        ],
    );
    let text = |v: &Value| -> Value {
        assert_eq!(v["result"]["isError"], false, "{v}");
        serde_json::from_str(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    assert_eq!(text(&out[0])["satellite"], "NOAA-20");
    let r = text(&out[1]);
    assert_eq!(r["satellite"], "NOAA-20");
    assert!(
        r["caveats"].to_string().contains("NOAA-20 alone"),
        "{}",
        r["caveats"]
    );

    let mix = session(
        &[dir.join("j.csv"), dir.join("n.csv")],
        &[call(1, "data_info", json!({}))],
    );
    assert_eq!(mix[0]["result"]["isError"], true);
    assert!(mix[0]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("one satellite at a time"));
}
