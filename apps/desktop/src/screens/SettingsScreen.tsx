import { Suspense, use, useEffect, useRef, useState } from "react";
import { UpdatesField } from "../components/UpdatesField";
import { DebugPanel } from "../components/DebugPanel";
import { PersonalSection } from "../components/PersonalSection";
import { MeetingSection, TranscriptionModels } from "../components/MeetingSection";
import { ModelDownload } from "../components/ModelSetup";
import { IconClose, IconDone } from "../components/icons";
import { gb, size, startDownload, useLocal } from "../lib/local";
import { refreshMeetingModels, useMeetingModels } from "../lib/meeting";
import { useT } from "../i18n";
import { commands, modelsFor, type Result } from "../lib/commands";
import { parseKeyPaste, plainKeyFor } from "../lib/keys";
import { saveSettings, useSettings } from "../lib/settings";
import { KNOWN_PROVIDERS, providerLabel, type ProvidersResponse, type Settings } from "../lib/types";

export type SettingsTab = "ai" | "writing" | "meetings" | "words" | "about";
const TABS: SettingsTab[] = ["ai", "writing", "meetings", "words", "about"];

/** Waits this long after the last change before saving, so typing saves once. */
const SAVE_DELAY_MS = 500;

/**
 * Settings, in tabs. Every change is saved on its own, a moment after the
 * last one; closing saves what is still waiting. `providers` is the list
 * request, started when the screen was opened.
 */
export function SettingsScreen({ providers, tab: firstTab, onClose }: { providers: Promise<Result<ProvidersResponse>>; tab: SettingsTab; onClose: () => void }) {
  const t = useT();
  const [tab, setTab] = useState<SettingsTab>(firstTab);
  const [draft, setDraft] = useState<Settings>(useSettings().settings);
  const [state, setState] = useState<"saved" | "saving" | "error">("saved");
  const [error, setError] = useState("");
  const pending = useRef<Settings | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  // Functional update: two edits in one event both land.
  const edit = (patch: Partial<Settings>) =>
    setDraft((d) => {
      const next = { ...d, ...patch };
      schedule(next);
      return next;
    });

  function schedule(next: Settings) {
    pending.current = next;
    setState("saving");
    clearTimeout(timer.current);
    timer.current = setTimeout(() => void flush(), SAVE_DELAY_MS);
  }

  async function flush() {
    clearTimeout(timer.current);
    const next = pending.current;
    if (!next) return true;
    pending.current = null;
    try {
      await saveSettings(next);
      refreshMeetingModels();
      if (!pending.current) setState("saved");
      setError("");
      return true;
    } catch (e) {
      setState("error");
      setError(String(e));
      return false;
    }
  }

  async function close() {
    if (await flush()) onClose();
  }

  useEffect(() => () => clearTimeout(timer.current), []);

  return (
    <div className="screen overlay" role="dialog" aria-label={t.settings}>
      <header className="settings-head">
        <h1 className="display small">{t.settings}</h1>
        <button className="icon-btn" onClick={() => void close()} aria-label={t.close} title={t.close}><IconClose /></button>
      </header>
      <nav className="tabs" aria-label={t.sections}>
        {TABS.map((id) => (
          <button key={id} className={tab === id ? "tab on" : "tab"} aria-current={tab === id ? "page" : undefined} onClick={() => setTab(id)}>
            {t.settingsTabs[id]}
          </button>
        ))}
      </nav>
      <div className="body form">
        {tab === "ai" && (
          <Suspense fallback={<ConnectAi draft={draft} edit={edit} list={null} />}>
            <LoadedProviderFields providers={providers} draft={draft} edit={edit} />
          </Suspense>
        )}
        {tab === "writing" && <WritingFields draft={draft} edit={edit} />}
        {tab === "meetings" && <MeetingSection draft={draft} edit={edit} />}
        {tab === "words" && <PersonalSection />}
        {tab === "about" && (
          <>
            <Suspense fallback={null}>
              <UpdatesField draft={draft} edit={edit} />
            </Suspense>
            <DebugPanel />
          </>
        )}
      </div>
      <footer className="bar">
        {state === "error" ? (
          <span className="error-text grow">{error}</span>
        ) : state === "saving" ? (
          <span>{t.saving}</span>
        ) : (
          <span className="saved-note"><IconDone /> {t.savedAuto}</span>
        )}
      </footer>
    </div>
  );
}

