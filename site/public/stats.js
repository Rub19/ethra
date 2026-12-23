import outils from "/outils.js";
import analyses from "/analyses.js";

const DD = "https://ddragon.leagueoflegends.com";
const CD = "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/";
const ROLES = { top: "Top", jungle: "Jungle", mid: "Mid", adc: "Bot", support: "Support" };
const TIERS = ["OP", "S", "A", "B", "C", "D"];
const RANKS = { IRON: "Fer", BRONZE: "Bronze", SILVER: "Argent", GOLD: "Or", PLATINUM: "Platine", EMERALD: "Émeraude", DIAMOND: "Diamant", MASTER: "Maître", GRANDMASTER: "Grand maître", CHALLENGER: "Challenger" };
const QUEUES = { SOLORANKED: "Classé Solo/Duo", FLEXRANKED: "Classé Flex", NORMAL: "Normale", ARAM: "ARAM", ARENA: "Arena", URF: "URF" };
const REGIONS = ["euw", "eune", "na", "kr", "br", "tr", "jp", "lan", "las", "oce", "me", "vn", "sg", "tw"];
const LEAGUES = ["lec", "lck", "lpl", "lcs", "cblol", "lcp", "worlds", "msi"];
const SHARDS = { 5001: "healthscaling", 5005: "attackspeed", 5007: "cdrscaling", 5008: "adaptiveforce", 5010: "movementspeed", 5011: "healthplus", 5013: "tenacity" };
const SHARD = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/statmods/statmods";

class Html extends String {}
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const de = (n) => (/^[AEIOUÉ]/.test(n) ? "d'" : "de ") + n;
const flat = (v) => (Array.isArray(v) ? v.map(flat).join("") : v instanceof Html ? v : v === false || v == null ? "" : esc(v));
const h = (s, ...v) => new Html(s.reduce((a, x, i) => a + flat(v[i - 1]) + x));
const vue = document.getElementById("vue");
const pct = (v, d = 0) => (v * 100).toFixed(d).replace(".", ",") + "\u00a0%";
const num = (v) => Math.round(v).toLocaleString("fr-FR");
const norm = (s) => s.normalize("NFD").replace(/[^a-z0-9]/gi, "").toLowerCase();
const cur = (on) => new Html(on ? ' aria-current="true"' : "");
const tone = (v) => (v >= 0.515 ? "good" : v < 0.485 ? "bad" : "");

const memo = {};
const json = (u) => (memo[u] ||= fetch(u).then(async (r) => {
  if (!r.ok) throw new Error((await r.json().catch(() => ({}))).erreur || "Donnée introuvable.");
  return r.json();
}).catch((e) => { delete memo[u]; throw e; }));
const api = (path, args = {}) => json("/api/" + path + "?" + new URLSearchParams({ ...args, v: 3 }));

let S;
async function base() {
  if (S) return S;
  const v = (await json(DD + "/api/versions.json"))[0];
  const f = (n) => json(`${DD}/cdn/${v}/data/fr_FR/${n}.json`);
  const [c, i, r, s] = await Promise.all([f("champion"), f("item"), f("runesReforged"), f("summoner")]);
  const champs = Object.values(c.data).map((x) => ({ id: +x.key, slug: x.id, name: x.name, k: norm(x.id), n: norm(x.name) }));
  const runes = {};
  for (const t of r) {
    runes[t.id] = t;
    t.slots.flatMap((x) => x.runes).forEach((x) => (runes[x.id] = x));
  }
  const [a, b] = v.split(".");
  return (S = { v, patch: `${+a + 10}.${b}`, champs, byId: Object.fromEntries(champs.map((x) => [x.id, x])), items: i.data, runes, spells: Object.fromEntries(Object.values(s.data).map((x) => [x.key, x])) });
}
const find = (name) => {
  const k = norm(name || "");
  return S.champs.find((c) => c.k === k || c.n === k) || (k.length > 3 && S.champs.find((c) => k.startsWith(c.k)));
};
const opKey = (c) => ({ MonkeyKing: "WUKONG", Nunu: "NUNU_WILLUMP", KogMaw: "KOGMAW", RekSai: "REKSAI" })[c.slug] || c.slug.replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase();
const pic = (u, alt = "", cls = "") => h`<img class="ic ${cls}" src="${u}" alt="${alt}" title="${alt}" loading="lazy">`;
const face = (c, cls) => (c ? pic(`${DD}/cdn/${S.v}/img/champion/${c.slug}.png`, c.name, cls) : "");
const item = (i, cls = "s") => (i && S.items[i] ? pic(`${DD}/cdn/${S.v}/img/item/${i}.png`, S.items[i].name, cls) : "");
const spell = (i, cls = "s") => (S.spells[i] ? pic(`${DD}/cdn/${S.v}/img/spell/${S.spells[i].image.full}`, S.spells[i].name, cls) : "");
const rune = (i, cls = "") => (S.runes[i] ? pic(`${DD}/cdn/img/${S.runes[i].icon}`, S.runes[i].name, "o " + cls) : "");
const shard = (i) => (SHARDS[i] ? pic(`${SHARD}${SHARDS[i]}icon.png`, "", "o s") : "");
const splash = (c) => `${DD}/cdn/img/champion/splash/${c.slug}_0.jpg`;
const crest = (t) => pic(`${CD}${t.toLowerCase()}.svg`, "", "o s");
const tier = (t) => h`<span class="tier t${t}">${TIERS[t] ?? "?"}</span>`;
const champ = (c, sub, role) => (c ? h`<a class="who" href="/champion/${c.slug}${role ? "/" + role : ""}">${face(c)}<span>${c.name}${sub ? h`<small>${sub}</small>` : ""}</span></a>` : "");
const rankText = (t) => (t?.tier ? `${RANKS[t.tier] || t.tier}${["MASTER", "GRANDMASTER", "CHALLENGER"].includes(t.tier) ? "" : " " + t.division}, ${num(t.lp)}\u00a0LP` : "Non classé");
const profile = (r, n, t) => `/joueur/${r}/${encodeURIComponent(n)}-${encodeURIComponent(t)}`;
const regions = (on) => h`<select name="region" aria-label="Région">${REGIONS.map((r) => h`<option value="${r}" ${new Html(r === on ? "selected" : "")}>${r.toUpperCase()}</option>`)}</select>`;
const seg = (list, on, href, label) => h`<div class="seg" role="navigation" aria-label="${label}">${list.map(([k, l]) => h`<a href="${href(k)}"${cur(k === on)}>${l}</a>`)}</div>`;
const roles = (on, href, all) => seg([...(all ? [["", "Tous"]] : []), ...Object.entries(ROLES)], on, href, "Rôle");
const searchBox = (r = localStorage.region || "euw") => h`<form class="find" data-find role="search"><input name="q" autocomplete="off" spellcheck="false" placeholder="Nom#TAG ou champion" aria-label="Joueur ou champion">${regions(r)}<button class="btn">Chercher</button><div class="hint"></div></form>`;

