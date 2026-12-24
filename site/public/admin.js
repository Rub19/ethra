const vue = document.getElementById("vue"), quit = document.getElementById("sortir"), tip = document.getElementById("bulle");
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const num = (n) => Number(n || 0).toLocaleString("fr-FR");
const date = (d) => new Date(d.length === 10 ? d + "T12:00:00" : d).toLocaleDateString("fr-FR", { day: "numeric", month: "short", year: "numeric" });
const land = new Intl.DisplayNames(["fr"], { type: "region" });
const NAMES = {
  pays: (n) => (n === "??" ? "Inconnu" : land.of(n)),
  origine: (n) => (n === "directe" ? "Accès direct ou inconnu" : n),
  appareil: (n) => (n === "mobile" ? "Téléphone" : "Ordinateur"),
};
const METRICS = { page: "Pages vues", arrivee: "Visites", telechargement: "Clics sur Télécharger" };
let span = 30, metric = "page", data;

function login(msg = "") {
  quit.hidden = true;
  tip.hidden = true;
  vue.innerHTML = `<form class="login"><h1>Page admin</h1><label for="cle">Clé d'admin</label><input id="cle" class="field" type="password" autocomplete="current-password" required><button class="btn">Entrer</button><p class="msg" role="alert">${esc(msg)}</p></form>`;
  vue.querySelector("form").onsubmit = async (e) => {
    e.preventDefault();
    const r = await fetch("/api/admin/entrer", { method: "POST", body: document.getElementById("cle").value }).catch(() => null);
    if (r?.ok) return load();
    login((await r?.json().catch(() => null))?.erreur || "Le serveur ne répond pas.");
    document.getElementById("cle").focus();
  };
}

const total = (type) => data.noms.filter((x) => x.type === type).reduce((n, x) => n + x.n, 0);

function tile(label, type) {
  const now = total(type), old = data.avant.find((x) => x.type === type)?.n || 0;
  const diff = Math.round((now / old - 1) * 100);
  return `<div class="box"><span>${label}</span><b>${num(now)}</b><small>${old ? `${diff < 0 ? "−" : "+"}${Math.abs(diff)} % par rapport à la période d'avant` : "Rien avant pour comparer"}</small></div>`;
}

function bars(title, type, note = "") {
  const all = data.noms.filter((x) => x.type === type), sum = total(type), list = all.slice(0, 10);
  const name = NAMES[type] || ((n) => n);
  const row = (x) => `<li><p><span>${esc(name(x.nom))}</span><span class="n">${num(x.n)} <small class="muted">${Math.round((x.n / sum) * 100)} %</small></span></p><div class="meter"><i style="width:${(x.n / list[0].n) * 100}%"></i></div></li>`;
  return `<section class="box"><h2>${title}</h2>${list.length ? `<ul class="bars">${list.map(row).join("")}</ul>` : '<p class="muted">Rien pour cette période.</p>'}${note && `<p class="sub">${note}</p>`}</section>`;
}

const seg = (list, on, key, label) => `<div class="seg" role="group" aria-label="${label}">${list.map(([v, l]) => `<button type="button" data-${key}="${v}"${String(v) === String(on) ? ' aria-current="true"' : ""}>${l}</button>`).join("")}</div>`;

function render() {
  const byDay = Object.fromEntries(data.parJour.filter((x) => x.type === metric).map((x) => [x.jour, x.n]));
  const top = Math.max(0, ...Object.values(byDay));
  const v = data.versions;
  const bar = (j) => `<button type="button" aria-label="${date(j)} : ${num(byDay[j])}" data-tip="${date(j)}\n${num(byDay[j])}"><i style="height:${((byDay[j] || 0) / (top || 1)) * 100}%"></i></button>`;
  const line = (x) => `<tr><td>${esc(x.version)}</td><td>${date(x.date)}</td><td class="n">${num(x.installeurs)}</td><td class="n">${num(x.verifications)}</td></tr>`;
  vue.innerHTML = `
<div class="head"><div><h1>Statistiques</h1><p class="sub">Des totaux par jour, sans aucune donnée sur les personnes.</p></div>${seg([[1, "Aujourd'hui"], [7, "7 jours"], [30, "30 jours"], [90, "90 jours"], [365, "1 an"]], span, "span", "Période")}</div>
<div class="tiles">${tile("Visites", "arrivee")}${tile("Pages vues", "page")}${tile("Clics sur Télécharger", "telechargement")}<div class="box"><span>Installeurs téléchargés</span><b>${v ? num(v.reduce((n, x) => n + x.installeurs, 0)) : "–"}</b><small>${v ? "Depuis le début, selon GitHub" : "GitHub ne répond pas"}</small></div></div>
<section class="box chart"><h2>${METRICS[metric]} par jour<small>Maximum : ${num(top)}</small></h2>${seg(Object.entries(METRICS), metric, "metric", "Mesure")}<div class="plot${span > 100 ? " dense" : ""}">${data.jours.map(bar).join("")}</div><div class="axis"><span>${date(data.jours[0])}</span><span>${date(data.jours.at(-1))}</span></div></section>
<div class="lists">${bars("Pages les plus vues", "page")}${bars("D'où viennent les visites", "origine")}${bars("Pays", "pays")}${bars("Appareils", "appareil")}${bars("Données demandées aux sources", "source", "Les réponses déjà en mémoire ne comptent pas.")}${bars("Erreurs des sources", "erreur")}</div>
<section class="box"><h2>Versions de l'app</h2>${v?.length ? `<table class="tbl"><thead><tr><th>Version</th><th>Date</th><th>Installeurs</th><th>Recherches de mise à jour</th></tr></thead><tbody>${v.map(line).join("")}</tbody></table>` : '<p class="muted">GitHub ne répond pas pour le moment.</p>'}<p class="sub">Un installeur téléchargé n'est pas forcément une nouvelle personne : les mises à jour comptent aussi.</p></section>`;
}

async function load() {
  const r = await fetch("/api/admin/stats?jours=" + span).catch(() => null);
  if (r?.status === 401) return login();
  if (!r?.ok) return login((await r?.json().catch(() => null))?.erreur || "Le serveur ne répond pas.");
  data = await r.json();
  quit.hidden = false;
  render();
}

vue.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (b?.dataset.span) { span = +b.dataset.span; load(); }
  if (b?.dataset.metric) { metric = b.dataset.metric; render(); }
});
const show = (e) => {
  const b = e.target.closest?.("[data-tip]");
  tip.hidden = !b;
  if (!b) return;
  tip.textContent = b.dataset.tip;
  const r = b.getBoundingClientRect();
  tip.style.top = r.top - 8 + "px";
  tip.style.left = Math.min(innerWidth - tip.offsetWidth - 8, Math.max(8, r.left + r.width / 2 - tip.offsetWidth / 2)) + "px";
};
vue.addEventListener("pointerover", show);
vue.addEventListener("focusin", show);
vue.addEventListener("pointerleave", () => (tip.hidden = true));
quit.onclick = async () => {
  await fetch("/api/admin/sortir", { method: "POST" }).catch(() => {});
  login();
};
load();