interface FieldsProps {
  draft: Settings;
  edit: (patch: Partial<Settings>) => void;
}

function WritingFields({ draft, edit }: FieldsProps) {
  const t = useT();
  return (
    <>
      <section className="section" aria-label={t.language}>
        <span className="eyebrow">{t.language}</span>
        <label className="field">
          <span className="field-label">{t.interfaceLanguage}</span>
          <select className="input" value={draft.ui_language} onChange={(e) => edit({ ui_language: e.target.value as Settings["ui_language"] })}>
            <option value="">{t.sameAsComputer}</option>
            <option value="pt-BR">Português (Brasil)</option>
            <option value="en">English</option>
          </select>
        </label>
        <label className="field">
          <span className="field-label">{t.aiLanguage}</span>
          <select className="input" value={draft.ai_language} onChange={(e) => edit({ ai_language: e.target.value as Settings["ai_language"] })}>
            <option value="">{t.automatic}</option>
            <option value="pt-BR">Português (Brasil)</option>
            <option value="en">English</option>
          </select>
          <span className="hint">{t.aiLanguageHint}</span>
        </label>
        <p className="notice muted-notice">{t.fixesStayInText}</p>
      </section>

      <DictationFields draft={draft} edit={edit} />

      <div className="card group">
        <label className="switch-row">
          <span className="grow">
            <span className="provider-name block">{t.overlayLabel}</span>
            <span className="hint block">{t.overlayHint}</span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={draft.overlay} onChange={(e) => edit({ overlay: e.target.checked })} />
        </label>
        <label className="switch-row">
          <span className="grow">
            <span className="provider-name block">{t.spellingOnlyLabel}</span>
            <span className="hint block">{t.spellingOnlyHint}</span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={draft.spelling_only} onChange={(e) => edit({ spelling_only: e.target.checked })} />
        </label>
        <label className="switch-row">
          <span className="grow">
            <span className="provider-name block">{t.startWithPcLabel}</span>
            <span className="hint block">{t.startWithPcHint}</span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={draft.start_with_pc} onChange={(e) => edit({ start_with_pc: e.target.checked })} />
        </label>
      </div>
    </>
  );
}

/** Dictation: on or off, the language it writes in, and the speech model it needs. */
function DictationFields({ draft, edit }: FieldsProps) {
  const t = useT();
  const models = useMeetingModels();
  const d = draft.dictation;
  const set = (patch: Partial<Settings["dictation"]>) => edit({ dictation: { ...d, ...patch } });
  // Typing at the caret is built on Windows UI Automation only, for now.
  if (!navigator.userAgent.includes("Windows")) {
    return (
      <section className="section" aria-label={t.dictation}>
        <span className="eyebrow">{t.dictation}</span>
        <p className="notice muted-notice">{t.dictationWindowsOnly}</p>
      </section>
    );
  }
  return (
    <section className="section" aria-label={t.dictation}>
      <span className="eyebrow">{t.dictation}</span>
      <div className="card group">
        <label className="switch-row">
          <span className="grow">
            <span className="provider-name block">{t.dictationLabel}</span>
            <span className="hint block">{t.dictationHint}</span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={d.enabled} onChange={(e) => set({ enabled: e.target.checked })} />
        </label>
        {d.enabled && (
          <label className="field pad">
            <span className="field-label">{t.dictationWriteIn}</span>
            <select className="input" value={d.write_in} onChange={(e) => set({ write_in: e.target.value as Settings["dictation"]["write_in"] })}>
              <option value="">{t.dictationSameLanguage}</option>
              <option value="en">{t.langName.en}</option>
              <option value="pt-BR">{t.langName["pt-BR"]}</option>
            </select>
          </label>
        )}
      </div>
      {d.enabled && models && (models.live || models.notes ? <p className="saved-note"><IconDone /> {t.dictationReady}</p> : <TranscriptionModels models={models} />)}
    </section>
  );
}

