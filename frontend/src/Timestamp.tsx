import { date, time } from "./i18n";
export function Timestamp({ value }: { value: string }) {
  return (
    <time dateTime={value}>
      {date(value)} · {time(value)} UTC
    </time>
  );
}
