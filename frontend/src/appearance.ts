import { useSyncExternalStore } from "react";
import type { User } from "./api";

type Theme = User["theme"];
type Scheme = Exclude<Theme, "system">;

// Gentum palettes. Layout and story colors use the same semantic reader tokens.
export const palettes = {
  light: [
    {
      name: "White",
      colors: [
        "#eceef2",
        "#f6f7f9",
        "#ffffff",
        "#e9ebef",
        "#dedfe3",
        "#1a1b1e",
        "#535962",
        "#0f766e",
      ],
    },
    {
      name: "Linen",
      colors: [
        "#ebe8de",
        "#f7f5ef",
        "#fffef9",
        "#e8e4d8",
        "#dcd8cc",
        "#282922",
        "#646354",
        "#066c6b",
      ],
    },
    {
      name: "Latte",
      colors: [
        "#e6e9ef",
        "#eff1f5",
        "#f9fafc",
        "#dce0e8",
        "#ccd0da",
        "#4c4f69",
        "#62657d",
        "#7237be",
      ],
    },
    {
      name: "Rosé Pine Dawn",
      colors: [
        "#f2e9e1",
        "#faf4ed",
        "#fffaf3",
        "#eee4df",
        "#ded3d0",
        "#524f67",
        "#675f78",
        "#984361",
      ],
    },
    {
      name: "Solarized Light",
      colors: [
        "#eee8d5",
        "#fdf6e3",
        "#fffaf0",
        "#ece4cb",
        "#d7cfb6",
        "#334d54",
        "#53686c",
        "#006f76",
      ],
    },
    {
      name: "Frost",
      colors: [
        "#e3edf8",
        "#f1f6fc",
        "#ffffff",
        "#dce8f6",
        "#c9d8eb",
        "#1e324d",
        "#52647c",
        "#275eae",
      ],
    },
  ],
  dark: [
    {
      name: "Carbon",
      colors: [
        "#202020",
        "#0a0a0a",
        "#171717",
        "#292929",
        "#333333",
        "#f0f0f0",
        "#acacac",
        "#5eead4",
      ],
    },
    {
      name: "Carbon Darker",
      colors: [
        "#101010",
        "#0a0a0a",
        "#151515",
        "#242424",
        "#303030",
        "#f0f0f0",
        "#acacac",
        "#5eead4",
      ],
    },
    {
      name: "Midnight",
      colors: [
        "#151c2d",
        "#0c111d",
        "#121a2a",
        "#253350",
        "#2a3550",
        "#eef2ff",
        "#acb9d1",
        "#c1ceff",
      ],
    },
    {
      name: "Dracula",
      colors: [
        "#20212c",
        "#282a36",
        "#303341",
        "#44475a",
        "#505368",
        "#f8f8f2",
        "#bfc1d8",
        "#bd93f9",
      ],
    },
    {
      name: "Mocha",
      colors: [
        "#181825",
        "#1e1e2e",
        "#252537",
        "#45475a",
        "#505269",
        "#cdd6f4",
        "#bac2de",
        "#cba6f7",
      ],
    },
    {
      name: "Nord",
      colors: [
        "#242b38",
        "#2e3440",
        "#353d4c",
        "#434c5e",
        "#505c71",
        "#eceff4",
        "#c2cddd",
        "#a7dfc9",
      ],
    },
  ],
} as const;
export type PaletteChoices = {
  [K in Scheme]: (typeof palettes)[K][number]["name"];
};
export const defaultPalettes: PaletteChoices = {
  light: "White",
  dark: "Carbon",
};
const paletteKey = "tellurium.appearance.palettes";
const deviceKey = "tellurium.appearance.reader";
const accents = {
  teal: { light: "#0f625c", dark: "#80f3dd" },
  indigo: { light: "#244b9a", dark: "#a0bbff" },
  amber: { light: "#794600", dark: "#ffe099" },
} as const;
const fonts = {
  system: '"Segoe UI", system-ui, sans-serif',
  serif: 'Georgia, "Times New Roman", serif',
} as const;
const corners = { square: "0px", classic: "14px", soft: "22px" } as const;
const textSizes = {
  standard: "1.0625rem",
  large: "1.1875rem",
  larger: "1.3125rem",
} as const;
export type ReaderAppearance = {
  accent: "palette" | keyof typeof accents;
  font: keyof typeof fonts;
  corners: keyof typeof corners;
  density: "comfortable" | "compact";
  textSize: keyof typeof textSizes;
  numbers: boolean;
  images: boolean;
  summaries: boolean;
  autoLoad: boolean;
};
export const defaultReaderAppearance: ReaderAppearance = {
  accent: "palette",
  font: "system",
  corners: "classic",
  density: "comfortable",
  textSize: "standard",
  numbers: true,
  images: true,
  summaries: true,
  autoLoad: true,
};
const readerOptions: {
  [K in keyof ReaderAppearance]: readonly ReaderAppearance[K][];
} = {
  accent: ["palette", "teal", "indigo", "amber"],
  font: ["system", "serif"],
  corners: ["square", "classic", "soft"],
  density: ["comfortable", "compact"],
  textSize: ["standard", "large", "larger"],
  numbers: [true, false],
  images: [true, false],
  summaries: [true, false],
  autoLoad: [true, false],
};
const media = window.matchMedia?.("(prefers-color-scheme: dark)");
const readSystem = () => media?.matches === true;

