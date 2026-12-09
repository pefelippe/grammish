import { Suspense, useState } from "react";
import { STRINGS } from "./i18n";
import { commands, settle, type Result } from "./lib/commands";
import { useSettings } from "./lib/settings";
import type { ProvidersResponse } from "./lib/types";
import { UpdateBar } from "./components/UpdateBar";
import { MainScreen } from "./screens/MainScreen";
import { SettingsScreen, type SettingsTab } from "./screens/SettingsScreen";

export function App() {
  return (
    <Suspense fallback={<Loading />}>
      <Panel />
    </Suspense>
  );
}

function Loading() {
  return <div className="screen"><p className="center muted">{STRINGS.en.loading}</p></div>;
}

function Panel() {
  useSettings(); // suspends until the settings are loaded
  // While open, settings hold the provider list request, started on the click.
  const [settings, setSettings] = useState<{ providers: Promise<Result<ProvidersResponse>>; tab: SettingsTab } | null>(null);

  return (
    <>
      <UpdateBar />
      <MainScreen onOpenSettings={(tab = "ai") => setSettings({ providers: settle(commands.listProviders()), tab })} />
      {settings && <SettingsScreen providers={settings.providers} tab={settings.tab} onClose={() => setSettings(null)} />}
    </>
  );
}