async function meta() {
  const m = await api("meta");
  return Object.entries(m).flatMap(([role, l]) => l.map((x) => ({ ...x, role, win_rate: x.win / x.play, c: find(x.champion) }))).filter((x) => x.c && x.play);
}

function table(cols, rows, sort, dir = -1) {
  const id = "t" + Math.random().toString(36).slice(2);
  const body = () => {
    const col = sort && cols.find((c) => c.k === sort);
    const list = col ? [...rows].sort((a, b) => { const x = col.v(a), y = col.v(b); return (typeof x === "string" ? x.localeCompare(y) : x - y) * dir; }) : rows;
    return h`<thead><tr>${cols.map((c) => h`<th class="${c.l ? "l" : ""} ${c.hide ? "hide" : ""}"${new Html(c.k && c.k === sort ? ` aria-sort="${dir < 0 ? "descending" : "ascending"}"` : "")}>${c.k ? h`<button type="button" data-k="${c.k}">${c.t}</button>` : c.t}</th>`)}</tr></thead><tbody>${list.map((r, i) => h`<tr>${cols.map((c) => h`<td class="${c.l ? "l" : ""} ${c.hide ? "hide" : ""}">${c.f(r, i)}</td>`)}</tr>`)}</tbody>`;
  };
  after.push(() => {
    const t = document.getElementById(id);
    t.onclick = (e) => {
      const k = e.target.dataset?.k;
      if (!k) return;
      dir = k === sort ? -dir : typeof cols.find((c) => c.k === k).v(rows[0]) === "string" ? 1 : -1;
      sort = k;
      t.innerHTML = body();
      t.querySelector(`[data-k="${k}"]`).focus();
    };
  });
  return h`<div class="scroll"><table class="tbl" id="${id}">${body()}</table></div>`;
}

const steady = (x) => x.rank_prev_patch > 0 && x.play > 5000 && x.role_rate >= 0.15;
const moved = (x) => x.rank_prev_patch - x.rank;
const moveRow = (x) => h`<div class="li">${champ(x.c, ROLES[x.role], x.role)}<span class="n muted">${x.rank_prev_patch}<sup>e</sup></span><span class="n ${moved(x) > 0 ? "good" : "bad"}">${x.rank}<sup>${x.rank === 1 ? "er" : "e"}</sup></span></div>`;
const barRow = (x, v, max) => h`<div class="li"><span style="flex:1;min-width:0">${champ(x.c, ROLES[x.role], x.role)}<span class="meter" style="display:block"><i style="width:${(v / max) * 100}%"></i></span></span><span class="n">${pct(v)}</span></div>`;
const top = (l, f, n) => [...l].sort((a, b) => f(b) - f(a)).slice(0, n);

async function home() {
  const m = await meta();
  const known = m.filter(steady);
  const up = top(known, moved, 3), down = top(known, (x) => -moved(x), 3);
  const seen = new Set(), solo = top(top(m, (x) => x.play, m.length), (x) => x.ban_rate, 60).filter((x) => !seen.has(x.c.id) && seen.add(x.c.id)).slice(0, 5);
  const pick = top(m, (x) => x.pick_rate, 5);
  const best = Object.fromEntries(Object.keys(ROLES).map((r) => [r, [...m].filter((x) => x.role === r).sort((a, b) => a.rank - b.rank)[0]]));
  const card = (r) => {
    const x = best[r];
    return h`<div class="best"><img src="${splash(x.c)}" alt=""><h3>${x.c.name}</h3><div class="kv"><div><b class="gold">${TIERS[x.tier]}</b><span>tier</span></div><div><b>${pct(x.win_rate)}</b><span>victoires</span></div><div><b>${pct(x.pick_rate)}</b><span>choisi</span></div><div><b>${num(x.play)}</b><span>parties</span></div></div><div><a class="btn small" href="/champion/${x.c.slug}/${r}">Voir le build</a></div></div>`;
  };
  after.push(() => {
    document.getElementById("best").onclick = (e) => {
      const b = e.target.closest("[data-r]");
      if (!b) return;
      document.querySelectorAll("[data-r]").forEach((x) => (x === b ? x.setAttribute("aria-current", "true") : x.removeAttribute("aria-current")));
      document.getElementById("bestcard").innerHTML = card(b.dataset.r);
    };
    api("pros").then((p) => {
      const l = p.sort((a, b) => b.solo.tier_info.lp - a.solo.tier_info.lp).slice(0, 5);
      const e = document.getElementById("pros");
      if (e) e.innerHTML = l.map(proRow).join("");
    }).catch(() => document.getElementById("probox")?.remove());
    api("esport").then((x) => {
      const e = document.getElementById("next");
      if (e) e.innerHTML = x.next.slice(0, 5).map(matchRow).join("") || "<p class='muted'>Aucun match prévu.</p>";
    }).catch(() => document.getElementById("nextbox")?.remove());
  });
  return ["Stats et builds League of Legends", h`
  <section class="open"><h1>Cherche un joueur</h1>${searchBox()}<p class="sub">Son rang, ses champions et ses vingt dernières parties.</p></section>
  <section class="promo"><div><h2>Kairo sur ton PC</h2><p>Les timers et ton prochain objet par-dessus la partie, et tes runes placées en sélection des champions.</p><a class="btn" href="/app" data-hard>Découvrir l'app</a></div><img src="/img/app-accueil.webp" alt="Page d'accueil de l'app Kairo"></section>
  <div class="three">
    <section class="box"><h2>Ça bouge <small>Rang dans le rôle, patch ${S.patch}</small></h2>${up.map(moveRow)}${down.map(moveRow)}</section>
    <section class="box"><h2>Les plus bannis <small>Part des parties</small></h2>${solo.map((x) => barRow(x, x.ban_rate, solo[0].ban_rate))}</section>
    <section class="box"><h2>Les plus joués <small>Part des parties</small></h2>${pick.map((x) => barRow(x, x.pick_rate, pick[0].pick_rate))}</section>
  </div>
  <section class="part" id="best"><h2>Le meilleur choix par rôle</h2><div class="seg" style="width:max-content">${Object.entries(ROLES).map(([k, l], i) => h`<button type="button" data-r="${k}"${cur(!i)}>${l}</button>`)}</div><div id="bestcard">${card("top")}</div></section>
  <section class="part two">
    <div class="box" id="probox"><h2>Les pros en solo queue <small><a href="/pros">Tout le classement</a></small></h2><div id="pros"><p class="muted">Chargement…</p></div></div>
    <div class="box" id="nextbox"><h2>Prochains matchs <small><a href="/esport">Tout l'esport</a></small></h2><div id="next"><p class="muted">Chargement…</p></div></div>
  </section>`];
}

