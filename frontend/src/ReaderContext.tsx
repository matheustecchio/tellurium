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
type AccountChange = Parameters<typeof api.patchPreferences>[0];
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
  const sessionVersion = useRef(0);
  const turn = useRef(0);
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const draft = useRef<AccountChange>({});
  const confirmed = useRef<User | null>(null);
  useEffect(() => {
    // Only the invalidation signal crosses tabs. A background story must not
    // be reopened automatically, since that could acknowledge it for a new reader.
    if (typeof BroadcastChannel === "undefined") return;
    const changes = new BroadcastChannel("tellurium-session");
    channel.current = changes;
    changes.onmessage = ({ data }) => {
      if (data !== "changed") return;
      sessionVersion.current++;
      turn.current++;
      draft.current = {};
      confirmed.current = null;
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
    const session = sessionVersion.current;
    api
      .session()
      .then((result) => {
        if (active && sessionVersion.current === session) {
          const next = result.user as User | null;
          confirmed.current = next;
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
    turn.current++;
    draft.current = {};
    if (confirmed.current?.id !== next?.id) {
      sessionVersion.current++;
      channel.current?.postMessage("changed");
    }
    confirmed.current = next;
    setUser(next);
    if (next) {
      setLocale(next.locale);
      setTheme(next.theme);
    } else {
      setLocale(initialLocale);
      setTheme(initialTheme);
    }
  }
  async function saveAccount(change: AccountChange): Promise<boolean> {
    setChoiceError(false);
    if (change.locale) setLocale(change.locale);
    if (change.theme) setTheme(change.theme);
    if (!user) {
      try {
        localStorage.setItem("tellurium.locale", change.locale ?? locale);
        localStorage.setItem("tellurium.theme", change.theme ?? theme);
      } catch {
        /* Preferences remain usable without browser storage. */
      }
      return true;
    }
    const current = ++turn.current;
    const session = sessionVersion.current;
    draft.current = { ...draft.current, ...change };
    // Only unsent fields are coalesced. A successful patch must never be
    // replayed by a later save that changes another field.
    const request = queue.current.then(async () => {
      if (turn.current !== current) return;
      const pending = draft.current;
      draft.current = {};
      try {
        const updated = await api.patchPreferences(pending);
        if (sessionVersion.current === session) confirmed.current = updated;
      } catch (error) {
        if (sessionVersion.current === session && turn.current !== current) {
          draft.current = { ...pending, ...draft.current };
        }
        throw error;
      }
    });
    queue.current = request.catch(() => {});
    try {
      await request;
      if (turn.current !== current) return false;
      identity(confirmed.current);
      return true;
    } catch {
      if (turn.current !== current) return false;
      identity(confirmed.current);
      setChoiceError(true);
      return false;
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
    saveAccount,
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
