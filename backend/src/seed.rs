pub struct Bulletin {
    pub id: &'static str,
    pub source: &'static str,
    pub publisher: &'static str,
    pub published: &'static str,
    pub value: &'static str,
}
pub fn bulletin(case: &str) -> Option<Bulletin> {
    let (id, source, publisher, published, value) = match case {
        "initial" => (
            "route-24-initial",
            "harbour-transit",
            "Harbour Transit",
            "2026-03-16T06:30:00Z",
            "08:15",
        ),
        "duplicate" => (
            "route-24-duplicate",
            "northbank-bulletin",
            "Northbank Bulletin",
            "2026-03-16T18:30:00Z",
            "08:15",
        ),
        "change" => (
            "route-24-change",
            "harbour-transit",
            "Harbour Transit",
            "2026-03-16T19:05:00Z",
            "08:35",
        ),
        _ => return None,
    };
    Some(Bulletin {
        id,
        source,
        publisher,
        published,
        value,
    })
}
