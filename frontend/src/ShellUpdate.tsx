import { useEffect, useRef, useState } from "react";
import { desktop } from "./native";
import { useReader } from "./ReaderContext";

const enabled =
  import.meta.env.PROD && !desktop() && "serviceWorker" in navigator;

export function ShellUpdate() {
  const { t } = useReader();
  const [available, setAvailable] = useState(false);
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);
  const requested = useRef(false);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    if (!enabled) return;
    const workers = navigator.serviceWorker;
    let active = true;
    let registration: ServiceWorkerRegistration | undefined;
    let installing: ServiceWorker | null = null;
    let controller = workers.controller;

    function offerWaiting() {
      if (registration?.waiting && workers.controller) setAvailable(true);
    }
    function observeInstallation() {
      installing?.removeEventListener("statechange", offerWaiting);
      installing = registration?.installing ?? null;
      installing?.addEventListener("statechange", offerWaiting);
      offerWaiting();
    }
    function adopted() {
      if (requested.current) window.location.assign("/");
      else if (controller && workers.controller) setAvailable(true);
      controller = workers.controller;
    }

    workers.addEventListener("controllerchange", adopted);
    void workers.register("/sw.js").then(
      (value) => {
        if (!active) return;
        registration = value;
        registration.addEventListener("updatefound", observeInstallation);
        observeInstallation();
      },
      () => {
        // Online reading remains available if registration fails.
      },
    );
    return () => {
      active = false;
      workers.removeEventListener("controllerchange", adopted);
      registration?.removeEventListener("updatefound", observeInstallation);
      installing?.removeEventListener("statechange", offerWaiting);
      window.clearTimeout(timer.current);
    };
  }, []);

  function retryableFailure() {
    window.clearTimeout(timer.current);
    requested.current = false;
    setPending(false);
    setFailed(true);
  }
  async function openEdition() {
    if (requested.current) return;
    requested.current = true;
    setFailed(false);
    setPending(true);
    try {
      const registration = await navigator.serviceWorker.getRegistration();
      if (!registration?.waiting) {
        window.location.assign("/");
        return;
      }
      timer.current = window.setTimeout(retryableFailure, 10_000);
      registration.waiting.postMessage("ACTIVATE_UPDATE");
    } catch {
      retryableFailure();
    }
  }

  if (!enabled) return null;
  const announcement = !available
    ? ""
    : failed
      ? t("shellUpdateFailed")
      : pending
        ? t("shellUpdating")
        : t("shellUpdateReady");
  return (
    <>
      <p className="sr-only" role="status">
        {announcement}
      </p>
      {available && (
        <div className="shell-update notice-inline">
          <span aria-hidden="true">{announcement}</span>
          <button
            type="button"
            className="text-button"
            aria-disabled={pending}
            onClick={() => void openEdition()}
          >
            {t("shellOpenEdition")}
          </button>
        </div>
      )}
    </>
  );
}
