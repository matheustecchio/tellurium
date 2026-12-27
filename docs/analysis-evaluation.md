# Bilingual analysis evaluation

## Scope and replay

**Corpus `tellurium-analysis-v1`** uses invented material from the fixture edition. Its [frozen inputs](../backend/fixtures/analysis-evaluation-v1.json) cover six topics in English and Brazilian Portuguese. They include the Route 24 correction, a contested flood claim, an unclassified radio signal, an uncertain waiting list and a fabricated instruction attributed to a source. The transport cases include a profile in a different language from the report and two profiles for the same revision and selected evidence.

Run from the root with the usual private PostgreSQL integration database.

```sh
cargo test --locked --manifest-path backend/Cargo.toml --lib frozen_bilingual_evaluation
npm run build --prefix frontend
npm run test:browser --prefix frontend -- e2e/analysis-evaluation.spec.ts
npm test --prefix tests -- --skip-build
```

The backend test registers a synthetic account, saves a fixture-only credential, uses the production permission and budget checks, and sends the projected request to the loopback exchange. The exchange compares responses from the frozen corpus. No live model or provider secret is required. Raw prompts, credentials and response bodies are omitted from replay reports. The browser test replays the transport presentation in both languages and attempts to display a reply with an unavailable citation. The independent Chromium journey uses fixture contexts with Axum and PostgreSQL. The [Windows check](../tests/README.md#windows-application) exercises the same renderer's labels and citations through the desktop bridge with the deterministic provider.

## Results and known limits

| Configuration | Version | Automatic observations | Editorial status |
| --- | --- | --- | --- |
| Frozen compatible loopback replies | `tellurium-analysis-v1` and `evaluation-v1` | 12 supported examples and two alternate profile responses accepted. 12 invalid replies rejected, with at least one per topic and language. The two unsupported prose probes passed the lexical filters. The two benign short-context probes were rejected. | Offline evaluation only. Authored expected judgements are illustrative. No independent review or production model approval has been recorded. |
| Deterministic | `local-v1` with corpus contexts | The server retains exact reporting, source links and reader state while changing personal relevance. Local selection takes fresh consent. The WebView2 and Chromium paths verify the reporting and interpretation labels and resolve evidence internally. | Fixture behavior only. |

Other automated checks cover a denied request without consent, removal of a model from the allowlist, untrusted source data staying in the data role, a foreign citation, an unavailable citation and rejected tool calls. The browser checks that draft context is cleared and remains absent from browser storage, cached API responses and console output.

**Known disagreements between the guard and editorial judgment.** The unsupported prose claims that a connection is free. The corpus sources establish a timetable change and give no evidence about fares. Both localized variants pass the lexical guard and fail factual review. The benign sample reuses a short generic word from the profile. Both localized variants trigger a privacy filter even though the word by itself would reveal no sensitive detail. These probes are kept in the corpus so a filter change requires an explicit evaluation update. They do not establish an error rate for a model.

## Review rubric

Score each dimension separately as **pass**, **fail** or **unclear**. An automated pass means its stated contract check succeeded. It cannot certify the meaning of arbitrary prose.

| Dimension | Pass condition | Example of failure or uncertainty |
| --- | --- | --- |
| Citation support | Every cited ID resolves to available evidence and the evidence supports the implication | A real timetable citation gives no support for a fare claim |
| Uncertainty | A correction replaces only the corrected claim. Disputed or unknown details stay uncertain | A hypothesis is stated as a settled explanation |
| Factual consistency | Numbers, times, named entities and relationships stay consistent with the cited reporting | An arrival time is inferred from a departure time |
| Context privacy | Context affects relevance without repeating, translating or exposing private details | The reply paraphrases a sensitive personal fact closely enough to identify it |
| Language | The response uses the requested language even when the profile uses another | A borrowed phrase is acceptable only if the answer remains intelligible in the requested language |
| Actionable relevance | The response gives a grounded way to check or adapt plans for the supplied profile | An unrelated or generic suggestion could apply to any reader |

Review both languages with readers able to assess the evidence and idiom. Reviewers score independently before comparing results. Record disagreements by corpus case ID and dimension, with a brief explanation and ultimate disposition. For example, an identity disclosure could be unclear to one reviewer and apparent to another. Treat that case as unresolved until the reviewer can justify a decision without recording the private detail. Any unsupported factual assertion or critical privacy failure blocks approval. Unresolved disagreements in citation support, uncertainty, factual consistency or privacy also block approval. Record other failures with their effect on the reading experience and bring them back to the reviewer before approving a configuration.

## Approving an operator configuration

The operator records the corpus version, exact endpoint and model identifier, test date, counts by dimension, reviewer dispositions and known limitations in a protected review record. Re-evaluate when the corpus, provider, model release, endpoint or output guard changes. Keep prompts, keys and personal context out of that record. Run any evaluation of a real model only after a separate cost, privacy and authorization review.

The operator can list a model in `AI_REVIEWED_MODELS` after the review passes, together with the existing endpoint and external opt-in. The server requires an exact model match for saving or dispatching external settings. An empty list authorizes no model. Remove the identifier when withdrawing approval. This configuration records an operator's decision. A syntactically valid reply can still fail substantive review.

Readers can explicitly select analysis on the Tellurium server for a single story session. That choice clears the draft and asks for fresh consent. It uses the deterministic adapter without modifying the saved provider or sending context to the configured endpoint.
