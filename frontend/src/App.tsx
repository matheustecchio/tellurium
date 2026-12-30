import { ContactPage, SecurityPage } from "./AccountSecurity";
import { useState } from "react";
import { ReaderProvider, useReader } from "./ReaderContext";
import { api } from "./api";
import { Satellite } from "./Illustrations";
import { Home } from "./Home";
import { StoryPage } from "./StoryPage";
import { ShellUpdate } from "./ShellUpdate";
import { ReleaseNotes } from "./ReleaseNotes";
import {
  AuthPage,
  TopicsPage,
  SettingsPage,
  PrivateGate,
} from "./AccountPages";
import { ProviderPage } from "./ProviderPage";
import { SourcesPage } from "./SourcesPage";
import { Loading } from "./UI";
import { Icon } from "./Icon";
import { desktop } from "./native";
function decodePath(value: string): string | null {
  try {
    return decodeURIComponent(value);
  } catch {
    return null;
  }
}
function Page() {
  const { t } = useReader();
  const path = location.pathname;
  const story = path.match(/^\/stories\/([^/]+)$/);
  const topic = path.match(/^\/topics\/([^/]+)$/);
  if (story) {
    const id = decodePath(story[1]);
    return id ? <StoryPage id={id} /> : <h1>{t("notFound")}</h1>;
  }
  if (topic) {
    const id = decodePath(topic[1]);
    return id ? <Home topic={id} /> : <h1>{t("notFound")}</h1>;
  }
  switch (path) {
    case "/":
      return <Home />;
    case "/latest":
      return <Home view="latest" />;
    case "/updates":
      return (
        <PrivateGate>
          <Home view="updates" />
        </PrivateGate>
      );
    case "/following":
      return (
        <PrivateGate>
          <Home view="following" />
        </PrivateGate>
      );
    case "/saved":
      return (
        <PrivateGate>
          <Home view="bookmarks" />
        </PrivateGate>
      );
    case "/history":
      return (
        <PrivateGate>
          <Home view="history" />
        </PrivateGate>
      );
    case "/search":
      return <Home search view="latest" />;
    case "/topics":
      return <TopicsPage />;
    case "/sources":
      return <SourcesPage />;
    case "/settings":
      return <SettingsPage />;
    case "/settings/security":
      return (
        <PrivateGate>
          <SecurityPage />
        </PrivateGate>
      );
    case "/recover":
      return <ContactPage />;
    case "/verify-contact":
      return <ContactPage verify />;
    case "/settings/analysis":
      return (
        <PrivateGate>
          <ProviderPage />
        </PrivateGate>
      );
    case "/login":
      return <AuthPage />;
    case "/signup":
      return <AuthPage register />;
    default:
      return (
        <div className="notice">
          <h1>{t("notFound")}</h1>
          <a href="/">{t("front")}</a>
        </div>
      );
  }
}
function Shell() {
  const {
    user,
    ready,
    locale,
    theme,
    t,
    identity,
    preferences,
    sessionError,
    sessionChanged,
    choiceError,
  } = useReader();
  const [menu, setMenu] = useState(false);
  const [signingOut, setSigningOut] = useState(false);
  const [error, setError] = useState(false);
  const path = location.pathname;
  async function logout() {
    setSigningOut(true);
    setError(false);
    try {
      await api.logout();
      identity(null);
      location.assign("/");
    } catch {
      setError(true);
      setSigningOut(false);
    }
  }
  if (sessionChanged)
    return (
      <main className="notice" data-session-changed>
        <h1>{t("sessionChanged")}</h1>
        <a className="button primary" href="/">
          {t("back")}
        </a>
      </main>
    );
  const offline = ready && sessionError && !navigator.onLine;
  const links = [
    ["/", "front"],
    ["/latest", "latest"],
    ["/following", "following"],
    ["/updates", "readerUpdates"],
    ["/topics", "topics"],
    ["/saved", "saved"],
    ["/history", "history"],
    ["/sources", "sources"],
  ] as const;
  return (
    <>
      <a className="skip-link" href="#main">
        {t("skip")}
      </a>
      <div className="page">
        <header className="masthead">
          <a className="brand" href="/">
            <Satellite />
            <span>
              Tellurium<small>{t("tagline")}</small>
            </span>
          </a>
          <div className="reader-tools">
            <label className="sr-only" htmlFor="header-lang">
              {t("language")}
            </label>
            <select
              id="header-lang"
              value={locale}
              onChange={(event) =>
                void preferences(event.target.value as "en" | "pt-BR", theme)
              }
            >
              <option value="en">EN</option>
              <option value="pt-BR">PT-BR</option>
            </select>
            <a
              className="settings-link"
              href="/settings"
              aria-label={t("settings")}
              title={t("settings")}
            >
              <Icon name="settings" size={19} />
              <span>{t("settings")}</span>
            </a>
            {ready &&
              (user ? (
                <button
                  className="text-button"
                  disabled={signingOut}
                  onClick={() => void logout()}
                >
                  {t(signingOut ? "busy" : "signout")}
                </button>
              ) : (
                <a className="signin-link" href="/login">
                  <Icon name="user" size={16} />
                  {t("signin")}
                </a>
              ))}
          </div>
        </header>
        <nav className="navigation" aria-label={t("feedLabel")}>
          <button
            className="mobile-menu"
            aria-expanded={menu}
            aria-controls="edition-navigation"
            onClick={() => setMenu(!menu)}
          >
            <Icon name={menu ? "close" : "menu"} />
            {t("menu")}
          </button>
          <div
            className={`nav-links ${menu ? "nav-open" : ""}`}
            id="edition-navigation"
          >
            {links
              .filter(([href]) => href !== "/updates" || user)
              .map(([href, key]) => (
                <a
                  key={href}
                  href={href}
                  aria-current={path === href ? "page" : undefined}
                >
                  {t(key)}
                </a>
              ))}
            {import.meta.env.VITE_PERSONAL_RSS === "true" && !desktop() && (
              <a href={`/personal-rss?lang=${locale}`}>{t("personalRss")}</a>
            )}
          </div>
          <a className="search-link" href="/search">
            <Icon name="search" /> {t("search")}
          </a>
        </nav>
        {sessionError && !offline && (
          <p className="notice-inline" role="status">
            {t("sessionError")}
          </p>
        )}
        {(choiceError || error) && <p role="alert">{t("saveError")}</p>}
        <ShellUpdate />
        <main id="main" tabIndex={-1} key={`${user?.id ?? "guest"}:${locale}`}>
          {!ready ? (
            <Loading />
          ) : offline ? (
            <section className="notice" role="alert">
              <h1>{t("offlineTitle")}</h1>
              <p>{t("offline")}</p>
              <button onClick={() => location.reload()}>{t("retry")}</button>
            </section>
          ) : (
            <Page />
          )}
          {offline && path === "/settings" && (
            <div className="settings-paper">
              <ReleaseNotes />
            </div>
          )}
        </main>
        <footer>
          <strong>
            Tellurium<span> / </span>
          </strong>
          <span>{t("tagline")}</span>
          <a href="/sources">{t("sources")}</a>
        </footer>
      </div>
    </>
  );
}
export default function App() {
  return (
    <ReaderProvider>
      <Shell />
    </ReaderProvider>
  );
}
