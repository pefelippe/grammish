// Copy of the landing page, kept apart from the layout so text changes don't
// touch components. Rendering lives in components/landing/.

import type { Kind } from "@/components/landing/kinds";

export const NAV_LINKS = [
  { id: "how", label: "How it works" },
  { id: "tones", label: "Tones" },
  { id: "ai", label: "Choose your AI" },
  { id: "privacy", label: "Privacy" },
  { id: "open-source", label: "Open source" },
  { id: "faq", label: "FAQ" },
] as const;

export const NAV_IDS = NAV_LINKS.map((l) => l.id);

export const KINDS: { kind: Kind; tint: string; from: string; to: string; why: string }[] = [
  { kind: "spelling", tint: "#FBEAF0", from: "definately", to: "definitely", why: "Typos and look-alike words like their, there and they’re." },
  { kind: "grammar", tint: "#FDF0E6", from: "She don’t agree", to: "She doesn’t agree", why: "Verb agreement, tenses, articles and prepositions." },
  { kind: "clarity", tint: "#E8F0FD", from: "due to the fact that", to: "because", why: "Shorter phrasing that keeps exactly what you meant." },
  { kind: "tone", tint: "#EFEAFD", from: "I need this ASAP.", to: "Could you send this by Friday?", why: "Friendlier or more formal, depending on who reads it." },
];

export const APPS = ["Slack", "Microsoft Teams", "Outlook", "Word", "Chrome", "Edge", "Notion", "Notepad", "Gmail in the browser", "Jira"];

export const TONE_POINTS = ["Formal for clients and managers", "Casual for teammates and chats", "Switch any time from the app panel"];

export type PrivacyIcon = "lock" | "erase" | "globe" | "pause";

export const PRIVACY: { icon: PrivacyIcon; title: string; body: string }[] = [
  {
    icon: "lock",
    title: "Never reads passwords",
    body: "Password fields and read-only pages are skipped. Only the field you’re typing in is read.",
  },
  {
    icon: "erase",
    title: "Your words aren’t stored",
    body: "Text goes to your AI provider for the check, then it’s gone. Grammish keeps counts, never content.",
  },
  {
    icon: "globe",
    title: "Other languages stay put",
    body: "The app checks the language first and skips messages that aren’t in English or Portuguese. Very short snippets may still be checked.",
  },
  {
    icon: "pause",
    title: "Pause in one click",
    body: "For 30 minutes, an hour, or until you’re ready. Nothing is read while paused.",
  },
];

export const FAQ = [
  {
    q: "Is Grammish really free?",
    a: "Yes, completely. No account, no plans, no card. Download it, open it, start typing. The AI checks run on us, with a generous daily limit; add your own Claude, OpenAI or Gemini key in Settings to go past it.",
  },
  {
    q: "Which apps does it work in?",
    a: "Most Windows apps with a standard text field: Slack, Teams, Outlook, Word, Chrome, Edge and Notepad. Apps that draw their own text, like some games, terminals and remote desktops, can’t be read.",
  },
  {
    q: "What is sent, and what is stored?",
    a: "When you pause, the field you’re typing in goes to Grammish and the AI provider you chose; messages in another language are skipped before sending. Grammish records how many checks you ran and in which app, for your usage page, never the text.",
  },
  {
    q: "Can I use my own API key?",
    a: "Yes, if you want a specific model, no daily limit, or your own provider account. Paste the key in the app’s Settings. It stays on your computer and passes through Grammish to the provider without being stored.",
  },
  {
    q: "What do the tones do?",
    a: "Choose Neutral, Formal or Casual right in the app. Suggestions follow that tone, and Rewrite turns a whole message around in it, keeping your facts and length.",
  },
  {
    q: "Which languages does it check?",
    a: "English and Brazilian Portuguese, in the same app. Grammish tells them apart as you type, and can explain its suggestions in Portuguese even when you write in English. The app itself is in both languages too.",
  },
  {
    q: "Is it really open source?",
    a: "Yes. Every line is public: the desktop app, the API, the website and the exact instructions sent to the AI. Read it, run your own server, or send a fix.",
  },
  {
    q: "Does it work on Mac?",
    a: "Not yet. Windows comes first and macOS is in the works.",
  },
];

export const OPEN_SOURCE = [
  { title: "See exactly what the AI is told", body: "The rules for checks and rewrites are plain text files you can read.", path: "services/api/prompts/" },
  { title: "See exactly what leaves your computer", body: "The app reads only the focused field and skips passwords and other languages.", path: "apps/desktop/src-tauri/src/" },
  { title: "Run it on your own server", body: "The API and website ship with Docker. Point the app at your own address.", path: "docker-compose.yml" },
];
