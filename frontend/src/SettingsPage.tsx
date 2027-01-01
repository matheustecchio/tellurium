import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import type { Language, User } from "./api";
import {
  defaultPalettes,
  defaultReaderAppearance,
  palettes,
  useScheme,
  type PaletteChoices,
  type ReaderAppearance,
} from "./appearance";
import { Icon, type IconName } from "./Icon";
import type { Message } from "./i18n";
import { personalRssHref } from "./native";
import { useReader } from "./ReaderContext";
import { ReleaseNotes } from "./ReleaseNotes";

function Row({
  id,
  icon,
  label,
  hint,
  children,
}: {
  id: string;
  icon: IconName;
  label: Message;
  hint?: ReactNode;
  children: ReactNode;
}) {
  const { t } = useReader();
  return (
    <div className="setting-row">
      <Icon name={icon} />
      <div className="setting-text">
        <label htmlFor={id}>{t(label)}</label>
        {hint && <p id={`${id}-hint`}>{hint}</p>}
      </div>
      {children}
    </div>
  );
}

function Choice<T extends string>({
  id,
  icon,
  label,
  value,
  options,
  onChange,
}: {
  id: string;
  icon: IconName;
  label: Message;
  value: T;
  options: readonly (readonly [T, string])[];
  onChange: (value: T) => void;
}) {
  return (
    <Row id={id} icon={icon} label={label}>
      <select
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value as T)}
      >
        {options.map(([option, name]) => (
          <option key={option} value={option}>
            {name}
          </option>
        ))}
      </select>
    </Row>
  );
}

function Switch({
  id,
  icon,
  label,
  hint,
  checked,
  onChange,
}: {
  id: string;
  icon: IconName;
  label: Message;
  hint: Message;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  const { t } = useReader();
  return (
    <Row id={id} icon={icon} label={label} hint={t(hint)}>
      <input
        id={id}
        type="checkbox"
        role="switch"
        aria-describedby={`${id}-hint`}
        checked={checked}
        onChange={(event) => onChange(event.target.checked)}
      />
    </Row>
  );
}

function Group({
  id,
  icon,
  title,
  children,
}: {
  id: string;
  icon: IconName;
  title: Message;
  children: ReactNode;
}) {
  const { t } = useReader();
  return (
    <section id={id} className="settings-group" aria-labelledby={`${id}-title`}>
      <h2 id={`${id}-title`}>
        <Icon name={icon} />
        {t(title)}
      </h2>
      {children}
    </section>
  );
}

function NameField({ user, onSave }: { user: User; onSave: SaveName }) {
  const [draft, setDraft] = useState<string | null>(null);
  const saving = useRef<string | null>(null);
  const next = draft?.trim();
  if (draft === user.display_name) setDraft(null);

  function save() {
    if (!next || next === user.display_name || next === saving.current) return;
    saving.current = next;
    void onSave(next).finally(() => {
      if (saving.current === next) saving.current = null;
    });
  }
  const saveAfterPause = useEffectEvent(save);
  useEffect(() => {
    if (draft === null) return;
    const timer = setTimeout(saveAfterPause, 700);
    return () => clearTimeout(timer);
  }, [draft]);
  return (
    <Row id="name" icon="user" label="displayName" hint={user.email}>
      <input
        id="name"
        value={draft ?? user.display_name}
        maxLength={80}
        autoComplete="off"
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() => {
          if (next && next !== user.display_name) {
            setDraft(next);
            save();
          } else setDraft(null);
        }}
      />
    </Row>
  );
}
type SaveName = (name: string) => Promise<void>;

