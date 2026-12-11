// Packs the built interface (dist/) into one JSON file for interface
// updates (src-tauri/src/ui_update.rs): the app version it is for, the
// commit, and every file by served path, base64-encoded.
// Usage: node scripts/pack-ui.mjs <dist> <out-dir> <app-version> <build>
import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";

const [dist, out, app, build] = process.argv.slice(2);
if (!dist || !out || !app || !build) throw new Error("usage: pack-ui.mjs <dist> <out-dir> <app-version> <build>");

const files = {};
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) walk(path);
    else files["/" + relative(dist, path).split(sep).join("/")] = readFileSync(path).toString("base64");
  }
};
walk(dist);
if (!files["/index.html"]) throw new Error(`no index.html in ${dist}`);

mkdirSync(out, { recursive: true });
writeFileSync(join(out, "ui.json"), JSON.stringify({ app, build, files }));
writeFileSync(join(out, "ui-meta.json"), JSON.stringify({ app, build }));
console.log(`${Object.keys(files).length} files for Grammish ${app}, build ${build}`);
