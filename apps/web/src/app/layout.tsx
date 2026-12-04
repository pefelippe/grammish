import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Grammish: write better English in every app",
  description: "An AI writing assistant that checks your English as you type, in any app on Windows and macOS.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