export function SettingsPage() {
  const {
    user,
    locale,
    theme,
    t,
    saveAccount,
    choiceError,
    palettes: choices,
    readerAppearance: reader,
    setAppearance,
  } = useReader();
  const scheme = useScheme(theme);
  const rssHref = personalRssHref(locale);
  // Each save gets a new number, so the notice starts over.
  const [saved, setSaved] = useState(0);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!saved) return;
    const timer = setTimeout(() => setShown(false), 3000);
    return () => clearTimeout(timer);
  }, [saved]);
  function confirm() {
    setSaved((value) => value + 1);
    setShown(true);
  }
  async function account(change: Parameters<typeof saveAccount>[0]) {
    setShown(false);
    if (await saveAccount(change)) confirm();
  }
  function device(next: Partial<ReaderAppearance>) {
    setAppearance(choices, { ...reader, ...next });
    confirm();
  }

  return (
    <div className="settings-paper settings-page">
      <header className="page-heading">
        <h1>{t("settings")}</h1>
        <p className="deck">{t("preferencesIntro")}</p>
      </header>
      <div className="settings-workspace">
        <nav className="settings-sections" aria-label={t("settings")}>
          <a href="#general">
            <Icon name="settings" /> {t("general")}
          </a>
          <a href="#appearance">
            <Icon name="appearance" /> {t("appearance")}
          </a>
          <a href="#reading">
            <Icon name="book" /> {t("reading")}
          </a>
          <a href="#app-updates">
            <Icon name="download" /> {t("appUpdates")}
          </a>
          <a href="/sources">
            <Icon name="sources" /> {t("sources")}
          </a>
          {rssHref && (
            <a href={rssHref}>
              <Icon name="rss" /> {t("personalRss")}
            </a>
          )}
          {user ? (
            <a href="/settings/security">
              <Icon name="shield" /> {t("accountSecurity")}
            </a>
          ) : (
            <a href="/login">
              <Icon name="user" /> {t("signin")}
            </a>
          )}
        </nav>
        <div className="settings-groups">
          <Group id="general" icon="settings" title="general">
            {user && (
              <NameField
                user={user}
                onSave={(display_name) => account({ display_name })}
              />
            )}
            <Choice<Language>
              id="locale"
              icon="globe"
              label="language"
              value={locale}
              options={[
                ["en", "English"],
                ["pt-BR", "Português brasileiro"],
              ]}
              onChange={(next) => void account({ locale: next })}
            />
            <p className="meta">
              {t(user ? "accountDescription" : "anonymousPrefs")}
            </p>
          </Group>

          <Group id="appearance" icon="appearance" title="appearance">
            <Choice<User["theme"]>
              id="theme"
              icon={scheme === "dark" ? "moon" : "sun"}
              label="theme"
              value={theme}
              options={[
                ["system", t("system")],
                ["light", t("light")],
                ["dark", t("dark")],
              ]}
              onChange={(next) => void account({ theme: next })}
            />
            <div className="setting-row setting-palette">
              <Icon name="palette" />
              <span className="setting-text" id="palette-label">
                {t("palette")}
              </span>
              <div
                className="palette-grid"
                role="group"
                aria-labelledby="palette-label"
              >
                {palettes[scheme].map(({ name, colors }) => {
                  const [rail, canvas, panel, , , , , accent] = colors;
                  const swatch = {
                    "--swatch-rail": rail,
                    "--swatch-canvas": canvas,
                    "--swatch-panel": panel,
                    "--swatch-accent": accent,
                  } as CSSProperties;
                  return (
                    <button
                      type="button"
                      key={name}
                      aria-pressed={choices[scheme] === name}
                      onClick={() => {
                        setAppearance(
                          { ...choices, [scheme]: name } as PaletteChoices,
                          reader,
                        );
                        confirm();
                      }}
                    >
                      <span
                        className="palette-swatch"
                        style={swatch}
                        aria-hidden="true"
                      >
                        <i />
                      </span>
                      <span>{name}</span>
                    </button>
                  );
                })}
              </div>
            </div>
            <Choice
              id="reader-accent"
              icon="drop"
              label="accentColor"
              value={reader.accent}
              options={[
                ["palette", t("paletteAccent")],
                ["teal", t("tealAccent")],
                ["indigo", t("indigoAccent")],
                ["amber", t("amberAccent")],
              ]}
              onChange={(accent) => device({ accent })}
            />
            <Choice
              id="panel-corners"
              icon="corners"
              label="panelCorners"
              value={reader.corners}
              options={[
                ["classic", t("classicCorners")],
                ["square", t("squareCorners")],
                ["soft", t("softCorners")],
              ]}
              onChange={(corners) => device({ corners })}
            />
            <Choice
              id="density"
              icon="density"
              label="density"
              value={reader.density}
              options={[
                ["comfortable", t("comfortable")],
                ["compact", t("compact")],
              ]}
              onChange={(density) => device({ density })}
            />
          </Group>

          <Group id="reading" icon="book" title="reading">
            <Choice
              id="reading-font"
              icon="font"
              label="readingFont"
              value={reader.font}
              options={[
                ["system", t("systemFont")],
                ["serif", t("serifFont")],
              ]}
              onChange={(font) => device({ font })}
            />
            <Choice
              id="text-size"
              icon="textSize"
              label="textSize"
              value={reader.textSize}
              options={[
                ["standard", t("standardText")],
                ["large", t("largeText")],
                ["larger", t("largerText")],
              ]}
              onChange={(textSize) => device({ textSize })}
            />
            <section
              className="appearance-preview"
              aria-labelledby="appearance-preview-title"
              data-scheme={scheme}
            >
              <h3 id="appearance-preview-title">{t("appearancePreview")}</h3>
              <p>{t("appearanceSample")}</p>
              <span>{t("sources")}</span>
            </section>
            <Switch
              id="show-numbers"
              icon="hash"
              label="showNumbers"
              hint="showNumbersHint"
              checked={reader.numbers}
              onChange={(numbers) => device({ numbers })}
            />
            <Switch
              id="show-images"
              icon="image"
              label="showImages"
              hint="showImagesHint"
              checked={reader.images}
              onChange={(images) => device({ images })}
            />
            <Switch
              id="show-summaries"
              icon="text"
              label="showSummaries"
              hint="showSummariesHint"
              checked={reader.summaries}
              onChange={(summaries) => device({ summaries })}
            />
            <Switch
              id="auto-load"
              icon="scroll"
              label="autoLoad"
              hint="autoLoadHint"
              checked={reader.autoLoad}
              onChange={(autoLoad) => device({ autoLoad })}
            />
          </Group>

          <div className="settings-reset">
            <p className="meta">{t("deviceAppearance")}</p>
            <button
              type="button"
              onClick={() => {
                setAppearance(defaultPalettes, defaultReaderAppearance);
                confirm();
              }}
            >
              <Icon name="updates" /> {t("resetAppearance")}
            </button>
          </div>
          <ReleaseNotes />
        </div>
      </div>
      <div className="settings-status">
        <p role="status">
          {shown && (
            <span key={saved}>
              <Icon name="check" /> {t("settingsSaved")}
            </span>
          )}
        </p>
        {choiceError && <p role="alert">{t("saveError")}</p>}
      </div>
    </div>
  );
}
