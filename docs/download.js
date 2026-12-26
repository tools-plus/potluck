// Download buttons: point each one straight at the newest installer for its
// system. Until GitHub answers (or if it does not), they open the release page.
const dl = [...document.querySelectorAll("[data-dl]")];
if (dl.length) {
  const mine = /Mac/i.test(navigator.platform) ? "mac" : /Win/i.test(navigator.platform) ? "win" : "";
  dl.forEach((a) => a.classList.toggle("primary", a.dataset.dl === mine));
  fetch("https://api.github.com/repos/tools-plus/potluck/releases/latest")
    .then((r) => (r.ok ? r.json() : null))
    .then((rel) => {
      if (!rel) return;
      const pick = { mac: /\.dmg$/, win: /-setup\.exe$/, msi: /\.msi$/ };
      dl.forEach((a) => {
        const file = rel.assets.find((x) => pick[a.dataset.dl].test(x.name));
        if (file) { a.href = file.browser_download_url; a.title = `${file.name} (${rel.tag_name})`; }
      });
      document.querySelectorAll("[data-version-wrap]").forEach((el) => (el.hidden = false));
      document.querySelectorAll("[data-version]").forEach((el) => (el.textContent = rel.tag_name.replace(/^v/, "")));
    })
    .catch(() => {});
}
