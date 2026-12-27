# Tellurium symbol decision

The [comparison page](brand/compare.html) shows the working Earth-observation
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

Recommend the Earth-observation satellite because the solar arrays express the
project's Earth-focused reporting concept. For favicon dimensions, simplify the
panel grid while retaining the two wings and central instrument. The telescope
is a viable direction if the maintainer prefers the direct visual reference
and its simpler tripod silhouette.

The teal optical accents are decorative. Keep the existing higher-contrast
link color for interactive text and focus. Maintain a distinct wordmark and
comfortable space between the instrument and the name. The dashed mask preview
uses the radius described by the Web Application Manifest specification.
[Icon masks and safe zone](https://www.w3.org/TR/appmanifest/#icon-masks-and-safe-zone)

## Approval and delivery

The working satellite geometry comes from Tellurium's
[current masthead source](../frontend/src/Illustrations.tsx). The comparison
uses original vector shapes stored in the project's licensed repository. Keep
the supplied reference in its private review context.

The maintainer decision is pending in [#13](https://github.com/matheustecchio/tellurium/issues/13).
After approval, record the direction and mark usage in [DESIGN.md](../DESIGN.md)
and regenerate the favicon, maskable PWA icon and Tauri platform assets from a
single approved vector. Verify the approved mark in both page themes, in a
physical installed PWA launcher and in the Windows taskbar at more than one
scale. Preserve the named masthead home link and decorative mark semantics.

The comparison ran in Chromium at all six exact sizes and reflowed at 320 px.
The selector retained a visible focus outline with forced colors. The
32 px and 48 px proofs show clearer internal detail than the 16 px samples.
Physical launcher and taskbar verification follows the asset approval.
