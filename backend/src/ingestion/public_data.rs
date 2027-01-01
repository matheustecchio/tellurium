//! Reviewed structured projections. No source prose, contact data or discovered URLs.
use super::{EditorialPriority, EventTiming, Report};
use serde_json::Value;
use time::{
    format_description::well_known::Rfc3339, macros::format_description, Date, Duration,
    OffsetDateTime, Time,
};

const SCHEMA: &str = "source_schema";
const CSO_FEED: &str =
    "https://ws.cso.ie/public/api.restful/PxStat.Data.Cube_API.ReadDataset/MUM01/JSON-stat/2.0/en";
const CSO_LINK: &str = "https://data.gov.ie/dataset/mum01-seasonally-adjusted-monthly-unemployment";
const EU_FEED: &str = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/une_rt_m?lang=EN&freq=M&s_adj=SA&age=TOTAL&sex=T&unit=PC_ACT&geo=EU27_2020&lastTimePeriod=3";
const EU_LINK: &str = "https://ec.europa.eu/eurostat/databrowser/view/une_rt_m/default/table";
const ACTS_FEED: &str = "https://api.oireachtas.ie/v1/legislation";
const ACT_LIMIT: usize = 20;
const ACT_WINDOW: Duration = Duration::days(45);

pub(super) fn endpoint(source: &str, now: OffsetDateTime) -> String {
    match source {
        "cso-unemployment" => CSO_FEED.to_owned(),
        "eurostat-unemployment" => EU_FEED.to_owned(),
        "oireachtas-acts" => format!(
            "{ACTS_FEED}?limit={ACT_LIMIT}&date_start={}&date_end={}&bill_status=Enacted",
            (now - ACT_WINDOW).date(),
            now.date()
        ),
        _ => unreachable!("only fixed public data adapters have an endpoint"),
    }
}

pub(super) fn parse(
    source: &str,
    body: &[u8],
    now: OffsetDateTime,
) -> Result<Vec<Report>, &'static str> {
    let data: Value = serde_json::from_slice(body).map_err(|_| SCHEMA)?;
    match source {
        "cso-unemployment" => Ok(vec![cso(&data, now)?]),
        "eurostat-unemployment" => Ok(vec![eurostat(&data, now)?]),
        "oireachtas-acts" => acts(&data, now),
        _ => Err("source_not_allowed"),
    }
}

pub(super) fn valid_evidence(report: &Report) -> bool {
    match report.source.as_str() {
        "cso-unemployment" => {
            report.story == "ireland-monthly-unemployment" && report.url == CSO_LINK
        }
        "eurostat-unemployment" => {
            report.story == "eu-monthly-unemployment" && report.url == EU_LINK
        }
        "oireachtas-acts" => {
            report.id == report.story
                && report.story.starts_with("ireland-act-")
                && report
                    .url
                    .strip_prefix("https://www.oireachtas.ie/en/bills/bill/")
                    .and_then(|link| link.strip_suffix('/'))
                    .and_then(|link| link.split_once('/'))
                    .is_some_and(|(year, number)| {
                        canonical_positive(year) && canonical_positive(number)
                    })
        }
        _ => false,
    }
}

fn sizes<const N: usize>(data: &Value, axes: [&str; N]) -> Result<[usize; N], &'static str> {
    if data["class"] != "dataset" || data["version"] != "2.0" {
        return Err(SCHEMA);
    }
    let ids = data["id"].as_array().ok_or(SCHEMA)?;
    if ids.len() != N
        || ids
            .iter()
            .zip(axes)
            .any(|(actual, wanted)| actual != wanted)
    {
        return Err(SCHEMA);
    }
    let dims: [usize; N] = serde_json::from_value::<Vec<usize>>(data["size"].clone())
        .map_err(|_| SCHEMA)?
        .try_into()
        .map_err(|_| SCHEMA)?;
    if dims.iter().any(|&size| size == 0 || size > 600) {
        return Err(SCHEMA);
    }
    Ok(dims)
}

fn cs_index(data: &Value, axis: &str, code: &str, size: usize) -> Result<usize, &'static str> {
    data["dimension"][axis]["category"]["index"]
        .as_array()
        .filter(|values| values.len() == size)
        .and_then(|values| values.iter().position(|value| value == code))
        .ok_or(SCHEMA)
}

fn published(data: &Value, now: OffsetDateTime) -> Result<OffsetDateTime, &'static str> {
    let value = data["updated"].as_str().ok_or(SCHEMA)?;
    let updated = OffsetDateTime::parse(value, &Rfc3339).or_else(|_| OffsetDateTime::parse(
        value,
        &format_description!("[year]-[month]-[day]T[hour]:[minute]:[second][offset_hour sign:mandatory][offset_minute]"),
    )).map_err(|_| SCHEMA)?;
    if updated.year() < 2000 || updated > now {
        return Err(SCHEMA);
    }
    Ok(updated)
}

