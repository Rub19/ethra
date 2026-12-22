const $ = (id) => document.getElementById(id);
const mmss = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const fr = (n) => Math.round(n).toLocaleString("fr-FR");
const img = (n) => `<img src="/img/${n}.webp" alt="">`;

const DRAKES = [
  { at: 300, dead: 385, side: "a", kind: "infernal" },
  { at: 685, dead: 740, side: "b", kind: "cloud" },
  { at: 1040, dead: 1075, side: "a", kind: "ocean" },
  { at: 1375, dead: 1450, side: "a", kind: "hextech" },
  { at: 1750, dead: 9999 },
];
const BARON = [{ at: 1200, dead: 1530 }, { at: 1890, dead: 9999 }];
const ITEMS = [
  { id: "i3020", name: "Chaussures de sorcier", price: 1100, from: 90, to: 390 },
  { id: "i3118", name: "Malfaisance", price: 2700, from: 390, to: 800 },
  { id: "i4645", name: "Flamme-ombre", price: 3200, from: 800, to: 1240 },
  { id: "i3089", name: "Coiffe de Rabadon", price: 3500, from: 1240, to: 1680 },
  { id: "i3157", name: "Sablier de Zhonya", price: 3250, from: 1680, to: 2080 },
];
const ORDER = [0, 2, 1, 0, 0, 3, 0, 2, 0, 2, 3, 2, 2, 1, 1, 3, 1, 1];
const LANES = [["Top", -0.06], ["Jungle", 0.05], ["Mid", 0.12], ["Bot", 0.04], ["Support", -0.03]];
const MARKS = [[60, "Départ"], [360, "Larves"], [900, "Héraut"], [1200, "Nashor"], [1560, "Inhibiteur"], [2040, "Âme"]];

const wave = (t, k) => Math.sin(t / 97 + k) * 0.6 + Math.sin(t / 41 + k * 2) * 0.4;
const level = (t) => Math.min(18, 1 + Math.floor(t / 105));
const STATS = [
  ["CS par min", (t) => 7.6 + wave(t, 1) * 0.7, () => 7.2, 1],
  ["Or par min", (t) => 405 + t / 25 + wave(t, 2) * 22, (t) => 398 + t / 30, 0],
  ["Participation", (t) => 58 + wave(t, 3) * 9, () => 55, 0],
  ["KDA", (t) => 3.4 + wave(t, 4) * 0.9, () => 3, 1],
  ["Niveau", level, (t) => level(Math.max(0, t - 45)), 0],
];

function objective(list, t) {
  const next = list.find((o) => t < o.dead);
  return next.at <= t ? 0 : next.at - t;
}

function render(t) {
  const box = (icon, s) => `<span class="${s === 0 ? "live" : s <= 60 ? "soon" : ""}">${img(icon)}<b>${s === 0 ? "En vie" : mmss(s)}</b></span>`;
  const objs = [box("dragon", objective(DRAKES, t))];
  if (t < 640) objs.push(box("grub", Math.max(0, 360 - t)));
  else if (t < 1130) objs.push(box("riftherald", Math.max(0, 900 - t)));
  objs.push(box("baron", objective(BARON, t)));
  $("objs").innerHTML = objs.join("");
  for (const s of ["a", "b"]) {
    const got = DRAKES.filter((d) => d.side === s && d.dead <= t);
    $("d" + s).innerHTML = [0, 1, 2, 3].map((i) => (got[i] ? img("dragon_" + got[i].kind) : "<i></i>")).join("");
  }
  $("perf").innerHTML = STATS.map(([label, f, goal, d]) => {
    const pts = Array.from({ length: 10 }, (_, i) => f(Math.max(60, t - (9 - i) * 25)));
    const lo = Math.min(...pts), span = Math.max(...pts) - lo || 1;
    const line = pts.map((v, i) => `${(i * 34) / 9},${13 - ((v - lo) / span) * 12}`).join(" ");
    const v = f(t), g = goal(t);
    return `<div class="row"><span>${label}</span><span class="${v >= g ? "up" : "down"}"><b>${v.toFixed(d).replace(".", ",")}</b><small>/${g.toFixed(d).replace(".", ",")}</small></span><svg class="${v >= g ? "up" : "down"}" viewBox="0 0 34 14"><polyline points="${line}"/></svg></div>`;
  }).join("");
  const it = ITEMS.find((i) => t < i.to) || ITEMS.at(-1);
  const part = Math.min(1, Math.max(0, (t - it.from) / (it.to - it.from - 25)));
  const left = Math.ceil((it.price * (1 - part)) / 10) * 10;
  $("buy").innerHTML = `<div class="next ${left ? "" : "ok"}">${img(it.id)}<span>${it.name}<b>${left ? "encore " + fr(left) : "Tu peux l'acheter"}</b></span></div><div class="gauge"><i style="width:${part * 100}%"></i></div><div class="path">${ITEMS.map((i) => `<img src="/img/${i.id}.webp" alt="" class="${t >= i.to ? "got" : ""}">`).join("")}</div>`;
  const up = ORDER[level(t) - 1];
  $("spells").innerHTML = ["ahriq", "ahriw", "ahrie", "ahrir"].map((s, i) => `<div class="${i === up ? "on" : ""}">${img(s)}</div>`).join("");
  $("inhib").textContent = t >= 1560 && t < 1860 ? mmss(1860 - t) : "";
  const base = (t / 60) * 330;
  const rows = LANES.map(([n, k], i) => [n, base * (k + wave(t, i) * 0.02)]);
  const sum = rows.reduce((a, r) => a + r[1], 0);
  $("ga").textContent = fr(base * 5 + sum / 2);
  $("gb").textContent = fr(base * 5 - sum / 2);
  $("gd").textContent = "Or des objets";
  $("rows").innerHTML = rows.map(([n, v]) => `<div class="lane"><span>${n}</span><span class="gap ${v >= 0 ? "ca" : "cb"}">${v >= 0 ? "‹ " : ""}${fr(Math.abs(v))}${v < 0 ? " ›" : ""}</span><span>${n}</span></div>`).join("");
  $("now").textContent = mmss(t);
  $("clock").setAttribute("aria-valuetext", mmss(t));
  $("clock").style.setProperty("--p", `calc(11px + (100% - 22px) * ${(t - 60) / 2040})`);
}