async function tierList(_, q) {
  const role = q.get("role") in ROLES ? q.get("role") : "";
  const all = (await meta()).filter((x) => !role || x.role === role);
  const main = q.get("principal") === "1", mur = q.get("vue") === "mur";
  const m = all.filter((x) => !main || x.role_rate >= 0.5);
  const link = (r, p, v = mur) => "/tier-list?" + new URLSearchParams({ ...(r && { role: r }), ...(p && { principal: 1 }), ...(v && { vue: "mur" }) });
  const dots = top(m, (x) => x.pick_rate, role ? 24 : 34);
  const px = Math.max(...dots.map((x) => x.pick_rate)) * 1.06, w = dots.map((x) => x.win_rate);
  const lo = Math.min(...w) - 0.004, hi = Math.max(...w) + 0.004;
  const known = m.filter(steady);
  const cols = [
    { t: "Champion", k: "nom", v: (x) => x.c.name, l: 1, f: (x) => champ(x.c, ROLES[x.role], x.role) },
    { t: "Tier", k: "tier", v: (x) => -x.tier * 1000 - x.rank, f: (x) => tier(x.tier) },
    { t: "Victoires", k: "win", v: (x) => x.win_rate, f: (x) => h`<span class="n ${tone(x.win_rate)}">${pct(x.win_rate)}</span>` },
    { t: "Choisi", k: "pick", v: (x) => x.pick_rate, f: (x) => h`<span class="n">${pct(x.pick_rate)}</span>` },
    { t: "Banni", k: "ban", v: (x) => x.ban_rate, f: (x) => h`<span class="n">${pct(x.ban_rate)}</span>` },
    { t: "KDA", k: "kda", v: (x) => x.kda, hide: 1, f: (x) => h`<span class="n">${x.kda.toFixed(2).replace(".", ",")}</span>` },
    { t: "Parties", k: "play", v: (x) => x.play, hide: 1, f: (x) => h`<span class="n">${num(x.play)}</span>` },
    { t: "Depuis le dernier patch", k: "mv", v: (x) => (x.rank_prev_patch ? moved(x) : 0), hide: 1, f: (x) => (x.rank_prev_patch && moved(x) ? h`<span class="n ${moved(x) > 0 ? "good" : "bad"}">${moved(x) > 0 ? "+" : "−"}${Math.abs(moved(x))}</span>` : h`<span class="muted">Stable</span>`) },
  ];
  return ["Tier list", h`
  <div class="head"><div><h1>Tier list</h1><p class="sub">Patch ${S.patch}, classé Solo/Duo, tous les serveurs.</p></div></div>
  <div class="tools">${roles(role, (r) => link(r, main), true)}${seg([["", "Tous les rôles joués"], ["1", "Rôle principal"]], main ? "1" : "", (p) => link(role, p), "Filtre")}${seg([["", "Liste"], ["mur", "Mur"]], mur ? "mur" : "", (v) => link(role, main, v), "Affichage")}</div>
  ${mur ? extra.wall(m.filter((x) => x.tier <= 5)) : h`  <div class="cols" data-wide><section class="box"><h2>Victoires et popularité <small>Les ${dots.length} plus joués</small></h2><div class="cloud">${[0.25, 0.5, 0.75].map((k) => h`<hr style="bottom:${k * 100}%"><span class="y" style="bottom:${k * 100}%">${pct(lo + (hi - lo) * k, 1)}</span>`)}${[0.25, 0.5, 0.75, 1].map((k) => h`<span class="x" style="left:${k * 100}%">${pct(px * k)}</span>`)}${dots.map((x) => h`<a href="/champion/${x.c.slug}/${x.role}" style="left:${(x.pick_rate / px) * 100}%;bottom:${((x.win_rate - lo) / (hi - lo)) * 100}%" aria-label="${x.c.name}, ${pct(x.win_rate)} de victoires, choisi ${pct(x.pick_rate)}">${face(x.c, "s")}</a>`)}</div></section>
  <section class="box"><h2>Ça bouge <small>Rang dans le rôle</small></h2>${top(known, moved, 3).map(moveRow)}${top(known, (x) => -moved(x), 3).map(moveRow)}</section></div>
  <section class="part">${table(cols, m, "tier")}</section>`}`];
}

const picks = (l) => l.filter(Boolean).map((x) => h`<div class="pickrow">${x.ids.map((i, k) => h`${k ? h`<span class="muted">›</span>` : ""}${item(i, "")}`)}<span class="end2"><span>${pct(x.pick_rate)} choisi</span><span class="${tone(x.win / x.play)}">${pct(x.win / x.play)} de victoires</span></span></div>`);

