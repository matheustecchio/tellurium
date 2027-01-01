import {
  useEffect,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from "react";
import { Icon } from "./Icon";
import { TelescopeMark } from "./Illustrations";
import { useReader } from "./ReaderContext";
import { ShellUpdate } from "./ShellUpdate";
import { ReleaseNotes } from "./ReleaseNotes";
import { personalRssHref } from "./native";
import { api } from "./api";
import { saveFeedPosition } from "./feedPosition";

const destinations = [
  ["/", "front", "home"],
  ["/latest", "latest", "list"],
  ["/following", "following", "following"],
  ["/updates", "readerUpdates", "updates"],
  ["/topics", "topics", "topics"],
  ["/saved", "saved", "bookmark"],
  ["/history", "history", "clock"],
  ["/sources", "sources", "sources"],
] as const;
const routes = new Set<string>([
  ...destinations.map(([href]) => href),
  "/search",
  "/settings",
  "/settings/security",
  "/login",
  "/signup",
  "/recover",
  "/verify-contact",
]);
const locationKey = () => location.pathname + location.search;

function storedRail() {
  try {
    return localStorage.getItem("tellurium.navigation.collapsed") === "true";
  } catch {
    return false;
  }
}

export function Workspace({ children }: { children: ReactNode }) {
  const {
    user,
    ready,
    locale,
    t,
    identity,
    saveAccount,
    sessionError,
    sessionChanged,
    choiceError,
  } = useReader();
  const [route, setRoute] = useState(locationKey);
  const [collapsed, setCollapsed] = useState(storedRail);
  const [menu, setMenu] = useState(false);
  const [signingOut, setSigningOut] = useState(false);
  const [error, setError] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const rail = useRef<HTMLElement>(null);
  const toolbar = useRef<HTMLElement>(null);
  const content = useRef<HTMLElement>(null);
  const focusOnNavigate = useRef(false);
  const path = location.pathname;
  const rssHref = personalRssHref(locale);
  const active = destinations.find(([href]) => href === path);
  const section = active
    ? t(active[1])
    : path.startsWith("/settings")
      ? t("settings")
      : path === "/search"
        ? t("search")
        : path.startsWith("/stories/")
          ? t("reporting")
          : path.startsWith("/topics/")
            ? t("topics")
            : t("account");
  const sectionIcon =
    active?.[2] ??
    (path.startsWith("/settings")
      ? "settings"
      : path === "/search"
        ? "search"
        : "sources");

  useEffect(() => {
    const sync = () => {
      setRoute(locationKey());
      setMenu(false);
    };
    window.addEventListener("popstate", sync);
    return () => window.removeEventListener("popstate", sync);
  }, []);

  useEffect(() => {
    document.title = `${section} · Tellurium`;
  }, [section]);

  useEffect(() => {
    if (!focusOnNavigate.current) return;
    focusOnNavigate.current = false;
    content.current?.focus({ preventScroll: true });
    if (location.hash === "#appearance") {
      document.getElementById("appearance")?.scrollIntoView();
    } else {
      window.scrollTo(0, 0);
    }
  }, [route]);
  useEffect(() => {
    if (!menu) return;
    // Enlarged text grows the toolbar; the mobile menu starts below it.
    rail.current?.style.setProperty(
      "--toolbar-height",
      `${toolbar.current?.offsetHeight}px`,
    );
    rail.current?.querySelector<HTMLAnchorElement>(".rail-nav a")?.focus();
  }, [menu]);

  function navigate(event: MouseEvent<HTMLDivElement>) {
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.ctrlKey ||
      event.metaKey ||
      event.shiftKey ||
      event.altKey ||
      !(event.target instanceof Element)
    )
      return;
    const link = event.target.closest("a[href]");
    if (
      !(link instanceof HTMLAnchorElement) ||
      link.target ||
      link.hasAttribute("download")
    )
      return;
    const url = new URL(link.href);
    const internal =
      routes.has(url.pathname) ||
      /^\/(?:stories|topics)\/[^/]+$/.test(url.pathname);
    const next = url.pathname + url.search;
    const opensAppearance =
      url.pathname === "/settings" && url.hash === "#appearance";
    if (
      url.origin !== location.origin ||
      !internal ||
      (url.hash && (!opensAppearance || next === route))
    )
      return;
    event.preventDefault();
    setMenu(false);
    if (next === route) {
      content.current?.focus({ preventScroll: true });
      window.scrollTo(0, 0);
      return;
    }
    saveFeedPosition();
    history.pushState(null, "", next + url.hash);
    focusOnNavigate.current = true;
    setRoute(next);
  }

  function changeRail() {
    const next = !collapsed;
    setCollapsed(next);
    try {
      localStorage.setItem("tellurium.navigation.collapsed", String(next));
    } catch {
      /* The control works without persistent storage. */
    }
  }

  async function logout() {
    if (signingOut) return;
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
  const collapseLabel = t(
    collapsed ? "expandNavigation" : "collapseNavigation",
  );

  return (
    <>
      <a className="skip-link" href="#main">
        {t("skip")}
      </a>
      <div
        className="app-shell"
        data-collapsed={collapsed}
        data-menu-open={menu}
        onClick={(event) => {
          // A tap outside the open mobile menu closes it.
          const target = event.target as Node;
          if (
            menu &&
            !rail.current?.contains(target) &&
            !toggle.current?.contains(target)
          )
            setMenu(false);
          navigate(event);
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape" && menu) {
            setMenu(false);
            toggle.current?.focus();
          }
        }}
      >
        <nav
          className="app-rail"
          id="workspace-rail"
          ref={rail}
          aria-label={t("feedLabel")}
        >
          <div className="rail-brand">
            <a href="/" aria-label={`Tellurium ${t("tagline")}`}>
              <TelescopeMark />
              <span className="rail-label">Tellurium</span>
            </a>
            <button
              type="button"
              className="rail-toggle"
              title={collapseLabel}
              aria-label={collapseLabel}
              aria-expanded={!collapsed}
              aria-controls="workspace-destinations"
              onClick={changeRail}
            >
              <Icon name="rail" />
            </button>
          </div>
          <div className="rail-nav" id="workspace-destinations">
            {destinations
              .filter(([href]) => href !== "/updates" || user)
              .map(([href, label, icon]) => (
                <a
                  key={href}
                  href={href}
                  title={t(label)}
                  aria-label={t(label)}
                  aria-current={path === href ? "page" : undefined}
                >
                  <Icon name={icon} />
                  <span className="rail-label">{t(label)}</span>
                </a>
              ))}
            {rssHref && (
              <a
                href={rssHref}
                title={t("personalRss")}
                aria-label={t("personalRss")}
              >
                <Icon name="rss" />
                <span className="rail-label">{t("personalRss")}</span>
              </a>
            )}
          </div>
          <div className="rail-actions">
            <a
              className="rail-search"
              href="/search"
              aria-label={t("search")}
              title={t("search")}
              aria-current={path === "/search" ? "page" : undefined}
            >
              <Icon name="search" />
              <span className="rail-label">{t("search")}</span>
            </a>
            <div className="rail-profile">
              <a
                href="/settings"
                aria-label={t("settings")}
                title={t("settings")}
                aria-current={path.startsWith("/settings") ? "page" : undefined}
              >
                <Icon name="settings" />
                <span className="rail-label">{t("settings")}</span>
              </a>
              {ready &&
                (user ? (
                  <button
                    type="button"
                    aria-disabled={signingOut}
                    onClick={() => void logout()}
                    aria-label={t(signingOut ? "busy" : "signout")}
                    title={t("signout")}
                  >
                    <Icon name="user" />
                    <span className="rail-label">
                      {t(signingOut ? "busy" : "signout")}
                    </span>
                  </button>
                ) : (
                  <a href="/login" aria-label={t("signin")} title={t("signin")}>
                    <Icon name="user" />
                    <span className="rail-label">{t("signin")}</span>
                  </a>
                ))}
            </div>
          </div>
        </nav>
        <div className="app-workspace">
          <header className="app-toolbar" ref={toolbar}>
            <div className="workspace-title">
              <button
                type="button"
                className="mobile-rail-toggle"
                ref={toggle}
                aria-label={t("menu")}
                aria-expanded={menu}
                aria-controls="workspace-rail"
                onClick={() => setMenu(!menu)}
              >
                <Icon name={menu ? "close" : "menu"} />
              </button>
              <Icon name={sectionIcon} />
              <span>{section}</span>
            </div>
            <div className="toolbar-actions">
              <label className="sr-only" htmlFor="header-lang">
                {t("language")}
              </label>
              <select
                id="header-lang"
                value={locale}
                onChange={(event) =>
                  void saveAccount({
                    locale: event.target.value as "en" | "pt-BR",
                  })
                }
              >
                <option value="en">EN</option>
                <option value="pt-BR">PT-BR</option>
              </select>
              <a
                href="/settings#appearance"
                aria-label={t("appearance")}
                title={t("appearance")}
              >
                <Icon name="appearance" />
              </a>
              <a
                className="mobile-settings"
                href="/settings"
                aria-label={t("settings")}
                title={t("settings")}
              >
                <Icon name="settings" />
              </a>
            </div>
          </header>
          {sessionError && !offline && (
            <p className="notice-inline" role="status">
              {t("sessionError")}
            </p>
          )}
          {((choiceError && path !== "/settings") || error) && (
            <p role="alert">{t("saveError")}</p>
          )}
          <ShellUpdate />
          <main
            ref={content}
            id="main"
            className="workspace-content"
            tabIndex={-1}
            // The open menu covers this content, so focus here closes it.
            onFocus={() => setMenu(false)}
          >
            {offline ? (
              <>
                <section className="notice" role="alert">
                  <h1>{t("offlineTitle")}</h1>
                  <p>{t("offline")}</p>
                  <button onClick={() => location.reload()}>
                    {t("retry")}
                  </button>
                </section>
                {path === "/settings" && (
                  <div className="settings-paper">
                    <ReleaseNotes />
                  </div>
                )}
              </>
            ) : (
              <div
                key={`${route}:${user?.id ?? "guest"}:${path === "/settings" ? "" : locale}`}
              >
                {children}
              </div>
            )}
          </main>
        </div>
      </div>
    </>
  );
}
