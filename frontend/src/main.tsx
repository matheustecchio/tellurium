import { desktop } from "./native";
import { createRoot } from "react-dom/client";
import "@fontsource/manrope/latin-700.css";
import "@fontsource/manrope/latin-800.css";
import App from "./App";
import "./styles.css";
import "./edition.css";
const root = createRoot(document.getElementById("root")!);
root.render(<App />);
// Do not revive a private reader snapshot from the browser back/forward cache.
window.addEventListener("pagehide", () => root.unmount());
window.addEventListener("pageshow", (event) => {
  if (event.persisted) location.reload();
});

if (import.meta.env.PROD && !desktop() && "serviceWorker" in navigator) {
  window.addEventListener("load", () => {
    void navigator.serviceWorker.register("/sw.js").catch(() => {
      /* Online reading remains available if installation fails. */
    });
  });
}
