const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

const state = { meetings: [], selected: null, detail: null, tab: "notes", recording: false, recStart: 0, progress: {}, cfg: null, partials: {}, drafts: {} };

// Each Service choice maps to how the core talks to it. "editable" shows the
// server address box; "local" means no API key is needed.
const SERVICES = {
  stt: {
    local: { provider: "local" },
    // "cloud": Potluck Cloud, offered only when the settings file names its server.
    cloud: { provider: "cloud", cloud: true },
    openai: { provider: "openai", url: "https://api.openai.com/v1" },
    gemini: { provider: "gemini" },
    openrouter: { provider: "chat_audio", url: "https://openrouter.ai/api/v1" },
    groq: { provider: "openai", url: "https://api.groq.com/openai/v1" },
    custom: { provider: "openai", url: "", editable: true, local: true },
  },
  llm: {
    cloud: { provider: "cloud", cloud: true },
    openai: { provider: "openai", url: "https://api.openai.com/v1" },
    anthropic: { provider: "anthropic" },
    gemini: { provider: "gemini" },
    openrouter: { provider: "openai", url: "https://openrouter.ai/api/v1" },
    ollama: { provider: "openai", url: "http://localhost:11434/v1", editable: true, local: true },
    custom: { provider: "openai", url: "", editable: true, local: true },
    // "cli": an assistant installed on this computer, using its own sign-in.
    claude_cli: { provider: "claude_cli", cli: true },
    codex_cli: { provider: "codex_cli", cli: true },
  },
};
// Settings saved before presets existed only have provider + address.
function serviceOf(kind, c) {
  const table = SERVICES[kind];
  const offered = (k) => table[k] && (!table[k].cloud || cloud.now.available);
  if (offered(c.service)) return c.service;
  if (c.provider === "chat_audio") return "openrouter";
  // A service this version no longer offers falls back to the first choice.
  if (c.provider !== "openai") return offered(c.provider) ? c.provider : table.local ? "local" : Object.keys(table).find((k) => table[k].local);
  const hit = Object.keys(table).find((k) => table[k].url && table[k].url === c.base_url);
  return hit || "custom";
}
const STATUS = { recording: "Recording", recorded: "Recorded", transcribing: "Transcribing", summarizing: "Writing notes", done: "", error: "Needs attention" };

function toast(msg, ms = 5000) {
  const t = $("toast");
  t.textContent = String(msg);
  t.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (t.hidden = true), ms);
}
async function call(cmd, args) {
  try { return await invoke(cmd, args); } catch (e) { toast(e); throw e; }
}
const X = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7"/></svg>';
const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
function clock(secs) {
  secs = Math.max(0, Math.floor(secs));
  const h = Math.floor(secs / 3600), m = Math.floor(secs / 60) % 60, s = secs % 60;
  const mm = String(m).padStart(2, "0"), ss = String(s).padStart(2, "0");
  return h ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}
function duration(secs) {
  const m = Math.round(secs / 60);
  if (secs < 60) return `${Math.round(secs)} sec`;
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}
function when(iso) {
  const d = new Date(iso);
  return isNaN(d) ? iso : d.toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
}

// Small Markdown renderer: headings, lists, checkboxes, bold, italic, code.
function inline(s) {
  // A backslash before a mark makes it plain text. Those are set aside until
  // the formatting is done, except inside code, which is shown as written.
  const kept = [];
  s = s.split(/(`[^`]+`)/).map((part, i) => (i % 2 ? part : part.replace(/\\([!-\/:-@\[-`{-~])/g, (_, c) => `\u0001${kept.push(c) - 1}\u0001`))).join("");
  return esc(s)
    .replace(/&amp;(amp|lt|gt|quot|#\d+);/g, "&$1;")
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*\[(\d\d:\d\d:\d\d)\] ([^*]+?):\*\*/g, '<span class="ts">$1</span> <b>$2:</b>')
    .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
    .replace(/(^|[\s(])\*([^*\s][^*]*)\*/g, "$1<i>$2</i>")
    .replace(/~~([^~]+)~~/g, "<s>$1</s>")
    // Links are shown, not followed: a click must not take the window away
    // from the app. The address is in the tooltip.
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, '<span class="lnk" title="$2">$1</span>')
    .replace(/\u0001(\d+)\u0001/g, (_, i) => esc(kept[i]));
}
// Diagrams written as mermaid blocks. The library is large, so it is loaded
// only when a diagram first appears; it ships with the app and fetches
// nothing. Drawn diagrams are kept, since the page is redrawn often.
const diagrams = new Map();
let mermaidReady = null, diagramSeq = 0;
function loadMermaid() {
  return (mermaidReady ||= new Promise((done, failed) => {
    const s = document.createElement("script");
    s.src = "vendor/mermaid.min.js";
    // "strict" keeps scripts and click actions in a diagram from running.
    s.onload = () => { window.mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: "base", themeVariables: {
      // Diagrams sit on a white card in both themes, in the app's browns.
      primaryColor: "#f3e9dd", primaryBorderColor: "#8a6245", primaryTextColor: "#2c1d13",
      secondaryColor: "#e9e3dd", secondaryBorderColor: "#8a6245", secondaryTextColor: "#2c1d13",
      tertiaryColor: "#f9f7f5", tertiaryBorderColor: "#c9a483", tertiaryTextColor: "#2c1d13",
      lineColor: "#5d4432", textColor: "#2c1d13", edgeLabelBackground: "#ffffff",
    } }); done(); };
    s.onerror = () => failed(new Error("the diagram library did not load"));
    document.head.appendChild(s);
  }));
}
// The drawn diagram for a mermaid block, as HTML.
async function diagramHtml(code) {
  if (!diagrams.has(code)) {
    const id = `diagram-${++diagramSeq}`;
    let html;
    try {
      await loadMermaid();
      html = `<div class="diagram">${(await window.mermaid.render(id, code)).svg}</div>`;
    } catch (e) {
      html = `<div class="diagram failed"><pre><code>${esc(code)}</code></pre><p>This diagram could not be drawn: ${esc(String((e && e.message) || e).split("\n")[0])}</p></div>`;
    }
    // A failed drawing can leave its scratch element behind.
    document.getElementById(id)?.remove();
    document.getElementById("d" + id)?.remove();
    diagrams.set(code, html);
  }
  return diagrams.get(code);
}
async function drawDiagrams(box) {
  for (const el of box.querySelectorAll(".diagram.pending")) {
    const code = el.dataset.src;
    await diagramHtml(code);
    // The page may have been redrawn while this was being drawn.
    for (const waiting of document.querySelectorAll(".diagram.pending")) {
      if (waiting.dataset.src === code) waiting.outerHTML = diagrams.get(code);
    }
  }
}
// The same for a diagram inside the notes editor, which owns its element.
async function drawDiagram(code, el) {
  el.innerHTML = `<pre><code>${esc(code)}</code></pre>`;
  if (!code.trim()) return;
  const drawn = document.createElement("div");
  drawn.innerHTML = await diagramHtml(code);
  el.className = drawn.firstElementChild.className;
  el.innerHTML = drawn.firstElementChild.innerHTML;
}
// The cells of one table row: "| a | b |" gives ["a", "b"].
function cells(line) {
  return line.trim().replace(/^\|/, "").replace(/\|$/, "").split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, "|"));
}
const TABLE_RULE = /^\s*\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$/;
function markdown(src) {
  const out = [], lines = src.split("\n");
  let para = [];
  // Open lists, innermost last: how far each is indented and its kind.
  const lists = [];
  const flushPara = () => { if (para.length) { out.push(`<p>${para.join(" ")}</p>`); para = []; } };
  const closeLists = (to = 0) => { while (lists.length > to) out.push(`</${lists.pop().kind}>`); };
  const flush = () => { flushPara(); closeLists(); };
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n].trimEnd();
    let m;
    if (!line.trim()) { flush(); continue; }
    if ((m = line.match(/^\s*(```|~~~)/))) {
      // A fenced block is shown exactly as written, up to the closing fence.
      flush();
      const body = [], kind = line.trim().slice(3).trim().toLowerCase();
      for (n++; n < lines.length && !lines[n].trim().startsWith(m[1]); n++) body.push(lines[n]);
      const code = body.join("\n");
      // A mermaid block is drawn as a diagram; until it is, its text shows.
      if (kind === "mermaid" && code.trim()) out.push(diagrams.get(code) || `<div class="diagram pending" data-src="${esc(code)}"><pre><code>${esc(code)}</code></pre></div>`);
      else out.push(`<pre><code>${esc(code)}</code></pre>`);
    } else if (line.includes("|") && n + 1 < lines.length && lines[n + 1].includes("-") && TABLE_RULE.test(lines[n + 1])) {
      flush();
      const head = cells(line);
      const align = cells(lines[n + 1]).map((c) => (c.startsWith(":") && c.endsWith(":") ? "center" : c.endsWith(":") ? "right" : ""));
      const cell = (tag, text, i) => `<${tag}${align[i] ? ` style="text-align:${align[i]}"` : ""}>${inline(text || "")}</${tag}>`;
      const rows = [];
      for (n += 2; n < lines.length && lines[n].trim() && lines[n].includes("|"); n++) rows.push(cells(lines[n]));
      n--;
      out.push(`<div class="table-wrap"><table><thead><tr>${head.map((c, i) => cell("th", c, i)).join("")}</tr></thead><tbody>${rows.map((r) => `<tr>${head.map((_, i) => cell("td", r[i], i)).join("")}</tr>`).join("")}</tbody></table></div>`);
    } else if ((m = line.match(/^(#{1,4})\s+(.*)$/))) {
      flush();
      out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`);
    } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flush();
      out.push("<hr>");
    } else if ((m = line.match(/^\s*>\s?(.*)$/))) {
      flush();
      const quote = [m[1]];
      for (; n + 1 < lines.length && (m = lines[n + 1].match(/^\s*>\s?(.*)$/)); n++) quote.push(m[1]);
      out.push(`<blockquote>${markdown(quote.join("\n"))}</blockquote>`);
    } else if ((m = line.match(/^(\s*)(?:[-*+]|(\d+)[.)])\s+(.*)$/))) {
      flushPara();
      const indent = m[1].replace(/\t/g, "    ").length, kind = m[2] ? "ol" : "ul";
      // Deeper than the open list starts a nested one; shallower closes back to it.
      while (lists.length && lists[lists.length - 1].indent > indent) out.push(`</${lists.pop().kind}>`);
      const top = lists[lists.length - 1];
      if (!top || top.indent < indent) { lists.push({ indent, kind }); out.push(`<${kind}>`); }
      else if (top.kind !== kind) { out.push(`</${lists.pop().kind}>`); lists.push({ indent, kind }); out.push(`<${kind}>`); }
      const box = m[3].match(/^\[([ xX])\]\s+(.*)$/);
      out.push(box ? `<li${box[1] === " " ? "" : ' class="ticked"'}><input type="checkbox" disabled ${box[1] === " " ? "" : "checked"}> ${inline(box[2])}</li>` : `<li>${inline(m[3])}</li>`);
    } else { closeLists(); para.push(inline(line.trim())); }
  }
  flush();
  return out.join("\n");
}

function view(name) {
  $("empty").hidden = name !== "empty";
  $("import").hidden = name !== "import";
  $("import-btn").classList.toggle("on", name === "import");
  $("detail").hidden = name !== "detail";
  if (name !== "detail") $("audio").pause();
  $("settings").hidden = name !== "settings";
}

const TRASH = '<svg viewBox="0 0 20 20" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.8 5.6h12.4M8 5.4V4.2a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.2M5.4 5.8l.7 9.6a1.6 1.6 0 0 0 1.6 1.5h4.6a1.6 1.6 0 0 0 1.6-1.5l.7-9.6M8.4 8.8v5M11.6 8.8v5"/></svg>';
// Deleting takes two clicks on the same control within a few seconds.
async function deleteMeeting(id, from) {
  const key = from === "list" ? id : "detail:" + id;
  if (state.armed !== key) {
    state.armed = key;
    clearTimeout(state.armTimer);
    state.armTimer = setTimeout(() => { state.armed = null; refreshList(); resetDelete(); }, 4000);
    if (from === "list") { resetDelete(); refreshList(); }
    else { $("delete-label").textContent = "Delete recording and notes?"; $("delete").classList.add("armed"); refreshList(); }
    return;
  }
  state.armed = null;
  clearTimeout(state.armTimer);
  try { await call("delete_meeting", { id }); } catch {}
  if (state.selected === id) { state.selected = null; state.detail = null; view("empty"); }
  resetDelete();
  refreshList();
}

const busyNow = (status) => status === "transcribing" || status === "summarizing";
// The list has two tabs, recordings and notes written by hand (state.kind:
// "rec" or "note"), and within a tab a tag filter (state.filter: "all",
// "untagged", or "tag:<name in small letters>").
try { state.filter = localStorage.getItem("list-filter") || "all"; state.kind = localStorage.getItem("list-kind") === "note" ? "note" : "rec"; } catch { state.filter = "all"; state.kind = "rec"; }
if (state.filter.startsWith("kind:")) state.filter = "all";
const inKind = (m) => !!m.note === (state.kind === "note");
function setKind(kind) {
  state.kind = kind;
  try { localStorage.setItem("list-kind", kind); } catch {}
  refreshList();
}
$("kinds").onclick = (e) => { const b = e.target.closest("[data-kind]"); if (b) setKind(b.dataset.kind); };
const sameTag = (a, b) => a.toLowerCase() === b.toLowerCase();
// Every tag in use, most used first, counted over the given recordings.
function tagCounts(among = state.meetings) {
  const counts = [];
  for (const t of state.meetings.flatMap((m) => m.tags || [])) if (!counts.some((c) => sameTag(c.tag, t))) counts.push({ tag: t, n: 0 });
  for (const t of among.flatMap((m) => m.tags || [])) counts.find((c) => sameTag(c.tag, t)).n++;
  return counts.sort((a, b) => b.n - a.n || a.tag.localeCompare(b.tag));
}
// The tags a filter asks for, in small letters. Several are kept in one
// string with a bar between them: "tag:ian|support".
const filterTags = (f = state.filter) => (f.startsWith("tag:") ? f.slice(4).split("|").filter(Boolean) : []);
const tagFilter = (tags) => (tags.length ? "tag:" + tags.join("|") : "all");
function inFilter(m, f = state.filter) {
  if (f === "untagged") return !(m.tags || []).length;
  // With several tags chosen, an item has to carry every one of them.
  const have = (m.tags || []).map((t) => t.toLowerCase());
  return filterTags(f).every((t) => have.includes(t));
}
function setFilter(f) {
  state.filter = f;
  try { localStorage.setItem("list-filter", f); } catch {}
  refreshList();
}
// The chosen tags as they are written, e.g. ["IAN", "Support"].
const filterNames = (f = state.filter) => filterTags(f).map((t) => (tagCounts().find((c) => c.tag.toLowerCase() === t) || { tag: t }).tag);
function filterName(f = state.filter, short = false) {
  const names = filterNames(f);
  if (names.length) return short && names.length > 1 ? `${names[0]} +${names.length - 1}` : names.join(" + ");
  return f === "untagged" ? "Untagged" : "All tags";
}
const CARET = '<svg viewBox="0 0 12 12" width="10" height="10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 4.5 6 8l3.5-3.5"/></svg>';
const PENCIL = '<svg viewBox="0 0 20 20" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13.5 3.5l3 3L7 16l-3.6.6L4 13l9.5-9.5Z"/></svg>';
function renderFilterMenu() {
  const all = state.meetings.filter(inKind), tags = tagCounts(all).filter((c) => c.n);
  const row = (f, label, n) => `<button data-f="${esc(f)}" class="${state.filter === f ? "on" : ""}">${esc(label)}<i>${n}</i></button>`;
  const chosen = filterTags();
  let html = row("all", "All tags", all.length);
  for (const { tag } of tags) {
    // Each tag can be ticked beside the others. Its number is how many
    // items the list would show with it among the chosen ones.
    const low = tag.toLowerCase(), on = chosen.includes(low);
    const n = all.filter((m) => inFilter(m, tagFilter(on ? chosen : [...chosen, low]))).length;
    html += state.tagEdit && sameTag(state.tagEdit, tag)
      ? `<input id="tag-rename" value="${esc(tag)}" maxlength="40" aria-label="New name for the tag ${esc(tag)}"><small class="wrap">Press Enter to rename it on every recording. Clear the name to remove the tag from them all.</small>`
      : `<span class="tag-row"><button data-tag="${esc(low)}" role="menuitemcheckbox" aria-checked="${on}" class="${on ? "on" : ""}${n ? "" : " none-left"}">${esc(tag)}<i>${n}</i></button><button class="edit" data-edit="${esc(tag)}" title="Rename or remove this tag" aria-label="Rename or remove the tag ${esc(tag)}">${PENCIL}</button></span>`;
  }

  html += row("untagged", "Untagged", all.filter((m) => !(m.tags || []).length).length);
  if (tags.length > 1) html += `<small class="wrap">Tick several tags to see what carries all of them.</small>`;
  if (!tags.length) html += `<small class="wrap">Open a ${state.kind === "note" ? "note" : "recording"} and press <b>+ Tag</b> under its title to file it.</small>`;
  $("filter-menu").innerHTML = html;
  const input = $("tag-rename");
  if (input) { input.focus(); input.select(); }
}
$("filter").onclick = (e) => {
  e.stopPropagation();
  closeRowMenu();
  state.tagEdit = null;
  $("filter-menu").hidden = !$("filter-menu").hidden;
  if (!$("filter-menu").hidden) renderFilterMenu();
};
$("filter-menu").addEventListener("click", (e) => {
  e.stopPropagation();
  const edit = e.target.closest("[data-edit]"), pick = e.target.closest("[data-f]"), tag = e.target.closest("[data-tag]");
  if (edit) { state.tagEdit = edit.dataset.edit; renderFilterMenu(); }
  else if (pick) { $("filter-menu").hidden = true; setFilter(pick.dataset.f); }
  else if (tag) {
    // The menu stays open, so that more tags can be ticked or unticked.
    const now = filterTags(), t = tag.dataset.tag;
    setFilter(tagFilter(now.includes(t) ? now.filter((x) => x !== t) : [...now, t]));
    renderFilterMenu();
  }
});
$("filter-menu").addEventListener("keydown", async (e) => {
  if (e.key === "Escape") { e.stopPropagation(); if (state.tagEdit) { state.tagEdit = null; renderFilterMenu(); } else $("filter-menu").hidden = true; return; }
  if (e.key !== "Enter" || e.target.id !== "tag-rename") return;
  const from = state.tagEdit, to = e.target.value.trim();
  state.tagEdit = null;
  if (to !== from) {
    try { await call("rename_tag", { from, to }); } catch { return; }
    // The list keeps following the tag under its new name; a removed tag has nothing to follow.
    if (filterTags().length) state.filter = tagFilter([...new Set(filterTags().map((t) => (t === from.toLowerCase() ? to.toLowerCase() : t)).filter(Boolean))]);
    try { localStorage.setItem("list-filter", state.filter); } catch {}
    await refreshList();
    if (state.selected) await loadDetail();
  }
  renderFilterMenu();
});

