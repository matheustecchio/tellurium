use serde::Deserialize;
use time::OffsetDateTime;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum EventTiming {
    Scheduled,
    #[default]
    Observed,
    Estimated,
    DateOnly,
    Corrected,
    Undated,
}

impl EventTiming {
    pub fn label(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Observed => "observed",
            Self::Estimated => "estimated",
            Self::DateOnly => "date-only",
            Self::Corrected => "corrected",
            Self::Undated => "undated",
        }
    }

    pub fn canonical(
        self,
        previous: Option<OffsetDateTime>,
        reported: Option<OffsetDateTime>,
    ) -> Option<OffsetDateTime> {
        match self {
            Self::Estimated | Self::Undated => previous,
            Self::Corrected => reported.or(previous),
            Self::Scheduled | Self::Observed | Self::DateOnly => previous.or(reported),
        }
    }
}
