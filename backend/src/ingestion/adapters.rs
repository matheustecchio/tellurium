//! Narrow official adapters: only authorized structured observations become synthesis.
use super::{public_data, EventTiming, Report};
use quick_xml::{events::Event, Reader};
use serde_json::Value;
use std::time::Duration;
use time::{Date, OffsetDateTime};

pub const USGS_FEED: &str =
    "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson";
pub const ECB_FEED: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
pub const ECB_PAGE: &str = "https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html";
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub(super) const OFFICIAL: [&str; 5] = [
    "usgs",
    "ecb",
    "cso-unemployment",
    "eurostat-unemployment",
    "oireachtas-acts",
];

fn transport_error(error: reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "source_timeout"
    } else {
        "source_unavailable"
    }
}

pub async fn fetch(source: &str) -> Result<Vec<Report>, &'static str> {
    let now = OffsetDateTime::now_utc();
    let endpoint = match source {
        "usgs" => USGS_FEED.to_owned(),
        "ecb" => ECB_FEED.to_owned(),
        "cso-unemployment" | "eurostat-unemployment" | "oireachtas-acts" => {
            public_data::endpoint(source, now)
        }
        _ => return Err("source_not_allowed"),
    };
    // No proxy environment, credentials, caller URL or redirects can change the destination.
    let client = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "transport_configuration")?;
    let mut response = client.get(endpoint).send().await.map_err(transport_error)?;
    if !response.status().is_success() {
        return Err("source_http_status");
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim();
    let expected = match source {
        "ecb" => matches!(content_type, "text/xml" | "application/xml"),
        "usgs" => matches!(content_type, "application/json" | "application/geo+json"),
        _ => content_type == "application/json",
    };
    if !expected {
        return Err("source_content_type");
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err("source_body_limit");
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if body.len() + chunk.len() > MAX_BYTES {
            return Err("source_body_limit");
        }
        body.extend_from_slice(&chunk);
    }
    match source {
        "usgs" => parse_usgs(&body),
        "ecb" => parse_ecb(&body),
        _ => public_data::parse(source, &body, now),
    }
}
fn millis(value: &Value) -> Result<OffsetDateTime, &'static str> {
    let date = OffsetDateTime::from_unix_timestamp_nanos(
        i128::from(value.as_i64().ok_or("source_schema")?) * 1_000_000,
    )
    .map_err(|_| "source_schema")?;
    if !(1970..=2100).contains(&date.year()) {
        return Err("source_schema");
    }
    Ok(date)
}
fn number(value: &Value, low: f64, high: f64) -> Result<f64, &'static str> {
    value
        .as_f64()
        .filter(|n| n.is_finite() && *n >= low && *n <= high)
        .ok_or("source_schema")
}

pub fn parse_usgs(body: &[u8]) -> Result<Vec<Report>, &'static str> {
    if body.len() > MAX_BYTES {
        return Err("source_body_limit");
    }
    let feed: Value = serde_json::from_slice(body).map_err(|_| "source_schema")?;
    if feed["type"] != "FeatureCollection" {
        return Err("source_schema");
    }
    let features = feed["features"]
        .as_array()
        .filter(|f| f.len() <= 10000)
        .ok_or("source_schema")?;
    let mut reports = Vec::new();
    for feature in features {
        let p = &feature["properties"];
        // Partner contributions and narratives are never retained, including mixed feed entries.
        if p["net"] != "us" || p["type"] != "earthquake" {
            continue;
        }
        let id = feature["id"].as_str().ok_or("source_schema")?;
        if !id.starts_with("us")
            || id.len() < 3
            || id.len() > 40
            || !id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            || feature["type"] != "Feature"
            || feature["geometry"]["type"] != "Point"
        {
            return Err("source_schema");
        }
        let url = format!("https://earthquake.usgs.gov/earthquakes/eventpage/{id}");
        if p["url"].as_str() != Some(&url) {
            return Err("source_schema");
        }
        let event = millis(&p["time"])?;
        let published = millis(&p["updated"])?;
        if published < event {
            return Err("source_schema");
        }
        let mag = number(&p["mag"], -5.0, 10.0)?;
        let coords = feature["geometry"]["coordinates"]
            .as_array()
            .filter(|a| a.len() == 3)
            .ok_or("source_schema")?;
        let lon = number(&coords[0], -180.0, 180.0)?;
        let lat = number(&coords[1], -90.0, 90.0)?;
        let depth = number(&coords[2], -20.0, 1000.0)?;
        let status = match p["status"].as_str() {
            Some("reviewed") => "confirmed",
            Some("automatic") => "unknown",
            _ => return Err("source_schema"),
        };
        let observation = format!(
            "M{mag}; latitude {lat}; longitude {lon}; depth {depth} km; event time {}",
            event
                .format(&time::format_description::well_known::Rfc3339)
                .map_err(|_| "source_schema")?
        );
        let observation_pt =
            format!("M{mag}; latitude {lat}; longitude {lon}; profundidade {depth} km; horário do evento {}", event.format(&time::format_description::well_known::Rfc3339).map_err(|_| "source_schema")?);
        reports.push(Report {
            id: format!("usgs-{id}-{}", published.unix_timestamp_nanos() / 1_000_000), story: format!("earthquake-{id}"), source: "usgs".into(), topic: "science".into(), publisher: "U.S. Geological Survey".into(), byline: None,
            title: format!("USGS earthquake observation {id}"), title_pt: format!("Observação sísmica do USGS {id}"),
            summary: format!("USGS reports {observation}. Observation status: {}. Measurements may change; damage and impacts are unknown.", p["status"].as_str().ok_or("source_schema")?),
            summary_pt: format!("O USGS informa {observation_pt}. Estado da observação: {}. As medições podem mudar; danos e impactos são desconhecidos.", if status == "confirmed" { "revisada" } else { "automática" }),
            context: "Structured USGS-origin observations only. Event time is the earthquake time; publication time is the source update. This is not an emergency notification service. Reviewed measurements do not confirm impacts.".into(),
            context_pt: "Somente observações estruturadas de origem USGS. O horário do evento corresponde ao terremoto; a publicação corresponde à atualização da fonte. Este serviço não emite alertas de emergência. Medições revisadas não confirmam impactos.".into(),
            value: observation.clone(), value_pt: observation_pt, status: status.into(), published, publication_date_only: false,
            editorial_priority: Default::default(), article: None,
            event: Some(event), event_timing: if status == "confirmed" { EventTiming::Corrected } else { EventTiming::Estimated },
            url, synthetic: false,
        });
    }
    Ok(reports)
}

