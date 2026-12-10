//! Command implementations: fetch from the API and render output.

use anyhow::Result;
use serde_json::{Value, json};

use crate::client::Client;
use crate::output::{b, f, fmt_duration, i, print_json, print_table, s};

/// RainMachine zone `state` enum.
fn zone_state(state: i64) -> &'static str {
    match state {
        0 => "idle",
        1 => "watering",
        2 => "queued",
        3 => "pending",
        _ => "unknown",
    }
}

/// RainMachine program `status` enum.
fn program_status(status: i64) -> &'static str {
    match status {
        0 => "idle",
        1 => "running",
        2 => "queued",
        _ => "unknown",
    }
}

fn yesno(v: bool) -> &'static str {
    if v { "yes" } else { "no" }
}

pub fn zones(client: &mut Client, as_json: bool) -> Result<()> {
    let data = client.get("zone")?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let empty = vec![];
    let zones = data
        .get("zones")
        .and_then(|z| z.as_array())
        .unwrap_or(&empty);
    let mut rows = Vec::new();
    for z in zones {
        let remaining = i(z, "remaining");
        let state = i(z, "state");
        rows.push(vec![
            i(z, "uid").to_string(),
            s(z, "name").trim().to_string(),
            yesno(b(z, "active")).to_string(),
            zone_state(state).to_string(),
            if remaining > 0 {
                fmt_duration(remaining)
            } else {
                "-".to_string()
            },
        ]);
    }
    print_table(&["ID", "Name", "Active", "State", "Remaining"], &rows);
    Ok(())
}

pub fn zone_detail(client: &mut Client, id: u32, as_json: bool) -> Result<()> {
    let data = client.get(&format!("zone/{id}"))?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let rows = vec![
        vec!["ID".into(), i(&data, "uid").to_string()],
        vec!["Name".into(), s(&data, "name").trim().to_string()],
        vec!["Active".into(), yesno(b(&data, "active")).into()],
        vec!["State".into(), zone_state(i(&data, "state")).into()],
        vec!["Remaining".into(), fmt_duration(i(&data, "remaining"))],
        vec![
            "User duration".into(),
            fmt_duration(i(&data, "userDuration")),
        ],
        vec![
            "Machine duration".into(),
            fmt_duration(i(&data, "machineDuration")),
        ],
        vec!["Master".into(), yesno(b(&data, "master")).into()],
        vec!["Restricted".into(), yesno(b(&data, "restriction")).into()],
    ];
    print_table(&["Field", "Value"], &rows);
    Ok(())
}

pub fn zone_start(client: &mut Client, id: u32, minutes: u32) -> Result<()> {
    let seconds = minutes * 60;
    let data = client.post(&format!("zone/{id}/start"), json!({ "time": seconds }))?;
    report_action(&data, &format!("Started zone {id} for {minutes} min"));
    Ok(())
}

pub fn zone_stop(client: &mut Client, id: u32) -> Result<()> {
    let data = client.post(&format!("zone/{id}/stop"), json!({}))?;
    report_action(&data, &format!("Stopped zone {id}"));
    Ok(())
}

pub fn programs(client: &mut Client, as_json: bool) -> Result<()> {
    let data = client.get("program")?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let empty = vec![];
    let progs = data
        .get("programs")
        .and_then(|p| p.as_array())
        .unwrap_or(&empty);
    let mut rows = Vec::new();
    for p in progs {
        rows.push(vec![
            i(p, "uid").to_string(),
            s(p, "name").trim().to_string(),
            yesno(b(p, "active")).to_string(),
            s(p, "startTime"),
            s(p, "nextRun"),
            program_status(i(p, "status")).to_string(),
        ]);
    }
    print_table(
        &["ID", "Name", "Active", "Start", "Next run", "Status"],
        &rows,
    );
    Ok(())
}

pub fn program_detail(client: &mut Client, id: u32, as_json: bool) -> Result<()> {
    let data = client.get(&format!("program/{id}"))?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    print_table(&["Field", "Value"], &program_fields(&data));
    print_program_zones(&data);
    Ok(())
}

fn program_fields(data: &Value) -> Vec<Vec<String>> {
    vec![
        vec!["ID".into(), i(data, "uid").to_string()],
        vec!["Name".into(), s(data, "name").trim().to_string()],
        vec!["Active".into(), yesno(b(data, "active")).into()],
        vec!["Start time".into(), s(data, "startTime")],
        vec!["Next run".into(), s(data, "nextRun")],
        vec!["Status".into(), program_status(i(data, "status")).into()],
        vec!["Cycles".into(), i(data, "cycles").to_string()],
        vec!["Soak".into(), fmt_duration(i(data, "soak"))],
        vec!["Frequency".into(), describe_frequency(data)],
        vec![
            "Weather adjust".into(),
            yesno(!b(data, "ignoreInternetWeather")).into(),
        ],
    ]
}