async function refreshList() {
  state.meetings = await invoke("list_meetings");
  // A tag that no recording has any more cannot be shown.
  if (filterTags().length) {
    const known = new Set(state.meetings.flatMap((m) => m.tags || []).map((t) => t.toLowerCase()));
    state.filter = tagFilter(filterTags().filter((t) => known.has(t)));
  }
  $("filter").innerHTML = `<span>${esc(filterName(state.filter, true))}</span>${CARET}`;
  $("filter").title = filterTags().length > 1 ? `Showing what is tagged ${filterName()}` : "Show only what is filed under a tag";
  $("filter").classList.toggle("set", state.filter !== "all");
  for (const b of $("kinds").children) { const on = b.dataset.kind === state.kind; b.classList.toggle("active", on); b.setAttribute("aria-selected", on); }
  const ul = $("list");
  ul.innerHTML = "";
  // What is being recorded or processed is always listed, whatever tag is shown.
  const mine = state.meetings.filter(inKind);
  const shown = mine.filter((m) => inFilter(m) || ["recording", "transcribing", "summarizing"].includes(m.status));
  if (!mine.length) ul.innerHTML = `<div class="none">${state.kind === "note" ? "No notes yet. Press the New note button above to write one." : "Nothing recorded yet."}</div>`;
  else if (!shown.length) ul.innerHTML = `<div class="none">No ${state.kind === "note" ? "notes" : "recordings"} under ${esc(filterName())}. Choose <b>All tags</b> above to see them all.</div>`;
  for (const m of shown) {
    const li = document.createElement("li");
    if (m.id === state.selected) li.className = "sel";
    const paused = m.status === "recording" && state.paused;
    // Work Potluck Cloud refused for an empty wallet is waiting, not broken.
    const waiting = m.status === "error" && !!m.needs_funds;
    const status = paused ? "Paused" : waiting ? "Waiting for money" : STATUS[m.status] || "";
    li.innerHTML = `<div class="name">${esc(m.title)}</div><div class="meta"><span>${esc(when(m.started_at))}</span>${
      m.status === "recording" ? "" : `<span>· ${m.note ? "Note" : duration(m.duration_secs)}</span>`}${status ? `<span class="st ${m.status}${paused ? " paused" : ""}${waiting ? " waiting" : ""}">${
      m.status === "recording" ? '<i class="rec-dot"></i>' : busyNow(m.status) ? '<i class="spin"></i>' : "· "}${status}</span>` : ""}</div>${
      (m.tags || []).length ? `<div class="tgs">${m.tags.map((t) => `<span>${esc(t)}</span>`).join("")}</div>` : ""}`;
    if (!["recording", "transcribing", "summarizing"].includes(m.status)) {
      const del = document.createElement("button");
      const armed = state.armed === m.id;
      del.className = "row-del" + (armed ? " armed" : "");
      del.title = "Delete this recording";
      del.innerHTML = armed ? "Delete?" : TRASH;
      del.onclick = (e) => { e.stopPropagation(); deleteMeeting(m.id, "list"); };
      li.appendChild(del);
    }
    li.dataset.id = m.id;
    li.onclick = () => select(m.id);
    ul.appendChild(li);
  }
}

// Search. A dialog, opened with Cmd+K (Ctrl+K on Windows), looks for the
// words typed in every title, tag, note and transcript. The arrow keys move
// through what was found, and Enter opens it at that place.
state.search = { q: "", terms: [], hits: [], seq: 0, opts: [], on: 0 };
$("find-open").title = `Search titles, tags, notes and transcripts (${/Mac|iPhone|iPad/.test(navigator.platform) ? "Cmd+K" : "Ctrl+K"})`;
const marked = (parts) => parts.map((p) => (p.hit ? `<mark>${esc(p.text)}</mark>` : esc(p.text))).join("");
function renderFinder() {
  const s = state.search, box = $("find-list");
  s.opts = [];
  const opt = (o, cls, html) => `<button class="opt ${cls}" role="option" data-i="${s.opts.push(o) - 1}">${html}</button>`;
  const about = (m, extra = "") => `<span class="meta">${esc(when(m.started_at))} · ${m.note ? "Note" : "Recording"}${extra}${(m.tags || []).map((t) => ` · ${esc(t)}`).join("")}</span>`;
  let html = "";
  if (!s.q) {
    // Before anything is typed, the latest recordings and notes are offered.
    const recent = state.meetings.slice(0, 7);
    html = `<p class="finder-note">Type to search titles, tags, notes and transcripts. Put words in quotes to find them side by side.</p>` +
      (recent.length ? `<small>Latest</small>` + recent.map((m) => opt({ id: m.id }, "head", `<b>${esc(m.title)}</b>${about(m)}`)).join("") : "");
  } else if (!s.hits.length) {
    html = `<p class="finder-note">Nothing found for <b>${esc(s.q)}</b>. Every word has to be in a title, a tag, the notes or the transcript.</p>`;
  }
  for (const h of s.q ? s.hits : []) {
    const m = h.meta, first = h.excerpts[0];
    html += opt({ id: m.id, at: first }, "head", `<b>${marked(h.title)}</b>${about(m, h.count ? ` · ${h.count} ${h.count === 1 ? "match" : "matches"}` : "")}`) +
      h.excerpts.map((x) => opt({ id: m.id, at: x }, "ex", `<small>${x.place === "notes" ? "Notes" : "Transcript"}${x.at ? " · " + esc(x.at) : ""}</small><span>${marked(x.parts)}</span>`)).join("");
  }
  box.innerHTML = html;
  box.scrollTop = 0;
  $("find-count").textContent = s.q && s.hits.length ? `${s.hits.length} found` : "";
  moveFinder(0, true);
}
// Marks one result as the one Enter will open.
function moveFinder(to, quiet) {
  const s = state.search, all = $("find-list").querySelectorAll(".opt");
  if (!all.length) return;
  s.on = (to + all.length) % all.length;
  all.forEach((b, i) => { b.classList.toggle("on", i === s.on); b.setAttribute("aria-selected", i === s.on); });
  if (!quiet) all[s.on].scrollIntoView({ block: "nearest" });
}
async function chooseFinder(i) {
  const s = state.search, o = s.opts[i];
  if (!o) return;
  closeFinder();
  // The words are marked in what is opened, until it is clicked or typed in.
  dropMarks();
  if (s.q) state.found = { id: o.id, terms: s.terms };
  if (o.at) {
    state.tab = o.at.place;
    state.jump = { id: o.id, place: o.at.place, n: o.at.n, total: o.at.total };
  }
  await select(o.id);
}
async function runSearch() {
  const s = state.search, q = $("find").value.trim(), seq = ++s.seq;
  if (!q) { Object.assign(s, { q: "", terms: [], hits: [] }); renderFinder(); return; }
  let found;
  try { found = await invoke("search", { query: q }); } catch (e) { toast(String(e)); return; }
  // An answer to something typed earlier is out of date.
  if (seq !== s.seq) return;
  Object.assign(s, { q, terms: found.terms, hits: found.hits });
  renderFinder();
}
function openFinder() {
  if (!$("setup").hidden || !$("update").hidden) return;
  $("finder").hidden = false;
  $("find").focus();
  $("find").select();
  // The folder may have changed since the last search.
  if (state.search.q) runSearch(); else renderFinder();
}
function closeFinder() {
  clearTimeout(state.findTimer);
  $("finder").hidden = true;
}
$("find-open").onclick = openFinder;
$("find").addEventListener("input", () => { clearTimeout(state.findTimer); state.findTimer = setTimeout(runSearch, 140); });
$("find").addEventListener("keydown", (e) => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (step) { e.preventDefault(); moveFinder(state.search.on + step); }
  if (e.key === "Enter") {
    e.preventDefault();
    // What was typed last is searched for before anything is opened.
    if (state.search.q !== $("find").value.trim()) { clearTimeout(state.findTimer); runSearch().then(() => state.search.hits.length && chooseFinder(0)); }
    else chooseFinder(state.search.on);
  }
  if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeFinder(); }
});
$("find-list").addEventListener("mousemove", (e) => { const b = e.target.closest(".opt"); if (b && +b.dataset.i !== state.search.on) moveFinder(+b.dataset.i, true); });
$("find-list").addEventListener("click", (e) => { const b = e.target.closest(".opt"); if (b) chooseFinder(+b.dataset.i); });
$("finder").addEventListener("mousedown", (e) => { if (e.target === $("finder")) closeFinder(); });
document.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && ["k", "f"].includes(e.key.toLowerCase())) {
    e.preventDefault();
    if (!$("finder").hidden && e.key.toLowerCase() === "k") closeFinder(); else openFinder();
  }
  // Esc takes the marks off what a search opened.
  if (e.key === "Escape" && $("finder").hidden) dropMarks();
});
// So does a click or a key in the text itself: the marks have shown the place.
for (const kind of ["mousedown", "keydown"]) {
  for (const id of ["content", "editor"]) $(id).addEventListener(kind, (e) => { if (!e.metaKey && !e.ctrlKey) dropMarks(); });
}
function dropMarks() {
  state.found = state.foundNow = state.jump = null;
  cancelAnimationFrame(state.markFrame);
  if (PAINT) { CSS.highlights.delete("found"); CSS.highlights.delete("found-now"); }
}
// Marks the words searched for in what is open, and moves to the place that
// was clicked in the list. Nothing in the text is changed: the marks are
// drawn over it, so the notes stay as they are for editing.
const PAINT = !!(window.CSS && CSS.highlights && window.Highlight);
const LETTER = /[\p{L}\p{N}]/u;
function markFound() {
  if (PAINT) { CSS.highlights.delete("found"); CSS.highlights.delete("found-now"); }
  const terms = state.found && state.found.id === state.selected ? state.found.terms : [];
  if (!terms.length || !state.detail || $("detail").hidden) return;
  const box = $("notes-pane").hidden ? $("content") : $("editor");
  const ranges = [], walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  for (let node; (node = walker.nextNode());) {
    const text = node.data, low = text.toLowerCase();
    if (low.length !== text.length) continue;
    const found = [];
    for (const t of terms) {
      for (let i = low.indexOf(t); i >= 0; i = low.indexOf(t, i + t.length)) {
        let end = i + t.length;
        while (end < text.length && LETTER.test(text[end])) end++;
        found.push([i, end]);
      }
    }
    found.sort((a, b) => a[0] - b[0]);
    let last = -1;
    for (const [from, to] of found) {
      if (from < last) continue;
      const r = new Range();
      r.setStart(node, from);
      r.setEnd(node, to);
      ranges.push(r);
      last = to;
    }
  }
  if (!ranges.length) return;
  const j = state.jump, here = `${state.selected}:${state.tab}`;
  if (j && j.id === state.selected && j.place === state.tab) {
    state.jump = null;
    // What is drawn can hold a few more or fewer places than the file does.
    const i = ranges.length === j.total ? j.n : Math.round((j.n / Math.max(1, j.total - 1)) * (ranges.length - 1));
    state.foundNow = { here, i: Math.min(i, ranges.length - 1) };
    const r = ranges[state.foundNow.i].getBoundingClientRect(), b = box.getBoundingClientRect();
    box.scrollTop += r.top - b.top - box.clientHeight / 3;
  }
  if (!PAINT) return;
  CSS.highlights.set("found", new Highlight(...ranges));
  const now = state.foundNow && state.foundNow.here === here && ranges[state.foundNow.i];
  if (now) { const h = new Highlight(now); h.priority = 1; CSS.highlights.set("found-now", h); }
}
function markSoon() {
  cancelAnimationFrame(state.markFrame);
  state.markFrame = requestAnimationFrame(markFound);
}

async function select(id) {
  if (id !== state.selected) await saveNotes();
  if (state.found && state.found.id !== id) dropMarks();
  state.selected = id;
  // The list turns to the tab that holds what is opened.
  const opened = state.meetings.find((m) => m.id === id);
  if (opened && !inKind(opened)) { state.kind = opened.note ? "note" : "rec"; try { localStorage.setItem("list-kind", state.kind); } catch {} }
  resetDelete();
  await loadDetail();
  view("detail");
  refreshList();
}

// Closes what is open, back to the empty window. Nothing is deleted, and a
// recording that is running carries on.
$("close-detail").onclick = async () => {
  await saveNotes();
  dropMarks();
  state.selected = null;
  state.detail = null;
  view("empty");
  refreshList();
};

async function loadDetail() {
  if (!state.selected) return;
  try { state.detail = await invoke("get_meeting", { id: state.selected }); }
  catch { state.selected = null; state.detail = null; view("empty"); return; }
  // What is being typed is newer than what is on disk.
  if (shown.id === state.selected && (state.unsaved || state.saving)) state.detail.notes = shown.text;
  if (state.liveId === state.selected && state.detail.meta.status === "done" && state.detail.notes.trim()) {
    state.tab = "notes";
    state.liveId = null;
  }
  renderDetail();
}

function renderDetail() {
  const d = state.detail;
  if (!d) return;
  const m = d.meta;
  // A note typed by hand has no transcript to show or rewrite from.
  if (m.note) state.tab = "notes";
  $("delete").title = m.note ? "Delete this note" : "Delete this recording";
  $("tabs").hidden = !!m.note;
  if (document.activeElement !== $("title")) $("title").value = m.title;
  // A language chosen for this recording alone is named beside its length.
  const spoken = m.language ? " · " + languageCodes(m.language).map(languageName).join(", ") : "";
  const busy = ["recording", "transcribing", "summarizing"].includes(m.status);
  // A note, or a recording brought in as a file, can be given the date it
  // really took place; what was recorded here cannot.
  const movable = !busy && (m.note || m.imported || !(m.tracks || []).length) && !(m.sessions || []).length && !(m.pauses || []).length;
  const rest = `${m.status === "recording" ? "" : " · " + (m.note ? "Note" : duration(m.duration_secs))}${spoken}`;
  if (state.dating !== m.id || !movable) {
    state.dating = null;
    $("sub").innerHTML = movable
      ? `<button id="when" class="link when" title="Change the date and time">${esc(when(m.started_at))}${PENCIL}</button>${esc(rest)}`
      : esc(when(m.started_at) + rest);
  }
  renderTags(m);
  renderUsage(m);
  loadUsage(m);
  const notes = [];
  if (m.status === "recording" && state.paused) notes.push('<div class="note warn">Recording paused. Nothing is being recorded until you press <b>Resume</b>.</div>');
  else if (m.status === "recording") notes.push(`<div class="note">Recording in progress.${state.cfg && state.cfg.live_transcribe ? (state.cfg.live_fast ? " Words appear below as they are spoken." : " The transcript below updates about every 30 seconds.") : ""}</div>`);
  if (m.status === "transcribing" || m.status === "summarizing") {
    const p = state.progress[m.id];
    const label = p && p.stage === m.status ? p.detail : m.status === "transcribing" && d.transcript.trim() ? "Finishing the transcript" : STATUS[m.status];
    const pct = p && p.stage === m.status ? Math.round(p.pct * 100) : 0;
    // A step whose length cannot be known has a moving bar and no number.
    notes.push(pct < 0
      ? `<div class="note">${esc(label)}…<div class="progress busy"><i></i></div></div>`
      : `<div class="note">${esc(label)}${pct ? ` · ${pct}%` : ""}<div class="progress"><i style="width:${pct}%"></i></div></div>`);
  }
  if (m.status === "recorded") notes.push('<div class="note">Recorded, not processed yet. Press <b>Transcribe again</b> to transcribe and write notes.</div>');
  // Work refused for an empty wallet carries on by itself once money is added.
  if (m.error && m.needs_funds) {
    const step = m.needs_funds === "notes" ? "notes" : "stt";
    // Trying again from here does only the step that is waiting, so a
    // transcript that is already paid for is not paid for again.
    const again = m.needs_funds === "notes" ? "Write the notes" : "Transcribe now";
    notes.push(`<div class="note warn"><b>Waiting for money.</b> ${esc(m.error)} The recording is kept. It carries on by itself when you add money here; or choose another service, then press <b>${again}</b>.<div class="row-buttons">${
      cloud.now.available ? '<button type="button" class="primary" data-add-money>Add money</button>' : ""}<button type="button" data-other-service="${step}">Use another service</button><button type="button" data-try-again="${step}">${again}</button></div></div>`);
  } else if (m.error) notes.push(`<div class="note err">${esc(m.error)}</div>`);
  // Older versions could save the same warning several times.
  for (const w of new Set(m.warnings || [])) notes.push(`<div class="note warn closable"><span>${esc(w)}</span><button class="close" data-warning="${esc(w)}" title="Dismiss" aria-label="Dismiss">${X}</button></div>`);
  $("banner").innerHTML = notes.join("");
  for (const id of ["renotes", "retranscribe", "delete"]) $(id).disabled = busy;
  // Only a recording with audio of its own can be added to.
  $("continue").hidden = !(m.tracks || []).length;
  $("continue").disabled = busy || state.recording;
  $("renotes").disabled = busy || !d.transcript.trim();
  // Each tab shows only the action that belongs to it.
  $("renotes").hidden = state.tab !== "notes" || !!m.note;
  $("export").disabled = !(state.tab === "notes" ? d.notes : d.transcript).trim();
  $("retranscribe-wrap").hidden = state.tab !== "transcript";
  document.querySelectorAll(".tab").forEach((t) => t.classList.toggle("active", t.dataset.tab === state.tab));
  // Notes being written are shown as they arrive, in place of the old ones.
  const draft = m.status === "summarizing" && state.drafts[m.id] || "";
  const text = state.tab === "notes" ? draft || d.notes : d.transcript;
  $("copy").disabled = !text.trim();
  // Finished notes are edited in place; the page below is what gets printed.
  const blank = state.tab === "notes" ? (state.cfg && state.cfg.write_notes === false && d.transcript.trim() ? "Notes are turned off in Settings. Press Rewrite notes to write them for this recording." : "No notes yet.") : m.status === "recording" ? "Listening… text appears as someone speaks." : "No transcript yet.";
  const editing = state.tab === "notes" && !busy;
  $("notes-pane").hidden = !editing;
  $("content").hidden = editing;
  if (!editing || state.selected !== shown.id) $("save-state").textContent = state.unsaved && editing ? "Saving…" : "";
  if (editing) {
    state.blank = m.note ? "Write your note here." : `${blank} Click here to write your own.`;
    const ed = notesEditor();
    if (shown.id !== m.id || shown.text !== d.notes) {
      const other = shown.id !== m.id;
      shown = { id: m.id, text: d.notes };
      // Another recording opens at its top, with no cursor in it.
      if (other) ed.blur();
      ed.set(d.notes);
      if (other) $("editor").scrollTop = 0;
    }
  }
  const box = $("content");
  const atEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 80;
  let html = text.trim() ? markdown(text) : "";
  // Speaker names in a finished transcript can be clicked to rename them.
  if (state.tab === "transcript" && !busy) {
    html = html.replace(/(<span class="ts">[^<]*<\/span> <b>)([^<]+?):<\/b>/g, '$1<span class="who" title="Click to rename this speaker">$2</span>:</b>');
  }
  if (state.tab === "transcript" && m.status === "recording" && state.partials.id === m.id) {
    for (const [who, words] of Object.entries(state.partials.text)) {
      if (words) html += `<p class="partial"><b>${esc(who)}:</b> ${esc(words)}</p>`;
    }
  }
  box.innerHTML = html || `<p class="muted">${blank}</p>`;
  // Notes that open with their own heading are exported under it alone.
  $("print-what").textContent = state.tab === "notes" ? "Notes" : "Transcript";
  $("detail").classList.toggle("own-title", state.tab === "notes" && /^\s*<h1[\s>]/.test(html));
  showPlayer(d, box);
  // A diagram is drawn once its text is complete.
  if (!(draft && state.tab === "notes")) drawDiagrams(box);
  if ((state.tab === "transcript" && m.status === "recording" || state.tab === "notes" && draft) && atEnd) box.scrollTop = box.scrollHeight;
  markSoon();
}

