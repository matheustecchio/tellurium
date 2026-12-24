import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
const apiPort = process.env.TELLURIUM_API_PORT || "8080";
if (
  !/^\d{2,5}$/.test(apiPort) ||
  Number(apiPort) < 1024 ||
  Number(apiPort) > 65535
)
  throw new Error("Invalid TELLURIUM_API_PORT");
const proxy = { "/api": "http://127.0.0.1:" + apiPort };
export default defineConfig({
  build: { assetsInlineLimit: 0 },
  plugins: [
    react(),
    {
      name: "tellurium-offline-shell",
      apply: "build",
      closeBundle() {
        const root = resolve("dist");
        const assets = readdirSync(resolve(root, "assets")).map(
          (file) => `/assets/${file}`,
        );
        const files = [
          "/",
          "/index.html",
          "/offline.html",
          "/manifest.webmanifest",
          "/icon-192.png",
          "/icon-512.png",
          ...assets,
        ];
        const template = readFileSync(resolve("public/sw.js"), "utf8");
        writeFileSync(
          resolve(root, "sw.js"),
          template
            .replace("__BUILD_VERSION__", String(Date.now()))
            .replace(
              /\/\*__PRECACHE__\*\/\s*\[[^\]]*\]/,
              JSON.stringify(files),
            ),
        );
      },
    },
  ],
  server: { host: "127.0.0.1", port: 5276, strictPort: true, proxy },
  preview: { host: "127.0.0.1", port: 4276, strictPort: true, proxy },
  test: {
    include: ["src/**/*.test.{ts,tsx}"],
    environment: "jsdom",
    setupFiles: "./src/test-setup.ts",
  },
});