function subscribe(notify: () => void) {
  media?.addEventListener("change", notify);
  return () => media?.removeEventListener("change", notify);
}

export function useScheme(theme: Theme): Scheme {
  const systemDark = useSyncExternalStore(subscribe, readSystem);
  return theme === "system" ? (systemDark ? "dark" : "light") : theme;
}

export function readPalettes(): PaletteChoices {
  try {
    const saved = JSON.parse(localStorage.getItem(paletteKey) ?? "null");
    return {
      light:
        palettes.light.find(({ name }) => name === saved?.light)?.name ??
        defaultPalettes.light,
      dark:
        palettes.dark.find(({ name }) => name === saved?.dark)?.name ??
        defaultPalettes.dark,
    };
  } catch {
    return defaultPalettes;
  }
}

export function readReaderAppearance(): ReaderAppearance {
  try {
    const saved = JSON.parse(localStorage.getItem(deviceKey) ?? "null");
    return Object.fromEntries(
      Object.entries(defaultReaderAppearance).map(([key, fallback]) => {
        const options: readonly unknown[] =
          readerOptions[key as keyof ReaderAppearance];
        return [key, options.includes(saved?.[key]) ? saved[key] : fallback];
      }),
    ) as ReaderAppearance;
  } catch {
    return defaultReaderAppearance;
  }
}

export function appearanceTokens(
  scheme: Scheme,
  choices: PaletteChoices,
  reader: ReaderAppearance,
) {
  const { colors } =
    palettes[scheme].find(({ name }) => name === choices[scheme]) ??
    palettes[scheme][0];
  const [rail, paper, panel, hover, line, ink, muted, paletteAccent] = colors;
  const accent =
    reader.accent === "palette"
      ? paletteAccent
      : accents[reader.accent][scheme];
  return {
    rail,
    paper,
    panel,
    surface: panel,
    hover,
    line,
    ink,
    muted,
    accent,
    "reading-font": fonts[reader.font],
    "reading-size": textSizes[reader.textSize],
    "panel-radius": corners[reader.corners],
    active: `color-mix(in srgb, ${ink} 15%, ${rail})`,
    change: `color-mix(in srgb, ${accent} 12%, ${panel})`,
  };
}

export function applyAppearance(
  scheme: Scheme,
  choices: PaletteChoices,
  reader: ReaderAppearance,
) {
  const root = document.documentElement;
  root.dataset.palette = choices[scheme];
  root.dataset.density = reader.density;
  root.dataset.images = reader.images ? "on" : "off";
  for (const [key, value] of Object.entries(
    appearanceTokens(scheme, choices, reader),
  ))
    root.style.setProperty(`--${key}`, value);
}

export function saveAppearance(
  choices: PaletteChoices,
  reader: ReaderAppearance,
) {
  try {
    if (
      choices.light === defaultPalettes.light &&
      choices.dark === defaultPalettes.dark
    ) {
      localStorage.removeItem(paletteKey);
    } else {
      localStorage.setItem(paletteKey, JSON.stringify(choices));
    }
    // Only choices that differ from the defaults are kept.
    const changed = Object.entries(reader).filter(
      ([key, value]) =>
        value !== defaultReaderAppearance[key as keyof ReaderAppearance],
    );
    if (changed.length)
      localStorage.setItem(
        deviceKey,
        JSON.stringify(Object.fromEntries(changed)),
      );
    else localStorage.removeItem(deviceKey);
  } catch {
    /* A device choice still applies for this session without storage. */
  }
}
