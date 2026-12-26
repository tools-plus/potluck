// Shared by every page: the sidebar, search, "on this page" list and the
// previous/next links. To add a page, add it to PAGES and copy an existing
// page's shell.
const PAGES = [
  ["Start"],
  ["index.html", "Overview"],
  ["install.html", "Install and update"],
  ["first-recording.html", "First recording"],
  ["Using it"],
  ["recording.html", "Recording"],
  ["transcription.html", "Transcription"],
  ["speakers.html", "Speakers"],
  ["notes.html", "Notes"],
  ["import-export.html", "Import and export"],
  ["assistants.html", "AI assistant access"],
  ["Reference"],
  ["settings.html", "Settings"],
  ["files.html", "Files and keys"],
  ["privacy.html", "Privacy and consent"],
  ["troubleshooting.html", "Troubleshooting"],
  ["building.html", "Building from source"],
];
const here = location.pathname.split("/").pop() || "index.html";
const pages = PAGES.filter((p) => p.length === 2);
const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const side = document.getElementById("side");
side.innerHTML =
  `<a class="brand" href="../" title="Potluck home"><img src="../logo.png" alt=""><span class="nm wm">Pot<i>luck</i></span></a>
   <p class="tag">Bring your own model to the meeting.</p>
   <input class="search" id="q" type="search" placeholder="Search the docs" aria-label="Search the docs">
   <div class="hits" id="hits" hidden></div>
   <nav id="nav">` +
  PAGES.map((p) => (p.length === 1 ? `<div class="grp">${p[0]}</div>` : `<a href="${p[0]}"${p[0] === here ? ' class="on" aria-current="page"' : ""}>${p[1]}</a>`)).join("") +
  `</nav><div class="links">
     <a href="https://github.com/tools-plus/potluck" title="Potluck on GitHub" aria-label="Potluck on GitHub"><svg viewBox="0 0 16 16" width="20" height="20" aria-hidden="true"><path fill="currentColor" d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"/></svg></a>
     <a href="install.html" title="Download" aria-label="Download"><svg viewBox="0 0 16 16" width="20" height="20" aria-hidden="true"><path fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" d="M8 2v8m0 0L4.8 6.8M8 10l3.2-3.2M2.5 13.5h11"/></svg></a>
   </div>`;
// The phone menu: a drawer with a backdrop. It closes on the backdrop, on
// Escape and when a link is chosen.
const menu = document.getElementById("menu");
const scrim = document.body.appendChild(Object.assign(document.createElement("div"), { className: "scrim" }));
const drawer = (open) => {
  side.classList.toggle("open", open);
  document.body.classList.toggle("nav-open", open);
  menu.setAttribute("aria-expanded", open);
};
menu.setAttribute("aria-controls", "side");
menu.setAttribute("aria-expanded", "false");
menu.onclick = () => drawer(!side.classList.contains("open"));
scrim.onclick = () => drawer(false);
addEventListener("keydown", (e) => { if (e.key === "Escape") drawer(false); });
side.addEventListener("click", (e) => { if (e.target.closest("a")) drawer(false); });

// On this page
const main = document.querySelector("main");
const heads = [...main.querySelectorAll("h2[id], h3[id], .setting[id]")];
const toc = document.getElementById("toc");
if (heads.length > 1) {
  const name = (h) => (h.classList.contains("setting") ? h.querySelector("h3") : h).textContent;
  toc.innerHTML = "<b>On this page</b>" + heads.map((h) => `<a href="#${h.id}"${h.tagName === "H2" ? "" : ' class="sub"'}>${esc(name(h))}</a>`).join("");
  const links = [...toc.querySelectorAll("a")];
  let picked = null; // the entry just clicked, kept until the reader scrolls on
  const mark = () => {
    let on = 0;
    heads.forEach((h, i) => { if (h.getBoundingClientRect().top < 120) on = i; });
    if (innerHeight + scrollY >= document.documentElement.scrollHeight - 2) on = heads.length - 1;
    if (picked !== null) {
      const top = heads[picked].getBoundingClientRect().top;
      if (top >= 0 && top < innerHeight) on = picked;
    }
    links.forEach((a, i) => a.classList.toggle("on", i === on));
    // Keep the marked entry in sight when the list is longer than the window.
    const a = links[on];
    if (a.offsetTop < toc.scrollTop + 40) toc.scrollTop = a.offsetTop - 40;
    else if (a.offsetTop + a.offsetHeight > toc.scrollTop + toc.clientHeight - 20) toc.scrollTop = a.offsetTop + a.offsetHeight - toc.clientHeight + 20;
  };
  links.forEach((a, i) => a.addEventListener("click", () => { picked = i; setTimeout(mark, 0); }));
  ["wheel", "touchmove", "keydown"].forEach((ev) => addEventListener(ev, () => (picked = null), { passive: true }));
  if (location.hash) picked = heads.findIndex((h) => "#" + h.id === location.hash), picked = picked < 0 ? null : picked;
  addEventListener("scroll", mark, { passive: true });
  mark();
}

// Previous and next
const at = pages.findIndex((p) => p[0] === here);
if (at >= 0) {
  const prev = pages[at - 1], next = pages[at + 1];
  main.insertAdjacentHTML("beforeend",
    `<div class="pager">${prev ? `<a href="${prev[0]}"><small>Previous</small>${prev[1]}</a>` : ""}${next ? `<a class="next" href="${next[0]}"><small>Next</small>${next[1]}</a>` : ""}</div>
     <p class="foot">Potluck is free software under the GNU General Public License v3.0 or later. It comes with no warranty.</p>`);
}

// Search: reads the other pages the first time the box is used.
let index;
async function build() {
  const out = [];
  await Promise.all(pages.map(async ([url, title]) => {
    try {
      const doc = new DOMParser().parseFromString(await (await fetch(url)).text(), "text/html");
      let cur = { url, page: title, head: title, text: "" };
      out.push(cur);
      for (const el of doc.querySelector("main").children) {
        if (/^H[23]$/.test(el.tagName) || el.classList.contains("setting")) {
          const h = el.classList.contains("setting") ? el.querySelector("h3") : el;
          cur = { url: `${url}#${el.id}`, page: title, head: h.textContent, text: el.classList.contains("setting") ? el.textContent : "" };
          out.push(cur);
        } else cur.text += " " + el.textContent;
      }
    } catch {}
  }));
  return out;
}
const q = document.getElementById("q"), hits = document.getElementById("hits"), nav = document.getElementById("nav");
q.addEventListener("input", async () => {
  const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
  hits.hidden = !words.length;
  nav.hidden = !!words.length;
  if (!words.length) return;
  index = index || build();
  const found = (await index)
    .map((s) => {
      const head = s.head.toLowerCase(), text = s.text.toLowerCase();
      if (!words.every((w) => head.includes(w) || text.includes(w))) return null;
      return { s, score: words.filter((w) => head.includes(w)).length };
    })
    .filter(Boolean).sort((a, b) => b.score - a.score).slice(0, 12);
  hits.innerHTML = found.length ? found.map(({ s }) => `<a href="${s.url}">${esc(s.head)}<small>${esc(s.page)}</small></a>`).join("") : "<p>Nothing found.</p>";
});
q.addEventListener("keydown", (e) => {
  const first = hits.querySelector("a");
  if (e.key === "Enter" && first) location.href = first.href;
});
