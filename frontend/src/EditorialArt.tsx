import { RouteIllustration } from "./Illustrations";
import { useReader } from "./ReaderContext";
import { topicMessage } from "./i18n";
import observatory from "./art/observatory.svg";

import market from "./art/market.svg";
import ferry from "./art/ferry.svg";
import library from "./art/library.svg";
import tidal from "./art/tidal.svg";

const scenes = {
  "market-repair": [market, "marketArt"],
  "river-archive": [ferry, "ferryArt"],
  "library-mesh": [library, "libraryArt"],
  "tidal-garden": [tidal, "tidalArt"],
  "night-observatory": [observatory, "observatoryArt"],
} as const;

export function EditorialArt({ topic, id }: { topic: string; id: string }) {
  const { t, readerAppearance } = useReader();
  if (!readerAppearance.images) return null;
  if (Object.hasOwn(scenes, id)) {
    const [image, caption] = scenes[id as keyof typeof scenes];
    return (
      <img
        className={`editorial-art art-${topic}`}
        src={image}
        alt={t(caption)}
        width="1100"
        height="550"
        decoding="async"
      />
    );
  }
  if (topic === "transport") return <RouteIllustration />;
  const label = topicMessage(topic);
  return (
    <svg
      className={`editorial-art art-${topic}`}
      viewBox="0 0 800 440"
      preserveAspectRatio="xMidYMid slice"
      role="img"
      aria-label={`${label ? t(label) : topic} · Tellurium`}
    >
      {topic === "climate" ? (
        <>
          <path fill="#d9e7da" d="M0 0h800v440H0z" />
          <circle cx="652" cy="100" r="58" fill="#d17a53" />
          <path fill="#799b80" d="M0 320Q180 140 400 290T800 260v180H0z" />
          <path fill="#315c4d" d="M0 398Q230 210 470 350T800 345v95H0z" />
          <g stroke="#e9f1e4" strokeWidth="6" fill="none">
            <path d="M390 390V132m0 142q-120 0-120-105 120 0 120 105Zm0-43q100-10 100-110-100 10-100 110Z" />
            <path d="M336 199l54 75m48-99-48 56" />
          </g>
          <path
            d="M115 105v95m30-74v95m30-115v95"
            stroke="#799b80"
            strokeWidth="3"
          />
          <path d="M605 354h98m-82 20h70" stroke="#d9e7da" strokeWidth="2" />
        </>
      ) : topic === "economy" ? (
        <>
          <path fill="#eee3cd" d="M0 0h800v440H0z" />
          <path d="M0 330 800 250v190H0z" fill="#cfb887" />
          <g fill="#a27b39" stroke="#ede1c5" strokeWidth="3">
            <ellipse cx="270" cy="320" rx="100" ry="34" />
            <path d="M170 300v-28h200v28q-100 65-200 0" />
            <ellipse cx="270" cy="272" rx="100" ry="34" />
            <path d="M170 257v-28h200v28q-100 65-200 0" />
            <ellipse cx="270" cy="229" rx="100" ry="34" />
          </g>
          <path
            d="M405 320V190h75v130m30 0V120h75v200m30 0V70h75v250"
            fill="#274d48"
          />
          <path
            d="m94 127 111-37 84 39 105-53"
            stroke="#a27b39"
            strokeWidth="3"
            fill="none"
          />
          <circle cx="622" cy="360" r="28" fill="#eee3cd" />
        </>
      ) : topic === "culture" ? (
        <>
          <path fill="#432735" d="M0 0h800v440H0z" />
          <path d="M120 0h560v350H120z" fill="#bd725f" />
          <path d="M210 50h380v300H210z" fill="#edc8a4" />
          <path d="M0 0h160l85 440H0zm800 0H640l-85 440h245z" fill="#713f50" />
          <path d="M0 384h800v56H0z" fill="#241d28" />
          <circle cx="400" cy="160" r="40" fill="#432735" />
          <path d="M380 192h40l60 153H320z" fill="#432735" />
          <path
            d="m335 255-80-48m210 48 80-48"
            stroke="#432735"
            strokeWidth="15"
          />
          <path
            d="m160 0 80 350M640 0l-80 350"
            stroke="#a85f57"
            strokeWidth="2"
          />
        </>
      ) : topic === "technology" ? (
        <>
          <path fill="#1f3848" d="M0 0h800v440H0z" />
          <g stroke="#57798a" strokeWidth="2" fill="none">
            <path d="M0 90h220l80 80h200l80-80h220M0 350h220l80-80h200l80 80h220M150 0v100l120 120-120 120v100M650 0v100L530 220l120 120v100" />
            <path d="M0 220h800M400 0v440" />
          </g>
          <path d="M315 135h170v170H315z" fill="#edae76" />
          <path d="M340 160h120v120H340z" fill="#263c46" />
          <path
            d="m365 195-20 25 20 25m70-50 20 25-20 25m-39-55-12 60"
            stroke="#edae76"
            strokeWidth="5"
            fill="none"
          />
          <g fill="#9ad7cc">
            <circle cx="150" cy="90" r="9" />
            <circle cx="650" cy="350" r="9" />
            <circle cx="150" cy="350" r="9" />
            <circle cx="650" cy="90" r="9" />
          </g>
        </>
      ) : (
        <>
          <path fill="#e9e9d8" d="M0 0h800v440H0z" />
          <circle cx="400" cy="220" r="95" fill="#5b6685" />
          <ellipse
            cx="400"
            cy="220"
            rx="240"
            ry="80"
            fill="none"
            stroke="#30384f"
            strokeWidth="3"
            transform="rotate(-25 400 220)"
          />
          <ellipse
            cx="400"
            cy="220"
            rx="210"
            ry="115"
            fill="none"
            stroke="#869999"
            strokeWidth="2"
            transform="rotate(40 400 220)"
          />
          <circle cx="185" cy="310" r="25" fill="#b77851" />
          <circle cx="575" cy="299" r="17" fill="#0f766e" />
          <path
            d="M105 78v30m-15-15h30m540 230v30m-15-15h30M590 70v20m-10-10h20"
            stroke="#5b6685"
            strokeWidth="2"
          />
          <circle cx="345" cy="175" r="15" fill="#a2b3b0" />
        </>
      )}
    </svg>
  );
}
