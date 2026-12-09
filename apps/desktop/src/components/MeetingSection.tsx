import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { gb } from "../lib/local";
import { useMeetingModels } from "../lib/meeting";
import type { MeetingModels, MeetingSettings, Settings } from "../lib/types";

/** Both transcription models, in bytes (core catalog: WHISPER_LIVE + WHISPER_NOTES). */
const MODELS_BYTES = 59_707_625 + 190_085_487;

/** Settings → Meetings: notes in Obsidian, live captions and suggested answers. */
export function MeetingSection({ draft, edit }: { draft: Settings; edit: (patch: Partial<Settings>) => void }) {
  const t = useT();
  const models = useMeetingModels();
  const m = draft.meetings;
  const set = (patch: Partial<MeetingSettings>) => edit({ meetings: { ...m, ...patch } });
  const canSearch = draft.provider === "anthropic" && !!draft.keys.anthropic;
  const vaults = models?.vaults ?? [];
  const custom = m.vault !== "" && !vaults.some((v) => v.path === m.vault);

  return (
    <section className="form-section">
      <label className="switch-row">
        <span className="grow">
          <span className="provider-name block">{t.meetingsLabel}</span>
          <span className="hint block">{t.meetingsHint}</span>
        </span>
        <input type="checkbox" role="switch" className="switch" checked={m.enabled} onChange={(e) => set({ enabled: e.target.checked })} />
      </label>

      {m.enabled && (
        <>
          <p className="notice">{t.meetingsConsent}</p>
          {models && <TranscriptionModels models={models} />}

          <label className="switch-row">
            <span className="grow">
              <span className="provider-name block">{t.meetingsAuto}</span>
              <span className="hint block">{t.meetingsAutoHint}</span>
            </span>
            <input type="checkbox" role="switch" className="switch" checked={m.auto_start} onChange={(e) => set({ auto_start: e.target.checked })} />
          </label>

          <label className="switch-row">
            <span className="grow">
              <span className="provider-name block">{t.meetingsCaptions}</span>
              <span className="hint block">{t.meetingsCaptionsHint}</span>
            </span>
            <input type="checkbox" role="switch" className="switch" checked={m.captions} onChange={(e) => set({ captions: e.target.checked })} />
          </label>

          <label className="field">
            <span className="eyebrow">{t.meetingsVault}</span>
            <select className="input" value={custom ? "custom" : m.vault} onChange={(e) => set({ vault: e.target.value === "custom" ? " " : e.target.value })}>
              <option value="">{vaults.length ? t.meetingsVaultOpen(vaults[0].name) : t.meetingsNoVault}</option>
              {vaults.map((v) => (
                <option key={v.path} value={v.path}>{v.name}</option>
              ))}
              <option value="custom">{t.meetingsVaultOther}</option>
            </select>
          </label>
          {custom && (
            <label className="field">
              <span className="eyebrow">{t.meetingsVaultPath}</span>
              <input className="input mono" value={m.vault.trim()} placeholder="C:\Users\…\Obsidian Vault" onChange={(e) => set({ vault: e.target.value || " " })} />
            </label>
          )}
          <label className="field">
            <span className="eyebrow">{t.meetingsFolder}</span>
            <input className="input" value={m.folder} onChange={(e) => set({ folder: e.target.value })} />
            <span className="hint">{t.meetingsFolderHint(m.folder || "Meeting Notes")}</span>
          </label>

          <label className="switch-row">
            <span className="grow">
              <span className="provider-name block">{t.meetingsAnswers}</span>
              <span className="hint block">{t.meetingsAnswersHint}</span>
            </span>
            <input type="checkbox" role="switch" className="switch" checked={m.answers} onChange={(e) => set({ answers: e.target.checked })} />
          </label>
          {m.answers && (
            <>
              <label className="field">
                <span className="eyebrow">{t.meetingsBackground}</span>
                <textarea className="input textarea" rows={4} value={m.background} placeholder={t.meetingsBackgroundPlaceholder} onChange={(e) => set({ background: e.target.value })} />
              </label>
              <label className={`switch-row ${canSearch ? "" : "disabled"}`}>
                <span className="grow">
                  <span className="provider-name block">{t.meetingsWeb}</span>
                  <span className="hint block">{canSearch ? t.meetingsWebHint : t.meetingsWebNeedsClaude}</span>
                </span>
                <input type="checkbox" role="switch" className="switch" disabled={!canSearch} checked={m.web_search && canSearch} onChange={(e) => set({ web_search: e.target.checked })} />
              </label>
            </>
          )}
        </>
      )}
    </section>
  );
}

function TranscriptionModels({ models }: { models: MeetingModels }) {
  const t = useT();
  const p = models.progress;
  const pct = p.total ? Math.floor((p.done / p.total) * 100) : 0;
  if (models.live && models.notes) return <p className="note-ok">{t.meetingsModelsReady}</p>;
  return (
    <div className="model-download">
      {!models.installed && <p className="error-text">{t.meetingsServerMissing}</p>}
      <p className="hint">{t.meetingsModelsNeeded(gb(MODELS_BYTES))}</p>
      {models.downloading ? (
        <>
          <div className="progress" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
            <span style={{ width: `${pct}%` }} />
          </div>
          <div className="row">
            <span className="hint grow">{p.state === "verifying" ? t.verifying : t.downloaded(gb(p.done), gb(p.total))}</span>
            <button className="btn-ghost small" onClick={() => void commands.meetingCancelDownload()}>{t.cancel}</button>
          </div>
        </>
      ) : (
        <>
          <button className="btn wide" onClick={() => void commands.meetingDownload()}>{t.downloadModel(gb(MODELS_BYTES))}</button>
          {p.state === "failed" && <p className="error-text">{p.error}</p>}
        </>
      )}
    </div>
  );
}
