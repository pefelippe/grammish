// Copy of the landing page, kept apart from the layout so text changes don't
// touch components. Rendering lives in components/landing/.

export const NAV_LINKS = [
  { id: "features", label: "Features" },
  { id: "ai", label: "AI models" },
  { id: "free", label: "Free" },
  { id: "privacy", label: "Privacy" },
  { id: "faq", label: "FAQ" },
] as const;

export const NAV_IDS = NAV_LINKS.map((l) => l.id);

export const AI_OPTIONS = [
  {
    eyebrow: "On your computer",
    name: "Local model",
    body: "Private and offline. Nothing you type leaves your PC. Downloads once, 1.3 to 2.5 GB.",
    points: ["Free, no key needed", "Works without internet"],
    main: true,
  },
  {
    eyebrow: "Bring your key",
    name: "Claude",
    body: "The sharpest rewrites and tone. You pay Anthropic only for what you use.",
    points: ["Your key stays on your PC", "Usage shown in the panel"],
    main: false,
  },
  {
    eyebrow: "Bring your key",
    name: "Gemini",
    body: "Fast and inexpensive, with a free tier from Google to start.",
    points: ["Your key stays on your PC", "Usage shown in the panel"],
    main: false,
  },
];

export const FREE_LIST = [
  "Spelling and grammar in any app",
  "Clarity and tone suggestions",
  "Rewrite in your tone",
  "Translate English ⇄ Portuguese",
  "Speak to write",
  "Meeting captions and notes",
  "Your own dictionary",
  "Unlimited, no account",
];

export const FAQ = [
  { q: "Is Grammish really free?", a: "Yes, completely. No account, no plans, no card, no word limit. It is open source under the MIT license. If you choose a cloud model with your own key, that provider bills you for what you use." },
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

