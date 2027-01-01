# Tellurium design system

## Identity

Show the Tellurium wordmark in Manrope 800 with the exact tagline “Beyond the headlines.” in supporting contexts. Pair it with the ground telescope mark: a tilted, segmented tube with a teal
objective on a two-legged mount. Keep the mark independent of typography. No letter monograms.

## Editorial layout

Lead with the news inside the Gentum workspace structure. Use a persistent 222 px rail with a 68 px collapsed mode, a compact 54 px workspace toolbar and inset panels. Keep the primary story and recent developments side by side where space permits. Search is the main rail action, with settings and the account at the bottom. On a story page, prioritize a clear headline, short deck, change since last visit, evidence, timeline, background, then optional analysis.

Show official records in compact, text-first rows. Display the reported event date or time when available, alongside the summary and official source label. Keep each event's link and reading state distinct. Use the original editorial illustrations for their assigned fictional stories.

## Tokens

Use semantic custom properties in [styles.css](frontend/src/styles.css). Load [workspace.css](frontend/src/workspace.css) after the story layout rules in [edition.css](frontend/src/edition.css), then [finish.css](frontend/src/finish.css) for corners, shadows and accent color. The default scheme follows the operating system. Explicit reader choices override it. Story imagery and the wordmark retain Tellurium's identity.

| Purpose | Property | White | Carbon |
| --- | --- | --- | --- |
| Canvas | `--paper` | #F6F7F9 | #0A0A0A |
| Navigation rail | `--rail` | #ECEEF2 | #202020 |
| Panel | `--panel` | #FFFFFF | #171717 |
| Ink | `--ink` | #1A1B1E | #F0F0F0 |
| Secondary text | `--muted` | #535962 | #ACACAC |
| Text link and focus | `--accent` | #0F766E | #5EEAD4 |
| Panel borders | `--line` | #DEDFE3 | #333333 |
| Change highlight | `--change` | 12% accent over panel | 12% accent over panel |

Use the brand teal #0D9488 for the lens of the telescope mark. The deeper accent improves legibility for links on white. Keep small text on a surface with sufficient contrast.

Raise panels from the canvas with a 1 px border and a soft shadow. Fill the main action, the active rail item's tint and the topic label with the accent. Use `--accent-strong` for small text on a tint so every palette keeps a 4.5:1 contrast.

Derive every corner from `--panel-radius`: 14 px panels by default, with controls and images at 70% of it and topic labels as pills. The square option therefore squares all of them, and the rounded option uses 22 px.

## Type and spacing

- Self-host Manrope Latin at weights 700 and 800 through Fontsource for headlines. The compact rail wordmark uses the 14 px workspace scale. Check the longer Brazilian Portuguese labels before reducing type.
- Use Segoe UI with system-ui and sans-serif fallbacks for reading and controls. The lead panel deck is 16 px. Article paragraphs are 17 px with 1.65 line height.
- Set type in relative units and allow navigation and reader controls to wrap when text size increases. Let the system highlight color define focus in forced colors.
- Prefer 4 px increments for spacing, especially 8, 12, 16, 24, 32, 48 and 64 px. Use fluid workspace gutters from 14 to 36 px.
- Stack recent developments below the lead at 980 px. Replace the persistent rail with the toolbar menu at 850 px. Escape closes the mobile rail and restores focus. Check 320, 768, 1024 and 1440 px, keyboard focus, zoom and text resizing.

## Components and states

