import { ImageResponse } from "next/og";

// The preview card shown when the site is shared (Slack, LinkedIn, WhatsApp, X).
export const alt = "Grammish: write with confidence, in English and Portuguese";
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

const MARK = `data:image/svg+xml;utf8,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="15" fill="#1D5FD6"/><path d="M19 25.5l8.5 8.5L45 16.5" fill="none" stroke="#fff" stroke-width="6.5" stroke-linecap="round" stroke-linejoin="round"/><path d="M14 46.5q4.5-5.5 9 0t9 0t9 0t9 0" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
)}`;

const CHIPS = [
  { label: "Spelling", color: "#C42A5E" },
  { label: "Grammar", color: "#C2510A" },
  { label: "Clarity", color: "#1D5FD6" },
  { label: "Tone", color: "#6741D9" },
];

export default function Image() {
  return new ImageResponse(
    (
      <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "space-between", padding: 80, background: "#FBFAF7", color: "#16181D" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 18 }}>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={MARK} width={64} height={64} alt="" />
          <span style={{ fontSize: 40, fontWeight: 700, letterSpacing: -1 }}>Grammish</span>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: 24 }}>
          <div style={{ fontSize: 76, fontWeight: 700, lineHeight: 1.05, letterSpacing: -2, maxWidth: 960 }}>
            Write with confidence, in every app.
          </div>
          <div style={{ fontSize: 30, color: "#4A4F5A" }}>English and Brazilian Portuguese, in Slack, Outlook, Word and your browser.</div>
        </div>
        <div style={{ display: "flex", gap: 14 }}>
          {CHIPS.map((c) => (
            <div key={c.label} style={{ display: "flex", alignItems: "center", gap: 10, padding: "10px 18px", borderRadius: 999, background: "#fff", border: "2px solid #E7E4DD", fontSize: 24, fontWeight: 600, color: c.color }}>
              <div style={{ width: 12, height: 12, borderRadius: 999, background: c.color }} />
              {c.label}
            </div>
          ))}
        </div>
      </div>
    ),
    size,
  );
}
