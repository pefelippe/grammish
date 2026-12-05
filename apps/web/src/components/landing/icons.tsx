import type { PrivacyIcon } from "@/content/landing";

// Inline stroke icons used across the landing page.

const stroke = { fill: "none", stroke: "currentColor", strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true };

export function CheckIcon({ color = "currentColor" }: { color?: string }) {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} stroke={color} strokeWidth="2.4"><path d="m5 12 5 5 9-10" /></svg>;
}

export function CodeIcon({ size = 18 }: { size?: number }) {
  return <svg width={size} height={size} viewBox="0 0 24 24" {...stroke} strokeWidth="2"><path d="m8 7-5 5 5 5M16 7l5 5-5 5" /></svg>;
}

export function DownloadIcon() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth="2"><path d="M12 3v12" /><path d="m7 10 5 5 5-5" /><path d="M5 21h14" /></svg>;
}

export function LaptopIcon() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth="2"><rect x="4" y="5" width="16" height="11" rx="2" /><path d="M2 19h20" /></svg>;
}

export function LockIcon({ size = 14 }: { size?: number }) {
  return <svg width={size} height={size} viewBox="0 0 24 24" {...stroke} strokeWidth="2"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></svg>;
}

export function PlusIcon() {
  return <svg width="12" height="12" viewBox="0 0 24 24" {...stroke} strokeWidth="2.6"><path d="M12 5v14M5 12h14" /></svg>;
}

const privacyPaths: Record<PrivacyIcon, React.ReactNode> = {
  lock: <><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></>,
  erase: <><path d="M4 7h16M4 12h10M4 17h6" /><path d="m15 15 5 5M20 15l-5 5" /></>,
  globe: <><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" /></>,
  pause: <path d="M9 5v14M15 5v14" />,
};

export function PrivacyGlyph({ name }: { name: PrivacyIcon }) {
  return <svg width="24" height="24" viewBox="0 0 24 24" {...stroke} stroke="#9DB8EE" strokeWidth="2">{privacyPaths[name]}</svg>;
}