fn print_program_zones(data: &Value) {
    let empty = vec![];
    let times = data
        .get("wateringTimes")
        .and_then(|w| w.as_array())
        .unwrap_or(&empty);
    let mut zrows = Vec::new();
    for t in times {
        zrows.push(vec![
            i(t, "id").to_string(),
            s(t, "name").trim().to_string(),
            yesno(b(t, "active")).to_string(),
            fmt_duration(i(t, "duration")),
            format!("{:.0}%", f(t, "userPercentage") * 100.0),
        ]);
    }
    if !zrows.is_empty() {
        println!("\nPer-zone watering:");
        print_table(&["Zone", "Name", "Active", "Duration", "Adjust"], &zrows);
    }
}

/// Decode the `frequency` object into a human string.
fn describe_frequency(prog: &Value) -> String {
    let Some(freq) = prog.get("frequency") else {
        return "-".to_string();
    };
    let ftype = i(freq, "type");
    let param = s(freq, "param");
    match ftype {
        0 => "daily".to_string(),
        1 => format!("every {param} days"),
        2 => weekday_string(&param),
        4 => "odd days".to_string(),
        5 => "even days".to_string(),
        _ => format!("type {ftype} ({param})"),
    }
}

/// Decode a weekday bitmask string like "0010010000" into day names.
fn weekday_string(param: &str) -> String {
    let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let active: Vec<&str> = param
        .chars()
        .take(7)
        .enumerate()
        .filter(|(_, c)| *c == '1')
        .filter_map(|(idx, _)| days.get(idx).copied())
        .collect();
    if active.is_empty() {
        "weekly (none set)".to_string()
    } else {
        active.join(", ")
    }
}

pub fn program_start(client: &mut Client, id: u32) -> Result<()> {
    let data = client.post(&format!("program/{id}/start"), json!({}))?;
    report_action(&data, &format!("Started program {id}"));
    Ok(())
}

pub fn program_stop(client: &mut Client, id: u32) -> Result<()> {
    let data = client.post(&format!("program/{id}/stop"), json!({}))?;
    report_action(&data, &format!("Stopped program {id}"));
    Ok(())
}

pub fn queue(client: &mut Client, as_json: bool) -> Result<()> {
    let data = client.get("watering/queue")?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let empty = vec![];
    let items = data
        .get("queue")
        .and_then(|q| q.as_array())
        .unwrap_or(&empty);
    if items.is_empty() {
        println!("Watering queue is empty.");
        return Ok(());
    }
    let mut rows = Vec::new();
    for q in items {
        rows.push(vec![
            i(q, "uid").to_string(),
            s(q, "name").trim().to_string(),
            fmt_duration(i(q, "remaining")),
        ]);
    }
    print_table(&["Zone", "Name", "Remaining"], &rows);
    Ok(())
}

pub fn log(client: &mut Client, days: u32, as_json: bool) -> Result<()> {
    let data = client.get(&format!("watering/log/details?days={days}"))?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let empty = vec![];
    let log_days = data
        .get("waterLog")
        .and_then(|w| w.get("days"))
        .and_then(|d| d.as_array())
        .unwrap_or(&empty);
    if log_days.is_empty() {
        println!("No watering log entries.");
        return Ok(());
    }
    let rows: Vec<Vec<String>> = log_days.iter().flat_map(log_day_rows).collect();
    if rows.is_empty() {
        println!("No watering activity in the last {days} day(s).");
        return Ok(());
    }
    print_table(
        &["Date", "Prog", "Zone", "Start", "Scheduled", "Actual"],
        &rows,
    );
    Ok(())
}

/// Array field `key` of `value`, or an empty slice when absent.
fn array_field<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// One row per watering cycle recorded for a log day.
fn log_day_rows(day: &Value) -> Vec<Vec<String>> {
    let date = s(day, "date");
    let mut rows = Vec::new();
    for prog in array_field(day, "programs") {
        let pid = i(prog, "id");
        for zone in array_field(prog, "zones") {
            let uid = i(zone, "uid");
            for cycle in array_field(zone, "cycles") {
                rows.push(vec![
                    date.clone(),
                    pid.to_string(),
                    uid.to_string(),
                    s(cycle, "startTime"),
                    fmt_duration(i(cycle, "userDuration")),
                    fmt_duration(i(cycle, "realDuration")),
                ]);
            }
        }
    }
    rows
}