// Changing the date: the date under the title turns into a date-and-time
// box. Enter or clicking away keeps the change, Esc leaves it as it was.
$("sub").addEventListener("click", (e) => {
  const m = state.detail && state.detail.meta;
  if (!m || !e.target.closest("#when")) return;
  state.dating = m.id;
  $("sub").innerHTML = `<input id="when-box" type="datetime-local" aria-label="Date and time" value="${esc(m.started_at.slice(0, 16))}">`;
  const box = $("when-box");
  box.focus();
  let done = false;
  const finish = async (keep) => {
    if (done) return;
    done = true;
    state.dating = null;
    const id = m.id, value = box.value;
    if (keep && value && value !== m.started_at.slice(0, 16)) {
      try { await call("set_started", { id, when: value }); } catch {}
      await refreshList();
    }
    if (state.selected === id) await loadDetail(); else renderDetail();
  };
  box.addEventListener("keydown", (k) => {
    if (k.key === "Enter") { k.preventDefault(); finish(true); }
    if (k.key === "Escape") { k.preventDefault(); k.stopPropagation(); finish(false); }
  });
  box.addEventListener("blur", () => finish(true));
});

// The tags under the title. Drawn again only when they change, so that a
// name being typed is not lost to an unrelated update.
function renderTags(m) {
  const box = $("tags"), tags = m.tags || [], adding = state.tagging === m.id;
  const key = JSON.stringify([m.id, tags, adding]);
  if (box.dataset.key === key) return;
  box.dataset.key = key;
  let html = tags.map((t) => `<span class="tag">${esc(t)}<button data-untag="${esc(t)}" title="Remove this tag" aria-label="Remove the tag ${esc(t)}">${X}</button></span>`).join("");
  if (adding) {
    const offer = tagCounts().map((c) => c.tag).filter((t) => !tags.some((have) => sameTag(have, t))).slice(0, 6);
    html += `<input id="tag-input" placeholder="Tag name" maxlength="40" aria-label="New tag">` + offer.map((t) => `<button class="tag offer" data-tag="${esc(t)}" title="Add this tag">${esc(t)}</button>`).join("");
  } else {
    html += `<button id="add-tag" class="link add-tag" title="File this under a tag, to find it with the filter above the list">+ Tag</button>`;
  }
  box.innerHTML = html;
  if (adding) $("tag-input").focus();
}
// Sets the tags of the open recording, or of the one named.
async function setTags(tags, id = state.selected) {
  let kept;
  try { kept = await call("set_tags", { id, tags }); } catch { return; }
  const open = state.detail && state.detail.meta;
  if (open && open.id === id) { open.tags = kept; renderTags(open); }
  await refreshList();
}

// What is started while the list shows one tag is filed under that tag, so
// that it appears in the list being looked at.
async function tagNew(id) {
  if (filterTags().length) await setTags(filterNames(), id);
}
const tagged = new Set();

// Right-clicking a row files it under tags without opening it. The menu
// stays up while tags are ticked, so several can be set in one go.
function renderRowMenu() {
  const m = state.meetings.find((m) => m.id === state.rowMenu), menu = $("row-menu");
  // A change that takes the row out of the list being shown ends the menu:
  // it would otherwise hang over a row that is no longer there.
  if (!m || !document.querySelector(`#list li[data-id="${CSS.escape(m.id)}"]`)) { closeRowMenu(); return; }
  const has = (t) => (m.tags || []).some((have) => sameTag(have, t));
  const tags = tagCounts().map((c) => c.tag);
  menu.innerHTML = `<small>Tags</small>` + tags.map((t) => `<button role="menuitemcheckbox" aria-checked="${has(t)}" data-toggle="${esc(t)}" class="${has(t) ? "on" : ""}">${esc(t)}</button>`).join("") +
    `<input id="row-tag" placeholder="${tags.length ? "New tag" : "Tag name"}" maxlength="40" aria-label="New tag">`;
}
function openRowMenu(id, x, y) {
  state.rowMenu = id;
  const menu = $("row-menu");
  renderRowMenu();
  menu.hidden = false;
  // Kept inside the window, wherever the click was.
  menu.style.left = Math.max(8, Math.min(x, innerWidth - menu.offsetWidth - 8)) + "px";
  menu.style.top = Math.max(8, Math.min(y, innerHeight - menu.offsetHeight - 8)) + "px";
}
// Placed on the page itself, so the sidebar's edge cannot cut it off.
document.body.appendChild($("row-menu"));
const closeRowMenu = () => { $("row-menu").hidden = true; $("row-menu").innerHTML = ""; state.rowMenu = null; };
// The web view's own menu offers only "Reload", which loses what is open.
// Text boxes, the notes and selected text keep theirs, for copy and paste.
document.addEventListener("contextmenu", (e) => {
  const row = e.target.closest("#list li[data-id]");
  if (row) { e.preventDefault(); $("filter-menu").hidden = true; openRowMenu(row.dataset.id, e.clientX, e.clientY); return; }
  closeRowMenu();
  if (!e.target.closest('input, textarea, [contenteditable="true"]') && !String(getSelection()).trim()) e.preventDefault();
});
$("row-menu").addEventListener("click", async (e) => {
  e.stopPropagation();
  const b = e.target.closest("[data-toggle]"), m = state.meetings.find((m) => m.id === state.rowMenu);
  if (!b || !m) return;
  const t = b.dataset.toggle, tags = m.tags || [];
  await setTags(tags.some((have) => sameTag(have, t)) ? tags.filter((have) => !sameTag(have, t)) : [...tags, t], m.id);
  renderRowMenu();
});
$("row-menu").addEventListener("keydown", async (e) => {
  if (e.key === "Escape") { closeRowMenu(); return; }
  if (e.key !== "Enter" || e.target.id !== "row-tag") return;
  const m = state.meetings.find((m) => m.id === state.rowMenu), typed = typedTags(e.target);
  if (!m || !typed.length) { closeRowMenu(); return; }
  await setTags([...(m.tags || []), ...typed], m.id);
  renderRowMenu();
  if ($("row-tag")) $("row-tag").focus();
});
$("list").addEventListener("scroll", closeRowMenu);
window.addEventListener("blur", closeRowMenu);
window.addEventListener("resize", closeRowMenu);

// Reads the recordings folder again: for files changed outside the app, such
// as by an AI assistant. What is open stays open.
$("reload").onclick = async () => {
  const b = $("reload");
  b.classList.add("turning");
  setTimeout(() => b.classList.remove("turning"), 600);
  await refreshList();
  if (state.selected && !$("detail").hidden) await loadDetail();
};
// Cmd+R, or Ctrl+R on Windows, refreshes the list in place of reloading the
// whole window, which would close what is open.
document.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "r") { e.preventDefault(); $("reload").click(); }
});
// Several tags can be typed at once, with commas between them.
const typedTags = (input) => input.value.split(",").map((t) => t.trim()).filter(Boolean);
$("tags").addEventListener("mousedown", (e) => { if (e.target.closest("[data-tag]")) e.preventDefault(); });
$("tags").addEventListener("click", (e) => {
  const m = state.detail && state.detail.meta;
  if (!m) return;
  const off = e.target.closest("[data-untag]"), offer = e.target.closest("[data-tag]");
  if (off) setTags((m.tags || []).filter((t) => t !== off.dataset.untag));
  else if (offer) setTags([...(m.tags || []), offer.dataset.tag]);
  else if (e.target.closest("#add-tag")) { state.tagging = m.id; renderTags(m); }
});
$("tags").addEventListener("keydown", (e) => {
  if (e.target.id !== "tag-input") return;
  const m = state.detail.meta, typed = typedTags(e.target);
  if (e.key === "Escape" || e.key === "Enter" && !typed.length) { state.tagging = null; renderTags(m); }
  else if (e.key === "Enter") { e.target.value = ""; setTags([...(m.tags || []), ...typed]); }
});
$("tags").addEventListener("focusout", (e) => {
  if (e.target.id !== "tag-input") return;
  const m = state.detail && state.detail.meta, typed = typedTags(e.target);
  state.tagging = null;
  if (m && typed.length) setTags([...(m.tags || []), ...typed]); else if (m) renderTags(m);
});

// Notes are edited in place, like a document, and saved as they change. The
// editor reads and writes Markdown, which is what the notes file holds.
let editor = null;
// The recording whose notes the editor holds, and their text.
let shown = { id: null, text: null };
function notesEditor() {
  return (editor ||= window.PotluckEditor.create({
    element: $("editor"),
    placeholder: () => state.blank || "",
    onChange: notesChanged,
    onState: () => { for (const b of $("fmt").querySelectorAll("button")) b.classList.toggle("on", !!editor && editor.focused() && editor.active(b.dataset.cmd)); },
    draw: drawDiagram,
  }));
}
function notesChanged(text) {
  if (!state.detail || shown.id !== state.selected) return;
  shown.text = text;
  state.detail.notes = text;
  state.unsaved = { id: shown.id, notes: text };
  $("save-state").textContent = "Saving…";
  $("copy").disabled = $("export").disabled = !text.trim();
  clearTimeout(state.saveTimer);
  state.saveTimer = setTimeout(saveNotes, 600);
  markSoon();
}
async function saveNotes() {
  clearTimeout(state.saveTimer);
  const work = state.unsaved;
  if (!work) return state.saving;
  state.unsaved = null;
  const done = (text) => { if (!state.unsaved && work.id === state.selected) $("save-state").textContent = text; };
  // One save at a time, so an older one can never land after a newer one.
  state.saving = (state.saving || Promise.resolve()).then(() => invoke("save_notes", work)).then(
    () => done("Saved"),
    (e) => { state.unsaved ||= work; done("Not saved"); toast(e); },
  );
  const mine = state.saving;
  await mine;
  if (state.saving === mine) state.saving = null;
}
// The toolbar keeps the place in the text: its buttons never take the focus.
$("fmt").addEventListener("mousedown", (e) => e.preventDefault());
$("fmt").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-cmd]");
  if (b && editor) editor.command(b.dataset.cmd);
});
// Clicking the empty space under the notes starts typing at their end.
$("editor").addEventListener("mousedown", (e) => { if (e.target === $("editor") && editor) { e.preventDefault(); editor.focus("end"); } });
window.addEventListener("blur", saveNotes);
window.addEventListener("beforeunload", saveNotes);

// Listening to a recording. The core mixes its tracks, and any parts added
// later, into one file as it is played.
const audio = $("audio");
const player = { key: null, loaded: false, rate: 1, now: null };
function runtime(secs) {
  const s = Math.max(0, Math.floor(secs)), pad = (n) => String(n).padStart(2, "0");
  return s >= 3600 ? `${Math.floor(s / 3600)}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}` : `${Math.floor(s / 60)}:${pad(s % 60)}`;
}
// Called whenever the open recording is drawn.
function showPlayer(d, box) {
  const m = d.meta;
  // A recording in progress is still being written.
  const key = d.audio_secs > 0 && m.status !== "recording" ? `${m.id}:${d.audio_secs}` : null;
  if (player.key !== key) {
    audio.pause();
    if (player.loaded) { audio.removeAttribute("src"); audio.load(); }
    Object.assign(player, { key, loaded: false, now: null });
    $("seek").max = d.audio_secs || 0;
    $("seek").value = 0;
    $("play-at").textContent = runtime(0);
    $("play-len").textContent = runtime(d.audio_secs || 0);
  }
  $("player").hidden = !key;
  // What is played aloud would be recorded too.
  for (const id of ["play", "back", "seek"]) $(id).disabled = state.recording;
  $("play").title = state.recording ? "Not while a recording is running" : "Listen to the recording";
  // Each time in the transcript starts the audio from that line.
  const stamps = box.querySelectorAll(".ts");
  if (key && state.tab === "transcript" && stamps.length === (d.marks || []).length) {
    stamps.forEach((el, i) => { el.dataset.at = d.marks[i]; el.classList.add("listen"); el.title = "Listen from here"; });
  }
  player.now = null;
  followPlayback();
}
function hear(at, play = true) {
  if (!player.key || state.recording) return;
  if (!player.loaded) {
    audio.src = `${window.__TAURI__.core.convertFileSrc(state.selected, "potluck-audio")}?v=${encodeURIComponent(player.key)}`;
    audio.playbackRate = player.rate;
    player.loaded = true;
  }
  if (at != null) audio.currentTime = Math.max(0, at);
  if (play) audio.play().catch(() => {});
}
// Moves the slider with the audio and marks the line being spoken.
function followPlayback() {
  const t = player.loaded ? audio.currentTime : 0;
  if (!player.dragging) $("seek").value = t;
  $("play-at").textContent = runtime(player.dragging ? +$("seek").value : t);
  $("player").classList.toggle("playing", player.loaded && !audio.paused);
  $("play").setAttribute("aria-label", player.loaded && !audio.paused ? "Pause" : "Play");
  let now = null;
  if (player.loaded && (t > 0 || !audio.paused)) {
    for (const el of $("content").querySelectorAll(".ts.listen")) {
      if (+el.dataset.at > t + 0.05) break;
      now = el;
    }
  }
  if (now === player.now) return;
  player.now?.closest("p")?.classList.remove("now");
  player.now = now;
  const line = now?.closest("p");
  if (!line) return;
  line.classList.add("now");
  if (!audio.paused) line.scrollIntoView({ block: "nearest", behavior: "smooth" });
}
for (const name of ["timeupdate", "play", "pause", "seeked", "ended", "emptied"]) audio.addEventListener(name, followPlayback);
audio.addEventListener("error", () => { if (player.loaded) { player.loaded = false; followPlayback(); toast("This recording's audio could not be played."); } });
$("play").onclick = () => (player.loaded && !audio.paused ? audio.pause() : hear(player.loaded && audio.ended ? 0 : null));
$("back").onclick = () => hear(Math.max(0, (player.loaded ? audio.currentTime : 0) - 10), player.loaded && !audio.paused);
$("seek").addEventListener("input", () => { player.dragging = true; followPlayback(); });
$("seek").addEventListener("change", () => { player.dragging = false; hear(+$("seek").value, player.loaded && !audio.paused); });
$("speed").onclick = () => {
  const steps = [1, 1.25, 1.5, 2, 0.75];
  player.rate = steps[(steps.indexOf(player.rate) + 1) % steps.length];
  audio.playbackRate = player.rate;
  $("speed").textContent = `${player.rate}×`;
};

$("banner").addEventListener("click", async (e) => {
  if (e.target.closest("[data-add-money]")) { state.pane = "cloud"; openSettings(); return; }
  const again = e.target.closest("[data-try-again]");
  if (again) { again.disabled = true; call("process_meeting", { id: state.selected, retranscribe: again.dataset.tryAgain !== "notes" }).catch(() => {}); return; }
  const other = e.target.closest("[data-other-service]");
  if (other) { state.pane = other.dataset.otherService === "notes" ? "notes" : "transcript"; openSettings(); return; }
  const b = e.target.closest("button.close");
  if (!b || !state.detail) return;
  const m = state.detail.meta;
  try {
    await invoke("dismiss_warning", { id: m.id, warning: b.dataset.warning });
    m.warnings = (m.warnings || []).filter((w) => w !== b.dataset.warning);
    renderDetail();
  } catch (err) {
    toast(String(err));
  }
});

