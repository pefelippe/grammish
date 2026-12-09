// Inline stroke icons, sized for the panel.

const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true };

export function IconGear() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth={1.8}><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>;
}

export function IconCheck() {
  return <svg width="26" height="26" viewBox="0 0 24 24" {...stroke} strokeWidth={2.2}><path d="m5 12 5 5 9-10" /></svg>;
}

export function IconPause({ small }: { small?: boolean }) {
  const size = small ? 12 : 26;
  return <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>;
}

export function IconWifiOff() {
  return <svg width="26" height="26" viewBox="0 0 24 24" {...stroke}><path d="M2 8.8a15 15 0 0 1 20 0" /><path d="M5 12.5a10 10 0 0 1 14 0" /><path d="M8.5 16a5 5 0 0 1 7 0" /><path d="M3 3l18 18" /></svg>;
}

export function IconClock() {
  return <svg width="26" height="26" viewBox="0 0 24 24" {...stroke}><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></svg>;
}

export function IconAlert({ small }: { small?: boolean }) {
  const size = small ? 18 : 26;
  return <svg width={size} height={size} viewBox="0 0 24 24" {...stroke}><path d="M12 3 2 21h20L12 3z" /><path d="M12 10v5" /><path d="M12 18h.01" /></svg>;
}

export function IconKey() {
  return <svg width="24" height="24" viewBox="0 0 24 24" {...stroke} strokeWidth={1.8}><circle cx="8" cy="15" r="4" /><path d="M10.8 12.2 20 3M16 7l3 3M14 9l2 2" /></svg>;
}

export function IconX() {
  return <svg width="14" height="14" viewBox="0 0 24 24" {...stroke} strokeWidth={2.2}><path d="M6 6l12 12M18 6 6 18" /></svg>;
}

export function IconFolder() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth={1.9}><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>;
}

export function IconPauseLine() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth={1.8}><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg>;
}

export function IconOpen() {
  return <svg width="16" height="16" viewBox="0 0 24 24" {...stroke} strokeWidth={1.8}><path d="M7 17 17 7M9 7h8v8" /></svg>;
}

export function IconClose() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth={1.8}><path d="M6 6l12 12M18 6 6 18" /></svg>;
}

export function IconDone() {
  return <svg width="14" height="14" viewBox="0 0 24 24" {...stroke} strokeWidth={2.4}><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>;
}
