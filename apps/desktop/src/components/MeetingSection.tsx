import { useT } from "../i18n";
import { commands } from "../lib/commands";
import { gb, size } from "../lib/local";
import { IconDone } from "./icons";
import { useMeetingModels } from "../lib/meeting";
import { MODELS_BYTES } from "./MeetingsTab";
import { ObsidianCard } from "./ObsidianCard";
import type { MeetingModels, MeetingSettings, Settings } from "../lib/types";

/** Settings → Meetings: where the notes go, what happens during a call, suggested answers. */
export function MeetingSection({ draft, edit }: { draft: Settings; edit: (patch: Partial<Settings>) => void }) {
  const t = useT();
  const models = useMeetingModels();
  const m = draft.meetings;
  const set = (patch: Partial<MeetingSettings>) => edit({ meetings: { ...m, ...patch } });
  const canSearch = draft.provider === "anthropic" && !!draft.keys.anthropic;

  return (
    <section className="form-section">
      <label className="switch-row">
        <span className="grow">
          <span className="provider-name big block">{t.meetingsLabel}</span>
          <span className="hint block">{t.meetingsHint}</span>
        </span>
        <input type="checkbox" role="switch" className="switch" checked={m.enabled} onChange={(e) => set({ enabled: e.target.checked })} />
      </label>

      {m.enabled && (
        <>
          <ObsidianCard onChoose={(vault) => set({ vault })} />
          <label className="field">
            <span className="field-label">{t.meetingsFolder}</span>
            <input className="input" value={m.folder} onChange={(e) => set({ folder: e.target.value })} />
            <span className="hint">{t.meetingsFolderHint(m.folder || "Meeting Notes")}</span>
          </label>

          <label className="field">
            <span className="field-label">{t.meetingsLanguage}</span>
            <select className="input" value={m.language} onChange={(e) => set({ language: e.target.value as MeetingSettings["language"] })}>
              <option value="">{t.meetingsLanguageAuto}</option>
              <option value="pt-BR">Português</option>
              <option value="en">English</option>
            </select>
            <span className="hint">{t.meetingsLanguageHint}</span>
          </label>

          {models && <TranscriptionModels models={models} />}

          <div className="field">
            <span className="eyebrow">{t.duringCall}</span>
            <div className="card group">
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
              <label className="switch-row">
                <span className="grow">
                  <span className="provider-name block">{t.meetingsAnswers}</span>
                  <span className="hint block">{t.meetingsAnswersHint}</span>
                </span>
                <input type="checkbox" role="switch" className="switch" checked={m.answers} onChange={(e) => set({ answers: e.target.checked })} />
              </label>
              {m.answers && (
                <label className={`switch-row ${canSearch ? "" : "disabled"}`}>
                  <span className="grow">
                    <span className="provider-name block">{t.meetingsWeb}</span>
                    <span className="hint block">{canSearch ? t.meetingsWebHint : t.meetingsWebNeedsClaude}</span>
                  </span>
                  <input type="checkbox" role="switch" className="switch" disabled={!canSearch} checked={m.web_search && canSearch} onChange={(e) => set({ web_search: e.target.checked })} />
                </label>
              )}
            </div>
          </div>
          {m.answers && (
            <label className="field">
              <span className="field-label">{t.meetingsBackground}</span>
              <textarea className="input textarea" rows={4} value={m.background} placeholder={t.meetingsBackgroundPlaceholder} onChange={(e) => set({ background: e.target.value })} />
            </label>
          )}
          <p className="notice muted-notice">{t.meetingsConsent}</p>
        </>
      )}
    </section>
  );
}

export function TranscriptionModels({ models }: { models: MeetingModels }) {
  const t = useT();
  const p = models.progress;
  const pct = p.total ? Math.floor((p.done / p.total) * 100) : 0;
  if (models.live && models.notes) return <p className="saved-note"><IconDone /> {t.meetingsModelsReady}</p>;
  return (
    <div className="model-download">
      {!models.installed && <p className="error-text">{t.meetingsServerMissing}</p>}
      <p className="hint">{t.meetingsModelsNeeded(size(MODELS_BYTES))}</p>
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
          <button className="btn wide" onClick={() => void commands.meetingDownload()}>{t.downloadSize(size(MODELS_BYTES))}</button>
          {p.state === "failed" && <p className="error-text">{p.error}</p>}
        </>
      )}
    </div>
  );
}