$("content").addEventListener("click", (e) => {
  const stamp = e.target.closest(".ts.listen");
  if (stamp) { hear(+stamp.dataset.at); return; }
  const who = e.target.closest(".who");
  if (!who || !state.selected) return;
  const from = who.textContent;
  const input = document.createElement("input");
  input.className = "who-edit";
  input.value = from;
  who.replaceWith(input);
  input.focus();
  input.select();
  let done = false;
  const finish = async (save) => {
    if (done) return;
    done = true;
    const to = input.value.trim();
    if (save && to && to !== from) {
      try {
        const remembered = await call("rename_speaker", { id: state.selected, from, to });
        if (remembered) toast(`${to}'s voice will be recognised in later recordings.`);
      } catch {}
    }
    await loadDetail();
  };
  input.addEventListener("keydown", (k) => {
    if (k.key === "Enter") { k.preventDefault(); finish(true); }
    if (k.key === "Escape") finish(false);
  });
  input.addEventListener("blur", () => finish(true));
});

async function refreshVoices() {
  const names = await invoke("list_voices");
  const ul = $("voices");
  ul.innerHTML = names.length ? "" : '<li class="muted">None yet. Click a speaker\'s name in a transcript to name them.</li>';
  for (const name of names) {
    const li = document.createElement("li");
    li.innerHTML = `<span>${esc(name)}</span><button type="button">Forget</button>`;
    li.querySelector("button").addEventListener("click", async () => {
      await call("forget_voice", { name });
      refreshVoices();
    });
    ul.appendChild(li);
  }
}

// The sidebar can be collapsed to a strip that only starts and stops a
// recording; the choice is remembered.
function setSidebar(collapsed) {
  document.body.classList.toggle("side-collapsed", collapsed);
  const label = collapsed ? "Show the sidebar" : "Collapse the sidebar";
  $("side-toggle").title = label;
  $("side-toggle").setAttribute("aria-label", label);
  $("rec-btn").title = collapsed ? (state.recording ? "Stop recording" : "Start recording") : "";
  try { localStorage.setItem("side-collapsed", collapsed ? "1" : ""); } catch {}
}
const sideCollapsed = () => document.body.classList.contains("side-collapsed");
$("side-toggle").onclick = () => setSidebar(!sideCollapsed());
try { setSidebar(localStorage.getItem("side-collapsed") === "1"); } catch {}

// Recording controls
// Muted: the others are recorded, the user's microphone is not.
function setMuted(muted, mic = true) {
  state.muted = muted;
  $("mute-btn").hidden = !mic;
  $("rec-live").classList.toggle("muted", muted);
  $("muted-note").hidden = !muted;
  $("mute-label").textContent = muted ? "Unmute" : "Mute";
  $("mute-btn").title = muted ? "Record your own voice again" : "Keep your own voice out of the recording";
  if (muted) $("lvl-mic").style.width = "0%";
}
$("mute-btn").onclick = async () => {
  $("mute-btn").disabled = true;
  try { await call("mute_recording", { muted: !state.muted }); } catch {} finally { $("mute-btn").disabled = false; }
};
listen("recording-muted", (e) => setMuted(!!e.payload));

function setRecording(on, elapsed = 0, paused = false, part = 1, muted = false, mic = true) {
  state.recording = on;
  setMuted(on && muted, mic);
  // Above 1 while adding to a recording that was stopped earlier.
  state.part = on ? part : 1;
  if (state.detail && !$("detail").hidden) renderDetail();
  state.recStart = Date.now() - elapsed * 1000;
  setPaused(on && paused, elapsed);
  $("rec-btn").classList.toggle("on", on);
  $("rec-label").textContent = on ? "Stop recording" : "Start recording";
  $("rec-live").hidden = !on;
  if (!on) $("stop-confirm").hidden = true;
  if (sideCollapsed()) $("rec-btn").title = on ? "Stop recording" : "Start recording";
}
// While paused the timer stands still: it counts recorded time only.
function setPaused(paused, elapsed) {
  const changed = !!state.paused !== paused;
  state.paused = paused;
  // The list and the open recording say "Paused" too.
  if (changed) { refreshList(); if (state.detail && !$("detail").hidden) renderDetail(); }
  if (elapsed !== undefined) {
    state.recStart = Date.now() - elapsed * 1000;
    $("timer").textContent = clock(elapsed);
  }
  $("rec-btn").classList.toggle("paused", paused);
  $("rec-live").classList.toggle("paused", paused);
  $("paused-note").hidden = !paused;
  $("pause-label").textContent = paused ? "Resume" : "Pause";
  $("pause-btn").title = paused ? "Carry on recording" : "Stop capturing for now, without ending the recording";
  if (paused) { $("lvl-mic").style.width = "0%"; $("lvl-sys").style.width = "0%"; }
}
$("pause-btn").onclick = async () => {
  $("pause-btn").disabled = true;
  try { await call(state.paused ? "resume_recording" : "pause_recording"); } catch {} finally { $("pause-btn").disabled = false; }
};
setInterval(() => { if (state.recording && !state.paused) $("timer").textContent = clock((Date.now() - state.recStart) / 1000); }, 500);
const level = (rms) => Math.max(0, Math.min(100, (20 * Math.log10(rms + 1e-6) + 60) * (100 / 60)));

// Stopping asks first: write the notes, discard the recording, or carry on.
function askStop(show) {
  // The choices do not fit the collapsed strip, so open the sidebar for them.
  if (show && sideCollapsed()) setSidebar(false);
  $("stop-confirm").hidden = !show;
  if (show) $("stop-yes").textContent = !state.cfg || (state.cfg.auto_process && state.cfg.write_notes) ? "Stop and write notes" : state.cfg.auto_process ? "Stop and transcribe" : "Stop and keep it";
}
async function recAction(cmd, args) {
  const buttons = ["rec-btn", "stop-yes", "stop-discard", "stop-no"].map($);
  buttons.forEach((b) => (b.disabled = true));
  try {
    // Leave the meeting's page first, so nothing tries to reload it once it is gone.
    // Discarding a part added to an earlier recording leaves that recording.
    const whole = cmd === "discard_recording" && !(state.part > 1);
    if (whole) { state.selected = null; state.detail = null; view("empty"); }
    const meta = await call(cmd, args);
    askStop(false);
    if (cmd === "start_recording" || cmd === "continue_recording") { state.tab = "transcript"; state.liveId = meta.id; }
    if (cmd === "discard_recording" && !whole) {
      await refreshList();
      if (meta) select(meta);
      toast("Discarded. The earlier recording is kept.", 3500);
    } else if (cmd === "discard_recording") {
      state.selected = null;
      state.detail = null;
      view("empty");
      await refreshList();
      toast("Recording discarded", 2500);
    } else {
      await refreshList();
      select(meta.id);
    }
  } catch {} finally { buttons.forEach((b) => (b.disabled = false)); }
}
$("rec-btn").onclick = () => (state.recording ? askStop($("stop-confirm").hidden) : recAction("start_recording"));
$("stop-yes").onclick = () => recAction("stop_recording");
$("stop-discard").onclick = () => recAction("discard_recording");
$("continue").onclick = () => recAction("continue_recording", { id: state.selected });
$("stop-no").onclick = () => askStop(false);

// Meeting actions
document.querySelectorAll(".tab").forEach((t) => (t.onclick = () => { state.tab = t.dataset.tab; renderDetail(); }));
$("title").onchange = async () => { await call("rename_meeting", { id: state.selected, title: $("title").value }); refreshList(); };
$("title").onkeydown = (e) => { if (e.key === "Enter") $("title").blur(); };
$("copy").onclick = async () => {
  const text = state.tab === "notes" ? state.detail.notes : state.detail.transcript;
  await navigator.clipboard.writeText(text);
  toast("Copied", 1500);
};
$("renotes").onclick = async () => { await saveNotes(); call("process_meeting", { id: state.selected, retranscribe: false }); };
// Always in the languages in Settings: a language once chosen for this
// recording alone, in an earlier version, is dropped.
$("retranscribe").onclick = () => call("process_meeting", { id: state.selected, retranscribe: true, language: "" });

