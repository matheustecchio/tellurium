import { useEffect, useState } from "react";
import { version } from "../package.json";
import { Icon } from "./Icon";
import { useReader } from "./ReaderContext";
import {
  automaticUpdateCheck,
  desktop,
  desktopUpdate,
  desktopUpdateEvent,
  saveAutomaticUpdateCheck,
  type DesktopUpdate,
} from "./native";

export function ReleaseNotes() {
  const { t } = useReader();
  const native = desktop();
  const [update, setUpdate] = useState<DesktopUpdate | null>(null);
  const [automatic, setAutomatic] = useState(automaticUpdateCheck);
  const [action, setAction] = useState<"check" | "install" | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const remotelyBusy =
    update !== null &&
    ["downloading", "cancelling", "installing"].includes(update.status);
  useEffect(() => {
    if (!native) return;
    let active = true;
    function refresh() {
      void desktopUpdate({ kind: "status" }).then(
        (result) => {
          if (active) setUpdate(result);
        },
        () => {
          if (active) setUpdate(null);
        },
      );
    }
    refresh();
    window.addEventListener(desktopUpdateEvent, refresh);
    return () => {
      active = false;
      window.removeEventListener(desktopUpdateEvent, refresh);
    };
  }, [native]);
  useEffect(() => {
    if (!remotelyBusy || action !== null) return;
    let active = true;
    const timer = setInterval(() => {
      void desktopUpdate({ kind: "status" }).then(
        (result) => {
          if (active) setUpdate(result);
        },
        () => {
          if (active) setUpdate(null);
        },
      );
    }, 500);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, [remotelyBusy, action]);

  async function run(kind: "check" | "install") {
    if (!update?.channel) return;
    const request =
      kind === "install"
        ? update.version && ({ kind, version: update.version } as const)
        : ({ kind } as const);
    if (!request) return;
    setAction(kind);
    try {
      setUpdate(await desktopUpdate(request));
    } catch {
      setUpdate({ channel: update.channel, status: "failed" });
    } finally {
      setAction(null);
    }
  }

  async function cancel() {
    setCancelling(true);
    try {
      const result = await desktopUpdate({ kind: "cancel" });
      if (result.status !== "cancelling" || action === null) setUpdate(result);
    } catch {
      if (update?.channel)
        setUpdate({ channel: update.channel, status: "failed" });
    } finally {
      setCancelling(false);
    }
  }

  const status =
    update &&
    (
      {
        disabled: null,
        idle: null,
        current: "updateCurrent",
        available: null,
        downloading: "updateDownloading",
        cancelling: "updateCancelling",
        installing: "updateInstalling",
        cancelled: "updateCancelled",
        offline: "updateOffline",
        failed: "updateFailed",
        unverified: "updateUnverified",
      } as const
    )[update.status];
  const available = update?.status === "available";
  const busy = action !== null || remotelyBusy;
  return (
    <section id="app-updates" aria-labelledby="app-updates-heading">
      <h2 id="app-updates-heading">
        <Icon name="download" /> {t("appUpdates")}
      </h2>
      <p>{t("appVersion", { version })}</p>
      {native && update?.channel ? (
        <>
          <p>{t("updateChannel", { channel: update.channel })}</p>
          <label className="update-automatic">
            <input
              type="checkbox"
              checked={automatic}
              onChange={(event) => {
                const enabled = event.target.checked;
                saveAutomaticUpdateCheck(enabled);
                setAutomatic(enabled);
              }}
            />
            {t("updateAutomatic")}
          </label>
          {available && (
            <div className="update-offer">
              <p>{t("updateAvailable", { version: update.version ?? "" })}</p>
              {update.notes && <p className="update-notes">{update.notes}</p>}
            </div>
          )}
          <div className="form-actions">
            <button
              type="button"
              disabled={busy || undefined}
              onClick={() => void run("check")}
            >
              {t("updateCheck")}
            </button>
            {available && !busy && (
              <button
                type="button"
                className="primary"
                onClick={() => void run("install")}
              >
                {t("updateInstall")}
              </button>
            )}
            {(available ||
              action === "install" ||
              update.status === "downloading") && (
              <button
                type="button"
                disabled={
                  cancelling ||
                  action === "check" ||
                  update.status === "installing"
                }
                onClick={() => void cancel()}
              >
                {t("updateCancel")}
              </button>
            )}
          </div>
          <p role="status">
            {action
              ? t(action === "check" ? "updateChecking" : "updateDownloading")
              : status && t(status)}
          </p>
        </>
      ) : (
        <p>{t(native ? "desktopUpdatesDisabled" : "browserUpdatesInfo")}</p>
      )}
      <h3>{t("releaseNotes")}</h3>
      <ul>
        <li>{t("releaseNoteStories")}</li>
        <li>{t("releaseNotePreferences")}</li>
        <li>{t("releaseNotePlatforms")}</li>
      </ul>
    </section>
  );
}
