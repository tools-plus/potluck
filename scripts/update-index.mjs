// Writes latest.json, the small index the app reads to learn whether a newer
// version exists. Run by the release job over the files the builds produced:
//   node scripts/update-index.mjs <folder> <tag> <owner/repo> [notes file]
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

const [dir, tag, repo, notesFile] = process.argv.slice(2);
if (!dir || !tag || !repo) throw new Error("usage: update-index.mjs <folder> <tag> <owner/repo> [notes file]");

const files = [];
const walk = (d) => {
  for (const f of readdirSync(d)) {
    const p = join(d, f);
    if (statSync(p).isDirectory()) walk(p);
    else files.push(p);
  }
};
walk(dir);

// Each update file sits beside a .sig holding its signature.
const entry = (pattern) => {
  const sig = files.find((f) => pattern.test(basename(f)));
  if (!sig) return null;
  const name = basename(sig).replace(/\.sig$/, "");
  return { signature: readFileSync(sig, "utf8").trim(), url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(name)}` };
};
const mac = entry(/\.app\.tar\.gz\.sig$/);
const nsis = entry(/-setup\.exe\.sig$/);
const msi = entry(/\.msi\.sig$/);

// The app looks for its system, then its system plus how it was installed.
const platforms = {};
if (mac) platforms["darwin-aarch64"] = platforms["darwin-aarch64-app"] = mac;
if (nsis) platforms["windows-x86_64"] = platforms["windows-x86_64-nsis"] = nsis;
if (msi) platforms["windows-x86_64-msi"] = msi;
if (!Object.keys(platforms).length) throw new Error(`no signed update files found in ${dir}`);

const notes = notesFile && existsSync(notesFile) ? readFileSync(notesFile, "utf8").trim() : `See https://github.com/${repo}/releases/tag/${tag}`;
const index = { version: tag.replace(/^v/, ""), notes, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(dir, "latest.json"), JSON.stringify(index, null, 2) + "\n");
console.log(`latest.json: ${index.version} for ${Object.keys(platforms).join(", ")}`);
