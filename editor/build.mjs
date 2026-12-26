// Bundles the notes editor into one file the app ships with, and writes the
// licence notices of everything that went into it.
import { build } from "esbuild";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";

const here = (path) => new URL(path, import.meta.url);
const pkg = (name) => JSON.parse(readFileSync(here(`./node_modules/${name}/package.json`)));

const result = await build({
  entryPoints: ["src/index.js"],
  bundle: true,
  minify: true,
  format: "iife",
  globalName: "PotluckEditor",
  target: ["safari15", "chrome110"],
  legalComments: "none",
  metafile: true,
  banner: { js: `/* Potluck notes editor. Contains Tiptap ${pkg("@tiptap/core").version}, ProseMirror and marked ${pkg("marked").version}. Notices: editor.LICENSE. Source: editor/ */` },
  outfile: "../ui/vendor/editor.min.js",
});

// Every package with code in the bundle, and its licence text.
const names = new Set();
for (const [file, info] of Object.entries(result.metafile.outputs["../ui/vendor/editor.min.js"].inputs)) {
  const m = /node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(file);
  if (m && info.bytesInOutput > 0) names.add(m[1]);
}
const allowed = new Set(["MIT", "ISC", "BSD-2-Clause", "BSD-3-Clause", "Apache-2.0", "0BSD"]);
const texts = new Map(); // hash -> { text, names }
for (const name of [...names].sort()) {
  const { version, license } = pkg(name);
  if (!allowed.has(license)) throw new Error(`${name} is under ${license}: check that Potluck can ship it`);
  const file = readdirSync(here(`./node_modules/${name}/`)).find((f) => /^licen[sc]e/i.test(f));
  if (!file) throw new Error(`${name} has no licence file`);
  const text = readFileSync(here(`./node_modules/${name}/${file}`), "utf8").replace(/\r\n/g, "\n").trim();
  const hash = createHash("sha256").update(text.replace(/\s+/g, " ")).digest("hex");
  if (!texts.has(hash)) texts.set(hash, { text, names: [] });
  texts.get(hash).names.push(`${name} ${version} (${license})`);
}
const rule = "-".repeat(72);
const out = ["The notes editor (ui/vendor/editor.min.js) contains these packages.", ""];
for (const { text, names } of texts.values()) out.push(rule, names.join("\n"), rule, text, "");
writeFileSync(here("../ui/vendor/editor.LICENSE"), out.join("\n"));
console.log(`${names.size} packages, ${texts.size} licence texts`);
