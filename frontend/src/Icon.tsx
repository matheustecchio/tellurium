const paths = {
  rail: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM9 4v16",
  home: "m3 10 9-7 9 7v9a2 2 0 0 1-2 2h-4v-7H9v7H5a2 2 0 0 1-2-2Z",
  list: "M8 6h13M8 12h13M8 18h13M3 6h1m-1 6h1m-1 6h1",
  following:
    "M12 20S3 15 3 8a4.5 4.5 0 0 1 9-1 4.5 4.5 0 0 1 9 1c0 7-9 12-9 12Z",
  topics: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
  rss: "M4 4c9 0 16 7 16 16M4 11a9 9 0 0 1 9 9M6 19a1 1 0 1 0-2 0 1 1 0 0 0 2 0Z",
  appearance: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18Zm0 0v18m0-4 6-6m-6 2 4-4",
  bookmark: "M6 4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v17l-6-4-6 4z",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0ZM15 15l6 6",
  menu: "M3 5h18M3 12h18M3 19h18",
  close: "M5 5l14 14m0-14L5 19",
  next: "M4 12h16m-7-7 7 7-7 7",
  sources: "M5 4h12v15H5zM8 8h6M8 12h4M2 7v15h12m6-15h2v15h-5",
  updates: "M4 10a8 8 0 1 1 2 7M4 4v6h6m2-3v5l3 2",
  user: "M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM4 21a8 7 0 1 1 16 0",
  moon: "M20.5 14.5A9 9 0 0 1 9.5 3.5a9 9 0 1 0 11 11Z",
  sun: "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M4.9 4.9l1.5 1.5m11.2 11.2 1.5 1.5m0-14.2-1.5 1.5M6.4 17.6l-1.5 1.5",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Zm-9-5v5l3 2",
  settings:
    "M3 6h7m4 0h7M3 12h2m4 0h12M3 18h11m4 0h3M14 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM9 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM18 18a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z",
  check: "m5 13 4 4L19 7",
  hash: "M4 9h16M4 15h16M10 3 8 21m8-18-2 18",
  image:
    "M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1ZM10 9a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0Zm10 6-4-4-9 9",
  text: "M4 6h16M4 12h16M4 18h9",
  scroll: "m7 4 5 5 5-5M7 11l5 5 5-5M5 21h14",
  globe:
    "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM3 12h18M12 3c3.5 4 3.5 14 0 18-3.5-4-3.5-14 0-18Z",
  palette:
    "M12 3a9 9 0 1 0 0 18c1.6 0 2-1.2 1.4-2.4-.7-1.3.2-2.6 1.7-2.6H18a3 3 0 0 0 3-3c0-5.5-4-10-9-10ZM7.5 12h.01M9.5 8h.01M14.5 8h.01",
  drop: "M12 3s6 6.5 6 11a6 6 0 0 1-12 0c0-4.5 6-11 6-11Z",
  corners: "M4 20v-7a9 9 0 0 1 9-9h7",
  density: "M4 4h16M4 20h16M8 9h8v6H8z",
  font: "M5 7V4h14v3M12 4v16m-3 0h6",
  textSize: "m2 18 5-12 5 12M4 14h6m4 4 3.5-8 3.5 8m-6-3h5",
  book: "M12 6c-2-1.5-5-2-9-2v14c4 0 7 .5 9 2 2-1.5 5-2 9-2V4c-4 0-7 .5-9 2Zm0 0v14",
  shield: "m12 3 8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z",
  download: "M12 4v11m-5-5 5 5 5-5M5 20h14",
};
export type IconName = keyof typeof paths;
export function Icon({
  name,
  size = 18,
  filled = false,
}: {
  name: IconName;
  size?: number;
  filled?: boolean;
}) {
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      <path d={paths[name]} />
    </svg>
  );
}
