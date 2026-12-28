// Writes ui/notices.txt: the licence notices of everything compiled into the
// app for this platform. Run before every build, so an installer always
// carries the notices for exactly what it contains.
//
// With --all it writes docs/open-source-licences.txt instead: the notices for
// every platform together, which is the copy the website and the repository
// show. Run it after the dependencies change: node scripts/notices.mjs --all
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const run = (cmd, args) => execFileSync(cmd, args, { cwd: join(root, "src-tauri"), encoding: "utf8", maxBuffer: 1 << 28 });

const host = /^host: (.+)$/m.exec(run("rustc", ["-vV"]))[1].trim();
const all = process.argv.includes("--all");
const meta = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked", ...(all ? [] : ["--filter-platform", host])]));
const used = new Set(meta.resolve.nodes.map((n) => n.id));
const own = new Set(meta.workspace_members);
const packages = meta.packages.filter((p) => used.has(p.id) && !own.has(p.id)).sort((a, b) => a.name.localeCompare(b.name));

const isNotice = (name) => /^(licen[sc]e|copying|notice|unlicense|copyright)/i.test(name);
// Some packages compile in another project's code, which has its own licence.
const inner = ["whisper.cpp", "sys/whisper.cpp"];

const texts = new Map(); // hash -> { text, names }
const bare = [];
for (const p of packages) {
  const dir = dirname(p.manifest_path);
  const files = [];
  for (const sub of ["", ...inner]) {
    const d = join(dir, sub);
    if (!existsSync(d)) continue;
    for (const f of readdirSync(d)) if (isNotice(f) && statSync(join(d, f)).isFile()) files.push(join(d, f));
  }
  if (!files.length) bare.push(p);
  for (const f of files) {
    const text = readFileSync(f, "utf8").replace(/\r\n/g, "\n").trim();
    const hash = createHash("sha256").update(text.replace(/\s+/g, " ")).digest("hex");
    if (!texts.has(hash)) texts.set(hash, { text, names: new Set() });
    texts.get(hash).names.add(p.name);
  }
}

const rule = "=".repeat(78);
const out = [
  "Potluck: third-party notices",
  "",
  "Potluck is free software under the GNU General Public License, version 3 or",
  "later. It includes the open-source software listed below. Each is used under",
  "the licence shown with it. Where a package offers a choice of licences,",
  "Potluck uses it under one that is compatible with its own.",
  "",
  `Built for ${host}. ${packages.length} Rust packages, plus the components listed first.`,
  "",
  rule,
  "Mermaid (diagrams in notes)",
  rule,
  readFileSync(join(root, "ui/vendor/mermaid.LICENSE"), "utf8").trim(),
  "",
  "Mermaid's own third-party notices are at the top of ui/vendor/mermaid.min.js.",
  "",
  rule,
  "The notes editor (Tiptap, ProseMirror and marked)",
  rule,
  readFileSync(join(root, "ui/vendor/editor.LICENSE"), "utf8").trim(),
  "",
  rule,
  "ONNX Runtime (used to tell speakers apart)",
  rule,
  "MIT License",
  "",
  "Copyright (c) Microsoft Corporation",
  "",
  "Permission is hereby granted, free of charge, to any person obtaining a copy",
  'of this software and associated documentation files (the "Software"), to deal',
  "in the Software without restriction, including without limitation the rights",
  "to use, copy, modify, merge, publish, distribute, sublicense, and/or sell",
  "copies of the Software, and to permit persons to whom the Software is",
  "furnished to do so, subject to the following conditions:",
  "",
  "The above copyright notice and this permission notice shall be included in all",
  "copies or substantial portions of the Software.",
  "",
  'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR',
  "IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,",
  "FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE",
  "AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER",
  "LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,",
  "OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE",
  "SOFTWARE.",
  "",
  rule,
  "Rust packages and their declared licences",
  rule,
  ...packages.map((p) => `${p.name} ${p.version}: ${p.license || "see its licence file"}${p.repository ? `  <${p.repository}>` : ""}`),
  "",
];
if (bare.length) {
  out.push(
    rule,
    "Packages that ship no licence file of their own",
    rule,
    "These are used under the licence each declares. The full text of every such",
    "licence appears further down, as shipped by other packages.",
    "",
    ...bare.map((p) => `${p.name}: ${p.license}${p.authors?.length ? `, by ${p.authors.join(", ")}` : ""}`),
    "",
  );
}
const groups = [...texts.values()].sort((a, b) => b.names.size - a.names.size);
for (const g of groups) {
  out.push(rule, "Used by: " + [...g.names].sort().join(", "), rule, g.text, "");
}
out.push(
  rule,
  "Models downloaded while you use the app",
  rule,
  "Speech and speaker models are not part of this app. Potluck downloads them to",
  "your computer when you choose them, and each comes under its publisher's terms.",
  "",
  "Parakeet TDT 0.6B v3 is by NVIDIA, under the Creative Commons Attribution 4.0",
  "licence (https://creativecommons.org/licenses/by/4.0/). Potluck downloads the",
  "ONNX conversion published at",
  "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx; the original is at",
  "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3.",
  "",
);
writeFileSync(join(root, all ? "docs/open-source-licences.txt" : "ui/notices.txt"), out.join("\n"));
console.log(`notices: ${packages.length} packages, ${groups.length} licence texts, ${bare.length} without a file`);
