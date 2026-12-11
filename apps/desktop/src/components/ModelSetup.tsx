import { useState, type ReactNode } from "react";
import { useT } from "../i18n";
import { IconDone } from "./icons";
import { useSettings } from "../lib/settings";
import mark from "../mark.svg";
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

type Choice = "local" | "anthropic" | "gemini";

/**
 * First run, in steps: welcome, pick the AI, then the one-time download with
 * a few tips while it runs. A cloud pick goes to Settings to paste its key.
 */
export function ModelSetupScreen({ onOpenSettings }: { onOpenSettings: () => void }) {
  const t = useT();
  const local = useLocal();
  const [step, setStep] = useState<"welcome" | "choose">("welcome");
  const [choice, setChoice] = useState<Choice>("local");
  const model = local?.models.find((m) => m.id === local.selected);
  const downloading = local?.downloading != null;

  if (downloading) {
    return (
      <Steps at={3}>
        <h1 className="display small">{t.downloadingTitle}</h1>
        <ModelDownload />
        <p className="section-body">{t.canClose}</p>
        <div className="tips">
          <span className="eyebrow">{t.meanwhile}</span>
          <p className="tip"><span className="dot" style={{ background: "var(--spelling)" }} />{t.tipUnderline}</p>
          <p className="tip"><span className="dot" style={{ background: "var(--clarity)" }} />{t.tipSelect}</p>
          <p className="tip"><span className="dot" style={{ background: "var(--tone)" }} />{t.tipTone}</p>
        </div>
      </Steps>
    );
  }

  if (step === "welcome") {
    return (
      <Steps at={1} centered>
        <span className="grow" />
        <img className="welcome-mark" src={mark} alt="" />
        <h1 className="display">{t.welcomeTitle}</h1>
        <p className="section-body">{t.welcomeBody}</p>
        <p className="welcome-free">{t.welcomeFree}</p>
        <span className="grow" />
        <button className="btn wide" onClick={() => setStep("choose")}>{t.getStarted}</button>
      </Steps>
    );
  }

  const options: { id: Choice; title: string; body: string; sub?: string }[] = [
    { id: "local", title: t.onThisComputer, body: t.localPrivate, sub: model && local ? t.setupModel(model.name, gb(model.bytes), local.ram_gb) : undefined },
    { id: "anthropic", title: "Claude", body: t.claudeKey },
    { id: "gemini", title: "Gemini", body: t.geminiKey },
  ];
  return (
    <Steps at={2}>
      <h1 className="display small">{t.chooseTitle}</h1>
      <p className="hint">{t.chooseSub}</p>
      <div className="choices" role="radiogroup" aria-label={t.chooseTitle}>
        {options.map((o) => (
          <button key={o.id} role="radio" aria-checked={choice === o.id} className={choice === o.id ? "choice on" : "choice"} onClick={() => setChoice(o.id)}>
            <span className="radio" aria-hidden="true" />
            <span className="grow">
              <span className="provider-name block">
                {o.title}
                {o.id === "local" && <span className="badge-on">{t.recommendedBadge}</span>}
              </span>
              <span className="choice-body block">{o.body}</span>
              {o.sub && <span className="hint block">{o.sub}</span>}
            </span>
          </button>
        ))}
      </div>
      <p className="hint">{t.openAiToo}</p>
      <span className="grow" />
      {choice === "local" ? <ModelDownload /> : <button className="btn wide" onClick={onOpenSettings}>{t.pasteKeyNext}</button>}
    </Steps>
  );
}

/** Once the first download is done: how a mistake looks, and the shortcuts. */
export function ReadyScreen({ onDone }: { onDone: () => void }) {
  const t = useT();
  const { dictation } = useSettings().settings;
  const [a, bad1, b, bad2, c] = t.sampleText;
  return (
    <Steps at={4}>
      <span className="ready-check" aria-hidden="true"><IconDone /></span>
      <h1 className="display small">{t.readyTitle}</h1>
      <p className="section-body">{t.readyBody}</p>
      <div className="sample">
        <span className="hint block">{t.looksLike}</span>
        <p>{a}<span className="sample-bad">{bad1}</span>{b}<span className="sample-bad">{bad2}</span>{c}</p>
      </div>
      <p className="key-line"><kbd>Ctrl+Alt+G</kbd>{t.keyPause}</p>
      {dictation.enabled && <p className="key-line"><kbd>Ctrl+Shift+Space</kbd>{t.keyDictate}</p>}
      <span className="grow" />
      <button className="btn wide" onClick={onDone}>{t.openPanel}</button>
    </Steps>
  );
}

function Steps({ at, centered, children }: { at: number; centered?: boolean; children: ReactNode }) {
  return (
    <div className="screen">
      <div className={centered ? "body setup-col centered" : "body setup-col"}>
        {children}
        <div className="step-dots" aria-hidden="true">
          {[1, 2, 3, 4].map((n) => <span key={n} className={n === at ? "on" : ""} />)}
        </div>
      </div>
    </div>
  );
}
