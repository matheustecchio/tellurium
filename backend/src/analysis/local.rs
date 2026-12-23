use super::*;

/// Preserve the boundary between the cited observation and interpretation in
/// every adapter. Never show a generated sentence as the verified observation.
pub(super) fn observation(story: &Story, lang: &str) -> (String, Vec<String>) {
    let latest = story
        .timeline
        .iter()
        .filter(|d| {
            d.revision <= story.summary.revision
                && story.sources.iter().any(|s| s.id == d.evidence_id)
        })
        .max_by_key(|d| d.revision);
    let Some(d) = latest else {
        return (String::new(), Vec::new());
    };
    let status = match (lang, d.status.as_str()) {
        ("pt-BR", "confirmed") => "Relatado",
        ("pt-BR", "disputed") => "Em disputa",
        ("pt-BR", _) => "Em aberto",
        (_, "confirmed") => "Reported",
        (_, "disputed") => "Disputed",
        (_, _) => "Unknown",
    };
    let title: String = d.title.chars().take(180).collect();
    let value = match &d.previous_value {
        Some(old) if d.status == "confirmed" && old != &d.new_value => {
            format!("{old} → {}", d.new_value)
        }
        _ if title == d.new_value => String::new(),
        _ => d.new_value.clone(),
    };
    let change = if value.is_empty() {
        String::new()
    } else {
        format!(" · {}", value.chars().take(400).collect::<String>())
    };
    (
        format!("{status} · {title}{change}"),
        vec![d.evidence_id.clone()],
    )
}

pub(super) fn interpret(story: &Story, request: &AnalysisRequest, lang: &str) -> Analysis {
    let context = if request.consent {
        request.context.trim().to_lowercase()
    } else {
        String::new()
    };
    let (reporting, evidence_ids) = observation(story, lang);
    let pt = lang == "pt-BR";
    let has = |words: &[&str]| words.iter().any(|w| context.contains(w));
    let cycling = has(&["cycle", "cycling", "bike", "bicicleta", "pedal", "ciclista"]);
    let commuting = has(&[
        "commut",
        "arriv",
        "bus",
        "route 24",
        "trabalho",
        "trabalhar",
        "chegar",
        "ônibus",
        "linha 24",
    ]);
    let later = story.summary.id == "route-24"
        && story.timeline.iter().any(|d| {
            d.revision == story.summary.revision
                && d.status == "confirmed"
                && d.previous_value.as_deref() == Some("08:15")
                && d.new_value == "08:35"
        });
    let say = |en, br| if pt { br } else { en };
    let impact = match story.summary.topic.as_str() {
        "transport" if cycling => say(
            "For a cycling commute, this may have no direct effect unless you connect with this service. Arrival time is unknown.",
            "Se você vai de bicicleta, a alteração pode ter pouco efeito direto, a menos que faça uma conexão com essa linha. A chegada ainda é incerta."),
        "transport" if commuting && later => say(
            "Leaving 20 minutes later could narrow the margin before your appointment. Check the journey time or look for an earlier connection. Arrival time is unknown.",
            "Sair 20 minutos mais tarde pode reduzir a folga até seu compromisso. Confira a duração do trajeto ou procure uma conexão anterior. A chegada ainda é incerta."),
        "transport" if later => say(
            "Anyone connecting to another service may need to allow for the 20 minutes between the original and revised departures. Arrival time is unknown.",
            "Quem faz uma conexão pode precisar levar em conta os 20 minutos entre a partida original e a nova. A chegada ainda é incerta."),
        "transport" => say(
            "Check how this departure fits your next connection. The bulletin does not establish an arrival time.",
            "Confira se essa partida combina com sua próxima conexão. O boletim ainda não informa a chegada."),
        "climate" if has(&["cycle", "bike", "walk", "bicicleta", "pedal", "caminh"]) => say(
            "If you pass along the quay on foot or by bike, check local access before setting out. A garden trial alone cannot establish that the path stays dry.",
            "Se você passa pelo cais a pé ou de bicicleta, confira o acesso antes de sair. O teste do jardim ainda não permite concluir que o caminho fica seco."),
        "climate" => say(
            "If you follow flood prevention, compare readings taken under similar conditions before attributing an improvement to a single intervention.",
            "Se você acompanha a prevenção de alagamentos, compare medições em condições semelhantes antes de atribuir uma melhora a uma única intervenção."),
        "science" if has(&["teach", "class", "school", "professor", "escola", "aula"]) => say(
            "This could make a useful classroom example. Compare the original explanation with the control test and ask what evidence would distinguish them.",
            "O caso pode render uma atividade em sala de aula. Compare a explicação inicial com o teste de controle e discuta quais evidências distinguem as hipóteses."),
        "science" => say(
            "If you are following the research, check how the finding was tested and which explanations remain open before using the result.",
            "Se você acompanha a pesquisa, confira como o resultado foi testado e quais hipóteses continuam em aberto antes de utilizá-lo."),
        "economy" if has(&["sell", "stall", "vendor", "banca", "venda", "feirante"]) => say(
            "If you plan to run a stall, ask about the waitlist and equipment costs. Reservations alone cannot tell you what you might earn.",
            "Se pretende montar uma banca, pergunte sobre a lista de espera e o custo dos equipamentos. As reservas, por si sós, não indicam quanto você pode ganhar."),
        "economy" => say(
            "If you track the local economy, compare participation with sales figures when available before drawing conclusions about income.",
            "Se você acompanha a economia local, compare a participação com os dados de vendas quando estiverem disponíveis antes de tirar conclusões sobre renda."),
        "culture" if has(&["histor", "research", "arquivo", "pesquis"]) => say(
            "When citing an archive, preserve disputed dates in your notes and check the original catalogue entries before assigning a year.",
            "Ao citar um arquivo, registre as datas em disputa nas suas anotações e confira as fichas originais antes de atribuir um ano."),
        "culture" => say(
            "If you plan to attend, check the program and access details. An opening date may say little about the age of an exhibit.",
            "Se pretende participar, confira a programação e as condições de acesso. A data de abertura pode dizer pouco sobre a idade do acervo."),
        "technology" if has(&["privac", "account", "security", "segurança", "conta"]) => say(
            "If account privacy matters to you, check whether authentication and data handling have been independently tested before signing in.",
            "Se a privacidade da conta é importante para você, confira se a autenticação e o tratamento de dados passaram por testes independentes antes de entrar."),
        "technology" => say(
            "If you depend on connectivity, check which services actually work where you intend to use them. Local access alone does not establish internet availability.",
            "Se depende de conexão, confira quais serviços funcionam onde você pretende usá-los. O acesso local por si só não comprova disponibilidade de internet."),
        _ => say(
            "Compare this update with your plans. Its individual impact remains uncertain.",
            "Compare a atualização com seus planos. O impacto individual continua incerto."),
    };
    Analysis {
        provider: "deterministic".into(),
        model: "local-v1".into(),
        reporting,
        text: impact.into(),
        question: None,
        evidence_ids,
        used_context: !context.is_empty(),
    }
}
