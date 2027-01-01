// @vitest-environment node
import { readFileSync } from "node:fs";
import { inflateSync } from "node:zlib";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(new URL(path, import.meta.url));
const text = (path: string) => read(path).toString("utf8");
const desktop = "../../../desktop/src-tauri/";

// Decodes the 8-bit RGBA, non-interlaced PNGs that the generator writes.
function decode(png: Buffer) {
  expect(png.toString("ascii", 1, 4)).toBe("PNG");
  expect([png[24], png[25], png[28]]).toEqual([8, 6, 0]);
  const width = png.readUInt32BE(16);
  const height = png.readUInt32BE(20);
  const data: Buffer[] = [];
  for (let at = 8; at < png.length; at += 12 + png.readUInt32BE(at))
    if (png.toString("ascii", at + 4, at + 8) === "IDAT")
      data.push(png.subarray(at + 8, at + 8 + png.readUInt32BE(at)));
  const raw = inflateSync(Buffer.concat(data));
  const stride = width * 4;
  const pixels = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    for (let x = 0; x < stride; x++) {
      const i = y * stride + x;
      const a = x < 4 ? 0 : pixels[i - 4];
      const b = y ? pixels[i - stride] : 0;
      const c = x < 4 || !y ? 0 : pixels[i - stride - 4];
      const p = a + b - c;
      const paeth = [a, b, c].reduce((best, next) =>
        Math.abs(p - next) < Math.abs(p - best) ? next : best,
      );
      pixels[i] =
        raw[y * (stride + 1) + 1 + x] + [0, a, b, (a + b) >> 1, paeth][filter];
    }
  }
  return { width, height, pixels };
}

function icoEntries(ico: Buffer) {
  return Array.from({ length: ico.readUInt16LE(4) }, (_, index) => {
    const at = 6 + index * 16;
    const offset = ico.readUInt32LE(at + 12);
    const png = decode(ico.subarray(offset, offset + ico.readUInt32LE(at + 8)));
    expect(png.width).toBe(ico[at] || 256);
    return png.width;
  });
}

const manifest = JSON.parse(text("../../public/manifest.webmanifest")) as {
  icons: { src: string; sizes: string; purpose: string }[];
};

describe("telescope icon family", () => {
  it("ships every manifest icon at its declared size", () => {
    expect(manifest.icons.map((icon) => icon.purpose)).toEqual([
      "any",
      "any",
      "maskable",
    ]);
    for (const icon of manifest.icons) {
      const { width, height } = decode(read(`../../public${icon.src}`));
      expect(`${width}x${height}`).toBe(icon.sizes);
    }
  });

  it("keeps the maskable mark inside the 40% safe circle", () => {
    const icon = manifest.icons.find((item) => item.purpose === "maskable")!;
    const { width, pixels } = decode(read(`../../public${icon.src}`));
    const background = pixels.subarray(0, 4);
    let radius = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      expect(pixels[i + 3]).toBe(255);
      if (pixels.subarray(i, i + 4).equals(background)) continue;
      const x = ((i / 4) % width) + 0.5 - width / 2;
      const y = Math.floor(i / 4 / width) + 0.5 - width / 2;
      radius = Math.max(radius, Math.hypot(x, y));
    }
    expect(radius).toBeGreaterThan(width * 0.3);
    expect(radius).toBeLessThanOrEqual(width * 0.4);
  });

  it("precaches the favicon and every manifest icon", () => {
    const icons = ["/favicon.ico", ...manifest.icons.map((icon) => icon.src)];
    expect(text("../../index.html")).toContain('href="/favicon.ico"');
    for (const source of ["../../public/sw.js", "../../vite.config.ts"])
      for (const icon of icons) expect(text(source)).toContain(`"${icon}"`);
  });

  it("provides the favicon and Tauri icon sizes", () => {
    expect(icoEntries(read("../../public/favicon.ico"))).toEqual([16, 32, 48]);
    expect(icoEntries(read(`${desktop}icons/icon.ico`))).toEqual([
      32, 16, 24, 48, 64, 256,
    ]);
    const config = JSON.parse(text(`${desktop}tauri.conf.json`)) as {
      bundle: { icon: string[] };
    };
    expect(
      config.bundle.icon
        .filter((path) => path.endsWith(".png"))
        .map((path) => decode(read(desktop + path)).width),
    ).toEqual([32, 128, 256]);
  });
});
