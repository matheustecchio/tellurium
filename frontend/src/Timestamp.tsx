import { useReader } from "./ReaderContext";
import { formatDate, relativeDate } from "./i18n";
export function Timestamp({
  value,
  relative = false,
  dateOnly = false,
}: {
  value: string;
  relative?: boolean;
  dateOnly?: boolean;
}) {
  const { locale } = useReader();
  if (dateOnly) {
    const date = new Intl.DateTimeFormat(locale, {
      dateStyle: "medium",
      timeZone: "UTC",
    }).format(new Date(value));
    return <time dateTime={value.slice(0, 10)}>{date}</time>;
  }
  return (
    <time dateTime={value} title={`${formatDate(value, locale)} UTC`}>
      {relative
        ? relativeDate(value, locale)
        : `${formatDate(value, locale)} UTC`}
    </time>
  );
}
