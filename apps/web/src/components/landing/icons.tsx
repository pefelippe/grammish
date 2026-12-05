// Inline stroke icons used on the landing page.

const stroke = { fill: "none", stroke: "currentColor", strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true };

export function DownloadIcon() {
  return <svg width="18" height="18" viewBox="0 0 24 24" {...stroke} strokeWidth="2"><path d="M12 3v12" /><path d="m7 10 5 5 5-5" /><path d="M5 21h14" /></svg>;
}

export function PlusIcon() {
  return <svg width="14" height="14" viewBox="0 0 24 24" {...stroke} strokeWidth="2"><path d="M12 5v14M5 12h14" /></svg>;
}
