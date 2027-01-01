import { useState, type FormEvent } from "react";
import { api } from "./api";
import { useReader } from "./ReaderContext";
import { useResource } from "./useResource";
import { Failure, Loading } from "./UI";

export function ContactPage({ verify = false }: { verify?: boolean }) {
  const { t, locale, theme, identity } = useReader();
  const [email, setEmail] = useState("");
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [confirming, setConfirming] = useState(verify);
  const [sent, setSent] = useState(false);
  const [saved, setSaved] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setError(false);
    try {
      if (!confirming) {
        await api.requestRecovery({ email, locale });
        setSent(true);
        setConfirming(true);
      } else if (verify) {
        const profile = await api.verifyContact({
          email,
          code: code.trim(),
          password,
          preferences: { display_name: name, locale, theme },
        });
        identity(profile);
        location.assign("/");
      } else {
        await api.resetPassword({ email, code: code.trim(), password });
        identity(null);
        setSaved(true);
      }
    } catch {
      setError(true);
    } finally {
      setCode("");
      setPassword("");
      setPending(false);
    }
  }

  return (
    <div className="account-paper">
      <h1>{t(verify ? "verifyContact" : "recoverAccess")}</h1>
      {sent && <p role="status">{t("codeIfEligible")}</p>}
      {saved ? (
        <p role="status">
          {t("passwordReset")} <a href="/login">{t("signin")}</a>
        </p>
      ) : (
        <form onSubmit={(event) => void submit(event)}>
          <label htmlFor="contact-email">{t("email")}</label>
          <input
            id="contact-email"
            type="email"
            autoComplete="email"
            required
            maxLength={254}
            value={email}
            onChange={(event) => setEmail(event.target.value)}
          />
          {confirming && (
            <>
              <label htmlFor="contact-code">{t("contactCode")}</label>
              <input
                id="contact-code"
                autoFocus={!verify}
                autoComplete="one-time-code"
                spellCheck={false}
                required
                maxLength={64}
                value={code}
                onChange={(event) => setCode(event.target.value)}
              />
              {verify && (
                <>
                  <label htmlFor="contact-name">{t("displayName")}</label>
                  <input
                    id="contact-name"
                    autoComplete="nickname"
                    required
                    maxLength={80}
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                  />
                </>
              )}
              <label htmlFor="contact-password">{t("newPassword")}</label>
              <input
                id="contact-password"
                type="password"
                autoComplete="new-password"
                required
                minLength={12}
                maxLength={128}
                value={password}
                onChange={(event) => setPassword(event.target.value)}
              />
            </>
          )}
          {error && <p role="alert">{t("contactError")}</p>}
          <button className="primary" aria-disabled={pending}>
            {t(
              pending
                ? "busy"
                : verify
                  ? "verifyContact"
                  : confirming
                    ? "resetPassword"
                    : "sendCode",
            )}
          </button>
          {!confirming && (
            <button
              type="button"
              className="text-button"
              onClick={() => setConfirming(true)}
            >
              {t("alreadyHaveCode")}
            </button>
          )}
        </form>
      )}
    </div>
  );
}

type Operation = "change" | "revoke" | "export" | "delete";
export function SecurityPage() {
  const { t, locale, identity } = useReader();
  const sessionList = useResource(api.sessions, []);
  const [operation, setOperation] = useState<Operation>("change");
  const [password, setPassword] = useState("");
  const [replacement, setReplacement] = useState("");
  const [confirm, setConfirm] = useState("");
  const [exported, setExported] = useState("");
  const [pending, setPending] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState(false);
  const date = new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setSaved(false);
    setError(false);
    setExported("");
    try {
      if (operation === "change")
        await api.changePassword({ password, new_password: replacement });
      else if (operation === "revoke") await api.revokeOthers({ password });
      else if (operation === "export")
        setExported(
          JSON.stringify(await api.exportAccount({ password }), null, 2),
        );
      else if (confirm === "DELETE") {
        await api.deleteAccount({ password, confirmation: "DELETE" });
        identity(null);
        location.assign("/");
        return;
      }
      setSaved(true);
      sessionList.retry();
    } catch {
      setError(true);
    } finally {
      setPending(false);
      setPassword("");
      setReplacement("");
      setConfirm("");
    }
  }

  return (
    <div className="settings-paper">
      <h1>{t("accountSecurity")}</h1>
      <h2>{t("activeSessions")}</h2>
      {sessionList.loading ? (
        <Loading />
      ) : sessionList.error ? (
        <Failure retry={sessionList.retry} />
      ) : (
        <ul>
          {sessionList.data?.sessions.map((item, index) => (
            <li key={index}>
              <time dateTime={item.created_at}>
                {date.format(new Date(item.created_at))}
              </time>{" "}
              {item.current ? t("currentSession") : t("otherSession")}
              {" · "}
              {t("expires")}{" "}
              <time dateTime={item.expires_at}>
                {date.format(new Date(item.expires_at))}
              </time>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={(event) => void submit(event)}>
        <label htmlFor="security-action">{t("securityAction")}</label>
        <select
          id="security-action"
          value={operation}
          disabled={pending}
          onChange={(event) => {
            setOperation(event.target.value as Operation);
            setPassword("");
            setReplacement("");
            setConfirm("");
            setExported("");
            setSaved(false);
            setError(false);
          }}
        >
          <option value="change">{t("changePassword")}</option>
          <option value="revoke">{t("revokeOtherSessions")}</option>
          <option value="export">{t("exportAccount")}</option>
          <option value="delete">{t("deleteAccount")}</option>
        </select>
        <label htmlFor="security-password">{t("currentPassword")}</label>
        <input
          id="security-password"
          type="password"
          required
          minLength={12}
          maxLength={128}
          autoComplete="current-password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
        />
        {operation === "change" && (
          <>
            <label htmlFor="security-new">{t("newPassword")}</label>
            <input
              id="security-new"
              type="password"
              required
              minLength={12}
              maxLength={128}
              autoComplete="new-password"
              value={replacement}
              onChange={(event) => setReplacement(event.target.value)}
            />
          </>
        )}
        {operation === "delete" && (
          <>
            <label htmlFor="security-confirm">{t("confirmDelete")}</label>
            <input
              id="security-confirm"
              autoComplete="off"
              required
              pattern="DELETE"
              value={confirm}
              onChange={(event) => setConfirm(event.target.value)}
            />
          </>
        )}
        {error && <p role="alert">{t("securityError")}</p>}
        {saved && <p role="status">{t("securitySaved")}</p>}
        <button className="primary" aria-disabled={pending}>
          {t(pending ? "busy" : "applySecurity")}
        </button>
      </form>
      {exported && (
        <>
          <label htmlFor="account-export">{t("accountExportData")}</label>
          <textarea id="account-export" rows={12} readOnly value={exported} />
        </>
      )}
    </div>
  );
}
