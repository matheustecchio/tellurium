import type { Story } from "./api";
export const storyFixture: Story = {
  id: "route-24",
  topic: "transport",
  title: "Route 24 departure moves to 08:35",
  summary:
    "The morning service from Harbour Square to Northbank will leave 20 minutes later.",
  updated_at: "2026-03-16T19:05:00Z",
  event_at: "2026-03-17T08:35:00Z",
  revision: 2,
  read_revision: 1,
  unread_count: 1,
  source_count: 2,
  bookmarked: false,
  read_at: "2026-03-16T07:00:00Z",
  synthetic: true,
  ai_allowed: true,
  date_only: false,
  latest_status: "confirmed",
  context:
    "The departure applies to the 17 March morning service. Arrival time has not been established.",
  timeline: [
    {
      revision: 2,
      title: "Departure revised",
      detail: "Harbour Transit revises the departure.",
      status: "confirmed",
      previous_value: "08:15",
      new_value: "08:35",
      evidence_id: "change",
      occurred_at: "2026-03-16T19:05:00Z",
    },
    {
      revision: 1,
      title: "Timetable announced",
      detail: "The initial departure is published.",
      status: "confirmed",
      previous_value: null,
      new_value: "08:15",
      evidence_id: "initial",
      occurred_at: "2026-03-16T06:30:00Z",
    },
  ],
  sources: [
    {
      id: "change",
      publisher: "Harbour Transit",
      title: "Revised timetable bulletin",
      url: "/api/v1/evidence/change",
      date_only: false,
      observation: null,
      published_at: "2026-03-16T19:05:00Z",
      attribution: "Fictional local evidence for the timetable scenario.",
    },
    {
      id: "initial",
      publisher: "Harbour Transit",
      title: "Initial timetable bulletin",
      url: "/api/v1/evidence/initial",
      date_only: false,
      observation: null,
      published_at: "2026-03-16T06:30:00Z",
      attribution: "Fictional initial reporting.",
    },
    {
      id: "duplicate",
      publisher: "Northbank Bulletin",
      title: "Independent departure confirmation",
      url: "/api/v1/evidence/duplicate",
      date_only: false,
      observation: null,
      published_at: "2026-03-16T18:30:00Z",
      attribution: "Fictional independent confirmation.",
    },
  ],
};
import type { User, Provider, Source, Topic, Language } from "./api";
export const readerFixture: User = {
  id: "reader-test",
  email: "reader@example.invalid",
  display_name: "Test Reader",
  locale: "en",
  theme: "light",
  is_admin: false,
};
export const providerFixture: Provider = {
  provider: "deterministic",
  model: "local-v1",
  has_key: false,
  context: "",
  endpoint: null,
  storage_available: true,
  external_enabled: false,
};
export const sourceFixture: Source = {
  id: "civic-desk",
  name: "Northbank Civic Desk",
  kind: "fixture",
  terms_url: "https://example.invalid/terms",
  license_url: "https://example.invalid/license",
  attribution: "Original fictional civic reporting.",
  review_status: "approved",
  reviewed_at: "2026-12-23",
  allow_storage: true,
  allow_display: true,
  allow_ai: true,
  enabled: true,
  last_attempt_at: "2026-12-23T12:00:00Z",
  last_success_at: "2026-12-23T12:00:00Z",
  last_error: null,
  failure_count: 0,
  next_attempt_at: null,
  items_processed: 6,
};
const subjects = [
  [
    "climate",
    "canopy-plan",
    "A greener Northbank: the canopy plan enters public review",
    "Planting sites are proposed, while funding remains an open question.",
    "Um Northbank mais verde: plano de arborização entra em consulta pública",
    "Locais de plantio são propostos, mas o financiamento segue em aberto.",
    "unknown",
  ],
  [
    "economy",
    "market-hall",
    "Market hall renewal keeps space for independent traders",
    "A revised proposal protects the ground-floor market; rents remain under discussion.",
    "Renovação do mercado mantém espaço para comerciantes independentes",
    "A proposta revista preserva o mercado térreo; os aluguéis seguem em discussão.",
    "disputed",
  ],
  [
    "culture",
    "harbour-stage",
    "The harbour stage returns with an open rehearsal programme",
    "A new civic programme gives the public a closer look at how performances are made.",
    "Palco do porto retorna com programa de ensaios abertos",
    "Novo programa cultural aproxima o público da criação dos espetáculos.",
    "confirmed",
  ],
  [
    "technology",
    "library-network",
    "Library network upgrade moves into its next phase",
    "Public access is planned to continue during the phased network replacement.",
    "Modernização da rede das bibliotecas entra em nova fase",
    "O acesso público deve continuar durante a substituição da rede por etapas.",
    "confirmed",
  ],
  [
    "science",
    "river-observatory",
    "River observatory publishes its first seasonal measurements",
    "The initial record establishes a baseline; researchers caution against early conclusions.",
    "Observatório do rio publica primeiras medições sazonais",
    "O registro inicial estabelece uma referência; pesquisadores pedem cautela com conclusões.",
    "unknown",
  ],
] as const;
export function civicFixtures(locale: Language = "en"): Story[] {
  const route = {
    ...storyFixture,
    ...(locale === "pt-BR"
      ? {
          title: "Partida da linha 24 muda para 08:35",
          summary:
            "O serviço matinal de Harbour Square a Northbank sairá 20 minutos mais tarde.",
          context:
            "A partida se aplica ao serviço da manhã de 17 de março. O horário de chegada não foi estabelecido.",
          timeline: storyFixture.timeline.map((item) => ({
            ...item,
            title:
              item.revision === 2 ? "Partida revisada" : "Horário anunciado",
            detail: "A operadora publicou os horários informados.",
          })),
        }
      : {}),
  };
  return [
    route,
    ...subjects.map(
      (
        [topic, id, title, summary, titlePt, summaryPt, status],
        index,
      ): Story => ({
        id,
        topic,
        title: locale === "pt-BR" ? titlePt : title,
        summary: locale === "pt-BR" ? summaryPt : summary,
        context:
          locale === "pt-BR"
            ? "Síntese original de um cenário cívico fictício. As questões em aberto continuam identificadas."
            : "Original synthesis of a fictional civic scenario. Open questions remain identified.",
        revision: 1,
        read_revision: null,
        read_at: null,
        unread_count: 0,
        source_count: 1,
        bookmarked: false,
        synthetic: true,
        ai_allowed: true,
        date_only: false,
        latest_status: status,
        updated_at: `2026-12-23T${String(11 - index).padStart(2, "0")}:00:00Z`,
        event_at: null,
        timeline: [
          {
            revision: 1,
            title: locale === "pt-BR" ? titlePt : title,
            detail: locale === "pt-BR" ? summaryPt : summary,
            status,
            previous_value: null,
            new_value:
              locale === "pt-BR" ? "Registro inicial" : "Initial record",
            evidence_id: `${id}-initial`,
            occurred_at: "2026-12-23T10:00:00Z",
          },
        ],
        sources: [
          {
            id: `${id}-initial`,
            publisher: "Northbank Civic Desk",
            title: locale === "pt-BR" ? titlePt : title,
            url: `/api/v1/evidence/${id}-initial`,
            date_only: false,
            observation: null,
            published_at: "2026-12-23T10:00:00Z",
            attribution: "Original fictional bulletin.",
          },
        ],
      }),
    ),
  ];
}
export function topicFixtures(locale: Language = "en"): Topic[] {
  const names =
    locale === "en"
      ? ["Transport", "Climate", "Economy", "Culture", "Technology", "Science"]
      : ["Transporte", "Clima", "Economia", "Cultura", "Tecnologia", "Ciência"];
  return [
    "transport",
    "climate",
    "economy",
    "culture",
    "technology",
    "science",
  ].map((id, index) => ({ id, name: names[index], followed: false }));
}
