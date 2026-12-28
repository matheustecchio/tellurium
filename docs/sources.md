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

## Editorial source review

Reviewed on 2026-12-28. Add reporting across regions and beats so that technical
measurements complement editorial coverage. The [reviewed briefs](../backend/INGESTION.md#reviewed-editorial-briefs)
pilot covers the two approved Brazilian sources. A single sample of ten items
from the Agência Brasil RSS feed had dates and bylines but no item-level
publisher or rights element. The site carries partner articles with different
permissions, so this pilot checks the individual article byline and terms.

| Candidate | Editorial role | Intake decision and evidence |
| --- | --- | --- |
| G1 | Brazilian general and regional reporting | Pending. Globo links to the [G1 terms](https://g1.globo.com/institucional/termos-de-uso-do-g1.ghtml), but a grant covering Tellurium intake, storage and display was not verified. [Globo site directory](https://www.globo.com/todos-os-sites/) |
| CNN Brasil and CNN | Brazilian and international coverage | Pending. CNN Brasil states that republication requires express permission. International CNN's feed and platform terms need their own verified grant. [CNN Brasil terms](https://conteudos.cnnbrasil.com.br/termos-de-uso-da-cnn-brasil/) · [CNN terms reference](https://help.cnn.com/Answer/Detail/000001025) |
| BBC News | International public-service reporting | Pending. The BBC's RSS terms allow a limited unchanged personal feed display with credit and require permission for business RSS use. Extracting metadata and building derived reporting are separate uses. [BBC terms, section 15](https://downloads.bbc.co.uk/usingthebbc/bbc_terms_of_use_19September2022english.pdf#page=20) |
| RTÉ News | Irish public-service reporting | Pending. RTÉ's terms distinguish individual personal RSS use from organizational access and restrict automated analysis of its site. [RTÉ terms, sections 3 and 8](https://www.rte.ie/documents/eile/2023/11/terms-and-conditions-for-rte.ie-23-october-2023.pdf) |
| Global Voices | Community reporting and multiple languages | Candidate for a separately reviewed pilot. The terms require an author credit and original link. Identify partner and third-party material before ingestion. [Republishing guidelines](https://globalvoices.org/about/global-voices-attribution-policy/) |
| 360info | English-language context and research-driven reporting | Candidate for contextual coverage. Its publisher guidance permits reuse under Creative Commons and has a dedicated publisher channel. Confirm the delivery route and item attribution before automating. [Publisher guidance](https://360info.org/about-us/how-360-helps-journalists-and-newsrooms/) |
| Houses of the Oireachtas | Primary Irish legislative evidence | Candidate for cited public records. The API publishes metadata under its open-data licence. Treat these records as institutional evidence and pair them with reporting where available. [API and licence](https://api.oireachtas.ie/) |

Pending sources have no collection, storage, display or model-use grant in
Tellurium. Store written approvals and the exact allowed fields in the
operator's rights record before a new adapter can publish anything.

## Decision procedure

1. Review the origin, fields, transport, license and credit language. Record a dated decision for each use. A feed URL or search result alone provides no permission.
2. Start disabled. Permit only reviewed adapters with fixed endpoints, explicit storage and display permission, a bounded body, a time limit and schema validation. Never crawl linked pages or follow redirects. Reject untrusted instructions and markup.
3. Save only an identifier, authorized facts, dates, source attribution and an evidence link. Group reports using stable event identities. Changes in article count or publication time alone do not generate developments.
4. Recheck permissions on retrieval and before model use. Pausing an adapter stops intake. A rights withdrawal must also hide derived reporting, review retention and purge any affected data as required.
5. Re-review scope before adding providers, enabling another publisher, monetizing or expanding deployment. GDELT could reduce discovery latency, but clustering and publication rights must still be established independently. No GDELT fetch or publisher fetch is enabled.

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
