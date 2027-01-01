# Tellurium symbol decision

**Decided on 2026-12-31: the maintainer, Matheus, chose the ground telescope,**
**and the same day approved a geometric redraw of it.**
Usage rules and the rights statement are in [DESIGN.md](../DESIGN.md#mark).
The rest of this page records the comparison that preceded the decision.

The [comparison page](brand/compare.html) shows the earlier Earth-observation
satellite alongside an original ground telescope. Both use the Tellurium
wordmark and tagline, including light, dark, monochrome, high-contrast and
maskable examples. Run `npm ci --prefix frontend` to load the local Manrope
font in the comparison. The size selector renders the two marks at 16, 32, 48,
192, 512 and 1024 CSS pixels.

![Satellite and telescope compared with the wordmark, four color treatments, three small icon sizes and mask previews](proof/brand-candidates.png)

| Criterion | Satellite | Telescope |
| --- | --- | --- |
| Recognition at 16 px | The diagonal wings and center read as an object in orbit. Fine panel lines become faint. | The three legs and tilted tube remain distinct. The small pivot blends into the body. |
| Recognition at 32 and 48 px | The solar arrays, antenna and central optic separate. | The eyepiece, lens and tripod separate. |
| 192 px and larger | The optical head and arrays distinguish Earth observation. | The strong lens and tripod recall familiar astronomical observation. |
| Single-color variant | The outline and negative apertures carry the shape. | The tripod and lens opening carry the shape. |
| Mask preview | The diagonal arrays fit inside the illustrated central circle. | The short tripod and optical tube fit inside the same circle. |

The comparison recommended the Earth-observation satellite because the solar arrays express the
project's Earth-focused reporting concept. The maintainer preferred the
telescope's direct visual reference and simpler tripod silhouette.

The teal optical accents are decorative. Keep the existing higher-contrast
link color for interactive text and focus. Maintain a distinct wordmark and
comfortable space between the instrument and the name. The dashed mask preview
uses the radius described by the Web Application Manifest specification.
[Icon masks and safe zone](https://www.w3.org/TR/appmanifest/#icon-masks-and-safe-zone)

## Delivery

The approved vector is [telescope.svg](../frontend/src/brand/telescope.svg),
a geometric redraw of the telescope that replaces the drawing in the
comparison. Its viewBox is cropped to the drawing, and small icons simplify
the pivot and legs. The favicon, PWA
icons, maskable icon and Tauri icons are generated from it. Both candidates are
original vector shapes stored in the project's licensed repository. Keep the
supplied reference in its private review context.

The satellite geometry remains in the comparison page only.

Still open for [#13](https://github.com/matheustecchio/tellurium/issues/13): a
person needs to check the installed PWA launcher icon and the Windows taskbar
icon on physical devices at more than one scale.

The comparison ran in Chromium at all six exact sizes and reflowed at 320 px.
The selector retained a visible focus outline with forced colors. The
32 px and 48 px proofs show clearer internal detail than the 16 px samples.
