use crate::ingestion::EventTiming;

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

pub(crate) fn report(b: Bulletin) -> Result<crate::ingestion::Report, sqlx::Error> {
    let bad = || sqlx::Error::Protocol("invalid fixture".into());
    let published =
        time::OffsetDateTime::parse(b.published, &time::format_description::well_known::Rfc3339)
            .map_err(|_| bad())?;
    if !matches!(b.value, "08:15" | "08:35") {
        return Err(bad());
    }
    let event = time::OffsetDateTime::parse(
        &format!("2026-03-17T{}:00Z", b.value),
        &time::format_description::well_known::Rfc3339,
    )
    .map_err(|_| bad())?;
    Ok(crate::ingestion::Report {
        id: b.id.into(), story: "route-24".into(), source: b.source.into(), publisher: b.publisher.into(), byline: None, topic: "transport".into(),
        title: "Route 24 morning departure".into(), title_pt: "Partida matinal da linha 24".into(),
        summary: format!("Departure at {}", b.value), summary_pt: format!("Partida às {}", b.value),
        context: "Fictional Route 24 journey from Harbour Square to Northbank on 2026-03-17. Arrival time is unknown.".into(),
        context_pt: "Viagem fictícia da linha 24 de Harbour Square a Northbank em 17/03/2026. O horário de chegada é desconhecido.".into(),
        value: b.value.into(), value_pt: b.value.into(), status: "confirmed".into(), published, publication_date_only: false,
        editorial_priority: Default::default(), article: None,
        event: Some(event), event_timing: if b.id == "route-24-change" { EventTiming::Corrected } else { EventTiming::Scheduled },
        url: format!("/api/v1/evidence/{}", b.id), synthetic: true,
    })
}

