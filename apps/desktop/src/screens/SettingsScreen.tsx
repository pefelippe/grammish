import { Suspense, use, useState } from "react";
import { ToneSwitch } from "../components/ToneSwitch";
import { UpdatesField } from "../components/UpdatesField";
import { DebugPanel } from "../components/DebugPanel";
import { PersonalSection } from "../components/PersonalSection";
import { MeetingSection } from "../components/MeetingSection";
import { ModelDownload } from "../components/ModelSetup";
import { gb, useLocal } from "../lib/local";
import { useT } from "../i18n";
import { commands, modelsFor, type Result } from "../lib/commands";
import { parseKeyPaste, plainKeyFor } from "../lib/keys";
import { saveSettings, useSettings } from "../lib/settings";
import { KNOWN_PROVIDERS, providerLabel, type ProvidersResponse, type Settings } from "../lib/types";

/**
 * Settings, edited as a draft and saved on "Save". `providers` is the list
 * request, started when the screen was opened.
 */
export function SettingsScreen({ providers, onClose }: { providers: Promise<Result<ProvidersResponse>>; onClose: () => void }) {
  const t = useT();
  const [draft, setDraft] = useState<Settings>(useSettings().settings);
  const [error, setError] = useState("");
  const edit = (patch: Partial<Settings>) => setDraft({ ...draft, ...patch });

  async function save() {
    setError("");
    try {
      await saveSettings(draft);
      onClose();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="screen overlay" role="dialog" aria-label={t.settings}>
      <div className="topbar">
        <h1 className="display small">{t.settings}</h1>
        <button className="btn-ghost" onClick={onClose}>{t.cancel}</button>
      </div>
      <div className="body form">
        <Suspense fallback={<ConnectAi draft={draft} edit={edit} list={null} />}>
          <LoadedProviderFields providers={providers} draft={draft} edit={edit} />
        </Suspense>

        <hr className="divider" />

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
        <fieldset>
          <legend className="eyebrow">{t.tone}</legend>
          <ToneSwitch value={draft.tone} onChange={(tone) => edit({ tone })} />
        </fieldset>

        <label className="field">
          <span className="eyebrow">{t.interfaceLanguage}</span>
          <select className="input" value={draft.ui_language} onChange={(e) => edit({ ui_language: e.target.value as Settings["ui_language"] })}>
            <option value="">{t.sameAsComputer}</option>
            <option value="en">English</option>
            <option value="pt-BR">Português (Brasil)</option>
          </select>
        </label>

        <hr className="divider" />
        <MeetingSection draft={draft} edit={edit} />
        <hr className="divider" />
        <PersonalSection />
        <hr className="divider" />
        <Suspense fallback={null}>
          <UpdatesField />
        </Suspense>
        <DebugPanel />

        {error && <p className="error-text">{error}</p>}
      </div>
      <footer className="bar">
        <span>{t.savedHere}</span>
        <button className="btn" onClick={save}>{t.save}</button>
      </footer>
    </div>
  );
}

interface FieldsProps {
  draft: Settings;
  edit: (patch: Partial<Settings>) => void;
}

function LoadedProviderFields({ providers, ...props }: FieldsProps & { providers: Promise<Result<ProvidersResponse>> }) {
  const res = use(providers);
  return <ConnectAi {...props} list={res.ok ? res.value : null} listError={res.ok ? "" : res.error} />;
}

type Note = { text: string; ok: boolean } | null;

/**
 * Connect your AI: one field takes a pasted key or .env lines and files the
 * key under its provider; the list below shows each provider's key and which
 * one is in use. Works with `list` null while it loads or when it failed.
 */
function ConnectAi({ draft, edit, list, listError = "" }: FieldsProps & { list: ProvidersResponse | null; listError?: string }) {
  const t = useT();
  const [typed, setTyped] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [note, setNote] = useState<Note>(listError ? { text: listError, ok: false } : null);
  const names = Array.from(new Set([...KNOWN_PROVIDERS, ...(list?.providers.map((p) => p.name) ?? [])])).filter((n) => n !== "local");
  const localOn = !draft.provider || draft.provider === "local";
  const modelOf = (name: string) => list?.providers.find((p) => p.name === name)?.default_model ?? t.defaultModel;

  // One edit() per event: edit spreads the draft it closed over, so a second call would undo the first.
  function take(text: string): boolean {
    const hit = parseKeyPaste(text);
    if (!hit) return false;
    setTyped("");
    setNote({ text: t.addedKey(providerLabel(hit.provider)), ok: true });
    edit({ provider: hit.provider, model: hit.provider === draft.provider ? draft.model : "", keys: { ...draft.keys, [hit.provider]: hit.key } });
    return true;
  }

  // On Enter or leaving the field. A key we can't place goes to the provider selected below.
  function settle() {
    const key = typed.trim();
    if (!key || take(key)) return;
    const plain = plainKeyFor(draft.provider, key);
    if (!plain) {
      setTyped("");
      setNote({ text: draft.provider && draft.provider !== "local" ? t.notAKey : t.unknownKey, ok: false });
      return;
    }
    setTyped("");
    setNote({ text: t.savedFor(providerLabel(plain.provider)), ok: true });
    edit({ keys: { ...draft.keys, [plain.provider]: plain.key } });
  }

  function pick(name: string) {
    edit({ provider: name, model: name === draft.provider ? draft.model : "" });
    setNote(draft.keys[name] ? null : { text: t.pasteToUse(providerLabel(name)), ok: false });
  }

  return (
    <section className="section">
      <div>
        <h2 className="section-title">{t.connectAi}</h2>
        <p className="section-body">{t.connectAiBody}</p>
      </div>
      <div className="row">
        <input
          type={showKey ? "text" : "password"} value={typed} aria-label={t.apiKey} placeholder={t.pasteKey}
          onPaste={(e) => { if (take(e.clipboardData.getData("text"))) e.preventDefault(); }}
          onChange={(e) => { setTyped(e.target.value); setNote(null); }}
          onBlur={settle} onKeyDown={(e) => e.key === "Enter" && settle()}
          spellCheck={false} autoComplete="off" className="input grow mono"
        />
        <button className="btn-ghost" onClick={() => setShowKey(!showKey)} aria-label={showKey ? t.hideKey : t.showKey}>{showKey ? t.hide : t.show}</button>
      </div>
      {note && <p className={note.ok ? "note-ok" : "hint"}>{note.text}</p>}

      <div className="provider-list" role="radiogroup" aria-label={t.aiProvider}>
        <LocalRow on={localOn} model={localOn ? draft.model : ""} onPick={() => { edit({ provider: "", model: "" }); setNote(null); }} onModel={(model) => edit({ model })} />
        {names.map((name) => {
          const key = draft.keys[name];
          const on = draft.provider === name;
          const model = on && draft.model ? draft.model : modelOf(name);
          return (
            <div key={name} className="provider-row">
              <button role="radio" aria-checked={on} className="provider-pick" onClick={() => pick(name)}>
                <span className={on ? "radio on" : "radio"} />
                <span className="provider-text">
                  <span className="provider-name">{providerLabel(name)}</span>
                  <span className={key ? "provider-sub mono" : "provider-sub"}>{key ? t.keyEnding(key.slice(-4), model) : t.noKeyYet}</span>
                </span>
              </button>
              {on && key && <span className="badge">{t.inUse}</span>}
              {!key && KNOWN_PROVIDERS.includes(name) && (
                <button className="link-btn" onClick={() => void commands.openKeyPage(name)}>{t.getKeyLink}</button>
              )}
            </div>
          );
        })}
      </div>

      {!localOn && draft.keys[draft.provider] && (
        <label className="field">
          <span className="eyebrow">{t.model}</span>
          <Suspense fallback={<select className="input" disabled><option>{t.loadingModels}</option></select>}>
            <ModelSelect
              key={`${draft.provider}:${draft.keys[draft.provider]}`}
              provider={draft.provider} apiKey={draft.keys[draft.provider]} value={draft.model}
              fallback={modelOf(draft.provider)} onChange={(model) => edit({ model })}
            />
          </Suspense>
        </label>
      )}
    </section>
  );
}

/** The model on this computer: pick one from the catalog and download it. */
function LocalRow({ on, model, onPick, onModel }: { on: boolean; model: string; onPick: () => void; onModel: (id: string) => void }) {
  const t = useT();
  const local = useLocal();
  const id = model || local?.recommended || "";
  const entry = local?.models.find((m) => m.id === id);
  return (
    <div className="provider-row local-row">
      <button role="radio" aria-checked={on} className="provider-pick" onClick={onPick}>
        <span className={on ? "radio on" : "radio"} />
        <span className="provider-text">
          <span className="provider-name">{t.onThisComputer}</span>
          <span className="provider-sub">{entry ? t.localSub(entry.name, entry.downloaded) : t.loading}</span>
        </span>
      </button>
      {on && entry?.downloaded && <span className="badge">{t.inUse}</span>}
      {on && local && (
        <div className="local-detail">
          <label className="field">
            <span className="eyebrow">{t.localModel}</span>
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
      <select className="input mono" value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">{t.defaultModelIs(fallback)}</option>
        {options.map((m) => <option key={m} value={m}>{m}</option>)}
      </select>
      {!res.ok && <span className="error-text">{res.error}</span>}
    </>
  );
}
