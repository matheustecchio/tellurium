// Renders every Tellurium icon from src/brand/telescope.svg with the Chromium
// that the locked @playwright/test version installs.
// Usage (from frontend/): npm run generate:icons
/* global Buffer, console, document, DOMParser, Image, URL, XMLSerializer */
import { chromium } from "@playwright/test";
import { readFileSync, writeFileSync } from "node:fs";

const source = readFileSync(
  new URL("../src/brand/telescope.svg", import.meta.url),
  "utf8",
);
const background = "#171a1c";
const ink = "#ffffff";

// Fraction of the canvas covered by the source viewBox.
const standard = 0.82;
const compact = 0.94; // 48 px and smaller
const maskable = 0.68; // keeps the whole mark inside the 40% safe-zone radius

const web = "../public/";
const desktop = "../../desktop/src-tauri/icons/";

const browser = await chromium.launch();
const page = await browser.newPage();

// Rounded corners for every icon except the maskable one, which the platform
// crops itself.
async function render(
  size,
  fill = size <= 48 ? compact : standard,
  round = 0.2,
) {
  const url = await page.evaluate(
    async ({ source, size, fill, round, background, ink }) => {
      const svg = new DOMParser().parseFromString(
        source.replace(/var\(--(ink|paper), #[\da-f]+\)/g, (_, name) =>
          name === "ink" ? ink : background,
        ),
        "image/svg+xml",
      ).documentElement;
      if (size <= 24) {
        for (const node of svg.querySelectorAll('[data-small="hide"]'))
          node.remove();
        for (const node of svg.querySelectorAll("[data-small-stroke]"))
          node.setAttribute("stroke-width", node.dataset.smallStroke);
      }
      const drawn = size * fill;
      svg.setAttribute("width", drawn);
      svg.setAttribute("height", drawn);
      const image = new Image();
      image.src =
        "data:image/svg+xml;charset=utf-8," +
        encodeURIComponent(new XMLSerializer().serializeToString(svg));
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = size;
      const context = canvas.getContext("2d");
      context.fillStyle = background;
      context.beginPath();
      context.roundRect(0, 0, size, size, size * round);
      context.fill();
      const offset = (size - drawn) / 2;
      context.drawImage(image, offset, offset, drawn, drawn);
      return canvas.toDataURL("image/png");
    },
    { source, size, fill, round, background, ink },
  );
  return Buffer.from(url.split(",")[1], "base64");
}

// ICO container with PNG entries, in the given order.
async function ico(sizes) {
  const images = [];
  for (const size of sizes) images.push(await render(size));
  const header = Buffer.alloc(6 + 16 * sizes.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  let offset = header.length;
  sizes.forEach((size, index) => {
    const at = 6 + 16 * index;
    header[at] = header[at + 1] = size % 256;
    header.writeUInt16LE(1, at + 4);
    header.writeUInt16LE(32, at + 6);
    header.writeUInt32LE(images[index].length, at + 8);
    header.writeUInt32LE(offset, at + 12);
    offset += images[index].length;
  });
  return Buffer.concat([header, ...images]);
}

const outputs = [
  [web + "icon-192.png", await render(192)],
  [web + "icon-512.png", await render(512)],
  [web + "icon-maskable-512.png", await render(512, maskable, 0)],
  [web + "favicon.ico", await ico([16, 32, 48])],
  [desktop + "32x32.png", await render(32)],
  [desktop + "128x128.png", await render(128)],
  [desktop + "128x128@2x.png", await render(256)],
  // Tauri takes the first entry as the window icon, so 32 px leads.
  [desktop + "icon.ico", await ico([32, 16, 24, 48, 64, 256])],
];
await browser.close();
for (const [path, bytes] of outputs)
  writeFileSync(new URL(path, import.meta.url), bytes);
console.log(`Wrote ${outputs.length} icon files.`);
