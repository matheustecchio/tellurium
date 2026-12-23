import { useReader } from "./ReaderContext";
import { formatDate, relativeDate } from "./i18n";
export function Timestamp({
  value,
  relative = false,
}: {
  value: string;
  relative?: boolean;
}) {
  const { locale } = useReader();
  return (
    <time dateTime={value} title={`${formatDate(value, locale)} UTC`}>
      {relative
        ? relativeDate(value, locale)
        : `${formatDate(value, locale)} UTC`}
    </time>
  );
}