function say(t) {
  if ($("tab").getAttribute("aria-pressed") === "true") return "Avec Tab, l'or des deux équipes apparaît sur le tableau des scores, et l'écart poste par poste.";
  if (t < 300) return "Avant 5 minutes : Kairo compte vers le premier dragon et te montre la compétence à monter.";
  if (t < 640) return "Les larves arrivent à 6 minutes. Le chrono passe en orange une minute avant.";
  if (t < 1130) return "Le Héraut remplace les larves à 15 minutes. Les dragons pris s'ajoutent sous les timers, équipe par équipe.";
  if (t < 1560) return "Nashor apparaît à 20 minutes. Ton prochain objet et l'or qui te manque restent à droite.";
  if (t < 1860) return "Un inhibiteur est tombé : son retour s'affiche à sa place, sur la minicarte.";
  return "Quatrième dragon en vue. Ton équipe en a trois : c'est celui de l'âme.";
}

const clock = $("clock");
let t = Number(clock.value), timer = 0;
const show = () => {
  render(t);
  const s = say(t);
  if ($("say").textContent !== s) $("say").textContent = s;
};
const stop = () => {
  clearInterval(timer);
  timer = 0;
  $("run").classList.remove("on");
  $("run").setAttribute("aria-label", "Lancer la partie");
};
const go = (v) => {
  t = v;
  clock.value = v;
  show();
};
const start = () => {
  if (t >= 2100) t = 60;
  $("run").classList.add("on");
  $("run").setAttribute("aria-label", "Mettre en pause");
  timer = setInterval(() => (t >= 2100 ? stop() : go(t + 5)), 160);
};
clock.addEventListener("input", () => { stop(); t = Number(clock.value); show(); });
$("run").addEventListener("click", () => (timer ? stop() : start()));
$("tab").addEventListener("click", () => {
  const on = $("tab").getAttribute("aria-pressed") !== "true";
  $("tab").setAttribute("aria-pressed", on);
  $("board").hidden = !on;
  $("stage").classList.toggle("tabbed", on);
  show();
});
$("marks").append(...MARKS.map(([at, name]) => {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = name;
  b.style.left = `calc(11px + (100% - 22px) * ${(at - 60) / 2040})`;
  b.onclick = () => { stop(); go(at); };
  return b;
}));
show();
if (!matchMedia("(prefers-reduced-motion:reduce)").matches) start();

const PAGES = [
  ["accueil", "Accueil", "Ton rang, tes dernières parties et tes stats du moment, dès que tu ouvres l'app."],
  ["profil", "Profil", "Tes champions, tes duos et tes performances face aux joueurs de ton rang."],
  ["champions", "Champions", "La tier list du patch, avec les champions les plus joués sur chaque lane."],
  ["build", "Build", "Runes, sorts, objets et ordre des compétences, prêts à envoyer dans le client."],
  ["overlays", "Overlays", "Chaque bloc a sa page : tu le déplaces, tu changes sa taille, tu choisis quand il s'affiche."],
];
const tabs = $("tabs");
const pick = (i) => {
  [...tabs.children].forEach((b, k) => { b.setAttribute("aria-selected", k === i); b.tabIndex = k === i ? 0 : -1; });
  $("shot").src = `/img/app-${PAGES[i][0]}.webp`;
  $("shot").alt = `Page ${PAGES[i][1]} de Kairo`;
  $("cap").textContent = PAGES[i][2];
};
PAGES.forEach(([, name], i) => {
  const b = document.createElement("button");
  b.type = "button";
  b.role = "tab";
  b.textContent = name;
  b.onclick = () => pick(i);
  tabs.append(b);
});
tabs.addEventListener("keydown", (e) => {
  const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (!d) return;
  const i = ([...tabs.children].indexOf(document.activeElement) + d + PAGES.length) % PAGES.length;
  pick(i);
  tabs.children[i].focus();
});
pick(0);

fetch("https://api.github.com/repos/Rub19/ethra/releases/latest")
  .then((r) => (r.ok ? r.json() : Promise.reject()))
  .then((r) => {
    const exe = r.assets.find((a) => a.name.endsWith("setup.exe"));
    if (!exe) return;
    document.querySelectorAll("[data-dl]").forEach((a) => (a.href = exe.browser_download_url));
    document.querySelector("[data-version]").textContent = `Gratuit, sans compte. Version ${r.tag_name.replace("v", "")}`;
  })
  .catch(() => {});
