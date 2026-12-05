import { useT } from "../i18n";
import { installUpdate, useUpdate } from "../lib/update";

/** A thin bar over the panel when a new version is ready to install. */
export function UpdateBar() {
  const t = useT();
  const update = useUpdate();
  if (update.stage !== "ready" && update.stage !== "installing" && update.stage !== "failed") return null;

  return (
    <div className="update-bar" role="status">
      {update.stage === "ready" && (
        <>
          <span>{t.updateReady(update.version)}</span>
          <button className="btn small" onClick={() => void installUpdate()}>{t.updateNow}</button>
        </>
      )}
      {update.stage === "installing" && <span>{t.updating(update.version, update.percent)}</span>}
      {update.stage === "failed" && (
        <>
          <span className="error-text">{t.updateFailed}</span>
          <button className="btn-ghost small" onClick={() => void installUpdate()}>{t.tryAgain}</button>
        </>
      )}
    </div>
  );
}
