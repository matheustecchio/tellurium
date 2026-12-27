//! Offline fixture evaluation. This binary is never run by ingestion.
mod evaluation;
mod model;
mod review;

use model::Corpus;
use std::{path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), &'static str> {
    let (corpus, args) = if args.first().is_some_and(|value| value == "--v2") {
        (Corpus::temporal(), &args[1..])
    } else {
        (Corpus::load(), args)
    };
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["evaluate", order] | ["evaluate", order, _] => {
            let history = args.get(2).map(|name| review::read(Path::new(name), &corpus))
                .transpose()?.unwrap_or_default();
            let evaluation = evaluation::evaluate(&corpus, &corpus.holdout, &history);
            match *order {
                "original" => {},
                "shuffled" => {
                    if evaluation != evaluation::evaluate(&corpus, &shuffled(&corpus.holdout), &history) {
                        return Err("matching changed under shuffled arrival or replay");
                    }
                },
                _ => return Err("expected original or shuffled"),
            }
            let json = serde_json::json!({
                "corpus": corpus.version,
                "tuning": evaluation::evaluate(&corpus, &corpus.tuning, &[]),
                "holdout": evaluation,
                "review_entries": history.len(),
            });
            println!("{}", serde_json::to_string_pretty(&json).map_err(|_| "evaluation encoding failed")?);
        }
        ["review", journal, action, report, anchor] => {
            let serial = review::record(
                Path::new(journal), &corpus, report, anchor, review::Action::parse(action)?,
            )?;
            println!("Recorded fixture review {serial}");
        }
        _ => return Err("usage: event_matching [--v2] evaluate original|shuffled [journal], or event_matching [--v2] review journal join|split|reset report anchor"),
    }
    Ok(())
}

fn shuffled(cases: &model::Cases) -> model::Cases {
    let mut anchors = cases.anchors.clone();
    let mut reports = cases.reports.clone();
    let replay: Vec<_> = reports
        .iter()
        .filter(|row| {
            matches!(
                row.id.as_str(),
                "route-duplicate" | "route-change" | "radio-confirm"
            )
        })
        .cloned()
        .collect();
    anchors.reverse();
    reports.reverse();
    reports.rotate_left(2);
    reports.extend(replay);
    model::Cases { anchors, reports }
}

#[cfg(test)]
mod tests;
