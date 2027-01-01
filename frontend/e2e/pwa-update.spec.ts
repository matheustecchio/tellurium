import { expect, test } from "@playwright/test";
import { once } from "node:events";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, resolve } from "node:path";
import { storyFixture } from "../src/fixtures";
import { mockApi } from "./mock-api";

const mime: Record<string, string> = {
  ".css": "text/css",
  ".js": "text/javascript",
  ".ico": "image/x-icon",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".webmanifest": "application/manifest+json",
  ".html": "text/html",
};

async function privateReleaseServer() {
  const dist = resolve("dist");
  const [shell, worker] = await Promise.all([
    readFile(resolve(dist, "index.html"), "utf8"),
    readFile(resolve(dist, "sw.js"), "utf8"),
  ]);
  let version = "first";
  const server = createServer((request, response) => {
    void (async () => {
      try {
        const path = new URL(request.url ?? "/", "http://127.0.0.1").pathname;
        const assetName = `/assets/rehearsal-${version}.css`;
        if (path === "/api" || path.startsWith("/api/")) {
          response.writeHead(404).end();
        } else if (path === "/sw.js") {
          const script = worker
            .replace(
              /tellurium-shell-[a-f\d]+/,
              `tellurium-shell-rehearsal-${version}`,
            )
            .replace(/const SHELL = \[/, `const SHELL = ["${assetName}",`);
          response
            .writeHead(200, {
              "content-type": mime[".js"],
              "cache-control": "no-store",
            })
            .end(script);
        } else if (path === assetName) {
          response
            .writeHead(200, { "content-type": mime[".css"] })
            .end(`:root { --fixture-edition: ${version}; }`);
        } else if (
          /^\/assets\/[a-z\d_.-]+$/i.test(path) ||
          [
            "/manifest.webmanifest",
            "/offline.html",
            "/favicon.ico",
            "/icon-192.png",
            "/icon-512.png",
            "/icon-maskable-512.png",
          ].includes(path)
        ) {
          const body = await readFile(resolve(dist, "." + path));
          response
            .writeHead(200, {
              "content-type": mime[extname(path)] ?? "application/octet-stream",
            })
            .end(body);
        } else {
          response.writeHead(200, { "content-type": mime[".html"] });
          response.end(
            shell.replace(
              "</head>",
              `<link rel="stylesheet" href="${assetName}"></head>`,
            ),
          );
        }
      } catch {
        response.writeHead(404).end();
      }
    })();
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  if (!address || typeof address === "string")
    throw new Error("Missing test listener");
  return {
    origin: `http://127.0.0.1:${address.port}`,
    upgrade: () => {
      version = "second";
    },
    close: () =>
      new Promise<void>((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };
}

test.use({
  viewport: { width: 390, height: 844 },
  isMobile: true,
  hasTouch: true,
});

test("two windows adopt an edition without background writes or private offline content", async ({
  page,
  context,
}) => {
  const release = await privateReleaseServer();
  const companion = await context.newPage();
  const current = await mockApi(page, { signedIn: true });
  const other = await mockApi(companion, { signedIn: true, locale: "pt-BR" });
  const action = page.getByRole("button", { name: "Open updated edition" });
  const otherAction = companion.getByRole("button", {
    name: "Abrir edição atualizada",
  });
  const route = release.origin + "/stories/route-24";
  const edition = () =>
    page.evaluate(() =>
      getComputedStyle(document.documentElement)
        .getPropertyValue("--fixture-edition")
        .trim(),
    );

  try {
    await page.goto(route);
    await companion.goto(route);
    await page.waitForFunction(() =>
      Boolean(navigator.serviceWorker.controller),
    );
    await expect.poll(edition).toBe("first");
    await expect
      .poll(() => current.reads.get("route-24"))
      .toBe(storyFixture.revision);
    await expect
      .poll(() => other.reads.get("route-24"))
      .toBe(storyFixture.revision);
    const source = companion.locator(".story-aside .citation button").first();
    await source.click();
    await expect(source).toHaveAttribute("aria-expanded", "true");
    await expect(action).toHaveCount(0);
    const writes = [current.writes.length, other.writes.length];
    const companionNavigation = await companion.evaluate(
      () => performance.timeOrigin,
    );

    release.upgrade();
    await page.evaluate(async () =>
      (await navigator.serviceWorker.getRegistration())?.update(),
    );
    await expect(action).toBeVisible();
    await expect(otherAction).toBeVisible();
    expect(await edition()).toBe("first");
    expect([current.writes.length, other.writes.length]).toEqual(writes);

    await action.focus();
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(release.origin + "/");
    await expect.poll(edition).toBe("second");
    await expect(companion).toHaveURL(route);
    await expect(otherAction).toBeVisible();
    await expect(source).toHaveAttribute("aria-expanded", "true");
    expect(await companion.evaluate(() => performance.timeOrigin)).toBe(
      companionNavigation,
    );
    expect([current.writes.length, other.writes.length]).toEqual(writes);

    await page.unroute("**/api/v1/**");
    await context.setOffline(true);
    await page.reload();
    await expect(page.getByText(/You’re offline/)).toBeVisible();
    await expect.poll(edition).toBe("second");
    await expect(
      page.getByText("Route 24 departure moves to 08:35"),
    ).toHaveCount(0);
    const cachedPaths = await page.evaluate(async () => {
      const names = await caches.keys();
      return (
        await Promise.all(
          names.map(async (name) =>
            (await (await caches.open(name)).keys()).map(
              (entry) => new URL(entry.url).pathname,
            ),
          ),
        )
      ).flat();
    });
    expect(cachedPaths).toContain("/assets/rehearsal-second.css");
    expect(cachedPaths).not.toContain("/assets/rehearsal-first.css");
    expect(cachedPaths.some((path) => path.startsWith("/api"))).toBe(false);
    expect([current.writes.length, other.writes.length]).toEqual(writes);

    await context.setOffline(false);
    await mockApi(page, { signedIn: true });
    await page.reload();
    const menu = page.getByRole("button", { name: "Menu", exact: true });
    await menu.click();
    await page.getByRole("button", { name: "Sign out", exact: true }).click();
    await expect(menu).toHaveAttribute("aria-expanded", "false");
    await menu.click();
    await expect(
      page.getByRole("link", { name: "Sign in", exact: true }),
    ).toBeVisible();
    await companion.close();
    await page.evaluate(async () => {
      for (const registration of await navigator.serviceWorker.getRegistrations()) {
        await registration.unregister();
      }
      for (const name of await caches.keys()) await caches.delete(name);
      localStorage.clear();
      sessionStorage.clear();
    });
    await context.clearCookies();
    await page.close();
    const restored = await context.newPage();
    await context.setOffline(true);
    await expect(restored.goto(release.origin)).rejects.toThrow(
      /ERR_INTERNET_DISCONNECTED|ERR_FAILED/,
    );
    await context.setOffline(false);
    await mockApi(restored);
    await restored.goto(release.origin);
    await restored.getByRole("button", { name: "Menu", exact: true }).click();
    await expect(
      restored.getByRole("link", { name: "Sign in", exact: true }),
    ).toBeVisible();
    await restored.waitForFunction(() =>
      Boolean(navigator.serviceWorker.controller),
    );
  } finally {
    await context.setOffline(false);
    await release.close();
  }
});
