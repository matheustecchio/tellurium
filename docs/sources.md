# Source policy and review record

The executable registry starts in [migration 0003](../backend/migrations/0003_sources.sql). Each row records terms and license links, attribution, separate permissions, review state and date. The sources endpoint exposes policy and sanitized health, including failures, latest success and the next retry. Only an administrator can toggle intake. The operator command below records restrictive decisions. A grant, renewal or expansion of rights requires a separately reviewed migration.

| Source | Permitted scope | Attribution | Storage | Display | Model use | Initial state |
| --- | --- | --- | --- | --- | --- | --- |
| Harbour Transit, Northbank Bulletin, Northbank Civic Desk | Original fictional records under the [project license](../LICENSE) | Name the fictional publisher and label the material as synthetic | Yes | Yes | Yes | Approved, enabled for fixtures |
| [USGS GeoJSON](https://earthquake.usgs.gov/earthquakes/feed/v1.0/geojson.php) | USGS-origin network `us` only. Event id, numeric observations, status, times and original event URL. See [copyrights and credits](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits) and [event fields](https://earthquake.usgs.gov/data/comcat/data-eventterms.php). | U.S. Geological Survey. Identify preliminary observations and link to the event | Limited | Limited | No | Approved, disabled |
| [ECB reference rates](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) | Unmodified EUR reference values with source dates from the official daily XML. See [ECB terms](https://www.ecb.europa.eu/services/disclaimer/html/index.en.html). No named-author publications | European Central Bank, with a link and free availability notice. Information only | Limited | Limited | No | Approved, disabled |
| [Agência Brasil](https://agenciabrasil.ebc.com.br/sobre) | Individually checked EBC-authored reporting for the local journalistic edition. Original factual synthesis, item date and evidence link. Exclude partner material and media. | Agência Brasil · EBC, displayed byline and article link | Limited | Limited | No | Approved for reviewed briefs, disabled |
| [Agência Câmara](https://www2.camara.leg.br/termo-de-uso-e-politica-de-privacidade/termos-gerais) | Individually checked Agência Câmara written coverage. Use original factual synthesis, item date, attribution and article link. | Agência Câmara · Câmara dos Deputados, displayed byline and article link | Limited | Limited | No | Approved for reviewed briefs, disabled |
| [GDELT](https://www.gdeltproject.org/data.html) | Event metadata considered for discovery. The [focused review](#gdelt-discovery-decision) keeps intake closed. | Dataset attribution would be required for a later approved trial | No | No | No | Pending, disabled |

USGS aggregates observations from multiple networks. Do not ingest partner narrative, imagery, media, brand marks, or other publishers' articles. Keep event time separate from the feed observation or publication timestamp. Treat preliminary reports as subject to change. This product is not an emergency notification service. Preserve exact ECB values. Display them with the relevant date and link to the full source page. Disclose any future transformations and revisit the ECB terms before charging for access.

## Scheduled public data

The grants in [migration 0016](../backend/migrations/0016_scheduled_public_sources.sql)
were reviewed on 2026-12-28 and expire on 2027-03-28. All three are disabled
on installation. The manual article and debate-record grants are separate.

| Registry key | Approved acquisition and projection | Model use |
| --- | --- | --- |
| `cso-unemployment` | Read the official MUM01 JSON-stat dataset. Keep the latest monthly, seasonally adjusted Irish unemployment rate for both sexes aged 15–74, the reference month and dataset timestamp. Credit CSO Ireland and link the dataset and license. Drop contact metadata and other series. [Dataset](https://data.gov.ie/dataset/mum01-seasonally-adjusted-monthly-unemployment) · [CSO reuse policy](https://www.cso.ie/en/aboutus/whoweare/copyrightpolicy/) | On-demand analysis of the retained first-party statistical projection under CC BY 4.0 |
| `eurostat-unemployment` | Query the official `une_rt_m` API for the EU-27 aggregate, total ages and both sexes as a share of the labour force, seasonally adjusted. Select the most recent unflagged observation in the three-month response and credit European Commission, Eurostat. Preserve the month and dataset timestamp. [API guide](https://ec.europa.eu/eurostat/en/web/user-guides/data-browser/api-data-access/api-introduction) · [Eurostat reuse policy](https://ec.europa.eu/eurostat/help/copyright-notice) | On-demand analysis of the retained first-party EU aggregate only |
| `oireachtas-acts` | Query the legislation API for up to 20 enacted items in a rolling 45-day window. Keep act and bill identifiers, the official short title, signing date and registry update time. Link the bill record and credit the Houses of the Oireachtas Service. Exclude bill text, debates, attachments, sponsor data and linked documents. [API terms](https://api.oireachtas.ie/) | Off |

The statistical grants block hosted dispatch. The worker does not call a model.
Reader-requested model analysis uses only permitted story data and explicitly
consented context. The in-app source links include attribution and disclose
Tellurium's summaries and translations. The original source controls whether a
law is in force. A signing date establishes enactment.

The local preview on 2026-12-28 collected one record for each unemployment
series and six Irish acts. The scheduler recorded success and a 15-minute
next attempt for each API. The PostgreSQL regression replays the same batch
and checks that a corrected rate advances the existing story exactly once.
Chromium verified a consented pt-BR analysis of the Irish statistic using
Qwen3 8B through Ollama on loopback. A legislative analysis request was
rejected by source policy and the cited statistical timeline remained unchanged.

## Editorial source review

Reviewed on 2026-12-28. Add reporting across regions and beats so that technical
measurements complement editorial coverage. The [reviewed briefs](../backend/INGESTION.md#reviewed-editorial-briefs)
pilot covers the two approved Brazilian sources and six additional
Irish and international publishers. A single sample of ten items
from the Agência Brasil RSS feed had dates and bylines but no item-level
publisher or rights element. The site carries partner articles with different
permissions, so this pilot checks the individual article byline and terms.

| Candidate | Editorial role | Intake decision and evidence |
| --- | --- | --- |
| G1 | Brazilian general and regional reporting | Pending. Globo links to the [G1 terms](https://g1.globo.com/institucional/termos-de-uso-do-g1.ghtml), but a grant covering Tellurium intake, storage and display was not verified. [Globo site directory](https://www.globo.com/todos-os-sites/) |
| CNN Brasil and CNN | Brazilian and international coverage | Pending. CNN Brasil states that republication requires express permission. International CNN's feed and platform terms need their own verified grant. [CNN Brasil terms](https://conteudos.cnnbrasil.com.br/termos-de-uso-da-cnn-brasil/) · [CNN terms reference](https://help.cnn.com/Answer/Detail/000001025) |
| BBC News | International public-service reporting | Pending. The BBC's RSS terms allow a limited unchanged personal feed display with credit and require permission for business RSS use. Extracting metadata and building derived reporting are separate uses. [BBC terms, section 15](https://downloads.bbc.co.uk/usingthebbc/bbc_terms_of_use_19September2022english.pdf#page=20) |
| RTÉ News | Irish public-service reporting | Pending. RTÉ's terms distinguish individual personal RSS use from organizational access and restrict automated analysis of its site. [RTÉ terms, sections 3 and 8](https://www.rte.ie/documents/eile/2023/11/terms-and-conditions-for-rte.ie-23-october-2023.pdf) |
| Global Voices | Community reporting and multiple languages | Approved for original bilingual syntheses of individually checked first-party English reporting under CC BY 3.0. Keep writer and outlet credit, original link, license and change notice. Exclude credited media, partner republications, conflicting item terms and translated copies. Recurring publisher delivery remains under review. [Republishing guidelines](https://globalvoices.org/about/global-voices-attribution-policy/) |
| 360info | International research and editorial context | Approved for original bilingual syntheses of individually checked first-party work under CC BY 4.0. Keep named authors, credit with 360info, original link, license and change notice. Attribute research findings and interpretation to their authors. Exclude third-party reporting, photos and branding. [Terms and attribution](https://360info.org/about-us/terms-of-use/) |
| Houses of the Oireachtas Service | Primary Irish parliamentary records | Approved for original bilingual syntheses of checked Dáil and Seanad proceedings under the Oireachtas PSI licence incorporating CC BY 4.0. Link the specific PDF page, preserve credit and the sitting date, verify the recorded outcome and exclude third-party submissions. Distinguish a motion or bill stage from enactment and commencement. [Oireachtas licence](https://data.oireachtas.ie/ie/oireachtas/corporate/governanceAndReform/2016/2016-03-27_oireachtas-psi-licence-open-data_en.pdf) |
| Central Statistics Office Ireland | Irish official statistics | Approved for original bilingual syntheses of individually checked first-party releases under CC BY 4.0. Attribute CSO and link the release and license. Explain the measure, comparison period and revisions. Exclude third-party assets and separately restricted data. [CSO copyright policy](https://www.cso.ie/en/aboutus/whoweare/copyrightpolicy/) |
| Eurostat | Comparable European statistics | Approved for original bilingual syntheses of individually checked first-party dated releases under CC BY 4.0. Credit European Commission, Eurostat and disclose the summary and translation. Exclude third-party works and datasets with separate restrictions. [Eurostat reuse policy](https://ec.europa.eu/eurostat/help/copyright-notice) |
| Economic and Social Research Institute (ESRI) | Independent Irish analysis and research reporting | Approved on 2026-12-29 for original bilingual syntheses of two named CC BY 4.0 reports. Credit the named researchers and ESRI, link the original and identify Tellurium's synthesis and translation. Keep estimates separate from observations. Exclude media, third-party material, scheduled intake and model use. [Independence](https://www.esri.ie/about-us/independence) · [Study SUSTAT149 licence](https://www.esri.ie/system/files/publications/SUSTAT149.pdf#page=2) · [Study RS247 licence](https://www.esri.ie/system/files/publications/RS247.pdf#page=2) |
| Courts News Ireland | Independent Irish court reporting | Approved for original headlines and article links in the personal browser reader. A separate same-day abstract grant has attribution, volume, reporting and non-substitution conditions. Story intake deferred on 2026-12-31. [Terms](https://courtsnewsireland.ie/terms-conditions/) · [Copyright policy](https://courtsnewsireland.ie/copyright-policy/) · [Review](publisher-qualification.md#recurring-independent-irish-newsroom-delivery) |
| Irish Examiner | Independent Irish newsroom with national and regional coverage | Approved for the published Ireland feed in the personal browser reader. Article reuse, story intake and model use remain pending, deferred on 2026-12-31. [Official syndication page](https://www.irishexaminer.com/syndication/) · [Terms](https://www.irishexaminer.com/terms-conditions/) · [Review](publisher-qualification.md#recurring-independent-irish-newsroom-delivery) |
| Coimisiún na Meán journalism schemes | Discovery route to funded stories from Irish local newsrooms | The hub permits reuse of eligible LDRS and CRS copy with the original byline, scheme attribution, notice of intent and a correction check. It requires unchanged copy. Keep the bilingual synthesis and scheduled routes closed pending a separate grant, confirmed on 2026-12-31. [Reuse conditions](https://journalismschemes.cnam.ie/terms_conditions) · [Review](publisher-qualification.md#recurring-independent-irish-newsroom-delivery) |
| Dublin Inquirer | Independent Dublin newsroom | Pending. Reproduction needs the editor's written permission. No intake. [Terms](https://www.dublininquirer.com/terms-of-service/) · [Review](publisher-qualification.md#recurring-independent-irish-newsroom-delivery) |

These six grants expire on 2027-03-28 and permit storage and display of
reviewed summaries and citation metadata. AI permission and default intake
are off. BBC and RTÉ are available in the separate local personal RSS reader.

The first private preview on 2026-12-28 used five individually reviewed reports.
Two CSO releases covered Irish electricity prices and payroll employment.
One Oireachtas record documented the Dáil's vote on Irish participation in
the African Development Bank. Eurostat covered EU renewable electricity
generation, and 360info provided attributed research context on collective
provision. The second import added zero records. The browser displayed all
five original links, credits and license links in English and pt-BR. The
360info article's third-party image was excluded. A subsequent preview added
a [Rising Voices interview on teaching Igbo online](https://globalvoices.org/2026/12/26/qa-meet-onyekachi-ogbu-igbo-language-activist/).
Rising Voices is a project of Global Voices. Its own interview qualified for
review and the portrait carried a separate permission credit. Stories
republished from other outlets, including the Portuguese Global Voices
story credited to Agência Pública, are outside this review. Chromium confirmed
the new report's author, original link and license in both languages.
Its second import added zero records. The first 12 home stories represented
seven publishers and Latest remained chronological. The [coverage
issue](https://github.com/matheustecchio/tellurium/issues/55) tracks recurring
delivery and independent Irish reporting. The 2026-12-31
[newsroom qualification](publisher-qualification.md#recurring-independent-irish-newsroom-delivery)
for [issue #62](https://github.com/matheustecchio/tellurium/issues/62) approved
no recurring route.

For the Brazilian pilot, open the original, record its named author and
publication date, and compare the byline, footer and copyright notice.
For Agência Brasil check that EBC originated the item. For Agência Câmara
verify that the reported fact is from its own article or the linked primary
record. Exclude partner credits, unclear authorship and third-party material.
Use the canonical article URL and attest first-party authorship in the
import file after checking the original. Reuse the existing
story ID for the same event, and only change its development for new facts.
The public feeds provide leads. Their bylines alone do not prove reuse rights.
Use the [local edition checklist](editorial-edition-checklist.md) for subsequent
editorial review and verification.

Pending sources have no grant in the story ingestion pipeline. Store the
approval and permitted fields in the policy record before a new adapter can
publish stories. A separate local reader can display the feeds listed below.

## Editorial review list

The local RSS reader has a **For editorial review** section. It polls the
approved feed endpoints every 15 minutes using the same loopback-only reader
and in-memory snapshot. The list retains original feed titles, dated canonical
links and any named byline. It excludes body text, imagery, explicitly
marked partner items and repeat article identities. Each retained item is
an unreviewed lead. Missing bylines and uncertain origin require checking the
publisher's article before preparing a local summary.

| Feed | Approved scope |
| --- | --- |
| Agência Brasil | The official latest-news RSS is offered for reader use. Only the canonical article link and feed metadata are used for leads. A comparison of the latest-news and partner endpoints on 2026-12-28 found common links, so feed selection or a feed byline alone cannot establish provenance. [RSS directory](https://agenciabrasil.ebc.com.br/feed/) · [Journalistic service](https://www.gov.br/pt-br/servicos/acessar-noticias-em-tempo-real-gratuitamente) |
| Agência Câmara | The publisher advertises RSS reader use and the current feed offers canonical article links. The sampled feed supplies publication dates but no named authors. Read the original byline or newsroom credit before importing. [Publisher RSS instructions](https://www2.camara.leg.br/agencia/assinarRSS.html) |
| Global Voices | The publisher offers an official English feed to RSS readers and websites. Use its links as leads and check the article byline and rights. The feed can include translations or partner work. [RSS directory](https://globalvoices.org/feeds/) · [Attribution policy](https://globalvoices.org/about/global-voices-attribution-policy/) |

Open [RSS pessoal](http://127.0.0.1:4173/personal-rss?source=agencia-brasil)
in the native local preview. The reviewed importer remains the route into
the story edition. No feed snapshots reach PostgreSQL or a model.

On 2026-12-28 Chromium showed 10 Agência Brasil, 20 Agência Câmara and 15
Global Voices leads in this local view. The Focus report by Pedro Peduzzi
became a story after the original attribution was checked and a bilingual
summary was explicitly imported. Replaying that import added zero evidence.

## Personal RSS reader

Reviewed on 2026-12-28 and 2026-12-29 for the loopback-only, individual and
non-commercial edition. The reader shows the selected feed in publisher order, opens articles
at the publisher and keeps the most recent snapshot in RAM. It adds no RSS
items to the database, search, timeline or AI analysis. Only plain feed text,
dates, optional credit and approved channel branding are rendered. Article
pages, bodies and photos are outside this review.

| Feed | Scope and evidence |
| --- | --- |
| BBC News and BBC News Brasil | Read the separate official feeds in order, preserving their item text, attribution and supplied branding. The metadata and business-use terms still apply. [BBC terms, section 15](https://downloads.bbc.co.uk/usingthebbc/bbc_terms_of_use_19September2022english.pdf#page=20) |
| RTÉ News | Individual, personal and non-commercial RSS reading only. No automated analysis or article collection. [RTÉ terms, sections 3 and 8](https://www.rte.ie/documents/eile/2023/11/terms-and-conditions-for-rte.ie-23-october-2023.pdf) |
| Irish Examiner | The publisher lists the Ireland feed for readers and browsers. Use its FeedBurner Atom endpoint and the original article links supplied there. Retain the title and valid publication timestamp for the current personal snapshot. [Official syndication page](https://www.irishexaminer.com/syndication/) |
| Courts News Ireland | Display the original headlines and canonical links from the publisher's RSS in the personal browser. Show the publisher's required copyright credit. The current snapshot is held in memory and expires on a failed refresh. [Copyright policy](https://courtsnewsireland.ie/copyright-policy/) · [Terms](https://courtsnewsireland.ie/terms-conditions/) |
| Irish Sun | The terms explicitly permit personal use of the RSS linked by the publisher. Keep original headlines and valid publication timestamps from items that link directly to the publisher's own news paths. Upgrade those same-host links to HTTPS and discard external partners and search redirects. This is the outlet operated by Midwest Radio Network. [RSS directory](https://www.irishsun.com/sitemap) · [Terms](https://www.irishsun.com/terms-and-conditions) |
| Central Bank of Ireland | The News feed is available for RSS readers. Show first-party announcement headlines, direct links and valid publication times in RAM, with the bank and Irish Public Sector Information attribution. Exclude attachments, bodies, imagery and third-party links. [RSS directory](https://www.centralbank.ie/fns/rss-feeds) · [PSI licence](https://www.centralbank.ie/docs/default-source/ftr/ftr-1-3-licence.pdf) |
| Le Monde | Personal, non-professional and individual use of the English news feed. [Publisher RSS instructions](https://www.lemonde.fr/en/about-us/article/2026/03/27/le-monde-rss-feeds_6751860_115.html) |
| CNA | Personal news reader with direct article links and no forwarding or redistribution. [RSS terms](https://www.channelnewsasia.com/rss/rssterms) |
| The Independent | Personal, non-commercial reading of its world feed. [Publisher RSS directory](https://www.independent.co.uk/service/rss-feeds-775086.html) |
| Los Angeles Times | Personal reader using the World & Nation feed listed by the publisher. [RSS directory](https://www.latimes.com/feeds) · [Site terms](https://www.latimes.com/terms-of-service) |
| El País América | Use the América feed as an individual subscriber to the free headline service. [Publisher feed directory](https://elpais.com/info/rss/) |
| Council of the EU | The press-release RSS directory explicitly allows title-and-link display in readers. Show the original English titles, direct release links and EU credit. The feed supplies update times, so those items have no displayed publication clock. [RSS directory](https://www.consilium.europa.eu/en/about-site/rss/) · [Copyright](https://www.consilium.europa.eu/about-site/copyright/) |
| The Conversation Europe | The publisher offers its English Europe feed for news readers. Show original research and commentary headlines, direct links, provided author names and valid publication dates. The separate article republication rules remain outside this decision. [RSS directory](https://theconversation.com/global/feeds) · [Republishing guidelines](https://theconversation.com/global/republishing-guidelines) |
| The Christian Science Monitor | The publisher explicitly permits individual RSS viewing. Show original World headlines, direct links without the feed's `icid=rss` parameter, author credit and valid publication timestamps. [RSS permissions](https://www.csmonitor.com/About/RSS) |

The [publisher qualification matrix](publisher-qualification.md) records
the permitted personal scope for BBC and RTÉ and the pending grants for
G1, CNN Brasil and international CNN. It also records the deferred recurring
routes for Irish Examiner, Courts News Ireland, Dublin Inquirer and the
journalism scheme portal.
The Guardian's reader help and current automated-access terms need a scope
decision before enabling it. An accessible feed alone does not establish a grant.
Recheck the allowed channels by 2027-03-28 and before any redistribution.
For the newly reviewed sources, durable storage, publication through the story
worker, translation and AI processing are disabled. The local view retains only
the current projected snapshot and discards it on a failed refresh.

For the local production preview, build the frontend with
`VITE_PERSONAL_RSS=true`. In PowerShell, set `$env:VITE_PERSONAL_RSS='true'`
before `npm run build --prefix frontend`. Then use
`node scripts/dev.mjs --local-db --preview --personal-rss` with the usual
native database prerequisites. Open **Personal RSS** in the navigation or visit
`http://127.0.0.1:4173/personal-rss`. The Rust listener on port 4188 and the
Vite proxy are opt-in. The reader polls its fixed URLs every 15 minutes on
success, waits 30 minutes on a failed request and hides snapshots older than
one hour. A browser refresh shows the latest in-memory snapshot. On 2026-12-28
Chromium verified 10 headlines from each Irish feed at mobile width in both
languages, with direct publisher links and the Courts News Ireland credit.
On 2026-12-29 the same local check found 24 Irish Sun headlines, 25 Central Bank
announcements, 20 Council press releases, 25 Conversation Europe articles and
20 Monitor World headlines. It verified unique direct links, no embedded
article images and uncached responses in both interface languages. Irish Sun
items linking to partners or search results were excluded.

## Decision procedure

1. Review the origin, fields, transport, license and credit language. Record a dated decision for each use. A feed URL or search result alone provides no permission.
2. Start disabled. Permit only reviewed adapters with fixed endpoints, explicit storage and display permission, a bounded body, a time limit and schema validation. Never crawl linked pages or follow redirects. Reject untrusted instructions and markup.
3. Save only an identifier, authorized facts, dates, source attribution and an evidence link. Group reports using stable event identities. Changes in article count or publication time alone do not generate developments.
4. Recheck permissions on retrieval and before model use. Pausing an adapter stops intake. A rights withdrawal must also hide derived reporting, review retention and purge any affected data as required.
5. Re-review scope before adding providers, enabling another publisher, monetizing or expanding deployment. GDELT could reduce discovery latency, but clustering and publication rights must still be established independently. The personal RSS fetches listed above have no path to scheduled story intake.

## GDELT discovery decision

Reviewed on 2026-12-27 for [#16](https://github.com/matheustecchio/tellurium/issues/16).
The GDELT Project permits reuse of its released datasets and requires a
citation to the project with a website link. Its Event Database records
machine-extracted event associations, and the Mentions table records coverage
of those associations. The program documents a 15-minute update cadence for
GDELT 2.0. Material controlled by the linked publishers requires separate
authorization. [GDELT terms](https://www.gdeltproject.org/about.html) · [Data products](https://www.gdeltproject.org/data.html) · [Event codebook](https://data.gdeltproject.org/documentation/GDELT-Event_Codebook-V2.0.pdf)

The candidate projection is limited to the Events export fields
`GlobalEventID`, `SQLDATE`, `DATEADDED`, `EventRootCode` and
`ActionGeo_CountryCode`. Treat the event ID as lead provenance, the event day
as a coarse date and the added date as the index time. Keep `SOURCEURL` and
document identifiers out of the projection. Article text, titles, images,
extracted snippets, personal details and analysis inputs need their own rights
assessment. The DOC API, GKG, visual collections and linked publisher pages
are outside this experiment. [Field definitions](https://data.gdeltproject.org/documentation/GDELT-Event_Codebook-V2.0.pdf)

**Decision. Keep GDELT disabled for live intake.** There is no live retention,
display or provider processing permission in Tellurium. The replay uses
invented events and metadata fields in memory. It performs no requests or
publisher storage. The existing official sources directly report the measured
earthquake observations and published daily reference rates within their
reviewed scopes. The simulated discovery metadata expands the range of
events available for editorial review.
The [source registry](#source-policy-and-review-record) documents the authorized
official terms separately.

Run the [offline fixture](../backend/fixtures/discovery-replay-v1.json) with:

```sh
npm run test:discovery --prefix tests
```

| Synthetic measure | Official fixtures | Candidate discovery |
| --- | ---: | ---: |
| Distinct events covered | 2 of 8 | 3 of 8 |
| English events covered | 2 of 4 | 1 of 4 |
| Brazilian Portuguese events covered | 0 of 4 | 2 of 4 |
| Median time from labeled event to first signal | 40 min | 10 min |

Combining the simulated signals covers four events. The one paired event has
a discovery lead 12 minutes before its official fixture. The replay encounters
one duplicate record ID, one repeated valid association, one false association,
two uncertain or unassociated leads and one policy rejection. Discovery covers
one of two northern fixtures and two of two southern fixtures. The official
fixture also covers the single central reference-rate event. Both leave the
two eastern research events and the island event uncovered. All coverage and
latency measurements come from eight invented events.

Re-review requires a dated field-level permission record, explicit GDELT
attribution and a small permitted benchmark with independent event labels.
Require zero automatic false joins before considering an operator-only trial.
Any approved trial should use an independent queue with a 24-hour expiry,
namespaced lead IDs, fixed HTTPS endpoints under
`https://data.gdeltproject.org/gdeltv2/`, bounded batches and a 15-minute
minimum interval. Use separate review gates for fetching, storing, displaying
or sending any publisher material to a provider. The publisher review must
remain current at the action time. A discovery hint alone cannot create a
visible story.

## Restriction and retirement

The registry treats an approval as current from `reviewed_at` until the start of `next_review_at` in UTC. Pending, rejected, missing, undated and expired permissions fail closed. Migration 0008 assigns existing approvals a 365-day window from their last recorded review. Review these dates before operating an official adapter. Changing a follow or a bookmark does not alter rights.

| Decision | Intake | Previously published reporting | AI | Stored records |
| --- | --- | --- | --- | --- |
| Pause | Stops | Remains available while rights are current | Existing permission applies | Retained |
| Withdraw AI | Existing permission applies | Remains available | Blocked for stories depending on the source | Retained |
| Withdraw display | Stops | Dependent stories and citations are hidden in both languages and every feed | Blocked | Retained while storage is permitted |
| Revoke storage | Stops | Same hide rule applies immediately | Blocked | Complete dependent stories can be purged after review |

The reviewer checks the grant, affected sources, jurisdictions, restrictions and cut-off dates before authorizing an action. This operation is scoped to the **entire source**. For rights changes to only part of a source, pause intake and escalate the precise scope. When existing display rights are uncertain, approve a display withdrawal while investigating. Assess retention, legal holds and backup expiry before approving a storage purge.

Use a protected operator role and database environment. Preserve the approved JSON decision independently of the application database, together with the reviewer’s authorization. Keep the records in a controlled, backed-up journal and never include reporting, account details, secrets or copyrighted text. Record an immutable decision ID, source ID, action, accountable reviewer, policy version, scope description, terms URL, date of decision and follow-up review date. The database separately records the authenticated PostgreSQL login and time of application. A follow-up review date on a restriction does not extend an existing permission.

```json
{
  "id": "fictional-retirement-01",
  "source_id": "harbour-transit",
  "action": "revoke-storage",
  "reviewer": "fixture-reviewer",
  "policy_version": "fixture-policy-v1",
  "scope": "All synthetic timetable bulletins for this source",
  "terms_url": "https://example.invalid/terms",
  "decided_at": "2026-03-16",
  "next_review_at": "2027-03-16"
}
```

From `backend/`, run the preview against the migrated database with the intended source ID. It counts every story that depends on the source and its localized summaries, timeline entries, observations, source counts, search entries, reader cursors and bookmarks. Search and source counts are derived from the same database rows. The preview also counts corroborating evidence from other publishers because that material may be removed with the same story. It does not expose reader identities or evidence content.

```sh
cargo run --locked --bin source_rights -- preview harbour-transit
cargo run --locked --bin source_rights -- apply /private/decision.json --confirm fictional-retirement-01
cargo run --locked --bin source_rights -- purge fictional-retirement-01 --confirm fictional-retirement-01
```

Use the packaged `source_rights` binary in a container whose operator can read the protected decision file. Apply the decision only after reviewing the preview. Reapplying an identical decision is a no-op. A reused ID with different content fails. The admin interface can resume a normal pause only while the registry still grants current intake rights. Use only the operator command for rights changes in a live installation.

Storage revocation hides reporting immediately. Confirm the approved removal and review the current preview again before purging. Each purge call removes at most 50 dependent stories atomically. Repeat with the same ID until it returns zero. A failure leaves earlier committed batches intact. Resume with the same IDs after investigating. Story summaries and chronology may combine multiple sources, so deletion also removes the affected timeline, evidence, reads and bookmarks. Accounts, follows and unrelated stories stay intact. The journal and retired story IDs retain only decision metadata and stable identifiers. If even those identifiers are legally restricted, escalate for a reviewed alternative suppression mechanism.

A corroborating publisher can support a new, independently reviewed summary when its own license covers that material. The current pipeline cannot reliably trace each assertion to that publisher. It withholds the original story and blocks replay of its retired identity. Any future replacement needs fresh verification and a deliberate editorial workflow. Do not copy previous summary text, dispute labels, chronology or reader cursors into it automatically.

Rights changes are serialized with active provider exchanges and ingestion. Queued provider requests recheck the current permission and reporting revision before dispatch. The compatible adapter has bounded timeouts. An already dispatched request may reach its provider before the decision commits. It cannot be recalled by this application. Record the exposure window with the provider and follow the agreed retention or deletion process. Previously rendered pages, copied material and external links are outside server control. API data is omitted from offline shell storage.

Keep pre-withdrawal backups private until the retention window expires or applicable rights require earlier destruction. Reconcile any legal hold with the owner and reviewer. When restoring, replay the independent journal before re-enabling access. See the [recovery runbook](recovery.md#restore-and-validation).
