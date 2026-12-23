use super::*;

pub(super) fn interpret(story: &Story, request: &AnalysisRequest, lang: &str) -> Analysis {
    let pt = lang == "pt-BR";
    let used_context = request.consent && !request.context.is_empty();
    let context = if used_context {
        request.context.to_lowercase()
    } else {
        String::new()
    };
    let latest = story
        .timeline
        .iter()
        .filter(|d| {
            d.revision <= story.summary.revision
                && story.sources.iter().any(|s| s.id == d.evidence_id)
        })
        .max_by_key(|d| d.revision);
    let status = match (pt, latest.map(|d| d.status.as_str())) {
        (true, Some("confirmed")) => "relatado",
        (true, Some("disputed")) => "contestado",
        (true, _) => "desconhecido",
        (false, Some("confirmed")) => "reported",
        (false, Some("disputed")) => "disputed",
        (false, _) => "unknown",
    };
    let mut evidence_ids = Vec::new();
    let reporting = if let Some(d) = latest {
        evidence_ids.push(d.evidence_id.clone());
        format!(
            "{}: {} [{}]",
            clip(&d.title, 160),
            clip(&d.new_value, 240),
            d.evidence_id
        )
    } else {
        clip(&story.summary.summary, 300)
    };
    let cycle = ["cycle", "cycling", "bike", "bicicleta", "pedal", "cicl"]
        .iter()
        .any(|w| context.contains(w));
    let route = story.summary.id == "route-24";
    let impact = match (pt, story.summary.topic.as_str()) {
        (true, "transport") if route && cycle => "Para quem pedala, pode não haver efeito direto, salvo conexão com a linha 24. O horário de chegada permanece desconhecido.",
        (false, "transport") if route && cycle => "For someone cycling, this may have no direct effect unless they connect with Route 24. Arrival time is unknown.",
        (true, "transport") => "Pode ser útil rever conexões e alternativas antes de viajar. As fontes não permitem prever seu horário de chegada.",
        (false, "transport") => "It may help to review connections and alternatives before travelling. Arrival time is unknown.",
        (true, "climate") => "Se seus planos dependem de atividades ao ar livre, pode valer conferir as condições locais; o relato não determina seu risco individual.",
        (false, "climate") => "If your plans depend on outdoor activities, checking local conditions may help; reporting does not establish your individual risk.",
        (true, "science") => "Se o tema é relevante para seus estudos, pode valer comparar métodos e limitações antes de aplicar o resultado ao seu caso.",
        (false, "science") => "If this relates to your studies, comparing methods and limitations may help before applying the result to your circumstances.",
        (true, "economy") => "Se a atualização se relaciona ao seu orçamento, pode valer conferir exposição e prazos; seu impacto financeiro individual permanece desconhecido.",
        (false, "economy") => "If this relates to your budget, reviewing exposure and timing may help; your individual financial impact remains unknown.",
        (true, "culture") => "Se você pretende participar, pode valer verificar acesso, programação e disponibilidade com o organizador antes de ajustar seus planos.",
        (false, "culture") => "If you plan to participate, checking access, scheduling and availability with the organizer may help before changing your plans.",
        (true, "technology") => "Se você usa a tecnologia envolvida, pode valer conferir compatibilidade e privacidade antes de mudar seu uso; o relato não estabelece impacto individual.",
        (false, "technology") => "If you use the technology involved, reviewing compatibility and privacy may help before changing your usage; reporting does not establish individual impact.",
        (true, _) => "Pode valer comparar a atualização com seus planos; o impacto individual permanece desconhecido.",
        (false, _) => "Comparing the update with your plans may help; individual impact remains unknown.",
    };
    let shift = if route
        && latest.is_some_and(|d| {
            d.status == "confirmed"
                && d.previous_value.as_deref() == Some("08:15")
                && d.new_value == "08:35"
        }) {
        if pt {
            " A partida passou de 08:15 para 08:35, 20 minutos depois."
        } else {
            " The departure shifted 20 minutes later, from 08:15 to 08:35."
        }
    } else {
        ""
    };
    let text = if pt {
        format!("Relato ({status}): {reporting}.{shift}\nInterpretação gerada e provisória: {impact} Questões contestadas ou desconhecidas permanecem sem resolução.")
    } else {
        format!("Reporting ({status}): {reporting}.{shift}\nTentative generated interpretation: {impact} Disputed or unknown questions remain unresolved.")
    };
    Analysis {
        provider: "deterministic".into(),
        model: "local-v1".into(),
        text,
        evidence_ids,
        used_context,
    }
}
fn clip(value: &str, max: usize) -> String {
    let mut clipped: String = value.chars().take(max).collect();
    if value.chars().count() > max {
        clipped.push('…');
    }
    clipped
}
