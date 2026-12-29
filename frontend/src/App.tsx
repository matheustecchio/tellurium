import { ContactPage, SecurityPage } from "./AccountSecurity";
import { ReaderProvider, useReader } from "./ReaderContext";
import { Home } from "./Home";
import { StoryPage } from "./StoryPage";
import {
  AuthPage,
  TopicsPage,
  SettingsPage,
  PrivateGate,
} from "./AccountPages";
import { ProviderPage } from "./ProviderPage";
import { SourcesPage } from "./SourcesPage";
import { Loading } from "./UI";
import { Workspace } from "./Workspace";
function decodePath(value: string): string | null {
  try {
    return decodeURIComponent(value);
  } catch {
    return null;
  }
}
function Page() {
  const { t } = useReader();
  const path = location.pathname;
  const story = path.match(/^\/stories\/([^/]+)$/);
  const topic = path.match(/^\/topics\/([^/]+)$/);
  if (story) {
    const id = decodePath(story[1]);
    return id ? <StoryPage id={id} /> : <h1>{t("notFound")}</h1>;
  }
  if (topic) {
    const id = decodePath(topic[1]);
    return id ? <Home topic={id} /> : <h1>{t("notFound")}</h1>;
  }
  switch (path) {
    case "/":
      return <Home />;
    case "/latest":
      return <Home view="latest" />;
    case "/updates":
      return (
        <PrivateGate>
          <Home view="updates" />
        </PrivateGate>
      );
    case "/following":
      return (
        <PrivateGate>
          <Home view="following" />
        </PrivateGate>
      );
    case "/saved":
      return (
        <PrivateGate>
          <Home view="bookmarks" />
        </PrivateGate>
      );
    case "/history":
      return (
        <PrivateGate>
          <Home view="history" />
        </PrivateGate>
      );
    case "/search":
      return <Home search view="latest" />;
    case "/topics":
      return <TopicsPage />;
    case "/sources":
      return <SourcesPage />;
    case "/settings":
      return <SettingsPage />;
    case "/settings/security":
      return (
        <PrivateGate>
          <SecurityPage />
        </PrivateGate>
      );
    case "/recover":
      return <ContactPage />;
    case "/verify-contact":
      return <ContactPage verify />;
    case "/settings/analysis":
      return (
        <PrivateGate>
          <ProviderPage />
        </PrivateGate>
      );
    case "/login":
      return <AuthPage />;
    case "/signup":
      return <AuthPage register />;
    default:
      return (
        <div className="notice">
          <h1>{t("notFound")}</h1>
          <a href="/">{t("front")}</a>
        </div>
      );
  }
}
function ReaderPage() {
  const { ready } = useReader();
  return ready ? <Page /> : <Loading />;
}
export default function App() {
  useEffect(() => {
    void runStartupUpdateCheck();
  }, []);
  return (
    <ReaderProvider>
      <Workspace>
        <ReaderPage />
      </Workspace>
    </ReaderProvider>
  );
}
import { useEffect } from "react";
import { runStartupUpdateCheck } from "./native";
