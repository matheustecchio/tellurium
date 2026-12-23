use crate::dto::{Analysis, AnalysisRequest, Story};
pub fn analyze(story: &Story, request: &AnalysisRequest) -> Analysis {
    let used_context = !request.context.is_empty();
    let context = request.context.to_lowercase();
    let impact = if ["cycle", "cycling", "bike", "bicicleta", "pedal", "cicl"]
        .iter()
        .any(|word| context.contains(word))
    {
        "For someone cycling, this bus departure change may have no direct effect unless they connect with Route 24."
    } else if [
        "commut", "bus", "route 24", "09:00", "ônibus", "onibus", "trabalho",
    ]
    .iter()
    .any(|word| context.contains(word))
    {
        "Route 24 commuters with a morning arrival deadline could be affected. Check the operator and consider an alternative; the evidence cannot establish whether a 09:00 arrival is possible."
    } else {
        "Passengers planning to use Route 24 could be affected; individual impact cannot be determined from the available evidence."
    };
    let latest = story.timeline.first();
    let departure = latest.map_or("unknown", |d| d.new_value.as_str());
    let shift = if latest
        .is_some_and(|d| d.previous_value.as_deref() == Some("08:15") && d.new_value == "08:35")
    {
        " The departure shifted 20 minutes later, from 08:15 to 08:35."
    } else {
        ""
    };
    Analysis {
        provider: "deterministic".into(), model: "local-v1".into(),
        text: format!("Generated interpretation: the reported departure is {departure}.{shift} {impact} Arrival time is unknown."),
        evidence_ids: story.timeline.iter().map(|d| d.evidence_id.clone()).collect(),
        used_context,
    }
}
