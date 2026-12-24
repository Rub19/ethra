const KEY = "kairo-ma-tier-list";
const COLORS = ["#ff8a5c", "#ffc061", "#f2e07a", "#7fd6a4", "#7db4ff", "#b79bff", "#ff8fb8", "#c9c1cd"];

export default (k) => {
  const { h, pct, num, norm, face, champ, splash, tier, pic, item, rankText, regions, profile, crest, later, meta, api, find } = k;
  const head = (t, s, extra = "") => h`<div class="head"><div><h1>${t}</h1><p class="sub">${s}</p></div>${extra}</div>`;
  const $ = (id) => document.getElementById(id);
  const save = (canvas, name) => canvas.toBlob((b) => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(b);
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  });
  const load = (src) => new Promise((ok) => {
    const i = new Image();
    i.crossOrigin = "anonymous";
    i.onload = () => ok(i);
    i.onerror = () => ok(null);
    i.src = src;
  });
  const square = (c) => `https://ddragon.leagueoflegends.com/cdn/${k.S.v}/img/champion/${c.slug}.png`;

  const TOOLS = [
    ["comparer", "Comparer deux joueurs", "Rang, victoires, KDA et champions, côte à côte.", "M8 4v16M8 4L4 8M8 4l4 4M16 20V4M16 20l-4-4M16 20l4-4"],
    ["ma-tier-list", "Créer ta tier list", "Classe les champions à ta façon et enregistre l'image.", "M4 6h4M12 6h8M4 12h4M12 12h6M4 18h4M12 18h3"],
    ["theorie", "Tester un build", "Deux builds sur le même champion, avec les vraies valeurs.", "M9 3h6M10 3v6l-5 9a2 2 0 0 0 2 3h10a2 2 0 0 0 2-3l-5-9V3M8 15h8"],
    ["strategie", "Tableau de stratégie", "Dessine un plan sur la carte pour ton équipe.", "M9 4L3 6v14l6-2 6 2 6-2V4l-6 2zM9 4v14M15 6v14"],
    ["donnees", "La méta en chiffres", "Les records du patch, tous rôles confondus.", "M4 20h16M7 16v-5M12 16V5M17 16v-8"],
    ["profils", "Les styles de jeu", "Les douze profils que l'app Kairo reconnaît.", "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c0-4 3.5-6 8-6s8 2 8 6"],
    ["multi", "Multi-recherche", "Cinq joueurs d'un coup avant la partie.", "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5M8 11h6M11 8v6"],
    ["duos", "Duos", "Les champions qui gagnent ensemble.", "M9 5a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM2 20c0-3 3-5 7-5s7 2 7 5M16 5a4 4 0 0 1 0 8M18 15c2.5.6 4 2.3 4 5"],
  ];
  const outils = async () => ["Outils", h`${head("Outils", "Tout marche dans ton navigateur, sans compte.")}<div class="toolgrid">${TOOLS.map(([u, t, s, d]) => h`<a class="box" href="/${u}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg><b>${t}</b><span class="muted">${s}</span></a>`)}</div>`];

  const comparer = async (_, q) => {
    const a = q.get("a") || "", b = q.get("b") || "", r = q.get("region") || localStorage.region || "euw";
    later(() => {
      $("cmp").onsubmit = (e) => {
        e.preventDefault();
        const f = e.target;
        localStorage.region = f.region.value;
        k.go("/comparer?" + new URLSearchParams({ a: f.a.value.trim(), b: f.b.value.trim(), region: f.region.value }));
      };
    });
    const form = h`<form id="cmp" class="tools"><input class="field" name="a" required pattern=".+#.+" placeholder="Nom#TAG" aria-label="Premier joueur" value="${a}"><input class="field" name="b" required pattern=".+#.+" placeholder="Nom#TAG" aria-label="Deuxième joueur" value="${b}">${regions(r)}<button class="btn small">Comparer</button></form>`;
    const top = head("Comparer deux joueurs", "Entre deux noms avec leur tag, sur le même serveur.");
    if (!a.includes("#") || !b.includes("#")) return ["Comparer", h`${top}${form}`];
    const get = (x) => { const [n, t] = x.split("#"); return api("player", { region: r, name: n.trim(), tag: t.trim() }).catch(() => null); };
    const both = await Promise.all([get(a), get(b)]);
    if (both.some((x) => !x)) return ["Comparer", h`${top}${form}<p class="muted">${both[0] ? b : a} est introuvable sur ${r.toUpperCase()}. Vérifie le tag et la région.</p>`];
    const stat = both.map((p) => {
      const solo = p.league_stats?.find((x) => x.game_type === "SOLORANKED") || {};
      const g = (p.games || []).filter((x) => x.sec > 300), sum = (f) => g.reduce((s, x) => s + (f(x) || 0), 0), min = sum((x) => x.sec) / 60 || 1;
      const n = (solo.win || 0) + (solo.lose || 0);
      return { p, solo, n, wr: n ? solo.win / n : 0, g: g.length, last: g.length ? g.filter((x) => /win/i.test(x.res)).length / g.length : 0, kda: (sum((x) => x.k) + sum((x) => x.a)) / (sum((x) => x.d) || 1), cs: sum((x) => x.cs) / min, dmg: sum((x) => x.dmg) / min, gold: sum((x) => x.gold) / min, dead: sum((x) => x.d) / (g.length || 1) };
    });
    const dec = (v) => v.toFixed(1).replace(".", ",");
    const line = (t, f, show, low) => {
      const [x, y] = stat.map(f), w = x === y ? -1 : (x > y) !== !!low ? 0 : 1;
      return h`<div class="cmp"><b class="n ${w === 0 ? "good" : ""}">${show(x)}</b><span class="muted">${t}</span><b class="n ${w === 1 ? "good" : ""}">${show(y)}</b></div>`;
    };
    const who = ({ p, solo }) => h`<div class="box"><a class="who" href="${profile(r, p.game_name, p.tagline)}">${pic(p.profile_image_url, "", "l")}<span>${p.game_name}<small>#${p.tagline}</small></span></a><p class="who" style="margin-top:14px">${solo.tier_info?.tier ? crest(solo.tier_info.tier) : ""}<span>${rankText(solo.tier_info)}</span></p>${(p.most_champions?.champion_stats || []).slice(0, 4).map((c) => h`<div class="li">${champ(k.S.byId[c.id], `${c.play} ${c.play > 1 ? "parties" : "partie"}`)}<span class="n">${pct(c.win / c.play)}</span></div>`)}</div>`;
    return [`${stat[0].p.game_name} contre ${stat[1].p.game_name}`, h`${top}${form}<div class="two">${who(stat[0])}${who(stat[1])}</div><section class="box part2"><h2>Face à face <small>Les 20 dernières parties, sauf le classé</small></h2>${line("Victoires en classé", (x) => x.wr, (v) => pct(v))}${line("Parties classées", (x) => x.n, num)}${line("Victoires récentes", (x) => x.last, (v) => pct(v))}${line("KDA", (x) => x.kda, dec)}${line("Morts par partie", (x) => x.dead, dec, true)}${line("CS par minute", (x) => x.cs, dec)}${line("Dégâts par minute", (x) => x.dmg, num)}${line("Or par minute", (x) => x.gold, num)}</section>`];
  };

  const maTierList = async () => {
    const start = () => ({ title: "Ma tier list", rows: ["S", "A", "B", "C", "D"].map((n) => ({ n, l: [] })) });
    let st = start();
    try {
      const old = JSON.parse(localStorage[KEY] || "null");
      if (Array.isArray(old?.rows) && old.rows.every((r) => typeof r.n === "string" && Array.isArray(r.l))) st = old;
    } catch {}
    const roles = Object.groupBy ? Object.groupBy(await meta(), (x) => x.role) : (await meta()).reduce((o, x) => ((o[x.role] ||= []).push(x), o), {});
    const inRole = Object.fromEntries(Object.entries(roles).map(([r, l]) => [r, new Set(l.filter((x) => x.role_rate >= 0.1).map((x) => x.c.id))]));
    let held = 0, role = "", text = "";
    const chip = (c) => h`<button type="button" class="chip" draggable="true" data-c="${c.id}" aria-pressed="${held === c.id}" title="${c.name}">${face(c)}</button>`;
    const draw = () => {
      const f = document.activeElement?.dataset, back = f && ["c", "name", "del"].find((x) => f[x]), sel = back && `[data-${back}="${f[back]}"]`;
      localStorage[KEY] = JSON.stringify(st);
      const used = new Set(st.rows.flatMap((r) => r.l)), t = norm(text);
      $("rows").innerHTML = st.rows.map((r, i) => h`<div class="tr" data-row="${i}"><input class="tn" style="background:${COLORS[i % COLORS.length]}" value="${r.n}" maxlength="12" aria-label="Nom de la ligne ${i + 1}" data-name="${i}"><div class="drop">${r.l.map((id) => k.S.byId[id]).filter(Boolean).map(chip)}</div><button type="button" class="x" data-del="${i}" aria-label="Supprimer la ligne ${r.n}">×</button></div>`).join("");
      $("pool").innerHTML = k.S.champs.filter((c) => !used.has(c.id) && (!role || inRole[role]?.has(c.id)) && (c.n.includes(t) || c.k.includes(t))).map(chip).join("") || "<p class='muted'>Aucun champion.</p>";
      if (sel) $("maker").querySelector(sel)?.focus({ preventScroll: true });
    };
    const put = (id, row, before) => {
      st.rows.forEach((r) => (r.l = r.l.filter((x) => x !== id)));
      if (row >= 0) {
        const l = st.rows[row].l, at = l.indexOf(before);
        l.splice(at < 0 ? l.length : at, 0, id);
      }
      held = 0;
      draw();
    };
    later(() => {
      const box = $("maker");
      draw();
      box.addEventListener("dragstart", (e) => { const c = e.target.closest("[data-c]"); if (c) { held = +c.dataset.c; e.dataTransfer.setData("text/plain", c.dataset.c); } });
      box.addEventListener("dragover", (e) => { if (held && e.target.closest("[data-row],#pool")) e.preventDefault(); });
      box.addEventListener("drop", (e) => {
        const z = e.target.closest("[data-row],#pool");
        if (!z || !held) return;
        e.preventDefault();
        put(held, z.id === "pool" ? -1 : +z.dataset.row, +e.target.closest("[data-c]")?.dataset.c);
      });
      box.onclick = (e) => {
        const c = e.target.closest("[data-c]"), row = e.target.closest("[data-row]"), del = e.target.closest("[data-del]"), r = e.target.closest("[data-role]");
        if (del) { st.rows.splice(+del.dataset.del, 1); return draw(); }
        if (r) { role = r.dataset.role; box.querySelectorAll("[data-role]").forEach((x) => (x === r ? x.setAttribute("aria-current", "true") : x.removeAttribute("aria-current"))); return draw(); }
        if (e.target.matches("[data-name]") && !held) return;
        if (held && row) return put(held, +row.dataset.row, c ? +c.dataset.c : 0);
        if (c) { held = held === +c.dataset.c ? 0 : +c.dataset.c; return draw(); }
        if (held && e.target.closest("#pool")) return put(held, -1);
      };
      box.onkeydown = (e) => { if (e.key === "Enter" && held && e.target.dataset.name) put(held, +e.target.dataset.name); };
      box.oninput = (e) => {
        if (e.target.dataset.name) st.rows[+e.target.dataset.name].n = e.target.value;
        if (e.target.id === "tt") st.title = e.target.value;
        if (e.target.id === "cs") { text = e.target.value; return draw(); }
        localStorage[KEY] = JSON.stringify(st);
      };
      $("add").onclick = () => { st.rows.push({ n: "Nouvelle", l: [] }); draw(); };
      $("reset").onclick = () => { if (confirm("Vider toute ta tier list ?")) { st = start(); $("tt").value = st.title; draw(); } };
      $("png").onclick = async () => {
        const per = 12, z = 84, w = 150 + per * z, hs = st.rows.map((r) => Math.max(1, Math.ceil(r.l.length / per)) * z);
        const cv = document.createElement("canvas"), g = cv.getContext("2d");
        cv.width = w;
        cv.height = 90 + hs.reduce((a, b) => a + b + 6, 0) + 40;
        g.fillStyle = "#0b0a0f"; g.fillRect(0, 0, w, cv.height);
        g.fillStyle = "#f6f1ea"; g.font = "700 34px Sora, sans-serif"; g.fillText(st.title, 20, 56, w - 40);
        let y = 90;
        for (const [i, r] of st.rows.entries()) {
          g.fillStyle = "#1b1822"; g.fillRect(0, y, w, hs[i]);
          g.fillStyle = COLORS[i % COLORS.length]; g.fillRect(0, y, 144, hs[i]);
          g.fillStyle = "#1a1016"; g.font = "700 24px Sora, sans-serif"; g.textAlign = "center"; g.fillText(r.n, 72, y + hs[i] / 2 + 9, 130); g.textAlign = "left";
          const im = await Promise.all(r.l.map((id) => k.S.byId[id] && load(square(k.S.byId[id]))));
          im.forEach((m, j) => m && g.drawImage(m, 150 + (j % per) * z, y + Math.floor(j / per) * z + 2, z - 4, z - 4));
          y += hs[i] + 6;
        }
        g.fillStyle = "#a99fb0"; g.font = "400 18px Sora, sans-serif"; g.fillText("Fait avec Kairo", 20, y + 24);
        save(cv, "ma-tier-list.png");
      };
    });
    return ["Créer ta tier list", h`${head("Créer ta tier list", "Glisse un champion, ou clique dessus puis sur une ligne. Ta liste reste dans ton navigateur.")}<div id="maker"><div class="tools"><input class="field" id="tt" value="${st.title}" maxlength="60" aria-label="Titre"><button class="btn small" type="button" id="png">Enregistrer l'image</button><button class="field" type="button" id="add">Ajouter une ligne</button><button class="field" type="button" id="reset">Tout vider</button></div><div id="rows"></div><div class="tools" style="margin-top:26px"><input class="field" id="cs" type="search" placeholder="Chercher un champion" aria-label="Chercher un champion"><div class="seg">${[["", "Tous"], ...Object.entries(k.ROLES)].map(([r, l], i) => h`<button type="button" data-role="${r}"${k.cur(!i)}>${l}</button>`)}</div></div><div id="pool" class="pool"></div></div>`];
  };

  const statsOf = (id) => {
    const out = {}, block = /<stats>(.*?)<\/stats>/s.exec(k.S.items[id]?.description || "")?.[1] || "";
    for (const l of block.split("<br>")) {
      const t = l.replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim(), m = /^\+?([\d.,]+) ?(%?) ?(?:de |d')?(.+)$/.exec(t);
      if (m) out[(m[2] ? "%" : "") + m[3]] = +m[1].replace(",", ".");
    }
    return out;
  };
  let back = null;
  const theorie = async (_, q) => {
    const c = find(q.get("champion")) || find("Ahri"), lvl = Math.min(18, Math.max(1, +q.get("niveau") || 13));
    const full = (await k.json(`https://ddragon.leagueoflegends.com/cdn/${k.S.v}/data/fr_FR/champion/${c.slug}.json`)).data[c.slug].stats;
    const ids = (s) => (q.get(s) || "").split("-").filter((x) => k.S.items[x]).slice(0, 6);
    const sets = { a: ids("a"), b: ids("b") };
    const foe = { armor: Math.max(0, +(q.get("armure") ?? 80) || 0), mr: Math.max(0, +(q.get("rm") ?? 60) || 0) };
    const at = (base, per) => base + per * (lvl - 1) * (0.7025 + 0.0175 * (lvl - 1));
    const calc = (list) => {
      const s = {};
      list.forEach((i) => Object.entries(statsOf(i)).forEach(([n, v]) => (s[n] = (s[n] || 0) + v)));
      const v = (...n) => n.reduce((a, x) => a + (s[x] || 0), 0);
      const o = { hp: at(full.hp, full.hpperlevel) + v("PV"), ar: at(full.armor, full.armorperlevel) + v("armure"), mr: at(full.spellblock, full.spellblockperlevel) + v("résistance magique"), ad: at(full.attackdamage, full.attackdamageperlevel) + v("dégâts d'attaque"), ap: v("puissance"), haste: v("accélération de compétence"), crit: Math.min(100, v("%chances de coup critique")), steal: v("%vol de vie"), pen: v("%pénétration d'armure"), leth: v("létalité"), mpen: v("%pénétration magique"), mflat: v("pénétration magique") };
      o.as = Math.min(2.5, full.attackspeed * (1 + (at(0, full.attackspeedperlevel) + v("%vitesse d'attaque")) / 100));
      const cut = (r) => 100 / (100 + Math.max(0, r));
      const armor = foe.armor * (1 - o.pen / 100) - o.leth, res = foe.mr * (1 - o.mpen / 100) - o.mflat;
      o.dps = o.ad * o.as * (1 + (o.crit / 100) * (1 + v("%dégâts de coup critique") / 100)) * cut(armor);
      o.spell = 100 * cut(res);
      o.ehp = o.hp * (1 + o.ar / 100);
      o.ehpm = o.hp * (1 + o.mr / 100);
      o.cdr = (o.haste / (100 + o.haste)) * 100;
      o.gold = list.reduce((a, i) => a + k.S.items[i].gold.total, 0);
      return o;
    };
    const [A, B] = [calc(sets.a), calc(sets.b)];
    const d1 = (x) => x.toFixed(1).replace(".", ","), p0 = (x) => Math.round(x) + " %";
    const rows = [["Or dépensé", "gold", num, 1], ["PV", "hp", num], ["Armure", "ar", num], ["Résistance magique", "mr", num], ["Dégâts d'attaque", "ad", num], ["Puissance", "ap", num], ["Attaques par seconde", "as", (x) => x.toFixed(2).replace(".", ",")], ["Coups critiques", "crit", p0], ["Accélération", "haste", num], ["Délais réduits de", "cdr", p0], ["Vol de vie", "steal", p0], ["Dégâts des attaques par seconde", "dps", num], ["Sur 100 dégâts magiques, passent", "spell", d1], ["PV réels contre le physique", "ehp", num], ["PV réels contre le magique", "ehpm", num]];
    const url = (x) => "/theorie?" + new URLSearchParams({ champion: c.slug, niveau: lvl, a: sets.a.join("-"), b: sets.b.join("-"), armure: foe.armor, rm: foe.mr, ...x });
    const seen = new Set();
    const shop = Object.entries(k.S.items).filter(([, x]) => x.maps["11"] && x.gold.purchasable && x.gold.total >= 900 && !x.requiredChampion && !seen.has(x.name) && seen.add(x.name)).sort((x, y) => y[1].gold.total - x[1].gold.total);
    const slot = (s, t) => h`<section class="box"><h2>${t} <small>${num((s === "a" ? A : B).gold)} or</small></h2><div class="steps2">${[0, 1, 2, 3, 4, 5].map((i) => (sets[s][i] ? h`<button type="button" class="slot" data-rm="${s}${i}" aria-label="Retirer ${k.S.items[sets[s][i]].name}">${item(sets[s][i], "")}</button>` : h`<span class="slot"></span>`))}</div><button type="button" class="field" style="margin-top:14px" data-to="${s}" aria-pressed="false">Ajouter ici</button></section>`;
    later(() => {
      const box = $("theo");
      let to = q.get("vers") === "b" ? "b" : "a";
      const mark = () => box.querySelectorAll("[data-to]").forEach((x) => { x.setAttribute("aria-pressed", x.dataset.to === to); x.textContent = x.dataset.to === to ? "Les objets vont ici" : "Ajouter ici"; });
      mark();
      const move = (x) => {
        const [key, v] = Object.entries(document.activeElement?.dataset || {})[0] || ["", ""];
        back = { text: $("fi").value, sel: key ? `[data-${key}="${v}"]` : `[name="${document.activeElement?.name}"]` };
        k.go(url(x), true);
      };
      box.onclick = (e) => {
        const r = e.target.closest("[data-rm]"), t = e.target.closest("[data-to]"), i = e.target.closest("[data-i]");
        if (t) { to = t.dataset.to; mark(); }
        if (r) move({ [r.dataset.rm[0]]: sets[r.dataset.rm[0]].filter((_, n) => n !== +r.dataset.rm[1]).join("-"), vers: to });
        if (i && sets[to].length < 6) move({ [to]: [...sets[to], i.dataset.i].join("-"), vers: to });
      };
      box.onchange = (e) => { if (e.target.name) move({ [e.target.name]: e.target.value, vers: to }); };
      $("fi").oninput = (e) => { const t = norm(e.target.value); box.querySelectorAll("[data-i]").forEach((x) => (x.hidden = !norm(x.title).includes(t))); };
      if (back) {
        $("fi").value = back.text;
        $("fi").oninput({ target: $("fi") });
        box.querySelector(back.sel)?.focus({ preventScroll: true });
        back = null;
      }
    });
    return ["Tester un build", h`${head("Tester un build", `Valeurs de base du patch ${k.S.patch}. Les effets passifs des objets ne sont pas comptés.`)}<div id="theo"><div class="tools"><select name="champion" aria-label="Champion">${[...k.S.champs].sort((x, y) => x.name.localeCompare(y.name)).map((x) => h`<option value="${x.slug}" ${x === c ? k.raw("selected") : ""}>${pic(square(x), "", "s")}${x.name}</option>`)}</select><label>Niveau <input class="field nb" name="niveau" type="number" min="1" max="18" value="${lvl}"></label><label>Armure adverse <input class="field nb" name="armure" type="number" min="0" max="500" value="${foe.armor}"></label><label>Résistance adverse <input class="field nb" name="rm" type="number" min="0" max="500" value="${foe.mr}"></label></div><div class="two">${slot("a", "Build 1")}${slot("b", "Build 2")}</div><section class="box part2"><h2>${c.name}, niveau ${lvl} <small>Le meilleur est en vert</small></h2>${rows.map(([t, f, show, low]) => { const w = Math.abs(A[f] - B[f]) < 0.005 ? -1 : (A[f] > B[f]) !== !!low ? 0 : 1; return h`<div class="cmp"><b class="n ${w === 0 ? "good" : ""}">${show(A[f])}</b><span class="muted">${t}</span><b class="n ${w === 1 ? "good" : ""}">${show(B[f])}</b></div>`; })}</section><section class="box part2"><h2>Objets <input class="field" id="fi" type="search" placeholder="Chercher un objet" aria-label="Chercher un objet"></h2><div class="pool">${shop.map(([i, x]) => h`<button type="button" class="chip" data-i="${i}" title="${x.name}">${item(i, "")}</button>`)}</div></section></div>`];
  };

  const strategie = async () => {
    const T = [["ally", "Allié"], ["foe", "Ennemi"], ["ward", "Balise"], ["pink", "Contrôle"], ["goal", "Objectif"], ["path", "Chemin"], ["text", "Texte"], ["del", "Effacer"]];
    later(async () => {
      const cv = $("map"), g = cv.getContext("2d"), N = 1000;
      const bg = await load(`https://ddragon.leagueoflegends.com/cdn/${k.S.v}/img/map/map11.png`);
      let steps = [[]], at = 0, tool = "ally", line = null, drag = null;
      const im = {};
      const icon = (c) => im[c.slug] || (im[c.slug] = load(square(c)).then((x) => { im[c.slug] = x; draw(); }), null);
      const all = () => steps[at];
      const draw = () => {
        if (!cv.isConnected) return;
        g.clearRect(0, 0, N, N);
        if (bg) g.drawImage(bg, 0, 0, N, N); else { g.fillStyle = "#16241c"; g.fillRect(0, 0, N, N); }
        for (const o of [...all(), ...(line ? [line] : [])]) {
          if (o.t === "path") {
            g.strokeStyle = "#ffc061"; g.lineWidth = 7; g.lineJoin = g.lineCap = "round"; g.beginPath();
            o.p.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y))); g.stroke();
            const [x, y] = o.p.at(-1), [u, v] = o.p[Math.max(0, o.p.length - 6)], w = Math.atan2(y - v, x - u);
            g.beginPath(); g.moveTo(x, y); g.lineTo(x - 24 * Math.cos(w - 0.5), y - 24 * Math.sin(w - 0.5)); g.moveTo(x, y); g.lineTo(x - 24 * Math.cos(w + 0.5), y - 24 * Math.sin(w + 0.5)); g.stroke();
          } else if (o.t === "text") {
            g.font = "700 28px Sora, sans-serif"; g.textAlign = "center"; g.lineWidth = 7; g.strokeStyle = "#0b0a0f"; g.strokeText(o.s, o.x, o.y); g.fillStyle = "#fff"; g.fillText(o.s, o.x, o.y);
          } else if (o.t === "ally" || o.t === "foe") {
            const r = 30, c = find(o.c), i = c && icon(c);
            g.save(); g.beginPath(); g.arc(o.x, o.y, r, 0, 7); g.fillStyle = o.t === "ally" ? "#2f7fe0" : "#e0414f"; g.fill(); g.clip();
            if (i instanceof HTMLImageElement) g.drawImage(i, o.x - r, o.y - r, r * 2, r * 2);
            g.restore(); g.lineWidth = 6; g.strokeStyle = o.t === "ally" ? "#5aa8ff" : "#ff5d6c"; g.beginPath(); g.arc(o.x, o.y, r, 0, 7); g.stroke();
          } else {
            const f = { ward: "#ffd34d", pink: "#ff6ab0", goal: "#8affc1" }[o.t], r = o.t === "goal" ? 24 : 15;
            g.beginPath(); for (let i = 0; i < 4; i++) g.lineTo(o.x + r * Math.cos((i * Math.PI) / 2), o.y + r * Math.sin((i * Math.PI) / 2)); g.closePath();
            g.fillStyle = f; g.fill(); g.lineWidth = 4; g.strokeStyle = "#0b0a0f"; g.stroke();
          }
        }
        $("st").textContent = `Étape ${at + 1} sur ${steps.length}`;
        $("prev").disabled = !at;
        $("next").disabled = at === steps.length - 1;
      };
      const pos = (e) => { const b = cv.getBoundingClientRect(); return [((e.clientX - b.left) / b.width) * N, ((e.clientY - b.top) / b.height) * N]; };
      const hit = (x, y) => all().findLast((o) => (o.t === "path" ? o.p.some(([a, b]) => Math.hypot(a - x, b - y) < 16) : Math.hypot(o.x - x, o.y - y) < 32));
      cv.onpointerdown = (e) => {
        const [x, y] = pos(e), h0 = hit(x, y);
        cv.setPointerCapture(e.pointerId);
        if (tool === "del") steps[at] = all().filter((o) => o !== h0);
        else if (tool === "path") line = { t: "path", p: [[x, y]] };
        else if (h0 && h0.t !== "path") drag = h0;
        else if (tool === "text") { const s = prompt("Texte à poser sur la carte")?.trim().slice(0, 40); if (s) all().push({ t: "text", s, x, y }); }
        else all().push({ t: tool, x, y, c: $("who").value });
        draw();
      };
      cv.onpointermove = (e) => { const [x, y] = pos(e); if (line) line.p.push([x, y]); else if (drag) [drag.x, drag.y] = [x, y]; else return; draw(); };
      cv.onpointerup = cv.onpointercancel = () => { if (line?.p.length > 3) all().push(line); line = drag = null; draw(); };
      $("strat").onclick = (e) => { const b = e.target.closest("[data-t]"); if (!b) return; tool = b.dataset.t; $("strat").querySelectorAll("[data-t]").forEach((x) => (x === b ? x.setAttribute("aria-current", "true") : x.removeAttribute("aria-current"))); };
      $("undo").onclick = () => { all().pop(); draw(); };
      $("clear").onclick = () => { steps[at] = []; draw(); };
      $("prev").onclick = () => { at--; draw(); };
      $("next").onclick = () => { at++; draw(); };
      $("plus").onclick = () => { steps.splice(at + 1, 0, structuredClone(all())); at++; draw(); };
      $("out").onclick = () => save(cv, `strategie-etape-${at + 1}.png`);
      draw();
    });
    return ["Tableau de stratégie", h`${head("Tableau de stratégie", "Choisis un outil puis clique sur la carte. Une nouvelle étape reprend la précédente.")}<div id="strat" class="cols" data-wide><canvas id="map" width="1000" height="1000" aria-label="Carte de la Faille"></canvas><div class="box side"><div class="seg wrap">${T.map(([t, l], i) => h`<button type="button" data-t="${t}"${k.cur(!i)}>${l}</button>`)}</div><label>Champion posé <input class="field" id="who" list="cl" placeholder="Aucun"><datalist id="cl">${k.S.champs.map((c) => h`<option value="${c.name}">`)}</datalist></label><p id="st" class="muted"></p><div class="tools"><button type="button" class="field" id="prev">Précédente</button><button type="button" class="field" id="next">Suivante</button><button type="button" class="field" id="plus">Nouvelle étape</button></div><div class="tools"><button type="button" class="field" id="undo">Annuler</button><button type="button" class="field" id="clear">Vider</button></div><button type="button" class="btn small" id="out">Enregistrer l'image</button></div></div>`];
  };

  const donnees = async () => {
    const m = await meta(), big = m.filter((x) => x.pick_rate >= 0.005 && x.role_rate >= 0.1);
    const top = (f, n = 6, l = big) => [...l].sort((a, b) => f(b) - f(a)).slice(0, n);
    const games = m.reduce((s, x) => s + x.play, 0) / 10, by = (r) => m.filter((x) => x.role === r).length;
    const list = (t, s, l, show) => h`<section class="box"><h2>${t} <small>${s}</small></h2>${l.map((x) => h`<div class="li">${champ(x.c, k.ROLES[x.role], x.role)}<span class="n">${show(x)}</span></div>`)}</section>`;
    const two = (x) => x.toFixed(2).replace(".", ",");
    return ["La méta en chiffres", h`${head("La méta en chiffres", `Patch ${k.S.patch}, classé Solo/Duo, tous les serveurs. Champions joués dans au moins 0,5 % des parties.`)}<div class="box kv" style="margin-bottom:22px"><div><b>${num(games)}</b><span class="muted">parties environ</span></div><div><b>${new Set(m.map((x) => x.c.id)).size}</b><span class="muted">champions joués</span></div>${Object.entries(k.ROLES).map(([r, l]) => h`<div><b>${by(r)}</b><span class="muted">${l}</span></div>`)}</div><div class="three">${list("Gagnent le plus", "Victoires", top((x) => x.win_rate), (x) => pct(x.win_rate, 1))}${list("Gagnent le moins", "Victoires", top((x) => -x.win_rate), (x) => pct(x.win_rate, 1))}${list("Meilleur KDA", "Kills, morts, assistances", top((x) => x.kda), (x) => two(x.kda))}${list("Les plus joués", "Part des parties", top((x) => x.pick_rate), (x) => pct(x.pick_rate, 1))}${list("Peu joués, très forts", "Choisis à moins de 3 %", top((x) => x.win_rate, 6, big.filter((x) => x.pick_rate < 0.03)), (x) => pct(x.win_rate, 1))}${list("Populaires mais faibles", "Choisis à plus de 5 %", top((x) => -x.win_rate, 6, big.filter((x) => x.pick_rate > 0.05)), (x) => pct(x.win_rate, 1))}</div>`];
  };

  const STYLES = [
    ["Combat", [["Le Duelliste", "Tu cherches le un contre un et tu le gagnes.", "Après chaque duel gagné, prends une tour ou un objectif dans la minute."], ["Le Casse-cou", "Beaucoup de dégâts, beaucoup de risques.", "Garde un sort pour repartir avant chaque combat."], ["Le Chasseur", "Tu bouges, tu participes et tu fais mal.", "Pousse ta vague avant de partir en chasse."]]],
    ["Or et niveaux", [["Le Fermier", "Tu gagnes la partie par l'or, vague après vague.", "Rejoins l'équipe dès que ton deuxième objet est fini."], ["Le Rouleau", "Tu écrases ta voie en or et en dégâts.", "Transforme chaque avance en plaques puis en première tour."], ["Le Patient", "Tu grandis sans te presser et tu ne meurs pas.", "Vise un premier objectif avec l'équipe avant 20 minutes."]]],
    ["Carte", [["L'Éclaireur", "Tu vois tout avant les autres.", "Pose la vision avec un coéquipier, 45 secondes avant l'objectif."], ["Le Démolisseur", "Les tours et les monstres tombent avec toi.", "Pousse une voie quand un objectif arrive de l'autre côté."], ["Le Stratège", "Tu gagnes par la carte plus que par les kills.", "Annonce le prochain objectif une minute avant."]]],
    ["Équipe", [["Le Lien", "Tu es partout où ton équipe se bat.", "Reprends une vague complète entre deux déplacements."], ["Le Gardien", "Vision, présence et peu d'erreurs.", "Choisis le joueur le plus en forme et joue autour de lui."], ["Le Survivant", "Tu meurs peu et tu restes utile longtemps.", "Prends un risque calculé par partie quand tu as l'avantage du nombre."]]],
  ];
  const profils = async () => ["Les styles de jeu", h`${head("Les styles de jeu", "L'app Kairo compare tes parties sur six axes (combat, or, vision, survie, objectifs, équipe) et te donne le profil le plus proche.", h`<a class="btn small" href="/app" data-hard>Trouver le mien</a>`)}${STYLES.map(([t, l]) => h`<section class="part"><h2>${t}</h2><div class="three">${l.map(([n, s, a]) => h`<div class="box"><b style="font-size:1.15rem">${n}</b><p class="muted" style="margin:8px 0 12px">${s}</p><p>${a}</p></div>`)}</div></section>`)}`];

  const FAQ = [
    ["D'où viennent les chiffres ?", "Les statistiques de champions et de joueurs viennent d'OP.GG. Les objets, les runes et les images viennent de Riot Games."],
    ["Que veut dire la lettre d'un champion ?", "OP, S, A, B, C ou D : c'est le classement d'OP.GG dans le rôle. Il tient compte des victoires, de la popularité et des bannissements."],
    ["Pourquoi je ne vois que 20 parties ?", "La source publique en donne 20 à la fois. L'app Windows garde les tiennes sur ton PC, donc ton historique s'allonge avec le temps."],
    ["Comment est calculée la note sur 100 de l'app ?", "Elle te compare aux neuf autres joueurs de la partie : KDA, présence, dégâts, morts, or, farm et vision, avec dix points de plus en cas de victoire. Autour de 50, la partie est moyenne."],
    ["Quand dites-vous qu'une habitude compte ?", "Il faut au moins cinq parties de chaque côté et un écart d'au moins dix points de victoires. L'app affiche les deux chiffres pour que tu juges toi-même."],
    ["Le conseil est-il écrit par une IA ?", "Non. Ce sont des règles fixes appliquées à tes parties."],
    ["Est-ce gratuit ?", "Oui, tout est gratuit, sur le site comme dans l'app."],
  ];
  const faq = async () => ["Questions et méthode", h`${head("Questions et méthode", "D'où viennent les chiffres et comment Kairo les calcule.")}<div class="qa">${FAQ.map(([q, a]) => h`<section><h2>${q}</h2><p>${a}</p></section>`)}</div>`];

  const wall = (list) => {
    const g = k.TIERS.map((_, i) => list.filter((x) => x.tier === i).sort((a, b) => a.rank - b.rank));
    return h`${g.map((l, i) => (l.length ? h`<section class="wall">${tier(i)}<div>${l.map((x) => h`<a href="/champion/${x.c.slug}/${x.role}"><img src="${splash(x.c)}" alt="" loading="lazy"><b>${x.c.name}</b><span class="n">${pct(x.win_rate)} <small>${k.ROLES[x.role]}</small>${x.rank_prev_patch && x.rank_prev_patch !== x.rank ? h` <em class="${x.rank_prev_patch > x.rank ? "good" : "bad"}">${x.rank_prev_patch > x.rank ? "+" : "−"}${Math.abs(x.rank_prev_patch - x.rank)}</em>` : ""}</span></a>`)}</div></section>` : ""))}`;
  };

  return { wall, pages: { outils, comparer, "ma-tier-list": maTierList, theorie, strategie, donnees, profils, faq } };
};
