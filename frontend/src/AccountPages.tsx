import { useState, type FormEvent } from "react";
import { api, type Language } from "./api";
import { useReader } from "./ReaderContext";
import { useResource } from "./useResource";
import { AccountGate, Loading, Failure } from "./UI";
import { ReleaseNotes } from "./ReleaseNotes";
import { AppearanceSettings } from "./AppearanceSettings";
import { personalRssHref } from "./native";
export function AuthPage({ register = false }: { register?: boolean }) {
  const { locale, theme, t, identity } = useReader();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [name, setName] = useState("");
  const [verification, setVerification] = useState(false);
  const options = useResource(
    () => (register ? api.accountOptions() : Promise.resolve(null)),
    [register],
  );
  const mode = options.data?.registration;
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setError(false);
    const input = { email, password };
    setPassword("");
    try {
      const next = register
        ? await api.register({ ...input, display_name: name, locale, theme })
        : await api.login(input);
      if ("verification_required" in next) {
        setVerification(true);
        setPassword("");
        setPending(false);
        return;
      }
      identity(next);
      location.assign("/");
    } catch {
      setError(true);
      setPending(false);
    }
  }
  if (register && options.loading) return <Loading />;
  if (register && options.error) return <Failure retry={options.retry} />;
  return (
    <div className="account-paper">
      <p className="eyebrow">Tellurium / {t("account")}</p>
      <h1>{t(register ? "signup" : "signin")}</h1>
      <p className="deck">{t("authIntro")}</p>
      {mode === "closed" ? (
        <p>{t("registrationClosed")}</p>
      ) : verification ? (
        <div role="status">
          <p>{t("codeIfEligible")}</p>
          <a href="/verify-contact">{t("verifyContact")}</a>
        </div>
      ) : (
        <form onSubmit={(event) => void submit(event)}>
          {register && mode !== "verified" && (
            <>
              <label htmlFor="display-name">{t("displayName")}</label>
              <input
                id="display-name"
                name="display_name"
                autoComplete="nickname"
                minLength={1}
                maxLength={80}
                required
                value={name}
                onChange={(event) => setName(event.target.value)}
              />
            </>
          )}
          <label htmlFor="email">{t("email")}</label>
          <input
            id="email"
            name="email"
            type="email"
            autoComplete="email"
            maxLength={254}
            required
            value={email}
            onChange={(event) => setEmail(event.target.value)}
          />
          {mode !== "verified" && (
            <>
              <label htmlFor="password">{t("password")}</label>
              <input
                id="password"
                name="password"
                type="password"
                autoComplete={register ? "new-password" : "current-password"}
                minLength={12}
                maxLength={128}
                required
                value={password}
                aria-describedby="password-hint"
                onChange={(event) => setPassword(event.target.value)}
              />
              <p className="meta" id="password-hint">
                {t("passwordHint")}
              </p>
            </>
          )}
          {error && <p role="alert">{t("authError")}</p>}
          <button className="primary" aria-disabled={pending}>
            {t(
              pending
                ? "busy"
                : mode === "verified"
                  ? "sendCode"
                  : register
                    ? "signup"
                    : "signin",
            )}
          </button>
        </form>
      )}
      <p>
        <a className="text-button" href={register ? "/login" : "/signup"}>
          {t(register ? "signin" : "signup")} →
        </a>
      </p>
      {!register && (
        <p>
          <a href="/recover">{t("recoverAccess")}</a>
        </p>
      )}
      <p className="meta">{t("accountDescription")}</p>
    </div>
  );
}
export function TopicsPage() {
  const { locale, user, t } = useReader();
  const resource = useResource(() => api.topics(locale), [locale, user?.id]);
  return (
    <>
      <header className="page-heading">
        <p className="eyebrow">Tellurium</p>
        <h1>{t("topics")}</h1>
        <p className="deck">{t("followIntro")}</p>
      </header>
      {resource.loading ? (
        <Loading />
      ) : resource.error ? (
        <Failure retry={resource.retry} />
      ) : (
        <div className="topic-list">
          {resource.data?.topics.map((topic) => (
            <TopicRow key={topic.id} topic={topic} />
          ))}
        </div>
      )}
    </>
  );
}
function TopicRow({
  topic,
}: {
  topic: { id: string; name: string; followed: boolean };
}) {
  const { user, t } = useReader();
  const [followed, setFollowed] = useState(topic.followed);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);
  async function toggle() {
    if (pending) return;
    setPending(true);
    setError(false);
    try {
      await api.follow(topic.id, !followed);
      setFollowed(!followed);
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  return (
    <article className="topic-row" data-topic-id={topic.id}>
      <h2 id={`topic-${topic.id}`}>
        <a href={`/topics/${encodeURIComponent(topic.id)}`}>
          {topic.name} <span aria-hidden="true">↗</span>
        </a>
      </h2>
      {user ? (
        <button
          aria-pressed={followed}
          aria-describedby={`topic-${topic.id}`}
          aria-disabled={pending}
          onClick={() => void toggle()}
        >
          {t(followed ? "unfollow" : "follow")}
        </button>
      ) : (
        <a
          className="button"
          href="/login"
          aria-describedby={`topic-${topic.id}`}
        >
          {t("follow")}
        </a>
      )}
      {error && <p role="alert">{t("saveError")}</p>}
    </article>
  );
}
export function SettingsPage() {
  const {
    user,
    locale,
    theme,
    t,
    preferences,
    identity,
    choiceError,
    palettes: savedPalettes,
    readerAppearance,
    setAppearance,
  } = useReader();
  const [name, setName] = useState(user?.display_name ?? "");
  const [lang, setLang] = useState(locale);
  const [selectedTheme, setTheme] = useState(theme);
  const [choices, setChoices] = useState(savedPalettes);
  const [reader, setReader] = useState(readerAppearance);
  const rssHref = personalRssHref(locale);
  const [pending, setPending] = useState(false);
  const [success, setSuccess] = useState(false);
  const [error, setError] = useState(false);
  // The toolbar can change the language while this form stays mounted.
  const [shownLocale, setShownLocale] = useState(locale);
  if (shownLocale !== locale) {
    setShownLocale(locale);
    setLang(locale);
  }
  async function save(event: FormEvent) {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setSuccess(false);
    setError(false);
    try {
      if (user) {
        identity(
          await api.account({
            display_name: name,
            locale: lang,
            theme: selectedTheme,
          }),
        );
      } else {
        await preferences(lang, selectedTheme);
      }
      setAppearance(choices, reader);
      setSuccess(true);
    } catch {
      setError(true);
    } finally {
      setPending(false);
    }
  }
  return (
    <div className="settings-paper">
      <header className="page-heading">
        <p className="eyebrow">Tellurium / {t("account")}</p>
        <h1>{t("preferences")}</h1>
        <p className="deck">{t("preferencesIntro")}</p>
      </header>
      <div className="settings-workspace">
        <nav className="settings-sections" aria-label={t("settings")}>
          <a href="#reader-preferences">{t("preferences")}</a>
          <a href="#appearance">{t("appearance")}</a>
          <a href="#app-updates">{t("appUpdates")}</a>
          <a href="/sources">{t("sources")}</a>
          {rssHref && <a href={rssHref}>{t("personalRss")}</a>}
          {user ? (
            <>
              <a href="/settings/security">{t("accountSecurity")}</a>
              <a href="/settings/analysis">{t("profile")}</a>
            </>
          ) : (
            <a href="/login">{t("signin")}</a>
          )}
        </nav>
        <form id="reader-preferences" onSubmit={(event) => void save(event)}>
          {user && (
            <>
              <label htmlFor="name">{t("displayName")}</label>
              <input
                id="name"
                value={name}
                minLength={1}
                maxLength={80}
                required
                onChange={(event) => setName(event.target.value)}
              />
              <p className="meta">{user.email}</p>
            </>
          )}
          <label htmlFor="locale">{t("language")}</label>
          <select
            id="locale"
            value={lang}
            onChange={(event) => setLang(event.target.value as Language)}
          >
            <option value="en">English</option>
            <option value="pt-BR">Português brasileiro</option>
          </select>
          <AppearanceSettings
            theme={selectedTheme}
            setTheme={setTheme}
            choices={choices}
            setChoices={setChoices}
            reader={reader}
            setReader={setReader}
          />
          <button className="primary" aria-disabled={pending}>
            {t(pending ? "busy" : "saveSettings")}
          </button>
          {success && <p role="status">{t("settingsSaved")}</p>}
          {(error || choiceError) && <p role="alert">{t("saveError")}</p>}
          <p className="meta">
            {t(user ? "accountDescription" : "anonymousPrefs")}
          </p>
        </form>
        <ReleaseNotes />
      </div>
    </div>
  );
}
export function PrivateGate({ children }: { children: React.ReactNode }) {
  const { user, ready, sessionError } = useReader();
  if (sessionError) return <Failure retry={() => location.reload()} />;
  return !ready ? <Loading /> : user ? <>{children}</> : <AccountGate />;
}
