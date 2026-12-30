import type { CSSProperties } from "react";
import {
  appearanceTokens,
  defaultPalettes,
  defaultReaderAppearance,
  palettes,
  useScheme,
  type PaletteChoices,
  type ReaderAppearance,
} from "./appearance";
import type { User } from "./api";
import { useReader } from "./ReaderContext";

type Props = {
  theme: User["theme"];
  setTheme: (theme: User["theme"]) => void;
  choices: PaletteChoices;
  setChoices: (choices: PaletteChoices) => void;
  reader: ReaderAppearance;
  setReader: (reader: ReaderAppearance) => void;
};

export function AppearanceSettings({
  theme,
  setTheme,
  choices,
  setChoices,
  reader,
  setReader,
}: Props) {
  const { t } = useReader();
  const scheme = useScheme(theme);
  const previewStyle = Object.fromEntries(
    Object.entries(appearanceTokens(scheme, choices, reader)).map(
      ([key, value]) => [`--${key}`, value],
    ),
  ) as CSSProperties;

  function reset() {
    setChoices(defaultPalettes);
    setReader(defaultReaderAppearance);
  }

  return (
    <fieldset className="settings-appearance" id="appearance">
      <legend>{t("appearance")}</legend>
      <label htmlFor="theme">{t("theme")}</label>
      <select
        id="theme"
        value={theme}
        onChange={(event) => setTheme(event.target.value as User["theme"])}
      >
        <option value="system">{t("system")}</option>
        <option value="light">{t("light")}</option>
        <option value="dark">{t("dark")}</option>
      </select>
      <div className="palette-heading">
        <span id="palette-label">{t("palette")}</span>
        <button type="button" className="text-button" onClick={reset}>
          {t("resetAppearance")}
        </button>
      </div>
      <div
        className="palette-grid"
        role="group"
        aria-labelledby="palette-label"
      >
        {palettes[scheme].map(({ name, colors }) => {
          const [rail, canvas, panel, , , , , accent] = colors;
          const swatch = {
            "--swatch-rail": rail,
            "--swatch-canvas": canvas,
            "--swatch-panel": panel,
            "--swatch-accent": accent,
          } as CSSProperties;
          return (
            <button
              type="button"
              key={name}
              aria-pressed={choices[scheme] === name}
              onClick={() =>
                setChoices({ ...choices, [scheme]: name } as PaletteChoices)
              }
            >
              <span
                className="palette-swatch"
                style={swatch}
                aria-hidden="true"
              >
                <i />
              </span>
              <span>{name}</span>
            </button>
          );
        })}
      </div>
      <label htmlFor="reader-accent">{t("accentColor")}</label>
      <select
        id="reader-accent"
        value={reader.accent}
        onChange={(event) =>
          setReader({
            ...reader,
            accent: event.target.value as ReaderAppearance["accent"],
          })
        }
      >
        <option value="palette">{t("paletteAccent")}</option>
        <option value="teal">{t("tealAccent")}</option>
        <option value="indigo">{t("indigoAccent")}</option>
        <option value="amber">{t("amberAccent")}</option>
      </select>
      <label htmlFor="reading-font">{t("readingFont")}</label>
      <select
        id="reading-font"
        value={reader.font}
        onChange={(event) =>
          setReader({
            ...reader,
            font: event.target.value as ReaderAppearance["font"],
          })
        }
      >
        <option value="system">{t("systemFont")}</option>
        <option value="serif">{t("serifFont")}</option>
      </select>
      <label htmlFor="panel-corners">{t("panelCorners")}</label>
      <select
        id="panel-corners"
        value={reader.corners}
        onChange={(event) =>
          setReader({
            ...reader,
            corners: event.target.value as ReaderAppearance["corners"],
          })
        }
      >
        <option value="classic">{t("classicCorners")}</option>
        <option value="square">{t("squareCorners")}</option>
        <option value="soft">{t("softCorners")}</option>
      </select>
      <p className="meta">{t("deviceAppearance")}</p>
      <section
        className="appearance-preview"
        aria-labelledby="appearance-preview-title"
        data-scheme={scheme}
        style={previewStyle}
      >
        <h2 id="appearance-preview-title">{t("appearancePreview")}</h2>
        <p>{t("appearanceSample")}</p>
        <span>{t("sources")}</span>
      </section>
    </fieldset>
  );
}