| Component | Reading behavior |
| --- | --- |
| Workspace navigation | The rail keeps the telescope mark beside a named home link. The toolbar identifies the current section and gives access to language and appearance. Use a skip link, visible active state and a labeled control that preserves the user's rail width. |
| Lead and story list | Identify the topic, fictional reporting when applicable, time, source count and status. Keep Save separate from the story link. Load more stories as the reader scrolls, keep a button for failures, and restore the loaded feed in batches on Back and look for the reader's previous story. |
| Change summary | Put changed values and a citation before the illustration. Retain the opening snapshot during the visit. Name previous and new values in reading order. Distinguish first visit, no change and new developments in words. |
| Timeline and sources | Keep the announcement, scheduled event and publication labels distinct. Display the original precision of each date. Provide a usable citation link or a fictional bulletin with expandable details. |
| Story numbers and settings | Show the topic and the public number as two separate labels, topic first, so a reader can quote the number to their own assistant. Keep settings short and free of account secrets. |
| Feedback | Give empty, loading, failure and offline states their own messages. Use stable status regions for source loading. Keep focus at the triggering control and private content out of the offline shell. |

Reuse [shared controls](frontend/src/UI.tsx), [icons](frontend/src/Icon.tsx), [time formatting](frontend/src/Timestamp.tsx) and [localized copy](frontend/src/i18n.ts). Keep a visible 3 px keyboard focus outline, generous tap targets and reduced-motion support. Avoid color-only status indicators.

The [Gentum Finance](https://github.com/matheustecchio/gentum-finance)
workspace supplies the rail, toolbar, panel treatment and palette family.
Every setting applies and saves as soon as the reader changes it. A short notice
confirms the save, and a failed account save restores the previous choice. Each
setting is one row with an icon, a label and its control. Use a switch for on/off
choices and a select for the rest. Readers can use the palette accent or a tested teal, indigo or amber
variant for each scheme. The serif option affects story paragraphs and leaves
controls, captions and the Manrope wordmark on their established typefaces.
Square, classic and rounded corners apply to panels, controls, images and labels.

The name, language and light, dark or system mode belong to signed-in accounts.
Every other choice stays on the current device: palettes, accent, corners,
spacing, font, text size, news IDs, illustrations, summaries and loading while
scrolling. Reset restores those device defaults. System mode selects
the corresponding saved palette and accent when the OS changes. Settings group
reading preferences, appearance, sources, account security, AI and software
updates. The personal RSS entry appears in the local browser edition.

## Mark

On 2026-12-31 the maintainer, Matheus, chose the ground telescope over the
Earth-observation satellite for [#13](https://github.com/matheustecchio/tellurium/issues/13).
On the same day the maintainer replaced the comparison drawing with a geometric
redraw of the telescope, which is the approved mark.
The [symbol comparison](docs/brand-review.md) keeps both candidates and the
earlier recommendation as a record.

[telescope.svg](frontend/src/brand/telescope.svg) is the only source for the
mark. The reader inlines it through `TelescopeMark` in
[Illustrations.tsx](frontend/src/Illustrations.tsx), and
`npm run generate:icons` in `frontend/` renders the favicon, PWA icons and
[desktop resources](desktop/README.md) from it. Commit the SVG and the
regenerated files together. Do not edit the raster files by hand.

Usage rules:

- Keep the drawing, its proportions and its tilt. Do not mirror it, add
  letters or effects, or combine it with other artwork.
- Draw the body and tripod in the current ink color and the objective in
  #0D9488 with its #5EEAD4 rim. Icons use white on graphite #171A1C, with
  rounded corners except on the maskable icon.
- At 24 px and smaller, the generator drops the pivot hole and thickens the
  legs. Both variants come from the same source.
- Keep the maskable icon's mark inside a circle with a radius of 40% of the
  canvas.
- Beside the named home link the mark is decorative and hidden from assistive
  technology.

Rights: the telescope is original vector work created in this repository. It
traces no third-party artwork or reference image and is distributed under the
repository [LICENSE](LICENSE).

## Artwork and review

The front page uses original, topic-specific vector illustrations through [EditorialArt.tsx](frontend/src/EditorialArt.tsx) and the Route 24 illustration. Illustrations convey subject matter. They are never documentary evidence. Credit and evaluate the rights to any future third-party media separately.

Compare the [desktop edition](docs/proof/front-page.png), [narrow edition](docs/proof/edition-mobile.png) and [changed departure](docs/proof/material-change.png) when reviewing hierarchy. These screenshots predate the telescope mark.