async function champion([slug, role], q) {
  const c = find(slug);
  if (!c) throw new Error("Ce champion n'existe pas.");
  const mode = q.get("mode") === "aram" ? "aram" : "ranked";
  const rank = q.get("rang") || "emerald_plus";
  const get = (r) => api("champion", { name: opKey(c), role: r, mode, rank });
  const [l, early] = await Promise.all([meta(), role in ROLES ? get(role) : null]);
  const mine = l.filter((x) => x.c.id === c.id).sort((a, b) => b.play - a.play);
  role = role in ROLES ? role : mine[0]?.role || "mid";
  const d = early || await get(role);
  const st = d.summary?.average_stats || {}, row = mine.find((x) => x.role === role);
  const link = (o) => { const x = { role, mode, rank, ...o }; const p = new URLSearchParams({ ...(x.mode === "aram" && { mode: "aram" }), ...(x.rank !== "emerald_plus" && { rang: x.rank }) }); return `/champion/${c.slug}/${x.role}${p.size ? "?" + p : ""}`; };
  const R = d.runes, order = d.skills?.order || [];
  const versus = (l, t, s) => (l?.length ? h`<section class="box"><h2>${t} <small>${s}</small></h2>${l.map((x) => h`<div class="li">${champ(S.byId[x.champion_id], num(x.play) + " parties", role)}<span class="n ${tone(x.win_rate)}">${pct(x.win_rate)}</span></div>`)}</section>` : "");
  const counters = (d.summary?.positions || []).find((p) => p.name.toLowerCase() === role)?.counters || [];
  const all = counters.map((x) => ({ ...x, c: S.byId[x.champion_id], w: x.win / x.play })).filter((x) => x.c && x.play >= 50);
  return [`${c.name}, build ${mode === "aram" ? "ARAM" : ROLES[role]}`, h`
  <section class="cover"><img src="${splash(c)}" alt=""><h1>${c.name}</h1><div class="kv">${row && mode !== "aram" ? h`<div><b class="gold">${TIERS[row.tier]}</b><span>tier, ${row.rank}${row.rank === 1 ? "er" : "e"} ${ROLES[role].toLowerCase()}</span></div>` : ""}<div><b>${pct(st.win_rate || 0)}</b><span>victoires</span></div><div><b>${pct(st.pick_rate || 0)}</b><span>choisi</span></div>${mode === "aram" ? "" : h`<div><b>${pct(st.ban_rate || 0)}</b><span>banni</span></div>`}<div><b>${num(st.play || 0)}</b><span>parties</span></div></div></section>
  <div class="tools">${seg([["ranked", "Faille"], ["aram", "ARAM"]], mode, (k) => link({ mode: k }), "Mode")}${mode === "aram" ? "" : h`${roles(role, (r) => link({ role: r }))}${seg([["all", "Tous les rangs"], ["emerald_plus", "Émeraude+"], ["diamond_plus", "Diamant+"], ["master_plus", "Maître+"]], rank, (k) => link({ rank: k }), "Rang")}`}</div>
  <div class="two">
    ${R ? h`<section class="box"><h2>Runes <small>${pct(R.pick_rate)} choisi, ${pct(R.win / R.play)} de victoires</small></h2><div class="tree"><div>${rune(R.primary_rune_ids[0], "key")}${R.primary_rune_ids.slice(1).map((i) => rune(i))}</div><div>${rune(R.secondary_page_id, "s")}${R.secondary_rune_ids.map((i) => rune(i))}</div><div>${(R.stat_mod_ids || []).map(shard)}</div></div></section>` : ""}
    <section class="box"><h2>Sorts et départ</h2><div class="tree"><div>${(d.summoner_spells?.ids || []).map((i) => spell(i, "l"))}</div><div>${(d.starter_items?.ids || []).map((i) => item(i, "l"))}</div><div>${(d.boots?.ids || []).map((i) => item(i, "l"))}</div></div></section>
  </div>
  <section class="box" style="margin-top:22px"><h2>Compétences <small>${(d.skill_masteries?.ids || []).join(", puis ")}</small></h2><div class="scroll"><div class="lv">${["Q", "W", "E", "R"].map((k) => h`<span>${k}</span>${Array.from({ length: 15 }, (_, i) => h`<b class="${order[i] === k ? "on" : ""}">${i + 1}</b>`)}`)}</div></div></section>
  <section class="box" style="margin-top:22px"><h2>Objets principaux</h2>${picks([d.core_items])}</section>
  <div class="three" style="margin-top:22px">${[["fourth_items", "Quatrième objet"], ["fifth_items", "Cinquième objet"], ["sixth_items", "Sixième objet"]].map(([k, t]) => (d[k]?.length ? h`<section class="box"><h2>${t}</h2>${d[k].slice(0, 5).map((x) => h`<div class="li">${item(x.ids[0], "")}<span style="flex:1">${S.items[x.ids[0]]?.name}</span><span class="n ${tone(x.win / x.play)}">${pct(x.win / x.play)}</span></div>`)}</section>` : ""))}</div>
  ${mode === "aram" ? "" : h`<div class="two" style="margin-top:22px">${versus((d.weak_counters || []).map((x) => ({ ...x, win_rate: 1 - x.win_rate })), "Difficile contre", "Tes victoires")}${versus(d.strong_counters, "Facile contre", "Tes victoires")}</div>
  ${all.length ? h`<section class="part"><h2>Tous les adversaires</h2>${table([{ t: "Adversaire", k: "n", v: (x) => x.c.name, l: 1, f: (x) => champ(x.c, "", role) }, { t: "Tes victoires", k: "w", v: (x) => x.w, f: (x) => h`<span class="n ${tone(x.w)}">${pct(x.w, 1)}</span>` }, { t: "Parties", k: "p", v: (x) => x.play, f: (x) => h`<span class="n">${num(x.play)}</span>` }], all, "p")}</section>` : ""}`}
  <p class="sub" style="margin-top:34px"><a href="/duos/${c.slug}/${role}">Ses meilleurs duos</a>, <a href="/meilleurs/${c.slug}">ses meilleurs joueurs</a></p>`];
}

const chooser = (path, c, end = "") => { after.push(() => { document.getElementById("who").onchange = (e) => go(`/${path}/${e.target.value}${end}`); }); return h`<select id="who" aria-label="Champion">${[...S.champs].sort((a, b) => a.name.localeCompare(b.name)).map((x) => h`<option value="${x.slug}" ${new Html(x === c ? "selected" : "")}>${x.name}</option>`)}</select>`; };

async function duos([slug, role, other]) {
  const c = find(slug || "Jinx") || find("Jinx");
  const mine = (await meta()).filter((x) => x.c.id === c.id).sort((a, b) => b.play - a.play);
  role = role in ROLES ? role : mine[0]?.role || "adc";
  const rest = Object.entries(ROLES).filter(([k]) => k !== role);
  other = rest.some(([k]) => k === other) ? other : { adc: "support", support: "adc" }[role] || (role === "jungle" ? "mid" : "jungle");
  const l = (await api("duos", { name: opKey(c), role, with: other })) || [];
  return [`Duos ${de(c.name)}`, h`
  <div class="head"><div><h1>Duos</h1><p class="sub">Avec qui ${c.name} gagne le plus, patch ${S.patch}.</p></div>${chooser("duos", c)}</div>
  <div class="tools">${roles(role, (r) => `/duos/${c.slug}/${r}`)}<span class="muted">avec</span>${seg(rest, other, (r) => `/duos/${c.slug}/${role}/${r}`, "Rôle du partenaire")}</div>
  ${l.length ? table([{ t: "Duo", l: 1, f: (x) => h`<span class="who">${face(c)}${champ(S.byId[x.synergy_champion_id], "", other)}</span>` }, { t: "Victoires", k: "w", v: (x) => x.win_rate, f: (x) => h`<span class="n ${tone(x.win_rate)}">${pct(x.win_rate)}</span>` }, { t: "Parties", k: "p", v: (x) => x.play, f: (x) => h`<span class="n">${num(x.play)}</span>` }], l, "p") : h`<p class="muted">Pas assez de parties pour ce duo.</p>`}`];
}

const proRow = (p, i) => h`<div class="li"><span class="n muted">${i + 1}</span><a class="who" href="${profile(p.region, p.jeu, p.tag)}">${face(S.byId[p.champs[0]])}<span>${p.nom}<small>${p.region === "kr" ? "Corée" : "EUW"}</small></span></a><span class="n">${num(p.solo.tier_info.lp)} LP</span></div>`;
const boards = (on) => seg([["pros", "Pros"], ["meilleurs", "Par champion"]], on, (k) => "/" + k, "Classements");

