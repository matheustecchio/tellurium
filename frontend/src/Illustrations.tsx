import { useId } from "react";
import { useReader } from "./ReaderContext";
export function Satellite() {
  return (
    <svg className="satellite" viewBox="0 0 100 76" aria-hidden="true">
      <g
        transform="rotate(-25 50 38)"
        stroke="var(--ink, #171a1c)"
        strokeWidth="3"
        strokeLinejoin="round"
      >
        <path d="M8 25h23v27H8zM69 25h23v27H69z" fill="#66706c" />
        <path
          d="M16 25v27m8-27v27m-16-18h23m38 0h23m-23 9h23m-15-18v27m8-27v27"
          stroke="#fff"
          strokeWidth="1"
        />
        <path d="M31 38h38" />
        <rect
          x="37"
          y="23"
          width="26"
          height="32"
          rx="5"
          fill="var(--ink, #171a1c)"
        />
        <path d="M42 24V14h16v10" fill="#0d9488" />
        <ellipse cx="50" cy="14" rx="8" ry="4" fill="#5eead4" />
        <circle cx="50" cy="40" r="8" fill="#0d9488" />
        <circle cx="50" cy="40" r="4" fill="#fff" />
        <path d="M50 55v8m-6 4 6-4 6 4" fill="none" />
      </g>
    </svg>
  );
}
export function RouteIllustration() {
  const id = useId();
  const { t } = useReader();
  return (
    <svg
      className="route-art"
      viewBox="0 0 800 440"
      preserveAspectRatio="xMidYMid slice"
      role="img"
      aria-labelledby={`${id}-title`}
    >
      <title id={`${id}-title`}>{t("routeArt")}</title>
      <defs>
        <pattern
          id={`${id}-water`}
          width="48"
          height="24"
          patternUnits="userSpaceOnUse"
        >
          <path d="M0 12h24" stroke="#a8d1c9" strokeWidth="1" />
        </pattern>
        <pattern
          id={`${id}-windows`}
          width="28"
          height="30"
          patternUnits="userSpaceOnUse"
        >
          <rect x="8" y="8" width="8" height="12" fill="#cad5cf" />
        </pattern>
      </defs>
      <path fill="#e8efeb" d="M0 0h800v440H0z" />
      <circle cx="643" cy="92" r="46" fill="#d3e2da" />
      <path
        d="M0 209 110 157l68 33 124-96 67 96 107-50 72 62 100-62 152 67v233H0z"
        fill="#d7e1d9"
      />
      <path d="M0 281q230-55 412 0t388-9v168H0z" fill="#b7d9d0" />
      <path d="M0 281q230-55 412 0t388-9v168H0z" fill={`url(#${id}-water)`} />
      <g fill="#99ada1">
        <path d="M44 145h61v123H44zM116 185h58v83h-58zM589 152h54v131h-54zM657 119h90v164h-90z" />
        <path
          d="M44 145h61v123H44zM116 185h58v83h-58zM589 152h54v131h-54zM657 119h90v164h-90z"
          fill={`url(#${id}-windows)`}
        />
      </g>
      <path d="M0 327 800 243v43L0 370z" fill="#f4f3e8" />
      <path d="m0 349 800-84" stroke="#171a1c" strokeWidth="7" />
      <path d="m0 365 800-84" stroke="#66706c" strokeWidth="3" />
      <path d="M172 354v86m388-127v127" stroke="#99ada1" strokeWidth="24" />
      <g transform="translate(304 193) rotate(-6)">
        <rect width="221" height="108" rx="12" fill="#0f766e" />
        <path d="M14 13h155v48H14zM180 13h27v78h-27z" fill="#daeae2" />
        <path
          d="M62 13v48m51-48v48m-99 4h155"
          stroke="#0f766e"
          strokeWidth="5"
        />
        <rect x="19" y="75" width="58" height="19" rx="2" fill="#171a1c" />
        <text
          x="48"
          y="89"
          textAnchor="middle"
          fill="white"
          fontSize="14"
          fontFamily="sans-serif"
        >
          24
        </text>
        <path d="M8 100h205" stroke="#5eead4" strokeWidth="4" />
        <circle cx="49" cy="109" r="17" fill="#171a1c" />
        <circle cx="49" cy="109" r="7" fill="#b7d9d0" />
        <circle cx="175" cy="109" r="17" fill="#171a1c" />
        <circle cx="175" cy="109" r="7" fill="#b7d9d0" />
      </g>
      <path d="M75 310v-74m0 0h38" stroke="#171a1c" strokeWidth="4" />
      <circle
        cx="113"
        cy="236"
        r="17"
        fill="#fff"
        stroke="#171a1c"
        strokeWidth="3"
      />
      <text
        x="113"
        y="241"
        textAnchor="middle"
        fontSize="13"
        fontFamily="sans-serif"
        fill="#171a1c"
      >
        24
      </text>
      <text
        x="32"
        y="408"
        fill="#335d52"
        fontSize="12"
        fontFamily="sans-serif"
        letterSpacing="3"
      >
        HARBOUR SQUARE → NORTHBANK
      </text>
      <path d="M753 32v38m-19-19h38" stroke="#0f766e" strokeWidth="1" />
    </svg>
  );
}
