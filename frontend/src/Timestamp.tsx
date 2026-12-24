import { date, time } from "./i18n";
export function Timestamp({
  value,
  dateOnly = false,
}: {
  value: string;
  dateOnly?: boolean;
}) {
  if (dateOnly) return <time dateTime={value.slice(0, 10)}>{date(value)}</time>;
  return (
    <time dateTime={value}>
      {date(value)} · {time(value)} UTC
    </time>
  );
}