async function pros(_, q) {
  const reg = q.get("region") || "";
  const l = (await api("pros")).filter((p) => !reg || p.region === reg).sort((a, b) => b.solo.tier_info.lp - a.solo.tier_info.lp);
  const wr = (p) => p.solo.win / (p.solo.win + p.solo.lose);
  return ["Classement des pros", h`
  <div class="head"><div><h1>Les pros en solo queue</h1><p class="sub">Les comptes reconnus de ${l.length} joueurs. Mis à jour toutes les 30 minutes.</p></div></div>
  <div class="tools">${boards("pros")}${seg([["", "Toutes"], ["euw", "EUW"], ["kr", "Corée"]], reg, (r) => "/pros" + (r ? "?region=" + r : ""), "Région")}</div>
  <div class="pod">${l.slice(0, 3).map((p, i) => h`<div class="box"><a class="who" href="${profile(p.region, p.jeu, p.tag)}">${face(S.byId[p.champs[0]])}<span>${p.nom}<small>${p.region === "kr" ? "Corée" : "EUW"}</small></span></a><span class="n ${i ? "" : "gold"}">${num(p.solo.tier_info.lp)} LP</span><span class="duo">${p.champs.map((c) => face(S.byId[c], "s"))}</span></div>`)}</div>
  ${table([{ t: "", l: 1, f: (_, i) => h`<span class="n muted">${i + 1}</span>` }, { t: "Joueur", k: "n", v: (p) => p.nom, l: 1, f: (p) => h`<a class="who" href="${profile(p.region, p.jeu, p.tag)}">${face(S.byId[p.champs[0]])}<span>${p.nom}<small>${p.region === "kr" ? "Corée" : "EUW"}</small></span></a>` }, { t: "Rang", k: "lp", v: (p) => p.solo.tier_info.lp, f: (p) => h`<span class="n">${rankText(p.solo.tier_info)}</span>` }, { t: "Victoires", k: "w", v: wr, hide: 1, f: (p) => h`<span class="n ${tone(wr(p))}">${pct(wr(p))}</span>` }, { t: "Parties", k: "g", v: (p) => p.solo.win + p.solo.lose, hide: 1, f: (p) => h`<span class="n">${num(p.solo.win + p.solo.lose)}</span>` }, { t: "Champions", hide: 1, f: (p) => h`<span class="duo" style="justify-content:flex-end">${p.champs.map((c) => face(S.byId[c], "s"))}</span>` }], l, "lp")}`];
}

async function leaders([slug, region]) {
  const c = find(slug || "Ahri") || find("Ahri");
  region = REGIONS.includes(region) ? region : "euw";
  const l = (await api("leaders", { name: opKey(c), region })) || [];
  const m = (x) => x.most_champion_stat || {}, wr = (x) => m(x).win / m(x).play;
  after.push(() => { document.querySelector(".head [name=region]").onchange = (e) => go(`/meilleurs/${c.slug}/${e.target.value}`); });
  return [`Meilleurs joueurs ${de(c.name)}`, h`
  <div class="head"><div><h1>Meilleurs joueurs ${de(c.name)}</h1><p class="sub">Les joueurs qui comptent le plus sur ce champion, cette saison.</p></div><div class="tools" style="margin:0">${chooser("meilleurs", c, "/" + region)}${regions(region)}</div></div>
  <div class="tools">${boards("meilleurs")}</div>
  ${l.length ? table([{ t: "", l: 1, f: (x) => h`<span class="n muted">${x.rank}</span>` }, { t: "Joueur", l: 1, f: (x) => h`<a class="who" href="${profile(region, x.summoner.game_name, x.summoner.tagline)}">${pic(x.summoner.profile_image_url)}<span>${x.summoner.game_name}<small>#${x.summoner.tagline}</small></span></a>` }, { t: "Rang", f: (x) => rankText(x.summoner.league_stats?.find((s) => s.game_type === "SOLORANKED")?.tier_info) }, { t: "Victoires", k: "w", v: wr, f: (x) => h`<span class="n ${tone(wr(x))}">${pct(wr(x))}</span>` }, { t: "Parties", k: "p", v: (x) => m(x).play, hide: 1, f: (x) => h`<span class="n">${num(m(x).play)}</span>` }, { t: "KDA", k: "k", v: (x) => (m(x).kill + m(x).assist) / Math.max(1, m(x).death), hide: 1, f: (x) => h`<span class="n">${((m(x).kill + m(x).assist) / Math.max(1, m(x).death)).toFixed(2).replace(".", ",")}</span>` }], l) : h`<p class="muted">Aucun joueur trouvé dans cette région.</p>`}`];
}

const ago = (d) => {
  const m = Math.max(0, (Date.now() - new Date(d)) / 6e4), f = new Intl.RelativeTimeFormat("fr", { numeric: "auto" });
  return m < 60 ? f.format(-Math.round(m), "minute") : m < 1440 ? f.format(-Math.round(m / 60), "hour") : f.format(-Math.round(m / 1440), "day");
};

function gameRow(g) {
  const w = g.res === "WIN", re = g.sec < 300 && g.res !== "WIN" && g.res !== "LOSE";
  return h`<details class="part"><summary class="game ${w ? "w" : ""}"><span><b class="${w ? "good" : "bad"}">${re ? "Annulée" : w ? "Victoire" : "Défaite"}</b><small>${QUEUES[g.type] || "Autre mode"}</small><small>${ago(g.at)}</small></span><span class="duo">${face(S.byId[g.champ], "l")}<span>${(g.spells || []).map((s) => spell(s))}</span></span><span><b class="n">${g.k} / <span class="bad">${g.d}</span> / ${g.a}</b><small>${((g.k + g.a) / Math.max(1, g.d)).toFixed(2).replace(".", ",")} KDA</small></span><span class="opt"><b class="n">${num(g.cs)} CS</b><small>${(g.cs / (g.sec / 60)).toFixed(1).replace(".", ",")} par min</small></span><span class="items">${(g.items || []).slice(0, 7).map((i) => item(i))}</span>${an.marks(g)}</summary>${an.debrief(g)}</details>`;
}

const rankBox = (s, t) => {
  const g = (s.win || 0) + (s.lose || 0);
  return h`<div class="li">${s.tier_info?.tier ? crest(s.tier_info.tier) : ""}<span style="flex:1"><b>${rankText(s.tier_info)}</b><small class="muted" style="display:block">${t}</small></span>${g ? h`<span style="text-align:right"><b class="n ${tone(s.win / g)}">${pct(s.win / g)}</b><small class="muted" style="display:block">${s.win}V ${s.lose}D</small></span>` : ""}</div>`;
};

const VIEWS = [["", "Parties"], ["habitudes", "Habitudes"], ["progression", "Progression"], ["champions", "Champions"]];
function partyList(G, q, here) {
  const f = { type: q.get("mode") || "", champ: q.get("champion") || "", res: q.get("resultat") || "" };
  const url = (k, v) => { const p = new URLSearchParams(q); v ? p.set(k, v) : p.delete(k); return `${here}${p.size ? "?" + p : ""}`; };
  const pickBox = (name, label, list, on) => h`<select data-go aria-label="${label}">${[["", label], ...list].map(([v, l]) => h`<option value="${url(name, v)}" ${new Html(String(v) === on ? "selected" : "")}>${l}</option>`)}</select>`;
  const uniq = (k) => [...new Set(G.map((g) => g[k]))];
  const list = G.filter((g) => (!f.type || g.type === f.type) && (!f.champ || String(g.champ) === f.champ) && (!f.res || (g.res === "WIN") === (f.res === "victoires")));
  const days = [];
  for (const g of list) {
    const d = new Date(g.at).toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });
    if (days.at(-1)?.d !== d) days.push({ d, l: [] });
    days.at(-1).l.push(g);
  }
  return h`<div class="filters">${pickBox("mode", "Tous les modes", uniq("type").map((t) => [t, QUEUES[t] || "Autre mode"]), f.type)}${pickBox("champion", "Tous les champions", uniq("champ").map((c) => [c, S.byId[c]?.name || "?"]), f.champ)}${pickBox("resultat", "Toutes", [["victoires", "Victoires"], ["defaites", "Défaites"]], f.res)}</div>${days.length ? days.map(({ d, l }) => { const v = l.filter((g) => g.res === "WIN").length; return h`<h3 class="day">${d} <small>${v}V ${l.length - v}D</small></h3>${l.map(gameRow)}`; }) : h`<p class="muted">Aucune partie avec ces filtres.</p>`}`;
}