pub fn restrictions(client: &mut Client, as_json: bool) -> Result<()> {
    let global = client.get("restrictions/global")?;
    let current = client.get("restrictions/currently")?;
    if as_json {
        print_json(&json!({ "global": global, "currently": current }));
        return Ok(());
    }
    println!("Currently active restrictions:");
    print_table(
        &["Restriction", "Active"],
        &current_restriction_rows(&current),
    );

    println!("\nGlobal settings:");
    print_table(&["Setting", "Value"], &global_setting_rows(&global));
    Ok(())
}

fn current_restriction_rows(current: &Value) -> Vec<Vec<String>> {
    vec![
        vec!["Hourly".into(), yesno(b(current, "hourly")).into()],
        vec!["Freeze".into(), yesno(b(current, "freeze")).into()],
        vec!["Month".into(), yesno(b(current, "month")).into()],
        vec!["Weekday".into(), yesno(b(current, "weekDay")).into()],
        vec!["Rain delay".into(), yesno(b(current, "rainDelay")).into()],
        vec!["Rain sensor".into(), yesno(b(current, "rainSensor")).into()],
    ]
}

fn global_setting_rows(global: &Value) -> Vec<Vec<String>> {
    vec![
        vec![
            "Freeze protect".into(),
            yesno(b(global, "freezeProtectEnabled")).into(),
        ],
        vec![
            "Freeze temp".into(),
            format!("{}C", i(global, "freezeProtectTemp")),
        ],
        vec![
            "Hot-day extra watering".into(),
            yesno(b(global, "hotDaysExtraWatering")).into(),
        ],
        vec![
            "No-water weekdays".into(),
            weekday_string(&s(global, "noWaterInWeekDays")),
        ],
        vec![
            "Rain delay duration".into(),
            format!("{} day(s)", i(global, "rainDelayDuration")),
        ],
    ]
}

pub fn mixer(client: &mut Client, as_json: bool) -> Result<()> {
    let data = client.get("mixer")?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let empty = vec![];
    let mixer_data = data
        .get("mixerData")
        .and_then(|m| m.as_array())
        .unwrap_or(&empty);
    let daily = mixer_data
        .first()
        .and_then(|m| m.get("dailyValues"))
        .and_then(|d| d.as_array())
        .unwrap_or(&empty);
    if daily.is_empty() {
        println!("No weather mixer data.");
        return Ok(());
    }
    let mut rows = Vec::new();
    for d in daily {
        rows.push(vec![
            s(d, "day").split(' ').next().unwrap_or("").to_string(),
            format!("{:.1}", f(d, "minTemp")),
            format!("{:.1}", f(d, "maxTemp")),
            format!("{}%", i(d, "pop")),
            format!("{:.1}", f(d, "qpf")),
            format!("{:.2}", f(d, "et0final")),
        ]);
    }
    print_table(&["Date", "MinT", "MaxT", "Rain%", "QPF mm", "ET0"], &rows);
    Ok(())
}

pub fn stats(client: &mut Client, as_json: bool) -> Result<()> {
    let data = client.get("dailystats")?;
    if as_json {
        print_json(&data);
        return Ok(());
    }
    let empty = vec![];
    let days = data
        .get("DailyStats")
        .and_then(|d| d.as_array())
        .unwrap_or(&empty);
    if days.is_empty() {
        println!("No daily stats.");
        return Ok(());
    }
    let mut rows = Vec::new();
    for d in days {
        rows.push(vec![
            s(d, "day"),
            format!("{:.1}", f(d, "mint")),
            format!("{:.1}", f(d, "maxt")),
            format!("{}%", i(d, "percentage")),
            format!("{:.0}%", f(d, "simulatedPercentage")),
        ]);
    }
    print_table(&["Date", "MinT", "MaxT", "Water%", "Sim%"], &rows);
    Ok(())
}

pub fn stop_all(client: &mut Client) -> Result<()> {
    let data = client.post("watering/stopall", json!({ "all": true }))?;
    report_action(&data, "Stopped all watering");
    Ok(())
}

/// Print a success/failure line for an action endpoint based on `statusCode`.
fn report_action(data: &Value, success_msg: &str) {
    let code = data.get("statusCode").and_then(|c| c.as_i64()).unwrap_or(0);
    if code == 0 {
        println!("{success_msg}.");
    } else {
        let msg = s(data, "message");
        println!("Action returned statusCode {code}: {msg}");
    }
}