fn period(value: &str, published: OffsetDateTime) -> Result<Date, &'static str> {
    let date = Date::parse(
        &format!("{value}-01"),
        &format_description!("[year]-[month]-[day]"),
    )
    .map_err(|_| SCHEMA)?;
    if date.year() < 2000 || date > published.date() {
        return Err(SCHEMA);
    }
    Ok(date)
}

fn rate(value: &Value) -> Result<f64, &'static str> {
    value
        .as_f64()
        .filter(|value| {
            (0.0..=100.0).contains(value) && (value * 10.0 - (value * 10.0).round()).abs() < 0.00001
        })
        .ok_or(SCHEMA)
}

fn cso(data: &Value, now: OffsetDateTime) -> Result<Report, &'static str> {
    let axes = ["STATISTIC", "TLIST(M1)", "C02076V02508", "C02199V02655"];
    let [statistics, months, ages, sexes] = sizes(data, axes)?;
    if data["extension"]["matrix"] != "MUM01"
        || data["extension"]["official"] != true
        || data["extension"]["copyright"]["code"] != "CSO"
        || data["dimension"]["STATISTIC"]["category"]["unit"]["MUM01C02"]["label"] != "%"
    {
        return Err(SCHEMA);
    }
    let statistic = cs_index(data, axes[0], "MUM01C02", statistics)?;
    let age = cs_index(data, axes[2], "316", ages)?;
    let sex = cs_index(data, axes[3], "-", sexes)?;
    let periods = data["dimension"][axes[1]]["category"]["index"]
        .as_array()
        .filter(|list| list.len() == months)
        .ok_or(SCHEMA)?;
    let (month, code) = periods
        .iter()
        .enumerate()
        .filter_map(|(i, value)| value.as_str().map(|text| (i, text)))
        .max_by_key(|(_, code)| *code)
        .ok_or(SCHEMA)?;
    let code = code.as_bytes();
    if code.len() != 6 || !code.iter().all(u8::is_ascii_digit) {
        return Err(SCHEMA);
    }
    let code = std::str::from_utf8(code).map_err(|_| SCHEMA)?;
    let updated = published(data, now)?;
    let month_date = period(&format!("{}-{}", &code[..4], &code[4..]), updated)?;
    let values = data["value"]
        .as_array()
        .filter(|v| v.len() == statistics * months * ages * sexes)
        .ok_or(SCHEMA)?;
    let index = ((statistic * months + month) * ages + age) * sexes + sex;
    Ok(unemployment(
        "cso-unemployment",
        month_date,
        rate(&values[index])?,
        updated,
    ))
}

fn eurostat(data: &Value, now: OffsetDateTime) -> Result<Report, &'static str> {
    let keys = ["freq", "s_adj", "age", "unit", "sex", "geo", "time"];
    let [1, 1, 1, 1, 1, 1, months @ 1..=3] = sizes(data, keys)? else {
        return Err(SCHEMA);
    };
    if data["extension"]["id"] != "UNE_RT_M" || data["extension"]["agencyId"] != "ESTAT" {
        return Err(SCHEMA);
    }
    for (axis, code) in keys
        .into_iter()
        .zip(["M", "SA", "TOTAL", "PC_ACT", "T", "EU27_2020"])
    {
        if data["dimension"][axis]["category"]["index"]
            .as_object()
            .is_none_or(|index| {
                index.len() != 1 || index.get(code).and_then(Value::as_u64) != Some(0)
            })
        {
            return Err(SCHEMA);
        }
    }
    let updated = published(data, now)?;
    let time = data["dimension"]["time"]["category"]["index"]
        .as_object()
        .filter(|index| index.len() == months)
        .ok_or(SCHEMA)?;
    let values = data["value"].as_object().ok_or(SCHEMA)?;
    let mut latest = None;
    let mut seen = [false; 3];
    for (code, index) in time {
        let index = index
            .as_u64()
            .filter(|index| *index < months as u64)
            .ok_or(SCHEMA)? as usize;
        if std::mem::replace(&mut seen[index], true) {
            return Err(SCHEMA);
        }
        let date = period(code, updated)?;
        let key = index.to_string();
        let Some(value) = values.get(&key) else {
            continue;
        };
        // Skip any observation whose estimate, break or other flag has not been reviewed.
        if let Some(flag) = data["status"].get(&key) {
            if flag != "" {
                continue;
            }
        }
        let value = rate(value)?;
        if latest.is_none_or(|(current, _)| date > current) {
            latest = Some((date, value));
        }
    }
    let (date, value) = latest.ok_or(SCHEMA)?;
    Ok(unemployment("eurostat-unemployment", date, value, updated))
}