async function joueur([region, id], q) {
  const at = (id || "").lastIndexOf("-");
  if (at < 1) throw new Error("Écris le nom complet, avec son tag : Nom#TAG.");
  const p = await api("player", { region, name: id.slice(0, at), tag: id.slice(at + 1) });
  const champs = p.most_champions?.champion_stats || [], G = p.games || [], w = G.filter((g) => g.res === "WIN").length;
  const avg = (f) => G.reduce((a, g) => a + f(g), 0) / G.length;
  const fav = S.byId[champs[0]?.id], here = profile(region, p.game_name, p.tagline), view = VIEWS.some(([k]) => k === q.get("vue")) ? q.get("vue") : "";
  localStorage.region = region;
  return [`${p.game_name}#${p.tagline}`, h`
  <section class="cover">${fav ? h`<img src="${splash(fav)}" alt="">` : ""}<div class="who" style="gap:20px">${pic(p.profile_image_url, "", "l")}<span><h1>${p.game_name} <span class="muted" style="font-weight:400">#${p.tagline}</span></h1><small style="font-size:.95rem">Niveau ${p.level}, ${region.toUpperCase()}${p.ladder_rank?.rank ? `, ${num(p.ladder_rank.rank)}e du serveur` : ""}</small></span></div>
  ${G.length ? h`<div class="kv"><div><b class="${tone(w / G.length)}">${pct(w / G.length)}</b><span>victoires sur ${G.length} parties</span></div><div><b>${(avg((g) => g.k + g.a) / Math.max(0.1, avg((g) => g.d))).toFixed(2).replace(".", ",")}</b><span>KDA</span></div><div><b>${avg((g) => g.cs / (g.sec / 60)).toFixed(1).replace(".", ",")}</b><span>CS par min</span></div><div><b>${num(avg((g) => g.gold / (g.sec / 60)))}</b><span>or par min</span></div></div>` : ""}</section>
  <div class="cols"><div style="display:grid;gap:18px">
    <section class="box"><h2>Rangs</h2>${["SOLORANKED", "FLEXRANKED"].map((k) => rankBox(p.league_stats?.find((s) => s.game_type === k) || {}, QUEUES[k]))}</section>
    ${champs.length ? h`<section class="box"><h2>Champions <small>Cette saison</small></h2>${champs.slice(0, 8).map((c) => h`<div class="li">${champ(S.byId[c.id], `${c.play} parties`)}<span style="text-align:right"><b class="n ${tone(c.win / c.play)}">${pct(c.win / c.play)}</b><small class="muted" style="display:block">${((c.kill + c.assist) / Math.max(1, c.death)).toFixed(2).replace(".", ",")} KDA</small></span></div>`)}</section>` : ""}
    ${p.previous_seasons?.length ? h`<section class="box"><h2>Avant</h2>${p.previous_seasons.slice(0, 5).map((s) => h`<div class="li">${s.tier_info?.tier ? crest(s.tier_info.tier) : ""}<span style="flex:1">${rankText(s.tier_info)}</span></div>`)}</section>` : ""}
  </div><section class="lead">${G.length ? h`${seg(VIEWS, view, (k) => here + (k ? "?vue=" + k : ""), "Analyses")}<div style="margin-top:16px">${view ? an.tabs[view](G) : partyList(G, q, here)}</div>` : h`<p class="muted">Aucune partie récente trouvée.</p>`}</section></div>`];
}

const day = (d) => new Date(d).toLocaleDateString("fr-FR", { day: "numeric", month: "short" });
const hour = (d) => new Date(d).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
const team = (t, first) => h`<div>${first ? h`<span>${t?.acronym || t?.name || "À définir"}</span>` : ""}${t?.image_url ? h`<img class="logo" src="${t.image_url}" alt="" loading="lazy">` : ""}${first ? "" : h`<span>${t?.acronym || t?.name || "À définir"}</span>`}</div>`;
const matchRow = (m) => h`<div class="match">${team(m.homeTeam, true)}<div class="mid2">${m.status === "FINISHED" ? h`<b class="n">${m.homeScore} : ${m.awayScore}</b>` : h`<b class="n">${hour(m.scheduledAt)}</b>`}<small>${m.league}, ${day(m.scheduledAt)}</small></div>${team(m.awayTeam)}</div>`;

async function esport([name]) {
  name = LEAGUES.includes(name) ? name : "lec";
  const [e, l] = await Promise.all([api("esport"), api("league", { name }).catch(() => null)]);
  return ["Esport", h`
  <div class="head"><div><h1>Esport</h1><p class="sub">Les matchs à venir, les résultats et les tableaux de chaque ligue.</p></div></div>
  <div class="two"><section class="box"><h2>À venir</h2>${e.next.length ? e.next.slice(0, 10).map(matchRow) : h`<p class="muted">Aucun match prévu.</p>`}</section><section class="box"><h2>Résultats</h2>${e.past.slice(0, 10).map(matchRow)}</section></div>
  <section class="part"><h2>Classement des ligues</h2><div class="tools">${seg(LEAGUES.map((x) => [x, x === "worlds" ? "Worlds" : x.toUpperCase()]), name, (k) => "/esport/" + k, "Ligue")}</div>
  ${l?.standings?.length ? h`<p class="sub" style="margin-bottom:14px">${l.league.name}, ${l.serie?.season || ""} ${l.serie?.year || ""}, ${l.tournament?.name || ""}</p>${table([{ t: "", l: 1, f: (x) => h`<span class="n muted">${x.position}</span>` }, { t: "Équipe", l: 1, f: (x) => h`<span class="who"><img class="logo" src="${x.team.imageUrl}" alt=""><span>${x.team.name}</span></span>` }, { t: "Matchs", k: "w", v: (x) => x.win, f: (x) => h`<span class="n"><span class="good">${x.win}</span> - ${x.lose}</span>` }, { t: "Manches", k: "s", v: (x) => x.setWin - x.setLose, f: (x) => h`<span class="n">${x.setWin} - ${x.setLose}</span>` }], l.standings)}` : h`<p class="muted">Pas de tableau pour cette ligue en ce moment.</p>`}</section>`];
}

