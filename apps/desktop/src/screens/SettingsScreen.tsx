import { Suspense, use, useState } from "react";
import { ToneSwitch } from "../components/ToneSwitch";
import { useT } from "../i18n";
import { commands, type Result } from "../lib/commands";
import { parseKeyPaste } from "../lib/keys";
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
        <span className="display small">{t.settings}</span>
        <button className="btn-ghost small" onClick={onClose}>{t.cancel}</button>
      </div>
      <div className="body form">
        <fieldset>
          <legend className="eyebrow">{t.tone}</legend>
          <ToneSwitch value={draft.tone} onChange={(tone) => edit({ tone })} />
        </fieldset>

        <label className="field">
          <span className="eyebrow">{t.interfaceLanguage}</span>
          <select value={draft.ui_language} onChange={(e) => edit({ ui_language: e.target.value as Settings["ui_language"] })}>
            <option value="">{t.sameAsComputer}</option>
            <option value="en">English</option>
            <option value="pt-BR">Português (Brasil)</option>
          </select>
        </label>

        <Suspense fallback={<ProviderFields draft={draft} edit={edit} list={null} />}>
          <LoadedProviderFields providers={providers} draft={draft} edit={edit} />
        </Suspense>

        {error && <p className="error-text">{error}</p>}
      </div>
      <footer className="bar">
        <span>{t.savedHere}</span>
        <button className="btn small" onClick={save}>{t.save}</button>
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
  return <ProviderFields {...props} list={res.ok ? res.value : null} listError={res.ok ? "" : res.error} />;
}

/**
 * Provider, model and own key. Works with `list` null while it loads or when
 * it failed. Pasting a key or .env lines picks the provider from the key.
 */
function ProviderFields({ draft, edit, list, listError = "" }: FieldsProps & { list: ProvidersResponse | null; listError?: string }) {
  const t = useT();
  const [showKey, setShowKey] = useState(false);
  const [found, setFound] = useState("");
  const current = list?.providers.find((p) => p.name === (draft.provider || list.default_provider));
  const defaultLabel = list ? t.grammishDefault(providerLabel(list.default_provider)) : t.grammishDefaultPlain;
  // A provider the admin turned off still works with the person's own key.
  const options = list ? Array.from(new Set([...list.providers.map((p) => p.name), ...KNOWN_PROVIDERS])) : KNOWN_PROVIDERS;

  function pickProvider(provider: string) {
    // The model and key belong to the previous provider.
    setFound("");
    edit({ provider, model: "", own_key: provider === draft.provider ? draft.own_key : "" });
  }

  // One edit() per event: edit spreads the draft it closed over, so a second call would undo the first.
  function paste(e: React.ClipboardEvent<HTMLInputElement>) {
    const hit = parseKeyPaste(e.clipboardData.getData("text"));
    if (!hit) return; // let the browser paste it as typed text
    e.preventDefault();
    setFound(hit.provider);
    edit({ provider: hit.provider, model: hit.provider === draft.provider ? draft.model : "", own_key: hit.key });
  }

  const keyStatus = found
    ? t.foundKey(providerLabel(found))
    : draft.own_key && !draft.provider
      ? t.keyNeedsProvider
      : t.keyHint(providerLabel(draft.provider || list?.default_provider || "anthropic"));

  return (
    <>
      <label className="field">
        <span className="eyebrow">{t.aiProvider}</span>
        <select value={draft.provider} onChange={(e) => pickProvider(e.target.value)}>
          <option value="">{defaultLabel}</option>
          {options.map((name) => <option key={name} value={name}>{providerLabel(name)}</option>)}
        </select>
        {listError && <span className="error-text">{listError}</span>}
      </label>

      <label className="field">
        <span className="eyebrow">{t.ownKey}</span>
        <div className="row">
          <input
            type={showKey ? "text" : "password"} value={draft.own_key} onPaste={paste}
            onChange={(e) => { setFound(""); edit({ own_key: e.target.value }); }}
            placeholder={t.pasteKey} spellCheck={false} autoComplete="off" className="grow mono"
          />
          <button className="btn-ghost small" onClick={() => setShowKey(!showKey)} aria-label={showKey ? t.hideKey : t.showKey}>{showKey ? t.hide : t.show}</button>
        </div>
        <span className={draft.own_key && !draft.provider && !found ? "error-text" : "hint"}>{keyStatus}</span>
        <span className="row hint">
          {t.getKey}
          {KNOWN_PROVIDERS.map((name) => (
            <button key={name} type="button" className="btn-ghost small" onClick={() => void commands.openKeyPage(name)}>
              {providerLabel(name)} ↗
            </button>
          ))}
        </span>
      </label>

      {draft.provider && (
        <label className="field">
          <span className="eyebrow">{t.model}</span>
          <input value={draft.model} onChange={(e) => edit({ model: e.target.value })} placeholder={current?.default_model ?? t.defaultModel} spellCheck={false} className="mono" />
          <span className="hint">{t.leaveEmpty}</span>
        </label>
      )}
    </>
  );
}