pub fn parse_ecb(body: &[u8]) -> Result<Vec<Report>, &'static str> {
    if body.len() > MAX_BYTES {
        return Err("source_body_limit");
    }
    let text = std::str::from_utf8(body).map_err(|_| "source_schema")?;
    let mut reader = Reader::from_str(text);
    let mut stack: Vec<String> = Vec::new();
    let mut date = None;
    let mut rate = None;
    let mut root = false;
    loop {
        let event = reader.read_event().map_err(|_| "source_schema")?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::DocType(_) | Event::GeneralRef(_) => return Err("source_schema"),
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.local_name().as_ref().to_owned();
                if stack.len() > 12 {
                    return Err("source_schema");
                }
                if stack.is_empty() {
                    if root || name != "Envelope" {
                        return Err("source_schema");
                    }
                    root = true;
                }
                let mut time = None;
                let mut currency = None;
                let mut value = None;
                for attr in e.attributes() {
                    let attr = attr.map_err(|_| "source_schema")?;
                    let val = attr
                        .normalized_value(quick_xml::XmlVersion::Explicit1_0)
                        .map_err(|_| "source_schema")?
                        .into_owned();
                    match attr.key.as_ref() {
                        "time" => time = Some(val),
                        "currency" => currency = Some(val),
                        "rate" => value = Some(val),
                        _ => {}
                    }
                }
                if name == "Cube" && stack == ["Envelope", "Cube"] && time.is_none() {
                    return Err("source_schema");
                }
                if let Some(time) = time {
                    if name != "Cube" || stack != ["Envelope", "Cube"] || date.is_some() {
                        return Err("source_schema");
                    }
                    let day = Date::parse(
                        &time,
                        time::macros::format_description!("[year]-[month]-[day]"),
                    )
                    .map_err(|_| "source_schema")?;
                    if day.to_string() != time {
                        return Err("source_schema");
                    }
                    date = Some(day);
                }
                if currency.as_deref() == Some("USD") {
                    if name != "Cube"
                        || stack != ["Envelope", "Cube", "Cube"]
                        || date.is_none()
                        || rate.is_some()
                    {
                        return Err("source_schema");
                    }
                    let value = value.ok_or("source_schema")?;
                    let (whole, fraction) = value.split_once('.').ok_or("source_schema")?;
                    if whole.is_empty()
                        || fraction.is_empty()
                        || value.len() > 16
                        || !whole
                            .bytes()
                            .chain(fraction.bytes())
                            .all(|b| b.is_ascii_digit())
                        || value
                            .parse::<f64>()
                            .ok()
                            .filter(|v| *v > 0.0 && *v < 1000.0)
                            .is_none()
                    {
                        return Err("source_schema");
                    }
                    rate = Some(value);
                }
                if !empty {
                    stack.push(name);
                }
            }
            Event::End(_) => {
                stack.pop().ok_or("source_schema")?;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !root || !stack.is_empty() {
        return Err("source_schema");
    }
    let date = date.ok_or("source_schema")?;
    let rate = rate.ok_or("source_schema")?;
    let event = date.midnight().assume_utc();
    let day = date.to_string().replace('-', "");
    Ok(vec![Report {
        id: format!("ecb-usd-{day}-{}", rate.replace('.', "-")), story: format!("ecb-usd-{day}"), source: "ecb".into(), topic: "economy".into(), publisher: "European Central Bank".into(),
        byline: None,
        title: format!("ECB USD reference rate for {date}"), title_pt: format!("Taxa de referência USD do BCE em {date}"),
        summary: format!("ECB reference value on {date}: EUR 1 = USD {rate}. Available free of charge at ecb.europa.eu; for information only, not a transaction rate."),
        summary_pt: format!("Valor de referência do BCE em {date}: EUR 1 = USD {rate}. Disponível gratuitamente em ecb.europa.eu; apenas informativo, não é uma taxa de transação."),
        context: "Exact unmodified daily USD reference value from the European Central Bank. Source supplies a date, not an intraday publication timestamp; midnight UTC represents that date only. No market forecast is inferred.".into(),
        context_pt: "Valor diário de referência USD do Banco Central Europeu, exato e sem alteração. A fonte fornece uma data, sem horário de publicação; meia-noite UTC representa apenas essa data. Não implica previsão de mercado.".into(),
        value: rate.clone(), value_pt: rate, status: "confirmed".into(), published: event, publication_date_only: true, event: Some(event),
        editorial_priority: Default::default(), article: None,
        event_timing: EventTiming::DateOnly, url: ECB_PAGE.into(), synthetic: false,
    }])
}