function LoadedProviderFields({ providers, ...props }: FieldsProps & { providers: Promise<Result<ProvidersResponse>> }) {
  const res = use(providers);
  return <ConnectAi {...props} list={res.ok ? res.value : null} listError={res.ok ? "" : res.error} />;
}

/**
 * Which AI checks the text: the model on this computer or a provider with
 * the person's key. A provider without a key opens a field for it in its
 * row, and is used once a key is pasted there. A pasted .env files each key
 * under its own provider.
 */
function ConnectAi({ draft, edit, list, listError = "" }: FieldsProps & { list: ProvidersResponse | null; listError?: string }) {
  const t = useT();
  const [adding, setAdding] = useState<string | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);
  const names = Array.from(new Set([...KNOWN_PROVIDERS, ...(list?.providers.map((p) => p.name) ?? [])])).filter((n) => n !== "local");
  const localOn = !draft.provider || draft.provider === "local";
  const modelOf = (name: string) => list?.providers.find((p) => p.name === name)?.default_model ?? t.defaultModel;

  function pick(name: string) {
    if (draft.keys[name]) {
      setAdding(null);
      edit({ provider: name, model: name === draft.provider ? draft.model : "" });
    } else {
      setAdding(name);
    }
  }

  function addKey(name: string, key: string) {
    setAdding(null);
    edit({ provider: name, model: name === draft.provider ? draft.model : "", keys: { ...draft.keys, [name]: key } });
  }

  function removeKey(name: string) {
    // Saving is automatic, so removing a key asks once more.
    if (removing !== name) {
      setRemoving(name);
      return;
    }
    setRemoving(null);
    const keys = { ...draft.keys };
    delete keys[name];
    edit(draft.provider === name ? { keys, provider: "", model: "" } : { keys });
  }

  return (
    <section className="section">
      <div>
        <h2 className="section-title">{t.aiTitle}</h2>
        <p className="section-body">{t.aiBody}</p>
      </div>
      {listError && <p className="error-text">{listError}</p>}

      <div className="provider-list" role="radiogroup" aria-label={t.aiProvider}>
        <LocalRow on={localOn} model={localOn ? draft.model : ""} onPick={() => { setAdding(null); edit({ provider: "", model: "" }); }} onModel={(model) => edit({ model })} />
        {names.map((name) => {
          const key = draft.keys[name];
          const on = draft.provider === name && !!key;
          return (
            <div key={name} className={on ? "provider-row open" : adding === name ? "provider-row open plain" : "provider-row"}>
              <button role="radio" aria-checked={on} className="provider-pick" onClick={() => pick(name)}>
                <span className={on ? "radio on" : "radio"} />
                <span className="provider-text">
                  <span className="provider-name">{providerLabel(name)}</span>
                  <span className="provider-sub">{key ? t.keyEndingIn(key.slice(-4)) : t.noKeyYet}</span>
                </span>
              </button>
              {on && <span className="badge">{t.inUse}</span>}
              {!key && adding !== name && <button className="link-btn" onClick={() => setAdding(name)}>{t.addKey}</button>}
              {adding === name && <KeyField name={name} known={KNOWN_PROVIDERS.includes(name)} onKey={(k) => addKey(name, k)} onOther={(p, k) => addKey(p, k)} />}
              {on && adding !== name && (
                <div className="provider-detail">
                  <label className="field">
                    <span className="field-label">{t.model}</span>
                    <Suspense fallback={<select className="input" disabled><option>{t.loadingModels}</option></select>}>
                      <ModelSelect
                        key={`${name}:${key}`}
                        provider={name} apiKey={key} value={draft.model}
                        fallback={modelOf(name)} onChange={(model) => edit({ model })}
                      />
                    </Suspense>
                  </label>
                  <div className="row tight">
                    <button className="link-btn" onClick={() => setAdding(name)}>{t.changeKey}</button>
                    <button className={removing === name ? "btn-ghost small danger" : "btn-ghost small"} onClick={() => removeKey(name)}>{removing === name ? t.removeKeySure : t.removeKey}</button>
                  </div>
                </div>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}

/** The key field in a provider's row. A key for another provider (or .env lines) goes to that one. */
function KeyField({ name, known, onKey, onOther }: { name: string; known: boolean; onKey: (key: string) => void; onOther: (provider: string, key: string) => void }) {
  const t = useT();
  const [typed, setTyped] = useState("");
  const [note, setNote] = useState("");

  function take(text: string): boolean {
    const value = text.trim();
    if (!value) return false;
    const hit = parseKeyPaste(value);
    if (hit) {
      setTyped("");
      if (hit.provider === name) onKey(hit.key);
      else onOther(hit.provider, hit.key);
      return true;
    }
    const plain = plainKeyFor(name, value);
    if (plain) {
      setTyped("");
      onKey(plain.key);
      return true;
    }
    setNote(t.keyNotFor(providerLabel(name)));
    return false;
  }

  return (
    <div className="provider-detail">
      <div className="row">
        <input
          type="password" value={typed} aria-label={t.pasteKeyFor(providerLabel(name))} placeholder={t.pasteKeyFor(providerLabel(name))}
          onPaste={(e) => { if (take(e.clipboardData.getData("text"))) e.preventDefault(); }}
          onChange={(e) => { setTyped(e.target.value); setNote(""); }}
          onKeyDown={(e) => e.key === "Enter" && take(typed)}
          spellCheck={false} autoComplete="off" autoFocus className="input grow"
        />
        {known && <button className="link-btn" onClick={() => void commands.openKeyPage(name)}>{t.getKeyLink}</button>}
      </div>
      {note ? <p className="error-text">{note}</p> : <p className="hint">{t.keyStaysHere}</p>}
    </div>
  );
}

/** The model on this computer: pick one from the catalog and download it. */
function LocalRow({ on, model, onPick, onModel }: { on: boolean; model: string; onPick: () => void; onModel: (id: string) => void }) {
  const t = useT();
  const local = useLocal();
  const id = model || local?.recommended || "";
  const entry = local?.models.find((m) => m.id === id);
  const canDownload = entry && !entry.downloaded && local && local.downloading === null;
  return (
    <div className={on ? "provider-row open" : "provider-row"}>
      <button role="radio" aria-checked={on} className="provider-pick" onClick={onPick}>
        <span className={on ? "radio on" : "radio"} />
        <span className="provider-text">
          <span className="provider-name">{t.onThisComputer}</span>
          <span className="provider-sub">{entry ? t.localSub(entry.name, entry.downloaded) : t.loading}</span>
        </span>
      </button>
      {on && entry?.downloaded && <span className="badge">{t.inUse}</span>}
      {!on && canDownload && <button className="btn-tint small" onClick={() => void startDownload(entry.id)}>{t.downloadSize(size(entry.bytes))}</button>}
      {on && local && (
        <div className="provider-detail">
          <label className="field">
            <span className="field-label">{t.localModel}</span>
            <select className="input" value={id} onChange={(e) => onModel(e.target.value === local.recommended ? "" : e.target.value)}>
              {local.models.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} · {gb(m.bytes)} GB{m.id === local.recommended ? ` · ${t.recommendedTag}` : ""}
                </option>
              ))}
            </select>
          </label>
          <ModelDownload modelId={id} />
        </div>
      )}
    </div>
  );
}

/** The models the key can use, from the provider. "" keeps the default. */
function ModelSelect({ provider, apiKey, value, fallback, onChange }: {
  provider: string;
  apiKey: string;
  value: string;
  fallback: string;
  onChange: (model: string) => void;
}) {
  const t = useT();
  const res = use(modelsFor(provider, apiKey));
  const models = res.ok ? res.value : [];
  // A model saved earlier stays selectable even if the list no longer has it.
  const options = value && !models.includes(value) ? [value, ...models] : models;
  return (
    <>
      <select className="input" value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">{t.defaultModelIs(fallback)}</option>
        {options.map((m) => <option key={m} value={m}>{m}</option>)}
      </select>
      {!res.ok && <span className="error-text">{res.error}</span>}
    </>
  );
}