fn unemployment(source: &str, month: Date, rate: f64, updated: OffsetDateTime) -> Report {
    let (story, publisher, location, location_pt, url) = if source == "cso-unemployment" {
        (
            "ireland-monthly-unemployment",
            "Central Statistics Office Ireland",
            "Ireland",
            "Irlanda",
            CSO_LINK,
        )
    } else {
        (
            "eu-monthly-unemployment",
            "Eurostat",
            "EU",
            "União Europeia",
            EU_LINK,
        )
    };
    let date = format!("{} {:04}", month.month(), month.year());
    let date_pt = format!("{:02}/{:04}", u8::from(month.month()), month.year());
    let value = format!("{rate:.1}%");
    let value_pt = value.replace('.', ",");
    Report {
        id: format!("{source}-{}-{}-{}", month.year(), u8::from(month.month()), updated.unix_timestamp_nanos()),
        story: story.into(), source: source.into(), topic: "economy".into(), publisher: publisher.into(),
        byline: None, title: format!("{location} unemployment at {value} in {date}"),
        title_pt: format!("Desemprego na {location_pt} fica em {value_pt} em {date_pt}"),
        summary: format!("{publisher} reports a seasonally adjusted unemployment rate of {value} for {location} in {date}."),
        summary_pt: format!("Segundo {publisher}, a taxa de desemprego com ajuste sazonal na {location_pt} foi de {value_pt} em {date_pt}."),
        context: "The reference month is shown with the rate. The timestamp is the dataset update. Estimates may be revised.".into(),
        context_pt: "A taxa vem acompanhada do mês de referência. A data de publicação indica a atualização da base. A estimativa pode ser revisada.".into(),
        value: format!("{value} in {date}"), value_pt: format!("{value_pt} em {date_pt}"),
        status: "confirmed".into(), editorial_priority: EditorialPriority::Standard, published: updated,
        publication_date_only: false, event: None, event_timing: EventTiming::Undated,
        url: url.into(), synthetic: false, article: None,
    }
}

fn canonical_positive(value: &str) -> bool {
    value
        .parse::<u16>()
        .is_ok_and(|number| number > 0 && value == number.to_string())
}

fn acts(data: &Value, now: OffsetDateTime) -> Result<Vec<Report>, &'static str> {
    let results = data["results"]
        .as_array()
        .filter(|rows| rows.len() <= ACT_LIMIT)
        .ok_or(SCHEMA)?;
    let mut reports = Vec::new();
    for item in results {
        let bill = &item["bill"];
        if bill["status"] != "Enacted" {
            return Err(SCHEMA);
        }
        let act = &bill["act"];
        let year = act["actYear"].as_str().ok_or(SCHEMA)?;
        let number = act["actNo"].as_str().ok_or(SCHEMA)?;
        let bill_year = bill["billYear"].as_str().ok_or(SCHEMA)?;
        let bill_number = bill["billNo"].as_str().ok_or(SCHEMA)?;
        let signed = Date::parse(
            act["dateSigned"].as_str().ok_or(SCHEMA)?,
            &format_description!("[year]-[month]-[day]"),
        )
        .map_err(|_| SCHEMA)?;
        if year != signed.year().to_string()
            || !canonical_positive(number)
            || !canonical_positive(bill_year)
            || !canonical_positive(bill_number)
            || signed > now.date()
        {
            return Err(SCHEMA);
        }
        if signed < (now - ACT_WINDOW).date() {
            continue;
        }
        let name = act["shortTitleEn"]
            .as_str()
            .filter(|name| !name.trim().is_empty() && name.len() <= 180)
            .ok_or(SCHEMA)?;
        if name
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>'))
        {
            return Err(SCHEMA);
        }
        let story = format!("ireland-act-{year}-{number}");
        let id = story.clone();
        let title = format!("Ireland enacts {name}");
        let title_pt = format!("Irlanda sanciona {name}");
        let updated = OffsetDateTime::parse(bill["lastUpdated"].as_str().ok_or(SCHEMA)?, &Rfc3339)
            .map_err(|_| SCHEMA)?;
        if updated > now || updated.date() < signed {
            return Err(SCHEMA);
        }
        reports.push(Report {
            id, story, source: "oireachtas-acts".into(), topic: "public-affairs".into(),
            publisher: "Houses of the Oireachtas Service".into(), byline: None, title, title_pt,
            summary: format!("The Oireachtas register records {name} as Act No. {number} of {year}, signed on {signed}."),
            summary_pt: format!("O registro parlamentar identifica {name} como a Lei nº {number} de {year}, sancionada em {signed}."),
            context: "Signing establishes enactment. Check the original act for when its provisions take effect.".into(),
            context_pt: "A sanção confirma a promulgação. Consulte o texto da lei para saber quando cada disposição entra em vigor.".into(),
            value: format!("Act No. {number} of {year} signed on {signed}"),
            value_pt: format!("Lei nº {number} de {year} sancionada em {signed}"),
            status: "confirmed".into(), editorial_priority: EditorialPriority::Standard, published: updated,
            publication_date_only: false, event: Some(signed.with_time(Time::MIDNIGHT).assume_utc()),
            event_timing: EventTiming::DateOnly,
            url: format!("https://www.oireachtas.ie/en/bills/bill/{bill_year}/{bill_number}/"),
            synthetic: false, article: None,
        });
    }
    Ok(reports)
}

#[cfg(test)]
mod tests;