const show = (v) => (typeof v === "number" ? String(+v.toFixed(3)).replace(".", ",") : v);
async function patch([ver]) {
  const all = await json("/data/patchs.json"), m = await meta();
  const label = (v) => { const [a, b] = v.split("."); return `${+a + 10}.${b}`; };
  const p = all.find((x) => label(x.version) === ver) || all[0], now = p === all[0] && label(p.version) === S.patch;
  const known = m.filter(steady);
  const lines = (x) => x.lignes.map((r) => h`<div class="chg"><span class="muted">${r.ou === "Base" || !r.ou ? "" : r.ou}</span><span>${r.quoi}</span><span class="n"><s>${show(r.de)}</s> › ${show(r.a)}</span></div>`);
  const seen = new Set(), skins = p.skins.filter((s) => !/\(.+\)$/.test(s.nom) && !seen.has(s.nom) && seen.add(s.nom));
  return [`Patch ${label(p.version)}`, h`
  <div class="head"><div><h1>Patch ${label(p.version)}</h1><p class="sub">Kairo compare les fichiers du jeu avant et après : stats de base, délais, coûts, portées et prix. Les dégâts des compétences n'y sont pas. Ils sont dans les <a href="https://www.leagueoflegends.com/fr-fr/news/tags/patch-notes/">notes officielles de Riot</a>.</p></div></div>
  <div class="tools">${seg(all.map((x) => [label(x.version), label(x.version)]), label(p.version), (k) => "/patch/" + k, "Patch")}</div>
  ${now ? h`<div class="two" style="margin-bottom:44px"><section class="box"><h2>Ils montent <small>Rang dans le rôle</small></h2>${top(known, moved, 6).map(moveRow)}</section><section class="box"><h2>Ils descendent <small>Rang dans le rôle</small></h2>${top(known, (x) => -moved(x), 6).map(moveRow)}</section></div>` : ""}
  <h2 style="font-size:1.6rem;margin-bottom:18px">Champions modifiés</h2><div class="three">${p.champions.map((x) => h`<section class="box">${champ(find(x.id), x.nouveau ? "Nouveau champion" : "")}<div style="margin-top:10px">${lines(x)}</div></section>`)}</div>
  ${p.objets.length ? h`<section class="part"><h2>Objets</h2><div class="three">${p.objets.map((x) => h`<section class="box"><span class="who">${item(x.id, "")}<span>${x.nom}${x.nouveau ? h`<small>Nouvel objet</small>` : ""}</span></span>${lines(x)}</section>`)}</div></section>` : ""}
  ${skins.length ? h`<section class="part"><h2>Nouveaux skins</h2><div class="skins">${skins.map((s) => h`<div><img src="${DD}/cdn/img/champion/splash/${s.image}.jpg" alt="" loading="lazy"><p>${s.nom}</p></div>`)}</div></section>` : ""}`];
}

