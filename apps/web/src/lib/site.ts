export const SITE_URL = (process.env.NEXT_PUBLIC_SITE_URL ?? "http://localhost:3000").replace(/\/$/, "");
export const SITE_NAME = "Grammish";
export const SITE_DESCRIPTION =
  "Grammish checks your English and Brazilian Portuguese as you type, in any app, and suggests fixes for spelling, grammar, clarity and tone. Free and open source. The AI runs on your computer, so your words never leave it.";
export const REPO_URL = "https://github.com/pefelippe/grammish";
export const WINDOWS_URL = process.env.NEXT_PUBLIC_DOWNLOAD_WINDOWS_URL || "https://github.com/pefelippe/grammish/releases/latest/download/Grammish-Setup-x64.exe";