/// Original fictional coverage. No publisher text or real personal data is used.
pub fn reports() -> Vec<crate::ingestion::Report> {
    let mut reports: Vec<_> = ["initial", "duplicate", "change"]
        .into_iter()
        .map(|case| report(bulletin(case).expect("known case")).expect("static fixture"))
        .collect();
    let stories = [
        ("tidal-garden", "climate", "A tidal garden opens its gates", "Um jardim de maré abre os portões",
         "Residents planted salt-tolerant beds beside Northbank quay. A sensor trial measures flooding; one dry afternoon cannot establish a trend.",
         "Moradores plantaram canteiros tolerantes ao sal junto ao cais de Northbank. Sensores medem alagamentos; uma tarde seca não estabelece tendência.",
         [
          ("unknown", "Sensors installed; flood reduction unknown", "Sensores instalados; redução de alagamentos desconhecida", "The civic desk reports six sensors installed at low tide. The first comparable high-tide reading is still pending.", "A redação cívica informa seis sensores instalados na maré baixa. Ainda falta a primeira leitura comparável na maré alta."),
          ("disputed", "Flood reduction claim disputed", "Alegação de redução de alagamentos contestada", "Volunteers report less standing water, while the gauge team says the tides differed. The comparison does not yet isolate the garden effect.", "Voluntários relatam menos água acumulada, mas a equipe dos medidores aponta marés diferentes. A comparação ainda não isola o efeito do jardim."),
          ("confirmed", "Matched tide readings scheduled", "Leituras com marés equivalentes agendadas", "The team published a matched-tide sampling schedule. This confirms the measurement plan, not a reduction in flood risk.", "A equipe publicou um cronograma de amostragem com marés equivalentes. Isso confirma o plano de medição, não uma redução do risco de alagamento.")]),
        ("night-observatory", "science", "The observatory listens after dark", "O observatório escuta depois do anoitecer",
         "The fictional Northbank observatory is testing a low-cost meteor receiver with local schools. Radio echoes alone do not identify their source.",
         "O observatório fictício de Northbank testa um receptor de meteoros de baixo custo com escolas locais. Ecos de rádio isolados não identificam sua origem.",
         [
          ("unknown", "Unclassified signal recorded", "Sinal sem classificação registrado", "Students recorded a short radio echo. The team has not ruled out terrestrial interference.", "Estudantes registraram um breve eco de rádio. A equipe ainda não descartou interferência terrestre."),
          ("disputed", "Meteor identification contested", "Identificação como meteoro contestada", "A school club proposes a meteor trail, but a second antenna recorded a maintenance transmission at the same time. Neither explanation is established.", "Um clube escolar propõe um rastro de meteoro, mas outra antena registrou uma transmissão de manutenção no mesmo horário. Nenhuma explicação está estabelecida."),
          ("confirmed", "Interference test published", "Teste de interferência publicado", "A controlled transmitter reproduced the echo. The team withdrew its meteor classification for this recording; the broader receiver trial continues.", "Um transmissor controlado reproduziu o eco. A equipe retirou a classificação de meteoro deste registro; o teste mais amplo do receptor continua.")]),
        ("market-repair", "economy", "Repair stalls return to the market", "Bancas de conserto voltam ao mercado",
         "Northbank market is piloting shared repair benches. Stall reservations measure participation, not revenue or employment growth.",
         "O mercado de Northbank testa bancadas compartilhadas de conserto. Reservas de bancas medem participação, não crescimento de renda ou emprego.",
         [
          ("confirmed", "Eight benches reserved", "Oito bancadas reservadas", "The market office confirms eight reservations for opening week. The fee waiver covers space only; tools remain each stallholder’s responsibility.", "A administração confirma oito reservas para a semana de abertura. A isenção cobre apenas o espaço; as ferramentas continuam sob responsabilidade dos feirantes."),
          ("unknown", "Waiting list under review", "Lista de espera em análise", "Organizers report additional interest but have not checked duplicate applications. Demand beyond the eight reservations is uncertain.", "Organizadores relatam mais interessados, mas ainda não conferiram inscrições duplicadas. A demanda além das oito reservas é incerta."),
          ("confirmed", "Ten distinct stalls confirmed", "Dez bancas distintas confirmadas", "After deduplication, two additional stalls received places. The total is ten distinct stalls; no sales figures have been released.", "Após remover duplicidades, outras duas bancas receberam vagas. O total é de dez bancas distintas; não foram divulgados dados de vendas.")]),
        ("river-archive", "culture", "The river archive finds a new voice", "O arquivo do rio ganha uma nova voz",
         "A fictional community archive is preparing an audio walk. Dates and speakers in old recordings require verification before public labeling.",
         "Um arquivo comunitário fictício prepara uma caminhada sonora. Datas e vozes de gravações antigas precisam ser verificadas antes da identificação pública.",
         [
          ("unknown", "Recording date unverified", "Data da gravação não verificada", "Archivists located an unlabeled reel describing a ferry crossing. Its recording date and speaker remain unknown.", "Arquivistas localizaram uma fita sem rótulo que descreve uma travessia de balsa. A data da gravação e a voz permanecem desconhecidas."),
          ("disputed", "Two catalog dates conflict", "Duas datas do catálogo divergem", "A donation list suggests 1962; a later index says 1964. The archive presents both dates as disputed instead of selecting one.", "Uma lista de doações sugere 1962; um índice posterior indica 1964. O arquivo apresenta as duas datas como contestadas, sem escolher uma."),
          ("confirmed", "Walk opens with uncertainty label", "Caminhada abre com aviso de incerteza", "The archive confirmed the audio walk opening. The reel is labeled date unknown, preserving the unresolved catalog conflict.", "O arquivo confirmou a abertura da caminhada sonora. A fita recebeu o rótulo data desconhecida, preservando a divergência não resolvida do catálogo.")]),
        ("library-mesh", "technology", "Library mesh reaches the reading room", "Rede da biblioteca chega à sala de leitura",
         "Northbank library is testing a local mesh for its public catalogue. A local connection is not proof of an internet connection or a privacy audit.",
         "A biblioteca de Northbank testa uma rede local para seu catálogo público. Uma conexão local não comprova acesso à internet nem auditoria de privacidade.",
         [
          ("confirmed", "Local catalogue trial begins", "Teste do catálogo local começa", "Staff connected two catalogue terminals over the local mesh. Personal account access remains disabled during the pilot.", "A equipe conectou dois terminais de catálogo pela rede local. O acesso a contas pessoais permanece desativado durante o piloto."),
          ("disputed", "Coverage claim challenged", "Alegação de cobertura questionada", "The bulletin reports full-room coverage, but staff found a dead zone behind metal shelves. The claim remains disputed pending a mapped test.", "O boletim relata cobertura de toda a sala, mas a equipe encontrou uma área sem sinal atrás das estantes metálicas. A alegação permanece contestada até um teste mapeado."),
          ("confirmed", "Dead zone mapped and relay moved", "Área sem sinal mapeada e repetidor movido", "A repeated local test reached all marked desks after a relay move. Outdoor coverage and account security have not been tested.", "Um teste local repetido alcançou todas as mesas marcadas após mover um repetidor. A cobertura externa e a segurança de contas não foram testadas.")]),
    ];
    for (story, topic, title, title_pt, context, context_pt, steps) in stories {
        for (index, (status, value, value_pt, summary, summary_pt)) in steps.into_iter().enumerate()
        {
            let id = format!("{story}-{}", index + 1);
            let published = time::macros::datetime!(2026-03-18 08:00 UTC)
                + time::Duration::hours(2 * index as i64);
            reports.push(crate::ingestion::Report {
                id: id.clone(),
                story: story.into(),
                source: "civic-desk".into(),
                publisher: "Northbank Civic Desk".into(),
                byline: None,
                topic: topic.into(),
                title: title.into(),
                title_pt: title_pt.into(),
                summary: summary.into(),
                summary_pt: summary_pt.into(),
                context: context.into(),
                context_pt: context_pt.into(),
                value: value.into(),
                value_pt: value_pt.into(),
                status: status.into(),
                published,
                publication_date_only: false,
                editorial_priority: Default::default(),
                article: None,
                event: Some(time::macros::datetime!(2026-03-18 07:30 UTC)),
                event_timing: EventTiming::Observed,
                url: format!("/api/v1/evidence/{id}"),
                synthetic: true,
            });
        }
        let mut duplicate = reports.last().expect("story step").clone();
        duplicate.id = format!("{story}-corroboration");
        duplicate.published += time::Duration::minutes(20);
        duplicate.url = format!("/api/v1/evidence/{}", duplicate.id);
        duplicate.source = "northbank-bulletin".into();
        duplicate.publisher = "Northbank Bulletin".into();
        reports.push(duplicate);
    }
    let updates = crate::ingestion::follow_ups(&reports);
    reports.extend(updates);
    reports
}
