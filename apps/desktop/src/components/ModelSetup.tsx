import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { gb, startDownload, useLocal } from "../lib/local";
import type { LocalStatus } from "../lib/types";

/** True when the model on this computer is the choice and isn't there yet. */
export function needsModel(provider: string, local: LocalStatus | null): boolean {
  if (provider && provider !== "local") return false;
  if (!local || local.ready) return false;
  return !local.models.find((m) => m.id === local.selected)?.downloaded;
}

/** Download the selected model, with progress; for the first run and Settings. */
export function ModelDownload({ modelId }: { modelId?: string }) {
  const t = useT();
  const local = useLocal();
  if (!local) return null;
  const model = local.models.find((m) => m.id === (modelId || local.selected)) ?? local.models[0];
  const busy = local.downloading !== null;
  const p = busy && local.downloading !== model.id ? { done: 0, total: 0, state: "", error: "" } : local.progress;
  const pct = p.total ? Math.floor((p.done / p.total) * 100) : 0;

  if (model.downloaded) return <p className="note-ok">{t.modelReady(model.name)}</p>;
  return (
    <div className="model-download">
      {!local.installed && <p className="error-text">{t.serverMissing}</p>}
      {busy ? (
        <>
          <div className="progress" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
            <span style={{ width: `${pct}%` }} />
          </div>
          <div className="row">
            <span className="hint grow">{p.state === "verifying" ? t.verifying : t.downloaded(gb(p.done), gb(p.total || model.bytes))}</span>
            <button className="btn-ghost small" onClick={() => void commands.cancelDownload()}>{t.cancel}</button>
          </div>
        </>
      ) : (
        <>
          <button className="btn wide" onClick={() => void startDownload(model.id)}>
            {p.done > 0 && p.done < (p.total || model.bytes) ? t.resumeDownload(gb(model.bytes)) : t.downloadModel(gb(model.bytes))}
          </button>
          {p.state === "failed" && <p className="error-text">{p.error}</p>}
        </>
      )}
    </div>
  );
}

/** First run: nothing leaves the computer, but the model has to be fetched once. */
export function ModelSetupScreen({ onOpenSettings }: { onOpenSettings: () => void }) {
  const t = useT();
  const local = useLocal();
  const model = local?.models.find((m) => m.id === local.selected);
  return (
    <div className="screen">
      <div className="body center-col">
        <h1 className="display small">{t.setupTitle}</h1>
        <p className="section-body">{t.setupBody}</p>
        {model && <p className="hint">{t.setupModel(model.name, gb(model.bytes), local!.ram_gb)}</p>}
        <ModelDownload />
        <button className="link-btn" onClick={onOpenSettings}>{t.useCloudInstead}</button>
      </div>
    </div>
  );
}
