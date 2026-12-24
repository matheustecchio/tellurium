# Source policy and review record

Reviewed on 2026-12-23. The executable registry starts in [migration 0003](../backend/migrations/0003_sources.sql). Each row records terms and license links, attribution, separate permissions, review state and date. The sources endpoint exposes policy and sanitized health, including failures, latest success and the next retry. Only an administrator can toggle intake. Changing legal scope requires a reviewed migration.

| Source | Permitted scope | Attribution | Storage | Display | Model use | Initial state |
| --- | --- | --- | --- | --- | --- | --- |
| Harbour Transit, Northbank Bulletin, Northbank Civic Desk | Original fictional records under the [project license](../LICENSE) | Name the fictional publisher and label the material as synthetic | Yes | Yes | Yes | Approved, enabled for fixtures |
| [USGS GeoJSON](https://earthquake.usgs.gov/earthquakes/feed/v1.0/geojson.php) | USGS-origin network `us` only. Event id, numeric observations, status, times and original event URL. See [copyrights and credits](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits) and [event fields](https://earthquake.usgs.gov/data/comcat/data-eventterms.php). | U.S. Geological Survey. Identify preliminary observations and link to the event | Limited | Limited | No | Approved, disabled |
| [ECB reference rates](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) | Unmodified EUR reference values with source dates from the official daily XML. See [ECB terms](https://www.ecb.europa.eu/services/disclaimer/html/index.en.html). No named-author publications | European Central Bank, with a link and free availability notice. Information only | Limited | Limited | No | Approved, disabled |
| [GDELT](https://www.gdeltproject.org/data.html) | Candidate discovery signal for event identifiers, topics and links. Downstream publisher permissions are unverified | Review required before use | No | No | No | Pending, disabled |

USGS aggregates observations from multiple networks. Do not ingest partner narrative, imagery, media, brand marks, or other publishers' articles. Keep event time separate from the feed observation or publication timestamp. Treat preliminary reports as subject to change. This product is not an emergency notification service. Preserve exact ECB values. Display them with the relevant date and link to the full source page. Disclose any future transformations and revisit the ECB terms before charging for access.

## Decision procedure

1. Review the origin, fields, transport, license and credit language. Record a dated decision for each use. A feed URL or search result alone provides no permission.
2. Start disabled. Permit only reviewed adapters with fixed endpoints, explicit storage and display permission, a bounded body, a time limit and schema validation. Never crawl linked pages or follow redirects. Reject untrusted instructions and markup.
3. Save only an identifier, authorized facts, dates, source attribution and an evidence link. Group reports using stable event identities. Changes in article count or publication time alone do not generate developments.
4. Recheck permissions on retrieval and before model use. Pausing an adapter stops intake. A rights withdrawal must also hide derived reporting, review retention and purge any affected data as required.
5. Re-review scope before adding providers, enabling another publisher, monetizing or expanding deployment. GDELT could reduce discovery latency, but clustering and publication rights must still be established independently. No GDELT fetch or publisher fetch is enabled.
