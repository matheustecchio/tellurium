import { version } from "../package.json";
import { useReader } from "./ReaderContext";
import { desktop } from "./native";

export function ReleaseNotes() {
  const { t } = useReader();
  return (
    <section id="app-updates" aria-labelledby="app-updates-heading">
      <h2 id="app-updates-heading">{t("appUpdates")}</h2>
      <p>{t("appVersion", { version })}</p>
      <p>{t(desktop() ? "desktopUpdatesDisabled" : "browserUpdatesInfo")}</p>
      <h3>{t("releaseNotes")}</h3>
      <ul>
        <li>{t("releaseNoteStories")}</li>
        <li>{t("releaseNotePreferences")}</li>
        <li>{t("releaseNotePlatforms")}</li>
      </ul>
    </section>
  );
}