// Spoken languages are picked by name and saved as their codes, separated by
// commas. Every language a speech model here can be told about:
const LANGUAGE_NAMES = { en: "English", zh: "Chinese", de: "German", es: "Spanish", ru: "Russian", ko: "Korean", fr: "French", ja: "Japanese", pt: "Portuguese", tr: "Turkish", pl: "Polish", ca: "Catalan", nl: "Dutch", ar: "Arabic", sv: "Swedish", it: "Italian", id: "Indonesian", hi: "Hindi", fi: "Finnish", vi: "Vietnamese", he: "Hebrew", uk: "Ukrainian", el: "Greek", ms: "Malay", cs: "Czech", ro: "Romanian", da: "Danish", hu: "Hungarian", ta: "Tamil", no: "Norwegian", th: "Thai", ur: "Urdu", hr: "Croatian", bg: "Bulgarian", lt: "Lithuanian", la: "Latin", mi: "Maori", ml: "Malayalam", cy: "Welsh", sk: "Slovak", te: "Telugu", fa: "Persian", lv: "Latvian", bn: "Bengali", sr: "Serbian", az: "Azerbaijani", sl: "Slovenian", kn: "Kannada", et: "Estonian", mk: "Macedonian", br: "Breton", eu: "Basque", is: "Icelandic", hy: "Armenian", ne: "Nepali", mn: "Mongolian", bs: "Bosnian", kk: "Kazakh", sq: "Albanian", sw: "Swahili", gl: "Galician", mr: "Marathi", pa: "Punjabi", si: "Sinhala", km: "Khmer", sn: "Shona", yo: "Yoruba", so: "Somali", af: "Afrikaans", oc: "Occitan", ka: "Georgian", be: "Belarusian", tg: "Tajik", sd: "Sindhi", gu: "Gujarati", am: "Amharic", yi: "Yiddish", lo: "Lao", uz: "Uzbek", fo: "Faroese", ht: "Haitian Creole", ps: "Pashto", tk: "Turkmen", nn: "Norwegian Nynorsk", mt: "Maltese", sa: "Sanskrit", lb: "Luxembourgish", my: "Burmese", bo: "Tibetan", tl: "Tagalog", mg: "Malagasy", as: "Assamese", tt: "Tatar", haw: "Hawaiian", ln: "Lingala", ha: "Hausa", ba: "Bashkir", jw: "Javanese", su: "Sundanese", yue: "Cantonese", ku: "Kurdish", ky: "Kyrgyz", or: "Odia" };
// Known to TinyASR only; Whisper and the services built on it have no code for them.
const NOT_WHISPER = ["ku", "ky", "or"];
const languageName = (code) => LANGUAGE_NAMES[code] || code;
const languageCodes = (setting) => [...new Set(String(setting || "").toLowerCase().split(/[\s,]+/).filter((c) => c && c !== "auto"))];
// A list to tick languages in, with the chosen ones as pills beside it. It
// offers what the chosen model knows. `api` gives the setting (`value`),
// takes a new one (`change`), and names the local model (`model`, null for
// a service) and whether a Whisper model can stand in (`standIn`).
function languagePicker(host, api) {
  host.classList.add("langs");
  host.innerHTML = `<div class="lang-pills"></div><button type="button" class="lang-open" aria-expanded="false">Choose languages</button>
    <div class="lang-panel" hidden><input type="search" placeholder="Search languages" aria-label="Search languages"><div class="lang-options"></div></div>`;
  const pills = host.querySelector(".lang-pills"), opener = host.querySelector(".lang-open"), panel = host.querySelector(".lang-panel");
  const search = panel.querySelector("input"), options = panel.querySelector(".lang-options");
  // TinyASR has a model for each language and none that detects it.
  const needsOne = () => { const m = api.model(); return !!m && m.engine === "tinyasr"; };
  const offered = () => {
    const m = api.model();
    const all = m && m.languages.length ? m.languages : Object.keys(LANGUAGE_NAMES).filter((c) => !NOT_WHISPER.includes(c));
    return [...all].sort((a, b) => languageName(a).localeCompare(languageName(b)));
  };
  const filter = () => {
    const q = search.value.trim().toLowerCase();
    let shown = 0;
    for (const row of options.querySelectorAll("label")) {
      row.hidden = !!q && !row.textContent.toLowerCase().includes(q) && row.querySelector("input").value !== q;
      if (!row.hidden) shown++;
    }
    options.querySelector(".none").hidden = shown > 0;
  };
  const set = (list) => {
    if (needsOne() && !list.length) list = ["en"];
    api.change(list.length ? list.join(", ") : "auto");
    draw();
  };
  function draw() {
    let chosen = languageCodes(api.value());
    if (needsOne() && !chosen.length) { chosen = ["en"]; api.change("en"); }
    const known = offered(), at = options.scrollTop;
    pills.innerHTML = chosen.length
      ? chosen.map((c) => {
          const other = !known.includes(c);
          const why = !other ? "" : api.standIn() ? "transcribed with Whisper" : "not known to this model";
          return `<span class="tag${other ? " other" : ""}">${esc(languageName(c))}${other ? `<small>${why}</small>` : ""}<button type="button" data-drop="${esc(c)}" title="Remove" aria-label="Remove ${esc(languageName(c))}">${X}</button></span>`;
        }).join("")
      : `<span class="tag auto">Detect the language</span>`;
    options.innerHTML = known.map((c) => `<label class="check"><input type="checkbox" value="${esc(c)}"${chosen.includes(c) ? " checked" : ""}>${esc(languageName(c))}</label>`).join("") + `<p class="muted none" hidden>No language by that name.</p>`;
    filter();
    options.scrollTop = at;
  }
  const open = (yes) => { panel.hidden = !yes; opener.setAttribute("aria-expanded", String(yes)); if (yes) { search.value = ""; filter(); search.focus(); } };
  opener.onclick = () => open(panel.hidden);
  search.oninput = filter;
  host.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !panel.hidden) { e.stopPropagation(); open(false); opener.focus(); }
    // Enter in the search box must not press the form's button.
    if (e.key === "Enter" && e.target === search) e.preventDefault();
  });
  options.addEventListener("change", (e) => {
    const code = e.target.value, chosen = languageCodes(api.value()).filter((c) => c !== code);
    set(e.target.checked ? [...chosen, code] : chosen);
  });
  pills.addEventListener("click", (e) => {
    const b = e.target.closest("[data-drop]");
    if (b) set(languageCodes(api.value()).filter((c) => c !== b.dataset.drop));
  });
  return { draw, close: () => open(false) };
}
// A click anywhere else closes an open list of languages.
document.addEventListener("click", (e) => {
  for (const panel of document.querySelectorAll(".lang-panel:not([hidden])")) {
    if (!panel.parentElement.contains(e.target)) { panel.hidden = true; panel.parentElement.querySelector(".lang-open").setAttribute("aria-expanded", "false"); }
  }
});
// The local model chosen in Settings, and the Whisper model that would
// stand in for a language it does not know.
const STAND_INS = ["large-v3-turbo-q5", "large-v3-turbo", "large-v3", "medium", "small", "base", "tiny"];
const shortName = (m) => (m.engine === "whisper" ? "Whisper " : "") + m.label.split(/[:(]/)[0].trim();
function localModels(id) {
  const all = state.models || [], stt = (state.cfg && state.cfg.stt) || {};
  const model = id ? all.find((m) => m.id === id) : stt.provider === "local" ? all.find((m) => m.id === stt.local_model) : null;
  const standIn = STAND_INS.map((s) => all.find((m) => m.id === s && m.downloaded)).find(Boolean);
  return { model, standIn };
}
// Export: the current tab as a Word document, or through the print dialog as a PDF.
$("export").onclick = (e) => { e.stopPropagation(); $("export-menu").hidden = !$("export-menu").hidden; };
document.addEventListener("click", () => { $("export-menu").hidden = true; $("filter-menu").hidden = true; closeRowMenu(); });
$("export-docx").onclick = async () => {
  try {
    await saveNotes();
    const path = await call("export_meeting", { id: state.selected, what: state.tab, foot: $("sub").textContent.trim() });
    if (path) toast("Saved " + path.split(/[\\/]/).pop(), 3000);
  } catch {}
};
$("export-pdf").onclick = async () => {
  const m = state.detail && state.detail.meta;
  if (!m) return;
  const name = `${m.title} - ${state.tab === "notes" ? "Notes" : "Transcript"}`;
  // What is printed is the page under the editor: bring it up to date.
  await saveNotes();
  renderDetail();
  // Let the page be laid out before it is printed.
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  try {
    const path = await call("export_pdf", { name, foot: $("sub").textContent.trim() });
    if (path === "print") {
      // No direct PDF writer on this system: the print window can save one.
      toast("In the print window, choose Save as PDF.", 6000);
      const was = document.title;
      document.title = name.replace(/[\\/:*?"<>|]/g, " ");
      window.addEventListener("afterprint", () => { document.title = was; }, { once: true });
      await call("print_page");
    } else if (path) {
      toast("Saved " + path.split(/[\\/]/).pop(), 3000);
    }
  } catch {}
};
$("reveal").onclick = () => call("reveal_meeting", { id: state.selected });
function resetDelete() { $("delete-label").textContent = ""; $("delete").classList.remove("armed"); if (String(state.armed || "").startsWith("detail:")) state.armed = null; }
$("delete").onclick = () => deleteMeeting(state.selected, "detail");

// Settings
const TRANSCRIBE_HINTS = {
  pause: "Text appears within a few seconds of each sentence. Heaviest on the computer.",
  slow: "Text appears in steps. Lighter on the computer, and fewer requests to a cloud service.",
  stop: "Nothing is transcribed during the call. The transcript is made when you stop.",
  ask: "Only the audio is saved. Open the recording and press Transcribe again when you want it.",
};
const CLOUD_TRANSCRIBE_HINTS = {
  pause: "Text appears within a few seconds of each sentence. Each sentence is sent to Potluck Cloud as it ends, and is counted up to the next whole second.",
  slow: "Text appears in steps. About every 30 seconds a piece is sent to Potluck Cloud.",
};
function transcribeHint() {
  const when = $("transcribe_when").value, onCloud = $("stt_service").value === "cloud";
  $("transcribe_hint").textContent = (onCloud && CLOUD_TRANSCRIBE_HINTS[when]) || TRANSCRIBE_HINTS[when] || "";
}
// What choosing Potluck Cloud means for each job, said where it is chosen.
const CLOUD_NOTES = {
  stt: "Potluck Cloud transcribes with the speech model it has chosen. The audio is sent to Potluck Cloud, which passes it to that model and keeps no copy. It is paid for from your free allowance first, then from your wallet.",
  llm: "Potluck Cloud writes the notes with the model it has chosen. The transcript and your instructions are sent to Potluck Cloud, which passes them to that model and keeps no copy. They are paid for from your free allowance first, then from your wallet.",
};
const FIELDS = { top: ["output_dir", "my_name", "shortcut", "language", "notes_prompt"], checks: ["capture_mic", "capture_system", "remove_echo", "separate_speakers", "write_notes", "mcp_enabled", "check_updates"] };
function options(id, values) { $(id).innerHTML = values.map((v) => `<option value="${esc(v)}">`).join(""); }
function syncSettingsVisibility() {
  for (const kind of ["stt", "llm"]) {
    const svc = SERVICES[kind][$(`${kind}_service`).value];
    $(`${kind}_url_row`).hidden = !svc.editable;
    $(`${kind}_api_key`).placeholder = svc.local ? "Leave empty if the server needs none" : "Paste your API key";
    const note = $(`${kind}_cloud_note`);
    note.hidden = !svc.cloud;
    note.classList.toggle("warn", !!svc.cloud && !cloud.now.signed_in);
    if (svc.cloud) note.textContent = cloud.now.signed_in ? `${CLOUD_NOTES[kind]} Signed in as ${cloud.now.email}.` : "This computer is not signed in to Potluck Cloud. Sign in on the Potluck Cloud tab; nothing is sent until you do.";
  }
  const llm = $("llm_service").value, cli = !!SERVICES.llm[llm].cli, llmCloud = !!SERVICES.llm[llm].cloud;
  $("llm_key_row").hidden = cli || llmCloud;
  $("llm_model_row").hidden = llmCloud;
  const tool = cli && state.assistants && state.assistants.tools.find((t) => t.id === llm);
  $("llm_cli_note").hidden = !cli;
  if (tool) {
    $("llm_cli_note").textContent = tool.path
      ? `Uses ${tool.name} on this computer (${tool.path}) and the account it is signed in to. No API key is needed; that account's usage limits apply.`
      : `${tool.name} was not found on this computer. Install it and sign in, then reopen Settings.`;
    $("llm_cli_note").classList.toggle("warn", !tool.path);
  }
  const local = $("stt_service").value === "local";
  $("stt_local").hidden = !local;
  $("stt_remote").hidden = local || !!SERVICES.stt[$("stt_service").value].cloud;
  transcribeHint();
  // A service knows other languages than the model on this computer.
  settingsLanguages.draw();
}
// Choosing another service must not carry the old service's address, key or
// model along; going back to the saved one restores what was saved.
function serviceChanged(kind) {
  const name = $(`${kind}_service`).value, svc = SERVICES[kind][name], saved = state.cfg[kind];
  const same = serviceOf(kind, saved) === name;
  $(`${kind}_base_url`).value = same ? saved.base_url : svc.url || "";
  $(`${kind}_api_key`).value = same ? saved.api_key : "";
  $(`${kind}_model`).value = same ? saved.model : svc.cli ? "default" : "";
  modelMode(kind, false);
  syncSettingsVisibility();
}
async function refreshLocalModels() {
  // TinyASR's size, and whether it is downloaded, follow the language typed here.
  const models = state.models = await invoke("local_models", { language: $("language").value });
  const sel = $("stt_local_model"), cur = sel.value || state.cfg.stt.local_model;
  const option = (m) => `<option value="${m.id}">${esc(m.label)} · ${m.size_mb >= 1000 ? (m.size_mb / 1000).toFixed(1) + " GB" : m.size_mb + " MB"}${m.suggested ? " · suggested for this computer" : ""}${m.downloaded ? " · downloaded" : ""}</option>`;
  const group = (label, engine) => `<optgroup label="${label}">${models.filter((m) => m.engine === engine).map(option).join("")}</optgroup>`;
  sel.innerHTML = group("Whisper: about 100 languages", "whisper") + group("Parakeet: English and 24 European languages", "parakeet") + group(TINY_GROUP, "tinyasr");
  sel.value = cur;
  const chosen = models.find((m) => m.id === sel.value);
  state.localModel = chosen;
  modelHint();
  $("dl-btn").hidden = !!(chosen && chosen.downloaded);
  $("dl-del").hidden = !(chosen && chosen.downloaded);
  disarmModelDelete();
  const missing = chosen && chosen.missing_mb && chosen.missing_mb < chosen.size_mb ? `The model for a language is missing: ${chosen.missing_mb} MB to download.` : "Not downloaded yet.";
  if (!$("dl-btn").disabled) $("dl-status").textContent = chosen && chosen.downloaded ? "Ready to use." : missing;
  settingsLanguages.draw();
}
// What the chosen model is good for, and a warning when it cannot
// transcribe the language that is set.
function modelHint() {
  const m = state.localModel;
  if (!m) return;
  const parakeet = m.engine === "parakeet", tiny = m.engine === "tinyasr";
  const name = tiny ? "TinyASR" : "Parakeet";
  $("model-hint").textContent = tiny
    ? `Fast on any computer, with little memory. It uses one small model for each group of languages in Spoken language, and writes each stretch of speech in the language heard. For these languages: ${m.parts.join("; ")}.`
    : parakeet
    ? "Many times faster than Whisper on a computer without a graphics card. Uses about 2 GB of memory. English and 24 European languages only."
    : MAC ? "Uses the Mac's graphics chip. Larger models are more accurate and slower." : "Runs on the processor here, so larger models are slow. Try Parakeet if your languages are covered.";
  const codes = languageCodes($("language").value);
  const unknown = (m.languages.length ? codes.filter((c) => !m.languages.includes(c)) : []).map(languageName);
  const { standIn } = localModels(m.id);
  $("model-lang").hidden = !unknown.length || $("stt_service").value !== "local";
  $("model-lang").classList.toggle("warn", !standIn);
  $("model-lang").textContent = standIn
    ? `${name} does not know ${unknown.join(", ")}. Recordings in it are transcribed with ${shortName(standIn)}, which is downloaded.`
    : `${name} cannot transcribe ${unknown.join(", ")}. Download a Whisper model as well, or change Spoken language.`;
}
// The shortcut field records the keys pressed in it instead of typing them.
const MAC = navigator.platform.toLowerCase().includes("mac");
$("shortcut").onkeydown = (e) => {
  if (e.key === "Tab") return;
  e.preventDefault();
  if (["Backspace", "Delete", "Escape"].includes(e.key)) { if (e.key !== "Escape") e.target.value = ""; return; }
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && (MAC ? "Cmd" : "Super")].filter(Boolean);
  const key = e.code.replace(/^Key/, "");
  const fn = /^F\d+$/.test(key);
  // A plain letter would hijack typing everywhere, so it needs Ctrl, Alt or Cmd.
  if (!fn && !mods.some((m) => m !== "Shift")) { $("save-status").textContent = "Hold Ctrl, Alt or " + (MAC ? "Cmd" : "Win") + " with the key."; return; }
  $("save-status").textContent = "";
  e.target.value = [...mods, key].join("+");
};
$("shortcut-clear").onclick = () => { $("shortcut").value = ""; };

async function openSettings() {
  const c = (state.cfg = await invoke("get_config"));
  // First, because whether Potluck Cloud is offered decides the service lists.
  renderCloud(await invoke("cloud_state"));
  for (const k of FIELDS.top) $(k).value = c[k];
  for (const k of FIELDS.checks) $(k).checked = c[k];
  // One choice stands for three stored values: live on or off, how often
  // live text appears, and whether anything runs when a recording stops.
  $("transcribe_when").value = !c.auto_process ? "ask" : !c.live_transcribe ? "stop" : c.live_fast ? "pause" : "slow";
  transcribeHint();
  $("stt_service").value = serviceOf("stt", c.stt);
  $("stt_base_url").value = c.stt.base_url; $("stt_api_key").value = c.stt.api_key; $("stt_model").value = c.stt.model;
  $("llm_service").value = serviceOf("llm", c.llm);
  $("llm_base_url").value = c.llm.base_url; $("llm_api_key").value = c.llm.api_key; $("llm_model").value = c.llm.model;
  $("save-status").textContent = "";
  state.assistants = await invoke("assistants");
  $("mcp_claude").value = state.assistants.connect.claude;
  $("mcp_codex").value = state.assistants.connect.codex;
  for (const t of state.assistants.tools) {
    const opt = $("llm_service").querySelector(`option[value="${t.id}"]`);
    if (opt) opt.textContent = `${t.name} (installed on this computer)${t.path ? "" : " · not found"}`;
  }
  modelMode("stt", false); modelMode("llm", false);
  syncSettingsVisibility();
  await refreshLocalModels();
  await refreshVoices();
  state.saved = JSON.stringify(readSettings());
  markUnsaved();
  showPane(state.pane || "recording");
  view("settings");
  // Asked after the screen is up, so being offline never holds Settings back.
  if (cloud.now.signed_in) { invoke("cloud_check").then(renderCloud, () => {}); loadWallet(); }
}
function readSettings() {
  const c = structuredClone(state.cfg);
  for (const k of FIELDS.top) c[k] = $(k).value;
  for (const k of FIELDS.checks) c[k] = $(k).checked;
  const when = $("transcribe_when").value;
  c.live_transcribe = when === "pause" || when === "slow";
  c.auto_process = when !== "ask";
  // "When I stop" and "Only when I ask" leave the live pace as it was.
  if (c.live_transcribe) c.live_fast = when === "pause";
  c.language = c.language.trim() || "auto";
  for (const kind of ["stt", "llm"]) {
    const service = $(`${kind}_service`).value, svc = SERVICES[kind][service];
    Object.assign(c[kind], {
      service,
      provider: svc.provider,
      base_url: svc.editable ? $(`${kind}_base_url`).value.trim() : svc.url || "",
      api_key: $(`${kind}_api_key`).value.trim(),
      model: $(`${kind}_model`).value.trim(),
    });
  }
  c.stt.local_model = $("stt_local_model").value;
  return c;
}
// Settings are split into tabs; one Save covers all of them, so say when
// something on any tab has changed and not been saved.
function showPane(name) {
  // A tab that is not offered, as Potluck Cloud is until it has a server, cannot be the one shown.
  if (document.querySelector(`.stab[data-pane="${name}"]`)?.hidden) name = "recording";
  state.pane = name;
  document.querySelectorAll(".stab").forEach((t) => t.classList.toggle("active", t.dataset.pane === name));
  document.querySelectorAll(".pane").forEach((p) => (p.hidden = p.dataset.pane !== name));
  document.querySelector(".panes").scrollTop = 0;
}
document.querySelectorAll(".stab").forEach((t) => (t.onclick = () => showPane(t.dataset.pane)));
function markUnsaved() {
  const changed = !!state.cfg && state.saved !== JSON.stringify(readSettings());
  const note = $("save-status");
  if (changed) note.textContent = "Unsaved changes";
  else if (note.classList.contains("unsaved")) note.textContent = "";
  note.classList.toggle("unsaved", changed);
}
for (const ev of ["input", "change", "keyup", "click"]) $("form").addEventListener(ev, () => setTimeout(markUnsaved));
$("open-settings").onclick = openSettings;
$("side-settings").onclick = openSettings;
$("open-project").onclick = () => invoke("open_project_page");
$("open-website").onclick = () => invoke("open_website");
$("close-settings").onclick = () => view(state.selected ? "detail" : "empty");
$("stt_service").onchange = () => serviceChanged("stt");
$("llm_service").onchange = () => serviceChanged("llm");
$("stt_local_model").onchange = refreshLocalModels;
// The languages chosen change what TinyASR has to download.
let languageTyped = 0;
$("language").addEventListener("input", () => { modelHint(); clearTimeout(languageTyped); languageTyped = setTimeout(refreshLocalModels, 300); });
const settingsLanguages = languagePicker($("language-picker"), {
  value: () => $("language").value,
  change: (setting) => { $("language").value = setting; $("language").dispatchEvent(new Event("input", { bubbles: true })); },
  model: () => ($("stt_service").value === "local" ? state.localModel : null),
  standIn: () => localModels().standIn,
});
$("transcribe_when").onchange = transcribeHint;
$("form").onsubmit = async (e) => {
  e.preventDefault();
  const c = readSettings();
  await call("save_config", { config: c });
  state.cfg = c;
  balanceMayHaveChanged();
  state.saved = JSON.stringify(readSettings());
  if (state.detail) renderDetail();
  $("save-status").classList.remove("unsaved");
  const unsigned = ["stt", "llm"].some((kind) => c[kind].provider === "cloud") && !cloud.now.signed_in;
  $("save-status").textContent = unsigned ? "Saved. Sign in on the Potluck Cloud tab to use Potluck Cloud." : "Saved.";
  refreshList();
};
// Deleting a model takes two clicks, like deleting a recording.
let modelArm = null;
function disarmModelDelete() {
  clearTimeout(modelArm);
  modelArm = null;
  $("dl-del").textContent = "Delete model";
}
$("dl-del").onclick = async () => {
  if (!modelArm) {
    $("dl-del").textContent = "Delete this model?";
    modelArm = setTimeout(disarmModelDelete, 4000);
    return;
  }
  disarmModelDelete();
  const id = $("stt_local_model").value;
  try {
    await invoke("delete_model", { id });
    await refreshLocalModels();
    $("dl-status").textContent = "Deleted. Download it again when you need it.";
  } catch (e) {
    $("dl-status").textContent = String(e);
  }
};
$("dl-btn").onclick = async () => {
  const id = $("stt_local_model").value;
  $("dl-btn").disabled = true;
  $("dl-status").textContent = "Starting download…";
  try { await call("download_model", { id, language: $("language").value }); } catch { $("dl-status").textContent = "Download failed."; }
  $("dl-btn").disabled = false;
  refreshLocalModels();
};
async function fetchModels(prefix) {
  const btn = $(`${prefix}_fetch`);
  btn.disabled = true;
  try {
    const svc = SERVICES[prefix][$(`${prefix}_service`).value];
    const provider = svc.provider === "chat_audio" ? "openai" : svc.provider;
    const baseUrl = svc.editable ? $(`${prefix}_base_url`).value : svc.url || "";
    const names = await call("remote_models", { provider, baseUrl, apiKey: $(`${prefix}_api_key`).value, audioOnly: prefix === "stt" });
    if (!names.length) { toast("The server listed no models.", 3000); return; }
    const pick = $(`${prefix}_pick`);
    const current = $(`${prefix}_model`).value.trim();
    const known = names.includes(current);
    pick.innerHTML = (known ? "" : '<option value="" selected disabled>Choose a model…</option>') +
      names.map((v) => `<option value="${esc(v)}"${v === current ? " selected" : ""}>${esc(v)}</option>`).join("") +
      `<option value="${TYPE_IT}">Type a name instead…</option>`;
    modelMode(prefix, true);
    if (prefix === "stt" && current && !known) toast(`"${current}" is not a model that can transcribe recordings here. Choose one from the list.`, 7000);
  } catch {} finally { btn.disabled = false; }
}
// The model is one control: a text box until a list is loaded, then a
// dropdown whose last entry switches back to the text box.
const TYPE_IT = "::type-a-name::";
function modelMode(kind, list) {
  $(`${kind}_pick`).hidden = !list;
  $(`${kind}_model`).hidden = list;
}
for (const kind of ["stt", "llm"]) {
  $(`${kind}_pick`).onchange = (e) => {
    if (e.target.value === TYPE_IT) { modelMode(kind, false); $(`${kind}_model`).focus(); $(`${kind}_model`).select(); }
    else if (e.target.value) $(`${kind}_model`).value = e.target.value;
  };
}
for (const b of document.querySelectorAll("button[data-copy]")) {
  b.onclick = async () => {
    await navigator.clipboard.writeText($(b.dataset.copy).value);
    b.textContent = "Copied";
    setTimeout(() => (b.textContent = "Copy"), 1500);
  };
}
$("stt_fetch").onclick = () => fetchModels("stt");
$("llm_fetch").onclick = () => fetchModels("llm");

// An AI assistant may have added or changed meetings while the window was
// in the background, so look again when it comes forward.
window.addEventListener("focus", () => {
  refreshList();
  if (state.selected && !$("detail").hidden && !document.querySelector("#detail input:focus")) loadDetail();
});

// Events from the app core
listen("levels", (e) => {
  $("lvl-mic").style.width = level(e.payload.mic) + "%";
  $("lvl-sys").style.width = level(e.payload.system) + "%";
});
listen("live-transcript", (e) => {
  if (e.payload === state.selected && !$("detail").hidden) loadDetail();
});
listen("live-partial", (e) => {
  const { id, speaker, text } = e.payload;
  if (state.partials.id !== id) state.partials = { id, text: {} };
  state.partials.text[speaker] = text;
  if (id === state.selected && state.detail && !$("detail").hidden && state.tab === "transcript") renderDetail();
});
listen("recording-paused", async (e) => {
  const rec = await invoke("recording_state");
  if (rec) setPaused(!!e.payload && rec.paused, rec.elapsed);
});
listen("recording-changed", async (e) => {
  const rec = e.payload ? await invoke("recording_state") : null;
  setRecording(!!rec, rec ? rec.elapsed : 0, !!rec && rec.paused, rec ? rec.part : 1, !!rec && rec.muted, !rec || rec.mic);
  // Watch the transcript while recording; show the notes once they exist.
  if (rec) { state.tab = "transcript"; state.liveId = rec.id; }
  // Only a recording that has just begun, and not a part added to an older one.
  if (rec && rec.part === 1 && rec.elapsed < 5 && !tagged.has(rec.id)) { tagged.add(rec.id); await tagNew(rec.id); }
  await refreshList();
  if (rec && $("settings").hidden) select(rec.id);
});
// Importing a recording made elsewhere: a file on this computer or a link.
async function importFrom(source) {
  if (!source || !source.trim()) return;
  const buttons = [$("import-file"), $("import-go")];
  buttons.forEach((b) => (b.disabled = true));
  try {
    const meta = await call("import_audio", { source });
    $("import-url").value = "";
    await tagNew(meta.id);
    await refreshList();
    select(meta.id);
  } catch {
    // call() has already shown the reason.
  } finally {
    buttons.forEach((b) => (b.disabled = false));
  }
}
// A note without a recording: it opens with its title ready to be typed over.
$("note-btn").onclick = async () => {
  const meta = await call("new_note");
  await tagNew(meta.id);
  state.tab = "notes";
  state.kind = "note";
  try { localStorage.setItem("list-kind", "note"); } catch {}
  await select(meta.id);
  $("title").focus();
  $("title").select();
};
$("import-btn").onclick = () => {
  state.selected = null;
  state.detail = null;
  view("import");
  refreshList();
};
$("import-file").onclick = async () => importFrom(await call("pick_audio"));
$("import-go").onclick = () => importFrom($("import-url").value);
$("import-url").onkeydown = (e) => { if (e.key === "Enter") importFrom($("import-url").value); };

listen("meeting-updated", async (e) => {
  await refreshList();
  // Work that has just ended on Potluck Cloud has changed the balance.
  const changed = state.meetings.find((m) => m.id === e.payload);
  if (changed && changed.cloud_used && ["done", "error", "recorded"].includes(changed.status)) balanceMayHaveChanged();
  if (e.payload === state.selected) loadDetail();
});
listen("notes-draft", (e) => {
  const { id, text } = e.payload;
  const first = !state.drafts[id];
  state.drafts[id] = text;
  if (id !== state.selected || !state.detail || $("detail").hidden || state.tab !== "notes") return;
  renderDetail();
  // The new notes start at the top, wherever the old ones were scrolled to.
  if (first && text) $("content").scrollTop = 0;
});
listen("progress", (e) => {
  state.progress[e.payload.id] = e.payload;
  if (e.payload.id === state.selected && state.detail) renderDetail();
});
listen("model-download", (e) => {
  const { done, total } = e.payload;
  $("dl-status").textContent = total ? `Downloading… ${Math.round((done / total) * 100)}%` : `Downloading… ${Math.round(done / 1e6)} MB`;
  if (state.setupDownload === e.payload.id) toast(total ? `Downloading the speech model… ${Math.round((done / total) * 100)}%` : `Downloading the speech model… ${Math.round(done / 1e6)} MB`, 60000);
});
listen("app-error", (e) => toast(e.payload));
listen("open-settings", () => openSettings());

// Updates. A check only asks GitHub which version is newest; installing
// happens only when the person says so, and never during a recording.
async function checkUpdate(asked) {
  let found;
  try {
    found = await invoke("check_update");
  } catch (e) {
    if (asked) toast(`Could not check for updates: ${e}`);
    return;
  }
  if (!found) {
    if (asked) toast("Potluck is up to date.");
    return;
  }
  $("update-title").textContent = `Potluck ${found.version} is available`;
  $("update-sub").textContent = `You have ${found.current}. Updating downloads the new version, installs it and restarts Potluck.`;
  $("update-notes").innerHTML = found.notes.trim() ? markdown(found.notes) : "";
  $("update-status").textContent = "";
  $("update-yes").disabled = $("update-later").disabled = false;
  $("update").hidden = false;
}
$("update-later").onclick = () => { $("update").hidden = true; };
$("update-yes").onclick = async () => {
  $("update-yes").disabled = $("update-later").disabled = true;
  $("update-status").textContent = "Downloading…";
  try {
    await invoke("install_update");
  } catch (e) {
    $("update-status").textContent = "";
    $("update-yes").disabled = $("update-later").disabled = false;
    toast(String(e));
  }
};
listen("update-progress", (e) => {
  const { done, total } = e.payload;
  $("update-status").textContent = total && done >= total ? "Installing…" : total ? `Downloading… ${Math.round((done / total) * 100)}%` : `Downloading… ${(done / 1048576).toFixed(1)} MB`;
});
listen("check-update", () => checkUpdate(true));

// Potluck Cloud, the optional paid service. Nothing here is shown unless
// the settings file names a server. Signing in and out take effect at once
// and are not part of Save.
const cloud = { now: { available: false, signed_in: false, email: "", ended: false }, tick: 0 };
function cloudSay(text, bad) {
  const note = $("cloud-status");
  note.textContent = text || "";
  note.classList.toggle("warn", !!bad);
}
function renderCloud(now) {
  const was = cloud.now;
  cloud.now = now;
  document.querySelector('.stab[data-pane="cloud"]').hidden = !now.available;
  if (!now.available && state.pane === "cloud") showPane("recording");
  // Potluck Cloud is one more service for each job, when there is a server.
  for (const kind of ["stt", "llm"]) {
    const list = $(`${kind}_service`), has = list.querySelector('option[value="cloud"]');
    if (now.available && !has) list.querySelector('option[value="openai"]').before(new Option("Potluck Cloud", "cloud"));
    if (!now.available && has) has.remove();
  }
  if (state.cfg) syncSettingsVisibility();
  if (now.signed_in && $("save-status").textContent.startsWith("Saved. Sign in")) $("save-status").textContent = "Saved.";
  $("cloud-out").hidden = now.signed_in;
  $("cloud-in").hidden = !now.signed_in;
  $("cloud-who").textContent = now.email;
  if (!now.signed_in && !$("cloud_email").value) $("cloud_email").value = now.email;
  if (now.signed_in) { $("cloud_code").value = ""; $("cloud-code-row").hidden = true; cloudWait(0); }
  // So does what a recording used.
  if (now.signed_in !== was.signed_in || now.email !== was.email) {
    usage.got = {};
    if (state.detail) { renderUsage(state.detail.meta); loadUsage(state.detail.meta); }
  }
  // The wallet belongs to the sign-in: read when one begins, gone when it ends.
  if (now.signed_in && !was.signed_in && state.cfg) loadWallet();
  if (!now.signed_in && was.signed_in) { wallet.upi = null; wallet.requests = []; wallet.upiSeen = {}; topupDone(""); $("activity").innerHTML = ""; $("wallet-balance").textContent = "…"; wallet.account = null; }
  renderLow();
  if (now.ended) cloudSay("Your sign-in on this computer has ended. Ask for a new code to sign in again. Your recordings are not affected.", true);
  else if (was.signed_in !== now.signed_in) cloudSay("");
}
// "Send again" stays off until the server will send another code.
function cloudWait(secs) {
  clearInterval(cloud.tick);
  const btn = $("cloud-send"), again = !$("cloud-code-row").hidden;
  const show = () => {
    btn.disabled = secs > 0;
    btn.textContent = secs > 0 ? `Send again in ${secs} s` : again ? "Send again" : "Send code";
  };
  show();
  if (secs > 0) cloud.tick = setInterval(() => { secs -= 1; show(); if (secs <= 0) clearInterval(cloud.tick); }, 1000);
}
async function cloudSend() {
  const email = $("cloud_email").value.trim();
  if (!email) { cloudSay("Enter your email address.", true); $("cloud_email").focus(); return; }
  $("cloud-send").disabled = true;
  cloudSay("Sending…");
  try {
    const sent = await invoke("cloud_send_code", { email });
    $("cloud-code-row").hidden = false;
    $("cloud_code").value = "";
    $("cloud_code").focus();
    cloudSay(`A code was sent to ${email}. It works once, for ${Math.round(sent.expires_in / 60)} minutes.`);
    cloudWait(sent.retry_in);
  } catch (e) {
    cloudSay(String(e), true);
    cloudWait(0);
  }
}
async function cloudVerify() {
  const email = $("cloud_email").value.trim(), code = $("cloud_code").value.replace(/\D/g, "");
  if (code.length !== 6) { cloudSay("Enter the six digits from the email.", true); $("cloud_code").focus(); return; }
  $("cloud-verify").disabled = true;
  cloudSay("Signing in…");
  try {
    const now = await invoke("cloud_verify", { email, code });
    renderCloud(now);
    cloudSay(now.new_account ? "Welcome. Your Potluck Cloud account is ready." : "");
  } catch (e) {
    cloudSay(String(e), true);
    $("cloud_code").select();
  }
  $("cloud-verify").disabled = false;
}
$("cloud-send").onclick = cloudSend;
$("cloud-verify").onclick = cloudVerify;
// Deleting the account is allowed only once its own address is typed.
function markDelete() {
  const mine = ((wallet.account && wallet.account.email) || "").toLowerCase();
  $("cloud-delete-go").disabled = !mine || $("cloud_delete_email").value.trim().toLowerCase() !== mine;
}
$("cloud_delete_email").addEventListener("input", markDelete);
$("cloud_delete_email").addEventListener("keydown", (e) => { if (e.key === "Enter") e.preventDefault(); });
$("cloud-delete-go").onclick = async () => {
  $("cloud-delete-go").disabled = true;
  cloudSay("Deleting your account…");
  try {
    const now = await invoke("cloud_delete_account", { email: $("cloud_delete_email").value.trim() });
    $("cloud_delete_email").value = "";
    $("cloud-delete").open = false;
    renderCloud(now);
    cloudSay("Your Potluck Cloud account was deleted. Your recordings are still on this computer.");
  } catch (e) { cloudSay(String(e), true); markDelete(); }
};
$("cloud-signout").onclick = async () => {
  try { renderCloud(await invoke("cloud_sign_out")); cloudSay("Signed out on this computer."); } catch (e) { cloudSay(String(e), true); }
};
// Enter in these boxes sends the code or signs in; it does not save Settings.
$("cloud_email").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); if (!$("cloud-send").disabled) cloudSend(); } });
$("cloud_code").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); cloudVerify(); } });
// A different email means a different code.
$("cloud_email").addEventListener("input", () => { if (!$("cloud-code-row").hidden) { $("cloud-code-row").hidden = true; cloudWait(0); cloudSay(""); } });
listen("cloud-changed", (e) => {
  renderCloud(e.payload);
  if (setup) renderSetup();
  if (e.payload.ended) toast("Your Potluck Cloud sign-in has ended. Sign in again in Settings.");
});
// The wallet on the Potluck Cloud tab: what can be spent, adding money in
// the browser, and what was used. Amounts arrive in micros, millionths of a
// rupee, and are only ever divided for showing.
const wallet = { options: {}, pending: null, poll: 0, next: null, loading: false };
const inr = (digits) => new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR", minimumFractionDigits: 2, maximumFractionDigits: digits });
const rupees = (micros) => inr(2).format(micros / 1e6);
// A price can be a fraction of a paisa.
const price = (micros) => inr(4).format(micros / 1e6);
const whole = (n) => new Intl.NumberFormat("en-IN").format(n);
function walletSay(text, bad) {
  const note = $("wallet-status");
  note.textContent = text || "";
  note.classList.toggle("warn", !!bad);
}
// How long a call the allowance and the wallet would cover, in seconds of
// audio; null when the price is not known.
function secondsCovered(a) {
  const price = (a.prices || {}).stt_second;
  const free = (a.free || {}).stt_seconds || 0;
  if (a.balance_micros <= 0) return free;
  return price > 0 ? free + Math.floor(a.balance_micros / price) : null;
}
const LOW_SECONDS = 30 * 60;
// Said under the Start button before a call, while there is still time to
// add money. Recording itself never depends on it.
function renderLow() {
  const note = $("low-balance"), a = wallet.account, c = state.cfg;
  const speech = !!c && c.stt.provider === "cloud", written = !!c && c.llm.provider === "cloud" && c.write_notes !== false;
  let text = "", empty = false;
  if (a && cloud.now.signed_in && (speech || written)) {
    const left = secondsCovered(a);
    const nothing = a.balance_micros <= 0 && !((a.free || {}).notes_tokens > 0);
    if (speech && left !== null && left < 60) { empty = true; text = "Potluck Cloud has nothing left to spend. Recordings are kept; transcription waits until you add money."; }
    else if (speech && left !== null && left < LOW_SECONDS) text = `Potluck Cloud covers about ${duration(left)} more of transcription.`;
    else if (!speech && nothing) { empty = true; text = "Potluck Cloud has nothing left to spend. Recordings are transcribed; notes wait until you add money."; }
  }
  note.hidden = !text;
  note.classList.toggle("empty", empty);
  note.innerHTML = text ? `${esc(text)} <button type="button" class="link" id="low-add">Add money</button>` : "";
}
$("low-balance").addEventListener("click", (e) => { if (e.target.closest("#low-add")) { state.pane = "cloud"; openSettings(); } });
function renderWallet(w) {
  const a = w.account, free = a.free || {}, p = a.prices || {};
  wallet.account = a;
  renderLow();
  wallet.options = w.topups || {};
  wallet.requests = w.upi || [];
  $("cloud-contact").hidden = !a.contact_email;
  $("cloud-contact").textContent = a.contact_email ? `Questions about your account? Write to ${a.contact_email}.` : "";
  const lost = [a.balance_micros > 0 ? `the ${rupees(a.balance_micros)} in your wallet` : "", (free.stt_seconds > 0 || free.notes_tokens > 0) ? "what is left of your free allowance" : ""].filter(Boolean).join(" and ");
  $("cloud-delete-what").textContent = `This removes your email address from Potluck Cloud and signs out every computer. ${lost ? `You give up ${lost}: it is not refunded. ` : ""}Records of payments are kept, without your name. It cannot be undone. Recordings, transcripts and notes on this computer are not touched.`;
  markDelete();
  $("wallet-balance").textContent = rupees(a.balance_micros);
  const left = [];
  if (free.stt_seconds > 0) left.push(`${duration(free.stt_seconds)} of transcription`);
  if (free.notes_tokens > 0) left.push(`${whole(free.notes_tokens)} tokens of notes`);
  $("wallet-free").hidden = !left.length;
  $("wallet-free").textContent = `Free allowance left: ${left.join(" and ")}. It is used before the wallet.`;
  const costs = [];
  if (p.stt_second != null) costs.push(`transcription ${price(p.stt_second * 60)} a minute`);
  if (p.notes_read_1k != null && p.notes_written_1k != null) costs.push(`notes ${price(p.notes_read_1k)} for 1,000 tokens read and ${price(p.notes_written_1k)} for 1,000 written`);
  $("wallet-prices").hidden = !costs.length;
  $("wallet-prices").textContent = `Prices now: ${costs.join("; ")}.`;
  renderTopup();
}
function renderTopup() {
  const o = wallet.options, waiting = !!wallet.pending, upi = !!wallet.upi, any = !!(o.enabled || o.upi);
  $("topup-form").hidden = waiting || upi || !any;
  $("topup-off").hidden = waiting || upi || any;
  $("topup-wait").hidden = !waiting;
  $("upi-pay").hidden = !upi;
  $("ask-pay").hidden = !o.ask;
  $("topup-pay").hidden = !o.enabled;
  $("upi-start").hidden = !o.upi;
  if (waiting) $("topup-waiting").textContent = `Waiting for your payment of ${rupees(wallet.pending.rupees * 1e6)}. Its page is open in your browser; the wallet updates here when it is paid.`;
  if (upi) {
    const u = wallet.upi;
    $("upi-qr").src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(u.upi.qr_svg || "");
    $("upi-what").textContent = `Pay ${rupees(u.rupees * 1e6)} to ${u.upi.payee} (${u.upi.vpa}). Reference ${u.reference}.`;
  }
  renderUpiRequests();
  if (!any) return;
  $("topup-amounts").innerHTML = (o.suggested || []).map((r) => `<button type="button" data-rupees="${Number(r)}">${esc(rupees(r * 1e6))}</button>`).join("");
  $("topup-range").textContent = `Whole rupees, from ${whole(o.min_rupees)} to ${whole(o.max_rupees)}.`;
  // Once the seller is registered for GST the tax is inside the amount paid,
  // and a business can have its own GSTIN on the invoice.
  $("topup-billing").hidden = !o.gst;
  if (o.gst && document.activeElement !== $("billing_gstin") && document.activeElement !== $("billing_state")) {
    const billing = o.billing || {};
    $("billing_gstin").value = billing.gstin || "";
    $("billing_state").innerHTML = '<option value="">Not given</option>' +
      (o.gst.states || []).map((s) => `<option value="${esc(s.code)}">${esc(s.name)}</option>`).join("");
    $("billing_state").value = billing.state || "";
    $("billing_state").disabled = !!billing.gstin;
  }
  const links = [["terms_url", "Terms of use"], ["privacy_url", "Privacy policy"]].filter(([k]) => o[k]);
  $("topup-links").innerHTML = (o.enabled ? "The payment page opens in your browser. Card details are entered there and never pass through Potluck." : "You pay from your own UPI app. The money is added once your payment has been confirmed.") +
    links.map(([k, name]) => ` <button type="button" class="link" data-open="${esc(o[k])}">${name}</button>`).join("");
  markAmount();
}
// The GST inside an amount of whole rupees, in paise, worked out as Potluck
// Cloud does: one tax, or two equal halves, each rounded to the paisa.
function gstInside(amount, gst) {
  const rate = Number(gst.percent), paise = amount * 100;
  return gst.kind === "igst" ? Math.round(paise * rate / (100 + rate)) : 2 * Math.round(paise * rate / 2 / (100 + rate));
}
function markAmount() {
  const typed = $("topup_rupees").value.trim(), gst = wallet.options.gst;
  for (const b of $("topup-amounts").children) b.classList.toggle("on", b.dataset.rupees === typed);
  $("topup-gst").hidden = !gst;
  if (!gst) return;
  const amount = /^\d+$/.test(typed) ? Number(typed) : 0, tax = amount ? gstInside(amount, gst) : 0;
  $("topup-gst").textContent = amount
    ? `${rupees(amount * 1e6)} includes ${gst.percent}% GST: ${rupees((amount * 100 - tax) * 1e4)} is added to your wallet and ${rupees(tax * 1e4)} is tax.`
    : `The amount includes ${gst.percent}% GST. Your wallet gets what is left after the tax.`;
}
async function saveBilling() {
  const say = (text, bad) => { $("billing-status").textContent = text; $("billing-status").classList.toggle("warn", !!bad); };
  $("billing-save").disabled = true;
  say("Saving…");
  try {
    wallet.options.billing = await invoke("cloud_billing_set", { gstin: $("billing_gstin").value, state: $("billing_state").value });
    $("billing-save").blur();
    say("Saved. It is used for payments you start from now.");
    await loadWallet(true);
  } catch (e) { say(String(e), true); }
  $("billing-save").disabled = false;
}
$("billing-save").onclick = saveBilling;
$("billing_gstin").addEventListener("input", () => { $("billing_state").disabled = !!$("billing_gstin").value.trim(); });
async function loadWallet(quiet) {
  if (!cloud.now.signed_in) return;
  // A full read asked for while another is under way follows it.
  if (wallet.loading) { if (quiet !== true) wallet.again = true; return; }
  wallet.loading = true;
  try {
    renderWallet(await invoke("cloud_wallet"));
    // Outside Settings only the balance matters.
    if (quiet !== true) await loadActivity(true);
    if ($("wallet-status").classList.contains("warn")) walletSay("");
  } catch (e) {
    if (cloud.now.signed_in && quiet !== true) walletSay(String(e), true);
  }
  wallet.loading = false;
  if (wallet.again) { wallet.again = false; loadWallet(); }
}
// The balance is read when it can have changed: on starting, when the
// choice of service is saved, and when paid work ends.
function balanceMayHaveChanged() {
  const c = state.cfg;
  if (c && cloud.now.signed_in && (c.stt.provider === "cloud" || c.llm.provider === "cloud")) loadWallet(true);
  else renderLow();
}
function activityLine(item) {
  const line = (what, detail, amount, cls = "") => `<li><span class="what">${what}${detail ? `<small>${detail}</small>` : ""}</span><span class="amount ${cls}">${amount}</span></li>`;
  const at = esc(when(item.at));
  if (item.type === "usage") {
    const known = state.meetings.find((m) => m.id === item.recording_id);
    const name = known ? known.title : item.recording_id ? "A recording no longer on this computer" : "";
    const speech = item.kind === "transcription";
    const size = speech ? `${duration(item.seconds)} of audio` : `${whole(item.tokens)} tokens`;
    const free = speech ? item.free_seconds : item.free_tokens;
    const part = item.charged_micros > 0 && free > 0 ? `, ${speech ? duration(free) : whole(free)} of it free` : "";
    return line(`${speech ? "Transcription" : "Notes"}${name ? `: ${esc(name)}` : ""}`, `${at} · ${size}${part}`, item.charged_micros > 0 ? `−${rupees(item.charged_micros)}` : "Free");
  }
  const amount = item.unit === "micros" ? rupees(Math.abs(item.amount)) : item.unit === "stt_seconds" ? `${duration(Math.abs(item.amount))} of transcription` : `${whole(Math.abs(item.amount))} tokens of notes`;
  const signed = `${item.amount < 0 ? "−" : "+"}${amount}`;
  if (item.type === "topup") {
    const receipt = item.topup_id ? ` · <button type="button" class="link" data-receipt="${esc(item.topup_id)}">${String(item.receipt_number || "").startsWith("INV/") ? "Tax invoice" : "Receipt"}${item.receipt_number ? ` ${esc(item.receipt_number)}` : ""}</button>` : "";
    return line("Money added", `${at}${receipt}`, signed, "in");
  }
  const what = { allowance: "Free allowance", refund: "Refund", manual: item.amount < 0 ? "Taken back by Potluck Cloud" : "Added by Potluck Cloud" }[item.type] || "Added";
  return line(what, at, signed, item.amount < 0 ? "" : "in");
}
async function loadActivity(fresh) {
  const page = await invoke("cloud_activity", { before: fresh ? null : wallet.next });
  const list = $("activity");
  if (fresh) list.innerHTML = "";
  list.insertAdjacentHTML("beforeend", page.items.map(activityLine).join(""));
  if (!list.children.length) list.innerHTML = '<li class="empty">Nothing yet. Usage and money added will be listed here.</li>';
  wallet.next = page.next_before;
  $("activity-more").hidden = !wallet.next;
}
function topupDone(text, bad) {
  clearInterval(wallet.poll);
  wallet.pending = null;
  renderTopup();
  walletSay(text, bad);
}
// Asking is what brings a payment in promptly, so it is asked every few
// seconds while the page is open, and once when the window comes back.
async function topupCheck() {
  const pending = wallet.pending;
  if (!pending || pending.asking) return;
  pending.asking = true;
  let now;
  try { now = await invoke("cloud_topup_status", { id: pending.id }); } catch { now = null; }
  pending.asking = false;
  if (wallet.pending !== pending) return;
  if (!cloud.now.signed_in) return topupDone("");
  if (!now || now.status === "created") {
    if (Date.now() > pending.expires) topupDone("The payment page has closed. Nothing was charged.", true);
    return;
  }
  if (now.status !== "paid") return topupDone({ expired: "The payment page closed without a payment. Nothing was charged.", cancelled: "The payment was cancelled. Nothing was charged." }[now.status] || "The payment did not go through. Nothing was charged.", true);
  const taxed = now.gst_percent != null && now.credited_micros != null;
  topupDone(`${rupees(taxed ? now.credited_micros : now.paid_micros)} was added to your wallet${taxed ? `: the ${rupees(now.paid_micros)} you paid, less ${now.gst_percent}% GST` : ""}.${now.receipt_number ? ` ${taxed ? "Tax invoice" : "Receipt"} ${now.receipt_number} has been emailed to you.` : ""}`);
  $("wallet-balance").textContent = rupees(now.balance_micros);
  $("topup_rupees").value = "";
  loadWallet();
  // Work that was refused for an empty wallet carries on from where it stopped.
  const taken = await invoke("cloud_carry_on").catch(() => 0);
  if (taken) { toast(`Payment received. Carrying on with ${taken === 1 ? "the recording" : `${taken} recordings`} that ${taken === 1 ? "was" : "were"} waiting for it.`, 7000); refreshList(); }
}
// The amount typed, when it is one that may be paid. Says so when it is not.
function topupAmount() {
  const o = wallet.options, typed = $("topup_rupees").value.trim(), amount = Number(typed);
  if (/^\d+$/.test(typed) && amount >= o.min_rupees && amount <= o.max_rupees) return amount;
  walletSay(`Enter a whole number of rupees from ${whole(o.min_rupees)} to ${whole(o.max_rupees)}.`, true);
  $("topup_rupees").focus();
  return 0;
}
// A payment by UPI is confirmed by a person, so it waits: the list says how
// each one stands, and is read again with the wallet.
function renderUpiRequests() {
  const list = wallet.requests || [], seen = wallet.upiSeen || {};
  $("upi-requests").hidden = !list.some((r) => r.status !== "paid");
  $("upi-requests").innerHTML = list.filter((r) => r.status !== "paid").map((r) => `<li>${esc(rupees(r.rupees * 1e6))} by UPI, UTR ${esc(r.utr)}: ${r.status === "pending" ? "waiting to be confirmed. The money is added once your payment is found." : `not confirmed. ${esc(r.note || "")} Nothing was added to your wallet.`}</li>`).join("");
  // One that was waiting and is now paid: say so, and carry on with work that waited for money.
  const paid = list.filter((r) => r.status === "paid" && seen[r.id] === "pending");
  wallet.upiSeen = Object.fromEntries(list.map((r) => [r.id, r.status]));
  if (!paid.length) return;
  const r = paid[0], taxed = r.gst_percent != null && r.credited_micros != null;
  walletSay(`Your UPI payment was confirmed: ${rupees(taxed ? r.credited_micros : r.paid_micros)} was added to your wallet.${r.receipt_number ? ` ${taxed ? "Tax invoice" : "Receipt"} ${r.receipt_number} has been emailed to you.` : ""}`);
  invoke("cloud_carry_on").then((taken) => { if (taken) { toast(`Payment confirmed. Carrying on with ${taken === 1 ? "the recording" : `${taken} recordings`} that ${taken === 1 ? "was" : "were"} waiting for it.`, 7000); refreshList(); } }).catch(() => {});
}
async function upiStart() {
  const amount = topupAmount();
  if (!amount) return;
  $("upi-start").disabled = true;
  walletSay("");
  try {
    wallet.upi = await invoke("cloud_upi_start", { rupees: amount });
    $("upi_utr").value = "";
    renderTopup();
  } catch (e) { walletSay(String(e), true); }
  $("upi-start").disabled = false;
}
async function upiPaid() {
  const utr = $("upi_utr").value.replace(/\s/g, "");
  if (!/^\d{12}$/.test(utr)) {
    walletSay(/[a-z]/i.test(utr) || utr.length > 12 ? "That looks like your UPI app's own transaction ID. Type the UTR instead: 12 digits with no letters, shown in the payment's details." : "The UTR is 12 digits with no letters. Your UPI app shows it in the payment's details.", true);
    $("upi_utr").focus();
    return;
  }
  $("upi-paid").disabled = true;
  try {
    await invoke("cloud_upi_paid", { id: wallet.upi.id, utr });
    wallet.upi = null;
    $("topup_rupees").value = "";
    walletSay("Thank you. Your payment was sent to be confirmed. The money is added once it is found, and you get an email.");
    renderTopup();
    loadWallet();
  } catch (e) { walletSay(String(e), true); }
  $("upi-paid").disabled = false;
}
async function askToPay() {
  const say = (text, bad) => { $("ask-status").textContent = text; $("ask-status").classList.toggle("warn", !!bad); };
  $("ask-send").disabled = true;
  say("Sending…");
  try {
    await invoke("cloud_ask_to_pay", { message: $("ask_message").value });
    $("ask_message").value = "";
    say("Sent. We will write to your account's email address.");
  } catch (e) { say(String(e), true); }
  $("ask-send").disabled = false;
}
async function topupPay() {
  const amount = topupAmount();
  if (!amount) return;
  $("topup-pay").disabled = true;
  walletSay("Opening the payment page…");
  try {
    const made = await invoke("cloud_topup_start", { rupees: amount });
    wallet.pending = { id: made.id, rupees: made.rupees, url: made.url, expires: Date.parse(made.expires_at) || Date.now() + 30 * 60000 };
    walletSay("");
    renderTopup();
    clearInterval(wallet.poll);
    wallet.poll = setInterval(topupCheck, 4000);
  } catch (e) { walletSay(String(e), true); }
  $("topup-pay").disabled = false;
}
$("topup-pay").onclick = topupPay;
$("upi-start").onclick = upiStart;
$("upi-paid").onclick = upiPaid;
$("upi_utr").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); upiPaid(); } });
$("upi-cancel").onclick = () => { wallet.upi = null; renderTopup(); walletSay("Cancelled. If you already paid, start again with the same amount and type your UTR."); };
$("ask-send").onclick = askToPay;
$("topup_rupees").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); if (wallet.options.enabled) topupPay(); else upiStart(); } });
$("topup_rupees").addEventListener("input", markAmount);
$("topup-amounts").addEventListener("click", (e) => {
  const b = e.target.closest("[data-rupees]");
  if (b) { $("topup_rupees").value = b.dataset.rupees; markAmount(); }
});
$("topup-links").addEventListener("click", (e) => {
  const b = e.target.closest("[data-open]");
  if (b) invoke("cloud_open", { url: b.dataset.open }).catch((err) => walletSay(String(err), true));
});
$("topup-again").onclick = () => wallet.pending && invoke("cloud_open", { url: wallet.pending.url }).catch((err) => walletSay(String(err), true));
$("topup-stop").onclick = () => topupDone("Stopped waiting. If you do pay on that page, the money is still added to your wallet: press Refresh to see it.");
$("wallet-refresh").onclick = () => { walletSay(""); loadWallet(); };
$("activity-more").onclick = () => loadActivity(false).catch((e) => walletSay(String(e), true));
$("activity").addEventListener("click", async (e) => {
  const b = e.target.closest("[data-receipt]");
  if (!b) return;
  b.disabled = true;
  try { await invoke("cloud_receipt", { id: b.dataset.receipt }); } catch (err) { walletSay(String(err), true); }
  b.disabled = false;
});
window.addEventListener("focus", topupCheck);
// A UPI payment is confirmed while the window is elsewhere, so the wallet is read again on return.
window.addEventListener("focus", () => { if ((wallet.requests || []).some((r) => r.status === "pending") && cloud.now && cloud.now.signed_in) loadWallet(); });
// What Potluck Cloud charged for a recording that used it: a short line
// under the date, which opens the breakdown. Asked again whenever the
// recording's work moves on, since each step adds to it.
const usage = { got: {}, open: null };
function usageRow(name, part, size, free) {
  if (!part.requests) return "";
  const freePart = part.charged_micros > 0 && free ? `, ${free} free` : "";
  return `<tr><th>${name}</th><td>${size}${freePart}<small>${whole(part.requests)} ${part.requests === 1 ? "request" : "requests"}</small></td><td class="amount">${part.charged_micros > 0 ? rupees(part.charged_micros) : "Free"}</td></tr>`;
}
function renderUsage(m) {
  const line = $("usage-line"), box = $("usage");
  const show = !!m.cloud_used && cloud.now.available;
  line.hidden = !show;
  if (!show) { box.hidden = true; return; }
  const got = usage.got[m.id];
  const u = got && got.usage;
  const none = u && !u.transcription.requests && !u.notes.requests;
  line.textContent = !cloud.now.signed_in ? "Potluck Cloud: sign in to see what this used"
    : got && got.error ? "Potluck Cloud: usage could not be read"
    : !u ? "Potluck Cloud: …"
    : none ? "Potluck Cloud: nothing charged yet"
    : `Potluck Cloud: ${u.charged_micros > 0 ? rupees(u.charged_micros) : "free"}`;
  const open = usage.open === m.id && cloud.now.signed_in && !!got;
  line.setAttribute("aria-expanded", String(open));
  box.hidden = !open;
  if (!open) return;
  if (got.error) { box.innerHTML = `<p>${esc(got.error)}</p>`; return; }
  if (none) { box.innerHTML = "<p>Potluck Cloud has charged nothing for this recording on the account signed in here. Work that failed is not charged, and work done while signed in to another account is listed on that account.</p>"; return; }
  const t = u.transcription, n = u.notes;
  const dates = u.first_at ? (when(u.first_at) === when(u.last_at) ? when(u.first_at) : `${when(u.first_at)} to ${when(u.last_at)}`) : "";
  box.innerHTML = `<table>${usageRow("Transcription", t, `${duration(t.seconds)} of audio`, t.free_seconds > 0 ? duration(t.free_seconds) : "")}${usageRow("Notes", n, `${whole(n.tokens)} tokens`, n.free_tokens > 0 ? whole(n.free_tokens) : "")}<tr class="total"><th>Total</th><td>${esc(dates)}</td><td class="amount">${u.charged_micros > 0 ? rupees(u.charged_micros) : "Free"}</td></tr></table>`
    + `<p>${u.charged_micros > 0 ? "Charged to your Potluck Cloud wallet." : "Paid for by your free allowance."} Transcribing again or rewriting the notes is new work and adds to these.</p>`;
}
async function loadUsage(m) {
  if (!m.cloud_used || !cloud.now.available || !cloud.now.signed_in) return;
  // One answer serves until the recording's work moves on.
  const stamp = `${cloud.now.email}|${m.status}|${m.duration_secs}`;
  const had = usage.got[m.id];
  if (had && had.stamp === stamp) return;
  usage.got[m.id] = { stamp, usage: had && had.usage };
  let got;
  try { got = { stamp, usage: await invoke("cloud_recording_usage", { id: m.id }) }; } catch (e) { got = { stamp, error: String(e) }; }
  if ((usage.got[m.id] || {}).stamp !== stamp) return;
  usage.got[m.id] = got;
  if (state.detail && state.detail.meta.id === m.id) renderUsage(state.detail.meta);
}
$("usage-line").onclick = () => {
  const m = state.detail && state.detail.meta;
  if (!m) return;
  if (!cloud.now.signed_in) { state.pane = "cloud"; openSettings(); return; }
  usage.open = usage.open === m.id ? null : m.id;
  renderUsage(m);
};
invoke("cloud_state").then(renderCloud, () => {}).then(async () => {
  // The settings may not be read yet when the sign-in is known.
  for (let i = 0; i < 40 && !state.cfg; i++) await new Promise((r) => setTimeout(r, 250));
  balanceMayHaveChanged();
});
$("check-updates").onclick = () => checkUpdate(true);

