import { invoke } from "@tauri-apps/api/core";
import { use, useEffect, useState } from "react";
import { useT } from "../i18n";
import { appVersion, checkNow, installUpdate, useUpdate } from "../lib/update";
import type { Settings } from "../lib/types";

/** Settings: this version, a button to look for a newer one, and whether to install it on its own. */
export function UpdatesField({ draft, edit }: { draft: Settings; edit: (patch: Partial<Settings>) => void }) {
  const t = useT();
  const version = use(appVersion());
  const update = useUpdate();
  // A newer interface published on its own (ui_update.rs), if one is in use.
  const [uiBuild, setUiBuild] = useState<string | null>(null);
  useEffect(() => {
    invoke<string | null>("ui_build").then(setUiBuild, () => {});
  }, []);

  const status =
    update.stage === "checking" ? t.checkingUpdates
    : update.stage === "latest" ? t.upToDate
    : update.stage === "check_failed" ? t.checkFailed
    : update.stage === "ready" ? t.updateReady(update.version)
    : update.stage === "installing" ? t.updating(update.version, update.percent)
    : update.stage === "failed" ? t.updateFailed
    : "";

  return (
    <div className="field">
      <span className="eyebrow">{t.updates}</span>
      <div className="row">
        <span className="grow">
          <span className="provider-name">Grammish {version}</span>
          {uiBuild && <span className="hint block">{t.uiBuild(uiBuild.slice(0, 7))}</span>}
          {status && <span className={update.stage === "check_failed" || update.stage === "failed" ? "error-text block" : "hint block"}>{status}</span>}
        </span>
        {update.stage === "ready" || update.stage === "failed" ? (
          <button className="btn small" onClick={() => void installUpdate()}>{t.updateNow}</button>
        ) : (
          <button className="btn-secondary small" onClick={() => void checkNow()} disabled={update.stage === "checking" || update.stage === "installing"}>
            {t.checkUpdates}
          </button>
        )}
      </div>
      <div className="card group">
        <label className="switch-row">
          <span className="grow">
            <span className="provider-name block">{t.autoUpdateLabel}</span>
            <span className="hint block">{t.autoUpdateHint}</span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={draft.auto_update} onChange={(e) => edit({ auto_update: e.target.checked })} />
        </label>
      </div>
    </div>
  );
}
