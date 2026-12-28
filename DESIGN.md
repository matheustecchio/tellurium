# Tellurium design system

## Identity

Show the Tellurium wordmark in Manrope 800 with the exact tagline “Beyond the headlines.” in supporting contexts. Pair it with a replaceable Earth-observation satellite with a teal optical aperture, graphite body and two clearly legible solar arrays. The reference telescope informs its optical detail, stroke weight and positive/negative color treatments. A tripod telescope remains an alternative. Keep the asset independent of typography. No letter monograms.

## Editorial layout

Lead with the news. Use a crisp masthead, a calm date line, compact topic navigation and an asymmetric front page with a dominant lead story and a narrower column of recent developments. Express hierarchy through type, fine rules, whitespace and deliberate illustration. Reserve teal for active navigation, focus and meaningful changes. Use flat, restrained surfaces. Avoid decorative statistics, unnecessary badges and repeated card borders. On a story page, prioritize a clear headline, short deck, change since last visit, evidence, timeline, background, then optional analysis.

Show official records in compact, text-first rows. Display the reported event date or time when available, alongside the summary and official source label. Keep each event's link and reading state distinct. Use the original editorial illustrations for their assigned fictional stories.

## Tokens

Use semantic custom properties in [styles.css](frontend/src/styles.css). Load [edition.css](frontend/src/edition.css) last for the front page and responsive adjustments. The default theme follows the operating system. Explicit reader choices override it.

| Purpose | Property | Light | Dark |
| --- | --- | --- | --- |
| Paper | `--paper` | #FFFFFF | #171A1C |
| Soft surface | `--surface` | #F4F5F6 | #222729 |
| Ink | `--ink` | #171A1C | #F4F5F6 |
| Secondary text | `--muted` | #66706C | #B9C4C1 |
| Text link and focus | `--accent` | #0F766E | #5EEAD4 |
| Editorial rules | `--line` | #DCE1DE | #3D4845 |
| Change highlight | `--change` | #EDF6F2 | #203A34 |

Use the brand teal #0D9488 for the optical details of the satellite. The deeper accent improves legibility for links on white. Keep small text on a surface with sufficient contrast.

## Type and spacing

- Self-host Manrope Latin at weights 700 and 800 through Fontsource. The wordmark is 42 px on desktop. Headlines scale from 28 to 52 px. Check the longer Brazilian Portuguese labels before reducing type.
- Use Segoe UI with system-ui and sans-serif fallbacks for reading and controls. The desktop lead deck is 19 px. Article paragraphs are 17 px with 1.65 line height.
- Set type in relative units and allow navigation and reader controls to wrap when text size increases. Let the system highlight color define focus in forced colors.
- Prefer 4 px increments for spacing, especially 8, 12, 16, 24, 32, 48 and 64 px. The centered page is at most 1376 px including gutters. Gutters step from 56 to 36, 20 and 14 px at 1160, 680 and 370 px.
- Stack recent developments below the lead at 960 px. Collapse the navigation to a menu at 820 px and leave Search accessible. Check 320, 768, 1024 and 1440 px, keyboard focus, zoom and text resizing.

## Components and states

| Component | Reading behavior |
| --- | --- |
| Masthead and navigation | The satellite is decorative beside a named home link. Show the language and account controls. Use a skip link and an underline on the active destination. |
| Lead and story list | Identify the topic, fictional reporting when applicable, time, source count and status. Keep Save separate from the story link. |
| Change summary | Put changed values and a citation before the illustration. Retain the opening snapshot during the visit. Name previous and new values in reading order. Distinguish first visit, no change and new developments in words. |
| Timeline and sources | Keep the announcement, scheduled event and publication labels distinct. Display the original precision of each date. Provide a usable citation link or a fictional bulletin with expandable details. |
| Analysis and settings | Separate reporting, background, uncertainty and generated interpretation. Show the destination, context and consent before each request. Never prefill a saved API key. |
| Feedback | Give empty, loading, failure and offline states their own messages. Use stable status regions for source and interpretation completion. Keep focus at the triggering control and private content out of the offline shell. |

Reuse [shared controls](frontend/src/UI.tsx), [icons](frontend/src/Icon.tsx), [time formatting](frontend/src/Timestamp.tsx) and [localized copy](frontend/src/i18n.ts). Keep a visible 3 px keyboard focus outline, generous tap targets and reduced-motion support. Avoid color-only status indicators.

## Artwork and review

Use the [symbol comparison](docs/brand-review.md) to review the satellite and
telescope candidates. The working satellite is a replaceable asset pending the
maintainer decision in [#13](https://github.com/matheustecchio/tellurium/issues/13).

The replaceable mark lives in [Illustrations.tsx](frontend/src/Illustrations.tsx). Update the PWA icons and [desktop resources](desktop/README.md) together if it changes. The front page uses original, topic-specific vector illustrations through [EditorialArt.tsx](frontend/src/EditorialArt.tsx) and the Route 24 illustration. Illustrations convey subject matter. They are never documentary evidence. Credit and evaluate the rights to any future third-party media separately.

Compare the [desktop edition](docs/proof/front-page.png), [narrow edition](docs/proof/edition-mobile.png) and [changed departure](docs/proof/material-change.png) when reviewing hierarchy. The final mark is tracked in [#13](https://github.com/matheustecchio/tellurium/issues/13).
