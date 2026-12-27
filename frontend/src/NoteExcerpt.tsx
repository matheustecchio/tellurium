import { useEffect, useRef, useState } from "react";
import { useReader } from "./ReaderContext";
import type { Message } from "./i18n";

const maxBytes = 64 * 1024;
export const maxContext = 2000;

function noteText(text: string): string {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  const marker = lines[0]?.trim();
  if (marker === "---" || marker === "+++") {
    const end = lines.findIndex(
      (line, index) =>
        index > 0 &&
        (line.trim() === marker || (marker === "---" && line.trim() === "...")),
    );
    if (end < 0) return "";
    lines.splice(0, end + 1);
  }
  // Hide Markdown link targets, embeds and reference definitions in the selector.
  return lines
    .filter((line) => !/^\s*\[[^\]]+\]:/.test(line))
    .map((line) =>
      line
        .replace(/!?\[\[[^[\]]*\]\]/g, "")
        .replace(/!?\[[^[\]]*\]\([^()[\]]*\)/g, "")
        .replace(/!?\[[^[\]]*\]\[[^[\]]*\]/g, ""),
    )
    .join("\n")
    .trim();
}

export function NoteExcerpt({
  disabled,
  onChoose,
  onApply,
}: {
  disabled: boolean;
  onChoose: () => void;
  onApply: (value: string) => void;
}) {
  const { t } = useReader();
  const picker = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const selector = useRef<HTMLTextAreaElement>(null);
  const reading = useRef<File | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<Message>();
  const [loading, setLoading] = useState(false);
  useEffect(
    () => () => {
      reading.current = null;
    },
    [],
  );

  async function pick(file: File) {
    reading.current = file;
    onChoose();
    setDraft(null);
    setError(undefined);
    if (!/\.(?:md|markdown|txt)$/i.test(file.name) || file.size > maxBytes) {
      reading.current = null;
      setLoading(false);
      setError(file.size > maxBytes ? "excerptFileLarge" : "excerptFileFormat");
      return;
    }
    setLoading(true);
    try {
      const text = new TextDecoder("utf-8", { fatal: true }).decode(
        await file.arrayBuffer(),
      );
      if (reading.current !== file) return;
      const cleaned = text.includes("\0") ? "" : noteText(text);
      if (!cleaned) {
        setError("excerptFileFormat");
        return;
      }
      setDraft(cleaned);
    } catch {
      if (reading.current === file) setError("excerptFileFormat");
    } finally {
      if (reading.current === file) {
        reading.current = null;
        setLoading(false);
      }
    }
  }
  function dismiss() {
    reading.current = null;
    setLoading(false);
    setDraft(null);
    setError(undefined);
    trigger.current?.focus();
  }
  function useSelection() {
    const field = selector.current;
    if (!field || draft === null) return;
    const value = draft.slice(field.selectionStart, field.selectionEnd).trim();
    if (!value || value.length > maxContext) {
      setError("excerptSelection");
      field.focus();
      return;
    }
    dismiss();
    onApply(value);
  }
  return (
    <div>
      <button
        ref={trigger}
        className="text-button"
        disabled={disabled}
        onClick={() => picker.current?.click()}
      >
        {t("chooseExcerpt")}
      </button>
      <input
        ref={picker}
        id="analysis-note-file"
        type="file"
        accept=".md,.markdown,.txt"
        disabled={disabled}
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) void pick(file);
        }}
      />
      {draft !== null && (
        <>
          <label htmlFor="analysis-note-selection">{t("noteSelection")}</label>
          <textarea
            ref={selector}
            id="analysis-note-selection"
            aria-describedby="note-selection-hint"
            value={draft}
            onChange={(event) => {
              setDraft(event.target.value);
              setError(undefined);
            }}
            maxLength={maxBytes}
            rows={5}
            disabled={disabled}
            spellCheck={false}
          />
          <p className="meta" id="note-selection-hint">
            {t("noteSelectionHint")}
          </p>
          <button
            className="text-button"
            disabled={disabled}
            onClick={useSelection}
          >
            {t("useExcerptSelection")}
          </button>
        </>
      )}
      {(loading || draft !== null) && (
        <button className="text-button" onClick={dismiss}>
          {t("cancelExcerpt")}
        </button>
      )}
      {error && <p role="alert">{t(error)}</p>}
    </div>
  );
}
