import { use } from "react";
import { useT } from "../i18n";
import { appVersion, checkNow, installUpdate, useUpdate } from "../lib/update";

/** Settings row: this version, and a button to look for a newer one. */
export function UpdatesField() {
  const t = useT();
  const version = use(appVersion());
  const update = useUpdate();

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
    </div>
  );
}