async function multi() {
  after.push(() => {
    const f = document.getElementById("multi");
    f.onsubmit = async (e) => {
      e.preventDefault();
      const region = f.region.value, out = document.getElementById("five");
      const names = [...new Set((f.noms.value.match(/[^\s,;][^,;\n#]{1,23}#[\p{L}\p{N}]{2,8}/gu) || []).map((x) => x.trim()))].slice(0, 5);
      if (!names.length) return (out.innerHTML = h`<p class="muted">Colle au moins un nom avec son tag, par exemple Caps#EUW.</p>`);
      out.innerHTML = names.map((n) => h`<section class="box"><b>${n}</b><p class="muted">Chargement…</p></section>`).join("");
      names.forEach(async (n, i) => {
        const [a, b] = n.split("#");
        const box = out.children[i];
        try {
          const p = await api("player", { region, name: a, tag: b, court: 1 });
          const s = p.league_stats?.find((x) => x.game_type === "SOLORANKED") || {}, g = (s.win || 0) + (s.lose || 0);
          box.innerHTML = h`<a class="who" href="${profile(region, a, b)}">${pic(p.profile_image_url)}<span>${p.game_name}<small>#${p.tagline}</small></span></a><span class="who">${s.tier_info?.tier ? crest(s.tier_info.tier) : ""}<span>${rankText(s.tier_info)}<small>${g ? `${pct(s.win / g)} de victoires, ${g} parties` : "Pas de partie classée"}</small></span></span><div>${(p.most_champions?.champion_stats || []).slice(0, 4).map((c) => h`<div class="li">${champ(S.byId[c.id], `${c.play} parties`)}<span class="n ${tone(c.win / c.play)}">${pct(c.win / c.play)}</span></div>`)}</div>`;
        } catch {
          box.innerHTML = h`<b>${n}</b><p class="muted">Introuvable sur ${region.toUpperCase()}. Vérifie le tag et la région.</p>`;
        }
      });
    };
  });
  return ["Multi-recherche", h`<div class="head"><div><h1>Multi-recherche</h1><p class="sub">Colle les noms de ton équipe, un par ligne, avec leur tag. Cinq joueurs au maximum.</p></div></div>
  <form id="multi"><textarea name="noms" aria-label="Noms des joueurs" placeholder="Nom#TAG&#10;Nom#TAG" spellcheck="false"></textarea><div class="tools" style="margin:14px 0 0">${regions(localStorage.region || "euw")}<button class="btn go" style="margin:0">Analyser</button></div></form><div class="five" id="five" aria-live="polite"></div>`];
}

async function objets() {
  const seen = new Set();
  const list = Object.entries(S.items).filter(([, x]) => x.maps["11"] && x.gold.purchasable && x.gold.total > 0 && !x.requiredChampion && !seen.has(x.name) && seen.add(x.name)).map(([id, x]) => ({ id, ...x })).sort((a, b) => b.gold.total - a.gold.total);
  const text = (x) => new DOMParser().parseFromString(x.description.replace(/<br>/g, "\n"), "text/html").body.textContent.replace(/[^\S\n]+/g, " ").replace(/\s*\n\s*/g, "\n").trim();
  const draw = (l) => l.map((x) => h`<section class="box"><div class="who">${item(x.id, "")}<span>${x.name}<small class="gold">${num(x.gold.total)} or</small></span></div><p>${text(x)}</p></section>`).join("");
  after.push(() => { document.getElementById("filtre").oninput = (e) => { const k = norm(e.target.value); document.getElementById("shop").innerHTML = draw(list.filter((x) => norm(x.name).includes(k))) || "<p class='muted'>Aucun objet avec ce nom.</p>"; }; });
  return ["Objets", h`<div class="head"><div><h1>Objets</h1><p class="sub">Les ${list.length} objets de la Faille, patch ${S.patch}.</p></div><input class="field" id="filtre" type="search" placeholder="Chercher un objet" aria-label="Chercher un objet"></div><div class="shop" id="shop">${new Html(draw(list))}</div>`];
}

async function news() {
  const t = await (await fetch("/data/nouveautes.md")).text();
  return ["Nouveautés de l'app", h`<div class="text"><h1>Nouveautés de l'app</h1>${t.split("\n").map((l) => l.trim()).filter((l) => l && !/^# /.test(l)).map((l) => (l.startsWith("#### ") ? h`<h4>${l.slice(5)}</h4>` : l.startsWith("### ") ? h`<h3>${l.slice(4)}</h3>` : l.startsWith("## ") ? h`<h2>${l.slice(3)}</h2>` : h`<p>${l.replace(/^[-*] /, "").replace(/\*\*/g, "")}</p>`))}</div>`];
}

const privacy = async () => ["Confidentialité", h`<div class="text"><h1>Confidentialité</h1><p class="sub">Ce site n'a ni compte, ni publicité, ni outil de suivi.</p><h2>Ce qui reste chez toi</h2><p>Ta dernière région, ton thème et ta tier list sont gardés dans ton navigateur.</p><h2>Ce qui part ailleurs</h2><p>Quand tu cherches un joueur, son nom est envoyé à OP.GG, qui fournit les statistiques. La réponse est gardée deux minutes sur notre serveur. Les images viennent de Riot Games, de CommunityDragon et d'OP.GG : ces services voient ton adresse IP, comme pour toute image. La page de l'app demande à GitHub le numéro de la dernière version.</p></div>`];

const an = analyses({ get S() { return S; }, h, raw: (x) => new Html(x), pct, num, champ, face });
const extra = outils({ get S() { return S; }, h, raw: (x) => new Html(x), pct, num, norm, cur, face, champ, splash, tier, pic, item, rankText, regions, profile, crest, meta, api, json, find, ROLES, TIERS, go: (u, stay) => go(u, stay), later: (f) => after.push(f) });
const PAGES = { ...extra.pages, "": home, "tier-list": tierList, champion, duos, pros, meilleurs: leaders, joueur, esport, patch, multi, objets, nouveautes: news, confidentialite: privacy };
const FIXED = ["outils", "profils", "faq", "nouveautes", "confidentialite"], META = ["", "tier-list", "champion", "duos", "donnees", "patch", "ma-tier-list"];
let after = [], turn = 0;

async function render() {
  const my = ++turn;
  let parts = location.pathname.split("/").filter(Boolean);
  try { parts = parts.map(decodeURIComponent); } catch { parts = ["introuvable"]; }
  const page = PAGES[parts[0] || ""];
  document.querySelectorAll(".bar nav a").forEach((a) => { const on = a.pathname.slice(1) === (parts[0] === "meilleurs" ? "pros" : ["comparer", "ma-tier-list", "theorie", "strategie", "donnees", "profils", "multi"].includes(parts[0]) ? "outils" : parts[0]); on ? a.setAttribute("aria-current", "page") : a.removeAttribute("aria-current"); });
  const wait = setTimeout(() => { if (my === turn) vue.innerHTML = '<p class="wait" role="status">Chargement…</p>'; }, 250);
  after = [];
  try {
    if (!page) throw new Error("Cette page n'existe pas.");
    if (META.includes(parts[0] || "")) api("meta").catch(() => {});
    if (!FIXED.includes(parts[0])) await base();
    const [title, body] = await page(parts.slice(1), new URLSearchParams(location.search));
    if (my !== turn) return;
    document.title = title + " | Kairo";
    vue.innerHTML = body;
    after.forEach((f) => f());
    document.querySelectorAll(".seg [aria-current], .bar nav [aria-current]").forEach((a) => (a.parentElement.scrollLeft = a.offsetLeft - a.parentElement.offsetLeft - 20));
  } catch (e) {
    if (my !== turn) return;
    document.title = "Introuvable | Kairo";
    vue.innerHTML = h`<div class="err"><h1>${e instanceof TypeError ? "La page ne s'ouvre pas" : "On n'a rien trouvé"}</h1><p>${e instanceof TypeError ? "Recharge-la dans un instant." : /[.!]$/.test(e.message) ? e.message : e.message + "."} ${parts[0] === "joueur" ? "Vérifie le nom, le tag et la région." : ""}</p><a class="btn small" href="/">Retour à l'accueil</a></div>`;
    if (e instanceof TypeError) console.error(e);
  } finally {
    clearTimeout(wait);
  }
}

function go(url, stay) {
  history[stay ? "replaceState" : "pushState"](null, "", url);
  if (!stay) { scrollTo(0, 0); vue.focus({ preventScroll: true }); }
  render();
}

document.querySelector(".theme").onclick = () => {
  const d = document.documentElement.dataset;
  if (d.theme) delete d.theme;
  else d.theme = "clair";
  localStorage.theme = d.theme || "";
};
addEventListener("popstate", render);
document.addEventListener("change", (e) => { if (e.target.dataset.go !== undefined) go(e.target.value, true); });
document.addEventListener("click", (e) => {
  const a = e.target.closest("a");
  if (!a || a.origin !== location.origin || a.dataset.hard !== undefined || a.hash || e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
  e.preventDefault();
  go(a.href);
});
document.addEventListener("input", (e) => {
  const f = e.target.closest("[data-find]");
  if (!f || e.target.name !== "q" || !S) return;
  const k = norm(e.target.value);
  f.querySelector(".hint").innerHTML = !k || e.target.value.includes("#") ? "" : S.champs.filter((c) => c.n.startsWith(k) || c.k.startsWith(k)).slice(0, 5).map((c) => champ(c)).join("");
});
document.addEventListener("submit", (e) => {
  const f = e.target.closest("[data-find]");
  if (!f) return;
  e.preventDefault();
  const q = f.q.value.trim(), [n, t] = q.split("#");
  if (!q) return f.q.focus();
  const c = t ? null : S && (find(q) || S.champs.find((x) => x.n.startsWith(norm(q))));
  if (c) return go("/champion/" + c.slug);
  if (t) return go(profile(f.region.value, n.trim(), t.trim()));
  f.querySelector(".hint").innerHTML = '<p class="muted" style="padding:9px 12px">Ajoute le tag du joueur, par exemple Caps#EUW.</p>';
});
render();
