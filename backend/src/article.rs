//! The structured article shown under a story's summary, in both languages.
//! It holds original factual writing only. Every section cites stored evidence.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Article {
    pub points: Vec<String>,
    pub sections: Vec<Section>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<Table>,
    pub unknowns: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub heading: String,
    pub paragraphs: Vec<String>,
    /// Evidence identifiers of the same story.
    #[serde(default)]
    pub sources: Vec<String>,
}

/// Each row starts with its label, followed by one value for every column.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    #[serde(default)]
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Articles {
    pub en: Article,
    #[serde(rename = "pt-BR")]
    pub pt: Article,
}

fn texts(values: &[String], limit: usize) -> bool {
    values.iter().all(|value| {
        !value.trim().is_empty()
            && value.len() <= limit
            && !value
                .chars()
                .any(|c| c.is_control() || c == '<' || c == '>')
    })
}

fn unique(values: &[String]) -> bool {
    values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

impl Article {
    fn valid(&self) -> bool {
        let headings: Vec<_> = self.sections.iter().map(|s| s.heading.clone()).collect();
        (1..=8).contains(&self.points.len())
            && texts(&self.points, 400)
            && unique(&self.points)
            && (1..=12).contains(&self.sections.len())
            && texts(&headings, 160)
            && unique(&headings)
            && self.sections.iter().all(|section| {
                (1..=8).contains(&section.paragraphs.len())
                    && texts(&section.paragraphs, 2000)
                    && unique(&section.paragraphs)
                    && (1..=8).contains(&section.sources.len())
                    && unique(&section.sources)
            })
            && self.unknowns.len() <= 8
            && texts(&self.unknowns, 400)
            && unique(&self.unknowns)
            && self.table.as_ref().is_none_or(Table::valid)
    }

    fn citations(&self) -> impl Iterator<Item = &String> {
        self.sections
            .iter()
            .flat_map(|section| &section.sources)
            .chain(self.table.iter().map(|table| &table.source))
    }

    fn cite_by_default(&mut self, evidence: &str) {
        for section in &mut self.sections {
            if section.sources.is_empty() {
                section.sources.push(evidence.into());
            }
        }
        if let Some(table) = &mut self.table {
            if table.source.is_empty() {
                table.source = evidence.into();
            }
        }
    }
}

impl Table {
    fn valid(&self) -> bool {
        let labels: Vec<_> = self
            .rows
            .iter()
            .filter_map(|row| row.first().cloned())
            .collect();
        (1..=6).contains(&self.columns.len())
            && texts(&self.columns, 80)
            && unique(&self.columns)
            && (1..=24).contains(&self.rows.len())
            && unique(&labels)
            && self
                .rows
                .iter()
                .all(|row| row.len() == self.columns.len() + 1 && texts(row, 160))
            && !self.source.is_empty()
    }
}

impl Articles {
    /// Both languages must be complete and make the same citations in the same places.
    pub fn valid(&self) -> bool {
        let shape = |article: &Article| {
            (
                article.points.len(),
                article.unknowns.len(),
                article
                    .sections
                    .iter()
                    .map(|section| section.sources.clone())
                    .collect::<Vec<_>>(),
                article
                    .table
                    .as_ref()
                    .map(|table| (table.columns.len(), table.rows.len(), table.source.clone())),
            )
        };
        self.en.valid() && self.pt.valid() && shape(&self.en) == shape(&self.pt)
    }

    /// Distinct evidence identifiers. Both languages cite the same ones.
    pub fn citations(&self) -> Vec<String> {
        let distinct: BTreeSet<_> = self.en.citations().chain(self.pt.citations()).collect();
        distinct.into_iter().cloned().collect()
    }

    /// A reviewed brief documents one publication, so it can leave its own citation out.
    pub fn cite_by_default(mut self, evidence: &str) -> Self {
        self.en.cite_by_default(evidence);
        self.pt.cite_by_default(evidence);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn article(heading: &str) -> Article {
        Article {
            points: vec!["One point".into()],
            sections: vec![Section {
                heading: heading.into(),
                paragraphs: vec!["One paragraph".into()],
                sources: vec!["evidence-1".into()],
            }],
            table: Some(Table {
                columns: vec!["Before".into(), "After".into()],
                rows: vec![vec!["Total".into(), "1".into(), "2".into()]],
                source: "evidence-2".into(),
            }),
            unknowns: vec![],
        }
    }
    fn articles() -> Articles {
        Articles {
            en: article("Heading"),
            pt: article("Título"),
        }
    }

    #[test]
    fn accepts_matching_languages_and_lists_each_citation_once() {
        assert!(articles().valid());
        assert_eq!(articles().citations(), ["evidence-1", "evidence-2"]);
        let text = serde_json::to_string(&articles()).unwrap();
        assert!(text.contains("\"pt-BR\""));
        assert_eq!(serde_json::from_str::<Articles>(&text).unwrap(), articles());
    }

    #[test]
    fn rejects_incomplete_unsafe_or_mismatched_articles() {
        type Change = fn(&mut Articles);
        let changes: [Change; 9] = [
            |a| a.pt.points.clear(),
            |a| a.en.points[0] = "<script>".into(),
            |a| a.en.sections[0].paragraphs[0] = "line\nbreak".into(),
            |a| a.en.sections[0].paragraphs[0] = "x".repeat(2001),
            |a| a.en.sections[0].sources.clear(),
            |a| a.pt.sections[0].sources[0] = "evidence-3".into(),
            |a| a.en.table.as_mut().unwrap().rows[0].truncate(2),
            |a| a.pt.table = None,
            |a| a.pt.unknowns.push("Only in one language".into()),
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut changed = articles();
            change(&mut changed);
            assert!(!changed.valid(), "change {index}");
        }
        assert!(serde_json::from_str::<Articles>(r#"{"en":{}}"#).is_err());
    }

    #[test]
    fn a_brief_can_leave_its_own_citation_out() {
        let mut articles = articles();
        for article in [&mut articles.en, &mut articles.pt] {
            article.sections[0].sources.clear();
            article.table.as_mut().unwrap().source.clear();
        }
        assert!(!articles.valid());
        let articles = articles.cite_by_default("own");
        assert!(articles.valid());
        assert_eq!(articles.citations(), ["own"]);
    }
}
