import {
  createContext,
  useContext,
  useEffect,
  useState,
  useRef,
  type ReactNode,
} from "react";
import { api, type User, type Language } from "./api";
import { translator } from "./i18n";
import {
  applyAppearance,
  readPalettes,
  readReaderAppearance,
  saveAppearance,
  useScheme,
  type PaletteChoices,
  type ReaderAppearance,
} from "./appearance";
type Theme = User["theme"];
function anonymousChoice(key: string) {
  try {
    return localStorage.getItem(`tellurium.${key}`);
  } catch {
    return null;
  }
}
const initialLocale: Language =
  anonymousChoice("locale") === "pt-BR" ? "pt-BR" : "en";
const initialTheme: Theme = ["light", "dark"].includes(
  anonymousChoice("theme") ?? "",
)
  ? (anonymousChoice("theme") as Theme)
  : "system";
function useReaderState() {
  const [user, setUser] = useState<User | null>(null);
  const [ready, setReady] = useState(false);
  const [sessionError, setSessionError] = useState(false);
  const [sessionChanged, setSessionChanged] = useState(false);
  const channel = useRef<BroadcastChannel | null>(null);
  useEffect(() => {
    // Only the invalidation signal crosses tabs. A background story must not
    // be reopened automatically, since that could acknowledge it for a new reader.
    if (typeof BroadcastChannel === "undefined") return;
    const changes = new BroadcastChannel("tellurium-session");
    channel.current = changes;
    changes.onmessage = ({ data }) => {
      if (data !== "changed") return;
      setSessionChanged(true);
      setUser(null);
    };
    return () => {
      channel.current = null;
      changes.close();
    };
  }, []);
  const [locale, setLocale] = useState<Language>(initialLocale);
  const [theme, setTheme] = useState<Theme>(initialTheme);
  const [palettes, setPalettes] = useState(readPalettes);
  const [readerAppearance, setReaderAppearance] =
    useState(readReaderAppearance);
  const scheme = useScheme(theme);
  const [choiceError, setChoiceError] = useState(false);
  useEffect(() => {
    let active = true;
    api
      .session()
      .then((result) => {
        if (active) {
          const next = result.user as User | null;
          setUser(next);
          if (next) {
            setLocale(next.locale);
            setTheme(next.theme);
          }
        }
      })
      .catch(() => {
        if (active) setSessionError(true);
      })
      .finally(() => {
        if (active) setReady(true);
      });
    return () => {
      active = false;
    };
  }, []);
  useEffect(() => {
    document.documentElement.lang = locale;
    document.documentElement.dataset.theme = theme;
  }, [locale, theme]);
  useEffect(
    () => applyAppearance(scheme, palettes, readerAppearance),
    [scheme, palettes, readerAppearance],
  );
  function setAppearance(next: PaletteChoices, reader: ReaderAppearance) {
    setPalettes(next);
    setReaderAppearance(reader);
    saveAppearance(next, reader);
  }
  function identity(next: User | null) {
    if (user?.id !== next?.id) channel.current?.postMessage("changed");
    setUser(next);
    if (next) {
      setLocale(next.locale);
      setTheme(next.theme);
    } else {
      setLocale(initialLocale);
      setTheme(initialTheme);
    }
  }
  async function preferences(nextLocale: Language, nextTheme: Theme) {
    setChoiceError(false);
    try {
      if (user) {
        const next = await api.account({
          display_name: user.display_name,
          locale: nextLocale,
          theme: nextTheme,
        });
        identity(next);
      } else {
        setLocale(nextLocale);
        setTheme(nextTheme);
        try {
          localStorage.setItem("tellurium.locale", nextLocale);
          localStorage.setItem("tellurium.theme", nextTheme);
        } catch {
          /* Preferences remain usable without browser storage. */
        }
      }
    } catch {
      setChoiceError(true);
    }
  }
  return {
    user,
    ready,
    sessionError,
    sessionChanged,
    locale,
    theme,
    t: translator(locale),
    identity,
    preferences,
    palettes,
    readerAppearance,
    setAppearance,
    choiceError,
  };
}
const ReaderContext = createContext<ReturnType<typeof useReaderState> | null>(
  null,
);
export function ReaderProvider({ children }: { children: ReactNode }) {
  const state = useReaderState();
  return (
    <ReaderContext.Provider value={state}>{children}</ReaderContext.Provider>
  );
}
export function useReader() {
  const state = useContext(ReaderContext);
  if (!state) throw new Error("Reader context missing");
  return state;
}
