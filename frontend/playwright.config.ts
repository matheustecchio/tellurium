import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "./e2e",
  fullyParallel: true,
  use: { baseURL: "http://127.0.0.1:4276", trace: "retain-on-failure" },
  webServer: {
    command: "npm run preview -- --port 4276 --strictPort",
    url: "http://127.0.0.1:4276",
    reuseExistingServer: false,
  },
});
