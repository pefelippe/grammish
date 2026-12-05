// Copy of the landing page, kept apart from the layout so text changes don't
// touch components. Rendering lives in components/landing/.

import type { Kind } from "@/components/landing/kinds";

export const NAV_LINKS = [
  { id: "how", label: "How it works" },
  { id: "tones", label: "Tones" },
  { id: "privacy", label: "Privacy" },
  { id: "faq", label: "FAQ" },
] as const;

export const NAV_IDS = NAV_LINKS.map((l) => l.id);

export const KINDS: { kind: Kind; from: string; to: string; why: string }[] = [
  { kind: "spelling", from: "definately", to: "definitely", why: "Typos and look-alike words like their, there and they’re." },
  { kind: "grammar", from: "She don’t agree", to: "She doesn’t agree", why: "Verb agreement, tenses, articles and prepositions." },
  { kind: "clarity", from: "due to the fact that", to: "because", why: "Shorter phrasing that keeps exactly what you meant." },
  { kind: "tone", from: "I need this ASAP.", to: "Could you send this by Friday?", why: "Friendlier or more formal, depending on who reads it." },
];

export const APPS = ["Slack", "Microsoft Teams", "Outlook", "Word", "Chrome", "Edge", "Notion", "Notepad", "Gmail", "Jira"];

export const STEPS = [
  { title: "Install the app", body: "It lives in a slim panel beside your work and stays out of the way until it has something useful to say." },
  { title: "Get the model once", body: "No account, no sign-in. The first time, Grammish downloads its writing model to your computer. After that it works offline." },
  { title: "Just write", body: "Pause for a second and suggestions appear over your text, in whatever app you’re using. Click to apply a fix, or let it go." },
];

export const PRIVACY = [
  { title: "Your words stay on your computer", body: "The AI model runs on your own machine. Nothing you type is sent anywhere, and checks work offline." },
  { title: "Never reads passwords", body: "Password fields and read-only pages are skipped. Only the field you’re typing in is read." },
  { title: "Nothing you type is kept", body: "Grammish keeps counts and timings to stay fast, never the text. Your dictionary holds only the words you add." },
  { title: "Pause in one click", body: "For 30 minutes, an hour, or until you’re ready. Nothing is read while paused." },
];

export const FAQ = [
  { q: "Is Grammish really free?", a: "Yes, completely. No account, no plans, no card. Download it, open it, start typing." },
  {
    q: "Which apps does it work in?",
    a: "Most Windows apps with a standard text field: Slack, Teams, Outlook, Word, Chrome, Edge and Notepad. Apps that draw their own text, like some games, terminals and remote desktops, can’t be read.",
  },
  {
    q: "Does my text leave my computer?",
    a: "No. The writing model runs on your computer and checks work offline. Grammish never stores what you type. If you’d rather use your own Claude, OpenAI or Gemini key, you can: then your text goes straight to that provider, never to us.",
  },
  {
    q: "What does my computer need?",
    a: "Windows 10 or 11 and about 3 GB of free disk space for the model. With 12 GB of RAM or more, Grammish uses a larger model that is better in Portuguese; with less, a lighter one. Spelling-only mode needs almost nothing.",
  },
  {
    q: "What do the tones do?",
    a: "Choose Neutral, Formal or Casual right in the app. Suggestions follow that tone, and Rewrite turns a whole message around in it, keeping your facts and length.",
  },
  {
    q: "Which languages does it check?",
    a: "English and Brazilian Portuguese, in the same app. Grammish tells them apart as you type, and the app itself is in both languages too.",
  },
  { q: "Does it work on Mac?", a: "Not yet. Windows comes first and macOS is in the works." },
];

export const OPEN_SOURCE = [
  { title: "See exactly what the AI is told", path: "apps/desktop/core/src/prompts/" },
  { title: "See how the model runs on your computer", path: "apps/desktop/core/src/local/" },
  { title: "See how well it does, in numbers", path: "apps/desktop/core/eval/RESULTS.md" },
];
