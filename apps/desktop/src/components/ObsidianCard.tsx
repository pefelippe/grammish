import { useState } from "react";
import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { useMeetingModels } from "../lib/meeting";
import { IconAlert, IconFolder } from "./icons";

/**
 * Where the meeting notes go. Nothing found: "Connect Obsidian" asks for the
 * vault folder. Found in Obsidian's list: use it or pick another. Picked:
 * open it in Obsidian or change it. Gone: pick it again.
 *
 * `onChoose` saves the folder ("" goes back to the vault Obsidian has open).
 */
export function ObsidianCard({ onChoose }: { onChoose: (path: string) => void | Promise<void> }) {
  const t = useT();
  const models = useMeetingModels();
  const [error, setError] = useState("");
  const vault = models?.vault ?? null;

  async function pick() {
    setError("");
    try {
      const path = await commands.meetingPickVault();
      if (path) await onChoose(path);
    } catch (e) {
      setError(String(e));
    }
  }

  const open = () => commands.meetingOpenVault().catch((e: unknown) => setError(String(e)));

  if (vault && !vault.exists) {
    return (
      <section className="card obs-card warn" aria-label="Obsidian">
        <div className="obs-head">
          <span className="obs-icon warn"><IconAlert small /></span>
          <span className="grow">
            <span className="provider-name block">{t.obsMissing}</span>
            <span className="hint block">{t.obsMissingBody}</span>
          </span>
        </div>
        <button className="btn small" onClick={() => void pick()}>{t.obsPickFolder}</button>
        {error && <p className="error-text">{error}</p>}
      </section>
    );
  }

  if (!vault) {
    return (
      <section className="card obs-card" aria-label="Obsidian">
        <div className="obs-head">
          <span className="obs-icon"><IconFolder /></span>
          <span className="grow">
            <span className="provider-name block">Obsidian</span>
            <span className="hint block">{t.obsPick}</span>
          </span>
        </div>
        <button className="btn small" onClick={() => void pick()}>{t.obsConnect}</button>
        <p className="hint center-text">{t.obsAnyFolder}</p>
        {error && <p className="error-text">{error}</p>}
      </section>
    );
  }

  return (
    <section className="card obs-card" aria-label="Obsidian">
      <div className="obs-head">
        <span className="obs-icon"><IconFolder /></span>
        <span className="grow">
          {vault.chosen ? (
            <span className="row tight">
              <span className="provider-name">Obsidian</span>
              <span className="badge ok">{t.obsConnected}</span>
            </span>
          ) : (
            <span className="provider-name block">{t.obsFound(vault.name)}</span>
          )}
          <span className="provider-sub block" title={vault.path}>{vault.chosen ? `${vault.name} · ${vault.path}` : vault.path}</span>
        </span>
      </div>
      {vault.chosen ? (
        <div className="row">
          <button className="btn-tint small grow" onClick={() => void open()}>{t.meetingOpen}</button>
          <button className="btn-secondary small grow" onClick={() => void pick()}>{t.obsChange}</button>
        </div>
      ) : (
        <div className="row">
          <button className="btn small grow" onClick={() => void onChoose(vault.path)}>{t.obsUse}</button>
          <button className="btn-secondary small grow" onClick={() => void pick()}>{t.obsOther}</button>
        </div>
      )}
      {error && <p className="error-text">{error}</p>}
    </section>
  );
}
