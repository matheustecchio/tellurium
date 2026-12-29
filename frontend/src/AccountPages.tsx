import { useState, type FormEvent } from "react";
import { api, type User, type Language } from "./api";
import { useReader } from "./ReaderContext";
import { useResource } from "./useResource";
import { AccountGate, Loading, Failure } from "./UI";
import { ReleaseNotes } from "./ReleaseNotes";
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
          <button className="primary" disabled={pending}>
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
      <h2>
        <a href={`/topics/${encodeURIComponent(topic.id)}`}>{topic.name} ↗</a>
      </h2>
      {user ? (
        <button
          aria-pressed={followed}
          disabled={pending}
          onClick={() => void toggle()}
        >
          {t(followed ? "unfollow" : "follow")}
        </button>
      ) : (
        <a className="button" href="/login">
          {t("follow")}
        </a>
      )}
      {error && <p role="alert">{t("saveError")}</p>}
    </article>
  );
}
export function SettingsPage() {
  const { user, locale, theme, t, preferences, identity, choiceError } =
    useReader();
  const [name, setName] = useState(user?.display_name ?? "");
  const [lang, setLang] = useState(locale);
  const [selectedTheme, setTheme] = useState(theme);
  const [pending, setPending] = useState(false);
  const [success, setSuccess] = useState(false);
  const [error, setError] = useState(false);
  async function save(event: FormEvent) {
    event.preventDefault();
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
        {user && <a href="/settings/security">{t("accountSecurity")}</a>}
      </header>
      <form onSubmit={(event) => void save(event)}>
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
        <label htmlFor="theme">{t("theme")}</label>
        <select
          id="theme"
          value={selectedTheme}
          onChange={(event) => setTheme(event.target.value as User["theme"])}
        >
          <option value="system">{t("system")}</option>
          <option value="light">{t("light")}</option>
          <option value="dark">{t("dark")}</option>
        </select>
        <button className="primary" disabled={pending}>
          {t(pending ? "busy" : "saveSettings")}
        </button>
        {success && <p role="status">{t("settingsSaved")}</p>}
        {(error || choiceError) && <p role="alert">{t("saveError")}</p>}
      </form>
      <p className="meta">
        {t(user ? "accountDescription" : "anonymousPrefs")}
      </p>
      {user ? (
        <a className="settings-link" href="/settings/analysis">
          {t("profile")} →
        </a>
      ) : (
        <a className="settings-link" href="/login">
          {t("signin")} →
        </a>
      )}
      <ReleaseNotes />
    </div>
  );
}
export function PrivateGate({ children }: { children: React.ReactNode }) {
  const { user, ready, sessionError } = useReader();
  if (sessionError) return <Failure retry={() => location.reload()} />;
  return !ready ? <Loading /> : user ? <>{children}</> : <AccountGate />;
}
