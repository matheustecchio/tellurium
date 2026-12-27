use crate::model::{self, Candidate, Corpus};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
use time::OffsetDateTime;

const MAX_JOURNAL_BYTES: u64 = 128 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Action {
    Join,
    Split,
    Reset,
}

impl Action {
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "join" => Ok(Self::Join),
            "split" => Ok(Self::Split),
            "reset" => Ok(Self::Reset),
            _ => Err("expected join, split or reset"),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    serial: usize,
    version: String,
    #[serde(with = "time::serde::rfc3339")]
    applied_at: OffsetDateTime,
    pub report: String,
    pub anchor: String,
    pub action: Action,
}

fn validate(corpus: &Corpus, entry: &Entry, history: &[Entry]) -> Result<()> {
    if entry.version != corpus.version || entry.serial != history.len() + 1 {
        return Err("journal version or sequence mismatch");
    }
    let cases = &corpus.holdout;
    let report = cases
        .reports
        .iter()
        .find(|row| row.id == entry.report && corpus.allowed(row))
        .ok_or("report is unavailable for review")?;
    if model::exact(report, &cases.anchors).is_some() {
        return Err("exact source identity cannot be overridden");
    }
    let allowed = match model::candidates(report, &cases.anchors) {
        Candidate::Attach(id) => entry.anchor == id,
        Candidate::Review(ids) => ids.contains(&entry.anchor.as_str()),
        Candidate::Separate => false,
    };
    if !allowed {
        return Err("anchor is outside the review candidates");
    }
    let previous = history
        .iter()
        .rev()
        .find(|previous| previous.report == entry.report);
    if entry.action == Action::Reset
        && !previous.is_some_and(|previous| {
            previous.action != Action::Reset && previous.anchor == entry.anchor
        })
    {
        return Err("reset must name the last active decision");
    }
    if entry.action == Action::Split
        && previous.is_some_and(|previous| {
            previous.action == Action::Join && previous.anchor != entry.anchor
        })
    {
        return Err("split must name the joined anchor");
    }
    Ok(())
}

fn read_locked(file: &mut File, corpus: &Corpus) -> Result<Vec<Entry>> {
    let mut text = String::new();
    file.take(MAX_JOURNAL_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|_| "journal unreadable")?;
    if text.len() as u64 > MAX_JOURNAL_BYTES || (!text.is_empty() && !text.ends_with('\n')) {
        return Err("journal is oversized or has an incomplete entry");
    }
    let mut history = Vec::new();
    for line in text.lines() {
        let entry = serde_json::from_str(line).map_err(|_| "invalid journal entry")?;
        validate(corpus, &entry, &history)?;
        history.push(entry);
    }
    Ok(history)
}

pub(super) fn read(path: &Path, corpus: &Corpus) -> Result<Vec<Entry>> {
    let mut file = File::open(path).map_err(|_| "could not open review journal")?;
    file.lock_shared()
        .map_err(|_| "could not lock review journal")?;
    read_locked(&mut file, corpus)
}

pub(super) fn record(
    path: &Path,
    corpus: &Corpus,
    report: &str,
    anchor: &str,
    action: Action,
) -> Result<usize> {
    let mut file = File::options()
        .create(true)
        .read(true)
        .append(true)
        .open(path)
        .map_err(|_| "could not open review journal")?;
    file.lock().map_err(|_| "could not lock review journal")?;
    let history = read_locked(&mut file, corpus)?;
    let entry = Entry {
        version: corpus.version.clone(),
        serial: history.len() + 1,
        applied_at: OffsetDateTime::now_utc(),
        report: report.to_owned(),
        anchor: anchor.to_owned(),
        action,
    };
    validate(corpus, &entry, &history)?;
    let mut line = serde_json::to_vec(&entry).map_err(|_| "could not encode review decision")?;
    line.push(b'\n');
    let current_size = file
        .metadata()
        .map_err(|_| "could not inspect review journal")?
        .len();
    if current_size + line.len() as u64 > MAX_JOURNAL_BYTES {
        return Err("journal capacity reached");
    }
    file.write_all(&line)
        .and_then(|_| file.sync_data())
        .map_err(|_| "could not persist review decision")?;
    Ok(entry.serial)
}