// First-run setup: three steps that look at the computer and leave the app
// ready to record. Nothing is saved until the last step, or Skip. The
// services offered are the ones in Settings, under the same names.
const SETUP_USUAL = { stt: { openai: "whisper-1", groq: "whisper-large-v3-turbo" }, llm: {} };
const setupServices = (kind) => [...$(`${kind}_service`).options].map((o) => [o.value, o.dataset.name || o.textContent]).filter(([k]) => k !== "local" && !SERVICES[kind][k].cli && !SERVICES[kind][k].cloud);
const TINY_GROUP = "TinyASR: about 70 languages";
const megabytes = (mb) => (mb >= 1000 ? (mb / 1000).toFixed(1) + " GB" : mb + " MB");
let setup = null;
async function openSetup() {
  const [info, models] = await Promise.all([invoke("computer"), invoke("local_models")]);
  const tools = (info.tools || []).filter((t) => t.found);
  const advice = info.advice || { local: true, model: (models.find((m) => m.suggested) || models[0]).id, why: "" };
  const service = (kind, name) => ({ service: name, url: SERVICES[kind][name].url || "", key: "", model: "", list: null, typed: false });
  setup = {
    step: 0, info, models, advice, tools,
    stt: { mode: advice.local ? "local" : "cloud", local: advice.model, ...service("stt", "openai") },
    llm: { choice: tools.length ? "cli" : "service", tool: tools.length ? tools[0].id : "", ...service("llm", "openai") },
    cloud: { email: cloud.now.email || "", code: "", sent: false, msg: "", bad: false },
    language: (state.cfg && state.cfg.language) || "auto",
  };
  $("setup").hidden = false;
  renderSetup();
  // If Ollama answers and has a model, it is the service offered first.
  invoke("remote_models", { provider: "openai", baseUrl: SERVICES.llm.ollama.url, apiKey: "", audioOnly: false })
    .then((list) => {
      if (!setup || !list.length || setup.llm.key || setup.llm.service !== "openai") return;
      Object.assign(setup.llm, service("llm", "ollama"), { list, model: list[0] });
      if (setup.step === 2) renderSetup();
    })
    .catch(() => {});
}
function setupOption(group, value, chosen, title, suggested, text, extra = "") {
  return `<label class="setup-opt${chosen ? " on" : ""}"><input type="radio" name="${group}" value="${esc(value)}"${chosen ? " checked" : ""}>
    <span class="setup-opt-body"><b>${esc(title)}</b>${suggested ? '<i class="setup-tag">Suggested</i>' : ""}<span class="setup-text">${text}</span>${chosen ? extra : ""}</span></label>`;
}
// Potluck Cloud as a choice: signed in already, or the same email and code
// as on its tab in Settings.
function setupCloud() {
  const c = setup.cloud;
  if (cloud.now.signed_in) return `<span class="setup-fields"><span class="setup-text">Signed in as <b>${esc(cloud.now.email)}</b>.</span></span>`;
  return `<span class="setup-fields">
    <span class="setup-row"><input type="email" data-set="cloud.email" value="${esc(c.email)}" placeholder="you@example.com" autocomplete="email" spellcheck="false" aria-label="Email"><button type="button" data-cloud="send">${c.sent ? "Send again" : "Send code"}</button></span>
    ${c.sent ? `<span class="setup-row"><input data-set="cloud.code" value="${esc(c.code)}" inputmode="numeric" maxlength="6" autocomplete="one-time-code" placeholder="6 digits from the email" aria-label="Code from the email"><button type="button" data-cloud="verify">Sign in</button></span>` : ""}
    <span class="setup-text${c.bad ? " warn" : ""}" role="status">${esc(c.msg || "There is no password: a six-digit code is emailed to you. An email that has not been used before becomes a new account.")}</span>
  </span>`;
}
async function setupCloudStep(what) {
  const c = setup.cloud, email = c.email.trim();
  const say = (msg, bad) => { Object.assign(c, { msg, bad: !!bad }); renderSetup(); };
  if (what === "send") {
    if (!email) return say("Enter your email address.", true);
    try {
      const sent = await invoke("cloud_send_code", { email });
      Object.assign(c, { sent: true, code: "" });
      say(`A code was sent to ${email}. It works once, for ${Math.round(sent.expires_in / 60)} minutes.`);
      $("setup-body").querySelector('[data-set="cloud.code"]')?.focus();
    } catch (e) { say(String(e), true); }
    return;
  }
  const code = c.code.replace(/\D/g, "");
  if (code.length !== 6) return say("Enter the six digits from the email.", true);
  try {
    const now = await invoke("cloud_verify", { email, code });
    Object.assign(c, { sent: false, code: "", msg: "", bad: false });
    renderCloud(now);
    if (setup) renderSetup();
  } catch (e) { say(String(e), true); }
}
// A service as in Settings: its address if it has one to enter, its key,
// and a model chosen from what the service lists or typed by hand.
function setupService(kind) {
  const s = setup[kind], svc = SERVICES[kind][s.service];
  const model = s.typed
    ? `<input data-set="${kind}.model" value="${esc(s.model)}" placeholder="Model name" aria-label="Model name">`
    : s.list ? `<select data-set="${kind}.model" aria-label="Model">${s.model ? "" : '<option value="" selected disabled>Choose a model…</option>'}${s.list.map((v) => `<option value="${esc(v)}"${v === s.model ? " selected" : ""}>${esc(v)}</option>`).join("")}<option value="${TYPE_IT}">Type a name instead…</option></select>` : "";
  return `<span class="setup-fields">
    <select data-set="${kind}.service" aria-label="Service">${setupServices(kind).map(([k, name]) => `<option value="${k}"${k === s.service ? " selected" : ""}>${esc(name)}</option>`).join("")}</select>
    ${svc.editable ? `<input data-set="${kind}.url" value="${esc(s.url)}" placeholder="Server address, such as http://localhost:8080/v1" aria-label="Server address">` : ""}
    <span class="setup-row"><input type="password" data-set="${kind}.key" value="${esc(s.key)}" placeholder="${svc.local ? "API key: leave empty if the server needs none" : "Paste your API key"}" autocomplete="off" aria-label="API key"><button type="button" data-check="${kind}">${svc.local ? "Load models" : "Check key"}</button></span>
    ${model}
    <span class="setup-text">A key is kept in this computer's ${setup.info.machine && setup.info.machine.os === "Windows" ? "Credential Manager" : "keychain"}, not in a file.</span>
  </span>`;
}
function renderSetup() {
  const { step, info, advice, models } = setup, m = info.machine || {};
  [...$("setup-steps").children].forEach((li, i) => { li.classList.toggle("on", i === step); li.classList.toggle("done", i < step); });
  $("setup-back").hidden = step === 0;
  $("setup-next").textContent = step === 2 ? "Finish" : "Continue";
  let html = "";
  if (step === 0) {
    const fact = (name, value) => `<dt>${name}</dt><dd>${value ? esc(String(value)) : '<span class="muted">Could not be read</span>'}</dd>`;
    html = `<h2 id="setup-title">Welcome to Potluck</h2>
      <p>Potluck records your calls, writes a transcript and turns it into notes. Two choices and it is ready: how to transcribe, and what writes the notes.</p>
      <h3>Your computer</h3>
      <dl class="setup-facts">${fact("System", m.os)}${fact("Processor", m.cpu)}${fact("Processor threads", m.cores)}${fact("Memory", m.ram_gb ? `${m.ram_gb} GB` : "")}${fact("Graphics", (m.gpu || []).join(", "))}</dl>
      <p class="setup-advice"><b>${advice.local ? "Suggested: transcribe on this computer." : "Suggested: transcribe with a cloud service."}</b> ${esc(advice.why)}</p>
      <p class="setup-text">This was read on your computer and is not sent anywhere.</p>`;
  } else if (step === 1) {
    const s = setup.stt, model = models.find((x) => x.id === s.local) || models[0];
    // Grouped by engine, as in Settings.
    const option = (x) => `<option value="${x.id}"${x.id === model.id ? " selected" : ""}>${esc(x.label)} · ${megabytes(x.size_mb)}${x.id === advice.model ? " · suggested for this computer" : ""}${x.downloaded ? " · downloaded" : ""}</option>`;
    const group = (label, engine) => `<optgroup label="${label}">${models.filter((x) => x.engine === engine).map(option).join("")}</optgroup>`;
    const local = `<span class="setup-fields">
      <select data-set="stt.local" aria-label="Speech model">${group("Whisper: about 100 languages", "whisper")}${group("Parakeet: English and 24 European languages", "parakeet")}${group(TINY_GROUP, "tinyasr")}</select>
      <span class="setup-text" id="setup-dl">${setupDownload(model)}</span></span>`;
    html = `<h2 id="setup-title">How should recordings be transcribed?</h2>
      ${setupOption("stt.mode", "local", s.mode === "local", "On this computer", advice.local, "Private: the audio never leaves your computer. Works offline.", local)}
      ${setupOption("stt.mode", "cloud", s.mode === "cloud", "With a service", !advice.local, "Fast on any computer. The audio is sent to the service or server you choose.", setupService("stt"))}
      ${cloud.now.available ? setupOption("stt.mode", "potluck", s.mode === "potluck", "With Potluck Cloud", false, "No API key to set up: you sign in with your email and pay as you go. The audio is sent to Potluck Cloud, which passes it to its speech model and keeps no copy.", setupCloud()) : ""}
      <h3>Which languages are spoken in your calls?</h3>
      <div id="setup-langs"></div>
      <p class="setup-text">${s.mode === "local" && model.engine === "tinyasr" ? "TinyASR downloads one small model for each group of languages, so tick every language you speak." : "Leave it at Detect the language, or tick the ones you speak to keep similar languages from being mixed up."} This does not translate.</p>
      <p class="setup-text">${esc(advice.why)}</p>`;
  } else {
    const l = setup.llm, any = setup.tools.length > 0;
    const names = (info.tools || []).map((t) => t.name).join(" or ");
    const cli = any ? setupOption("llm.choice", "cli", l.choice === "cli", `Your ${names} subscription`, true,
      `${setup.tools.map((t) => t.name).join(" and ")} ${setup.tools.length > 1 ? "were" : "was"} found on this computer. Potluck asks it to write the notes, using the account it is signed in to. No API key is needed.`,
      `<span class="setup-fields"><select data-set="llm.tool" aria-label="Assistant">${(info.tools || []).map((t) => `<option value="${t.id}"${t.id === l.tool ? " selected" : ""}${t.found ? "" : " disabled"}>${esc(t.name)}${t.found ? "" : " · not found"}</option>`).join("")}</select></span>`) : "";
    html = `<h2 id="setup-title">What should write the notes?</h2>
      ${any ? "" : `<p class="setup-text">${esc(names)} ${(info.tools || []).length > 1 ? "were" : "was"} not found on this computer, so an AI service is the way to start.</p>`}
      ${cli}
      ${setupOption("llm.choice", "service", l.choice === "service", "An AI service", !any, "The transcript is sent to the service or server you choose.", setupService("llm"))}
      ${cloud.now.available ? setupOption("llm.choice", "potluck", l.choice === "potluck", "Potluck Cloud", false, "No API key to set up: you sign in with your email and pay as you go. The transcript is sent to Potluck Cloud, which passes it to its model and keeps no copy.", setupCloud()) : ""}
      ${setupOption("llm.choice", "none", l.choice === "none", "No notes for now", false, "Keep the transcript only. You can turn notes on later in Settings.")}`;
  }
  $("setup-body").innerHTML = html;
  $("setup-body").scrollTop = 0;
  if (step === 1) {
    languagePicker($("setup-langs"), {
      value: () => setup.language,
      change: (setting) => { setup.language = setting; setupLanguageChanged(); },
      model: () => (setup.stt.mode === "local" ? setup.models.find((x) => x.id === setup.stt.local) || setup.models[0] : null),
      standIn: () => null,
    }).draw();
  }
}
const setupDownload = (model) => (model.downloaded ? "This model is already downloaded." : `Finishing the setup starts a one-time download of ${megabytes(model.missing_mb && model.missing_mb < model.size_mb ? model.missing_mb : model.size_mb)}.`);
// TinyASR's download follows the languages ticked.
let setupLanguageTimer = 0;
function setupLanguageChanged() {
  clearTimeout(setupLanguageTimer);
  setupLanguageTimer = setTimeout(async () => {
    if (!setup) return;
    const asked = setup.language, models = await invoke("local_models", { language: asked });
    if (!setup || setup.language !== asked) return;
    setup.models = models;
    const line = $("setup-dl"), model = models.find((x) => x.id === setup.stt.local);
    if (line && model) line.textContent = setupDownload(model);
  }, 200);
}
// Asks the service for its models, which also shows whether the key works.
async function setupCheck(kind) {
  const s = setup[kind], svc = SERVICES[kind][s.service];
  if (!svc.local && !s.key.trim()) { toast("Paste the API key first.", 3000); return false; }
  if (svc.editable && !s.url.trim()) { toast("Enter the server's address first.", 3000); return false; }
  let list;
  try {
    list = await call("remote_models", { provider: svc.provider === "chat_audio" ? "openai" : svc.provider, baseUrl: svc.editable ? s.url.trim() : svc.url || "", apiKey: s.key.trim(), audioOnly: kind === "stt" });
  } catch { return false; }
  if (!list.length) {
    // Some servers work without listing their models: the name can be typed.
    toast("The service listed no models. Type the model's name.", 5000);
    Object.assign(s, { list: null, typed: true });
    renderSetup();
    return false;
  }
  const usual = SETUP_USUAL[kind][s.service];
  Object.assign(s, { list, typed: false });
  if (!list.includes(s.model)) s.model = list.includes(usual) ? usual : "";
  renderSetup();
  return true;
}
$("setup-body").addEventListener("input", (e) => {
  const path = e.target.dataset.set;
  if (!path || e.target.type === "radio") return;
  const [kind, field] = path.split("."), s = setup[kind];
  if (field === "model" && e.target.value === TYPE_IT) { Object.assign(s, { typed: true, model: "" }); renderSetup(); $("setup-body").querySelector(`[data-set="${kind}.model"]`).focus(); return; }
  s[field] = e.target.value;
  // Another service has another address, other keys and other models.
  if (field === "service") { Object.assign(s, { url: SERVICES[kind][s.service].url || "", key: "", model: "", list: null, typed: false }); renderSetup(); }
  if (field === "key" || field === "url") { if (s.list) { Object.assign(s, { list: null, model: "" }); } }
  if (field === "local") renderSetup();
});
$("setup-body").addEventListener("change", (e) => {
  if (e.target.type !== "radio") return;
  const [kind, field] = e.target.name.split(".");
  setup[kind][field] = e.target.value;
  renderSetup();
});
$("setup-body").addEventListener("click", async (e) => {
  const step = e.target.closest("[data-cloud]");
  if (step) {
    step.disabled = true;
    await setupCloudStep(step.dataset.cloud);
    if (step.isConnected) step.disabled = false;
    return;
  }
  const b = e.target.closest("[data-check]");
  if (!b) return;
  b.disabled = true;
  if (!(await setupCheck(b.dataset.check)) && b.isConnected) b.disabled = false;
});
$("setup-back").onclick = () => { setup.step--; renderSetup(); };
$("setup-next").onclick = async () => {
  const next = $("setup-next");
  next.disabled = true;
  try {
    // A service needs a model before going on; asking for its list checks the key.
    const kind = setup.step === 1 && setup.stt.mode === "cloud" ? "stt" : setup.step === 2 && setup.llm.choice === "service" ? "llm" : null;
    if (kind) {
      const s = setup[kind];
      if (!s.list && !s.typed && !(await setupCheck(kind))) return;
      if (!s.model.trim()) { toast(s.typed ? "Type the model's name." : "Choose a model from the list.", 3000); return; }
    }
    const l = setup.llm, t = setup.stt;
    if ((setup.step === 1 ? t.mode : l.choice) === "potluck" && setup.step > 0 && !cloud.now.signed_in) { toast("Sign in to Potluck Cloud first, or choose another way.", 4000); return; }
    // Signed in for transcription: the same account can write the notes.
    if (setup.step === 1 && t.mode === "potluck" && l.choice === "service" && !l.key && !l.list) l.choice = "potluck";
    if (setup.step === 1 && t.mode === "cloud" && !l.key && !l.list && t.key && SERVICES.llm[t.service] && !SERVICES.llm[t.service].editable) {
      // The same company's key usually serves both.
      Object.assign(l, { service: t.service, url: SERVICES.llm[t.service].url || "", key: t.key });
    }
    if (setup.step < 2) { setup.step++; renderSetup(); return; }
    await finishSetup();
  } finally { next.disabled = false; }
};
async function finishSetup() {
  const c = structuredClone(await invoke("get_config")), s = setup.stt, l = setup.llm;
  const chosen = (kind, x) => { const svc = SERVICES[kind][x.service]; return { service: x.service, provider: svc.provider, base_url: svc.editable ? x.url.trim() : svc.url || "", api_key: x.key.trim(), model: x.model.trim() }; };
  const potluck = { service: "cloud", provider: "cloud", base_url: "", api_key: "", model: "" };
  if (s.mode === "local") Object.assign(c.stt, { service: "local", provider: "local", local_model: s.local });
  else if (s.mode === "potluck") Object.assign(c.stt, potluck);
  else Object.assign(c.stt, chosen("stt", s));
  c.write_notes = l.choice !== "none";
  if (l.choice === "potluck") Object.assign(c.llm, potluck);
  else if (l.choice === "service") Object.assign(c.llm, chosen("llm", l));
  else if (l.choice === "cli") Object.assign(c.llm, { service: l.tool, provider: l.tool, base_url: "", api_key: "", model: "default" });
  c.language = languageCodes(setup.language).join(", ") || "auto";
  c.setup_done = true;
  try { await call("save_config", { config: c }); } catch { return; }
  state.cfg = c;
  balanceMayHaveChanged();
  // Asked again, since what is downloaded depends on the languages just saved.
  const model = s.mode === "local" && (await invoke("local_models", { language: c.language }).catch(() => setup.models)).find((x) => x.id === s.local);
  setup = null;
  $("setup").hidden = true;
  if (!$("settings").hidden) openSettings();
  if (model && !model.downloaded) {
    // The download carries on while the app is used; its progress shows below.
    state.setupDownload = model.id;
    $("dl-btn").disabled = true;
    toast(`Downloading the speech model (${megabytes(model.missing_mb && model.missing_mb < model.size_mb ? model.missing_mb : model.size_mb)})…`, 60000);
    try { await call("download_model", { id: model.id, language: c.language }); toast("The speech model is downloaded. Potluck is ready: press Start recording when your call begins.", 8000); }
    catch { toast("The speech model did not download. Open Settings, then Transcript, to try again.", 10000); }
    state.setupDownload = null;
    // Settings shows this download too, so bring its line and buttons up to date.
    $("dl-btn").disabled = false;
    refreshLocalModels();
  } else {
    toast("Potluck is ready: press Start recording when your call begins.", 7000);
  }
}
$("setup-skip").onclick = async () => {
  const c = structuredClone(await invoke("get_config"));
  c.setup_done = true;
  try { await call("save_config", { config: c }); } catch { return; }
  state.cfg = c;
  balanceMayHaveChanged();
  setup = null;
  $("setup").hidden = true;
  toast("Setup skipped. Everything is in Settings, the icon at the top of the sidebar.", 7000);
};
$("run-setup").onclick = () => openSetup();

(async () => {
  state.cfg = await invoke("get_config");
  if (state.cfg.setup_done === false) openSetup();
  const rec = await invoke("recording_state");
  setRecording(!!rec, rec ? rec.elapsed : 0, !!rec && rec.paused, rec ? rec.part : 1, !!rec && rec.muted, !rec || rec.mic);
  await refreshList();
  if (state.cfg.check_updates !== false) setTimeout(() => checkUpdate(false), 4000);
  view("empty");
})();
