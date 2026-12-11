import { ImageResponse } from "next/og";

// The preview card shown when the site is shared (Slack, LinkedIn, WhatsApp, X).
export const alt = "Grammish: write with confidence, in English and Portuguese";
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

const MARK = `data:image/svg+xml;utf8,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="16" fill="#027E6F"/><path d="M19 25.5l8.5 8.5L45 16.5" fill="none" stroke="#fff" stroke-width="6.5" stroke-linecap="round" stroke-linejoin="round"/><path d="M14 46.5q4.5-5.5 9 0t9 0t9 0t9 0" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
)}`;

const CHIPS = [
  { label: "Spelling", color: "#EE1437" },
  { label: "Grammar", color: "#EE1437" },
  { label: "Clarity", color: "#4A6EDE" },
  { label: "Tone", color: "#5F47E5" },
];

export default function Image() {
  return new ImageResponse(
    (
      <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "space-between", padding: 80, background: "#FFFFFF", color: "#1C1C1C" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 18 }}>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={MARK} width={64} height={64} alt="" />
          <span style={{ fontSize: 40, fontWeight: 700, letterSpacing: -1 }}>Grammish</span>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: 24 }}>
          <div style={{ fontSize: 76, fontWeight: 700, lineHeight: 1.05, letterSpacing: -2, maxWidth: 960 }}>
            Write it right, in every app. Free, for good.
          </div>
          <div style={{ fontSize: 30, color: "#1F243C" }}>English and Brazilian Portuguese, in Slack, Outlook, Word and your browser.</div>
        </div>
        <div style={{ display: "flex", gap: 14 }}>
          {CHIPS.map((c) => (
            <div key={c.label} style={{ display: "flex", alignItems: "center", gap: 10, padding: "10px 18px", borderRadius: 999, background: "#fff", border: "2px solid #D8D8D8", fontSize: 24, fontWeight: 600, color: c.color }}>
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
