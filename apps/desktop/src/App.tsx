import { Suspense, useState } from "react";
import { STRINGS } from "./i18n";
import { commands, settle, type Result } from "./lib/commands";
import { useSettings } from "./lib/settings";
import type { ProvidersResponse } from "./lib/types";
import { UpdateBar } from "./components/UpdateBar";
import { MainScreen } from "./screens/MainScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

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
  const [settings, setSettings] = useState<Promise<Result<ProvidersResponse>> | null>(null);

  return (
    <>
      <UpdateBar />
      <MainScreen onOpenSettings={() => setSettings(settle(commands.listProviders()))} />
      {settings && <SettingsScreen providers={settings} onClose={() => setSettings(null)} />}
    </>
  );
}
