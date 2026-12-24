const COLORS = { magicDamage: "mag", scaleAP: "mag", physicalDamage: "phy", scaleAD: "phy", healing: "vie", health: "vie", scaleHealth: "vie", lifeSteal: "vie", omnivamp: "vie", shield: "vie", scaleMana: "man", speed: "vit", attackSpeed: "vit", rules: "", font: "" };
const comma = (t) => t.replace(/(\d)\.(\d)/g, "$1,$2").replace(/(\d)%/g, "$1\u00a0%");
const plain = (t) => t.replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim();

const rich = (t) => {
  const out = [], open = [];
  for (const x of t.replace(/<\/?mainText>/g, "").split(/(<[^>]+>)/)) {
    const m = /^<(\/?)(\w+)/.exec(x);
    if (!m) { if (x) out.push([comma(x.replace(/\s+/g, " ")), open.at(-1) ?? ""]); }
    else if (m[2] === "br" || m[2] === "li") out.push(["\n", ""]);
    else if (m[1]) open.pop();
    else open.push(COLORS[m[2]] ?? "mot");
  }
  while (out[0] && !out[0][0].trim()) out.shift();
  while (out.length && !out.at(-1)[0].trim()) out.pop();
  return out;
};

export function read(description) {
  const [, block = "", rest = description] = /<stats>(.*?)<\/stats>(.*)/s.exec(description) || [];
  const stats = block.split("<br>").map(plain).filter(Boolean).map((l) => {
    const m = /^(\+?-?[\d.,]+ ?%?) ?(?:de |d')?(.+)$/.exec(l);
    return m ? [comma(m[1].trim()), m[2][0].toUpperCase() + m[2].slice(1)] : ["", l];
  });
  const effects = rest.split(/(?:<br>\s*){2,}/).filter((b) => plain(b)).map((b) => {
    const m = /^\s*<(passive|active)>([^<]*)<\/\1>\s*(\([^)]*\)[^<]*)?(?:<br>|$)/.exec(b);
    const note = m?.[3] && !/^\(0 sec\)/.test(m[3]) ? comma(m[3].replace(/[()]/g, "").trim()) : "";
    return m ? { title: m[2].trim(), active: m[1] === "active", note, text: rich(b.slice(m[0].length)) } : { title: "", active: false, note: "", text: rich(b) };
  });
  return { stats, effects, unknown: /(^|[^\d.,])0 ?(%|pts|PV|dégâts)/.test(plain(rest)) };
}

export const GROUPS = { legendaires: "Légendaires", bottes: "Bottes", composants: "Composants", depart: "Départ", consommables: "Consommables", autres: "Autres" };
export function group(x, all) {
  const t = x.tags;
  if (t.includes("Boots") || x.from?.some((i) => all[i]?.tags.includes("Boots"))) return "bottes";
  if (t.includes("Consumable")) return "consommables";
  if ((t.includes("Lane") && x.gold.total < 1000 && !(x.into?.length > 1)) || t.includes("Jungle")) return "depart";
  if (x.into?.length && x.gold.total < 2000) return "composants";
  return x.from ? "legendaires" : "autres";
}

const KINDS = {
  degats: ["Dégâts", (t) => t.includes("Damage")],
  puissance: ["Puissance", (t) => t.includes("SpellDamage")],
  critique: ["Critique", (t) => t.includes("CriticalStrike")],
  vitesse: ["Vitesse d'attaque", (t) => t.includes("AttackSpeed")],
  tank: ["Tank", (t) => !t.includes("Damage") && !t.includes("SpellDamage") && ["Health", "Armor", "SpellBlock"].some((x) => t.includes(x))],
  support: ["Support", (t, d) => /régénération de base du mana|efficacité des soins/.test(d) || (t.includes("Aura") && t.includes("Active"))],
};
const SORTS = { "": ["Les plus chers", (a, b) => b.gold.total - a.gold.total], prix: ["Les moins chers", (a, b) => a.gold.total - b.gold.total], nom: ["De A à Z", (a, b) => a.name.localeCompare(b.name, "fr")] };

const DROP = "M12 3s6 6.5 6 11a6 6 0 0 1-12 0c0-4.5 6-11 6-11z", SHIELD = "M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z", RING = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z";
const ICONS = [
  [/régénération.*PV|efficacité des soins/i, "vie", "M12 5v14M5 12h14"],
  [/régénération.*mana/i, "man", "M12 5v14M5 12h14"],
  [/^PV/i, "vie", "M12 20s-7-4.6-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.4-7 10-7 10z"],
  [/^mana/i, "man", DROP],
  [/pénétration|létalité/i, "phy", "M4 12h15M14 7l5 5-5 5M9 6v12"],
  [/critique/i, "phy", "M12 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM12 2v6M12 16v6M2 12h6M16 12h6"],
  [/vitesse d'attaque/i, "vit", "M13 3L5 13h6l-1 8 8-10h-6z"],
  [/déplacement/i, "vit", "M5 6l6 6-6 6M12 6l6 6-6 6"],
  [/dégâts|adaptative/i, "phy", "M19 5l-9 9M19 5h-4l-8 8 4 4 8-8zM5 14l5 5M4 20l3-3"],
  [/puissance/i, "mag", "M12 3l2.2 6.8L21 12l-6.8 2.2L12 21l-2.2-6.8L3 12l6.8-2.2z"],
  [/armure/i, "vit", SHIELD],
  [/résistance/i, "man", SHIELD + "M12 8v7M8.5 11.5h7"],
  [/vol de vie|vampirisme/i, "vie", DROP + "M12 11v6M9 14h6"],
  [/accélération/i, "mot", RING + "M12 7v5l3 2"],
  [/^PO/i, "vit", RING + "M12 8v8"],
  [/./, "mot", "M12 4l7 8-7 8-7-8z"],
];

export default (k) => {
  const { h, raw, num, norm, pic, seg, later } = k;
  const $ = (id) => document.getElementById(id);
  const icon = (i, cls = "") => pic(`https://ddragon.leagueoflegends.com/cdn/${k.S.v}/img/item/${i}.png`, "", cls);
  const price = (x) => (x.gold.purchasable && x.gold.total ? `${num(x.gold.total)} or` : "Ne s'achète pas");
  const glyph = (name) => { const [, tone, d] = ICONS.find(([r]) => r.test(name)); return h`<svg class="c-${tone}" viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`; };
  let last = "";

  return async ([id = ""], q) => {
    const all = k.S.items, seen = new Set();
    const list = Object.entries(all).filter(([, x]) => x.maps["11"] && x.gold.purchasable && x.gold.total > 0 && !x.requiredChampion && !seen.has(x.name) && seen.add(x.name)).map(([i, x]) => ({ id: i, ...x, g: group(x, all) }));
    if (id && !all[id]) throw new Error("Cet objet n'existe pas.");
    const f = { groupe: q.get("groupe") in GROUPS ? q.get("groupe") : "", type: q.get("type") in KINDS ? q.get("type") : "", tri: q.get("tri") in SORTS ? q.get("tri") : "" };
    let text = "";
    const url = (o = {}) => {
      const { id: i, ...x } = { id, ...f, ...o }, p = new URLSearchParams(Object.entries(x).filter(([, v]) => v));
      return "/objets" + (i ? "/" + i : "") + (p.size ? "?" + p : "");
    };
    const link = (i, body, cls) => h`<a class="${cls}" href="${url({ id: i })}" data-i="${i}"${raw(i === id ? ' aria-current="true"' : "")}>${body}</a>`;
    const tile = (x) => link(x.id, h`${icon(x.id)}<span>${x.name}<small class="n">${price(x)}</small></span>`, "tile");
    const bars = () => h`${seg([["", "Tous"], ...Object.entries(GROUPS)], f.groupe, (v) => url({ groupe: v }), "Catégorie")}${seg([["", "Tous les types"], ...Object.entries(KINDS).map(([v, [l]]) => [v, l])], f.type, (v) => url({ type: v }), "Type")}`;
    const shelves = () => {
      const l = list.filter((x) => (!f.groupe || x.g === f.groupe) && (!f.type || KINDS[f.type][1](x.tags, x.description)) && norm(x.name).includes(norm(text))).sort(SORTS[f.tri][1]);
      const out = Object.entries(GROUPS).map(([g, t]) => [t, l.filter((x) => x.g === g)]).filter(([, x]) => x.length);
      return out.length ? h`${out.map(([t, x]) => h`<section class="shelf"><h2>${t} <small>${x.length}</small></h2><div class="tiles2">${x.map(tile)}</div></section>`)}` : h`<p class="muted">Aucun objet ne correspond. Essaie un autre nom ou enlève un filtre.</p>`;
    };
    const small = (i) => link(i, h`${icon(i, "s")}<span>${all[i].name}</span><small class="n">${price(all[i])}</small>`, "mini");
    const sheet = () => {
      const x = all[id], { stats, effects, unknown } = read(x.description), names = new Set();
      const from = (x.from || []).filter((i) => all[i]);
      const into = (x.into || []).filter((i) => all[i]?.maps["11"] && !all[i].requiredChampion && !names.has(all[i].name) && names.add(all[i].name)).sort((a, b) => all[b].gold.total - all[a].gold.total);
      return h`<div class="fiche"><header>${icon(id, "l")}<div><h2 id="fn">${x.name}</h2><p><b class="n gold">${price(x)}</b>${x.gold.purchasable && x.gold.sell ? h` <span class="muted">revente ${num(x.gold.sell)}</span>` : ""}</p></div><button type="button" class="x" data-close aria-label="Fermer la fiche">×</button></header>
      ${stats.length ? h`<ul class="st">${stats.map(([v, l]) => h`<li>${glyph(l)}<b class="n">${v}</b><span>${l}</span></li>`)}</ul>` : ""}
      ${effects.map((e) => h`<section class="fx">${e.title ? h`<h3>${e.title}${e.active && !/active/i.test(e.title) ? h` <small class="tag">Actif</small>` : ""}${e.note ? h` <small>${e.note}</small>` : ""}</h3>` : ""}<p>${e.text.map(([t, c]) => (c ? h`<span class="c-${c}">${t}</span>` : t))}</p></section>`)}
      ${unknown ? h`<p class="muted fine">Un 0 dans ce texte veut dire que la valeur dépend de la partie. Riot ne la donne pas dans ses fichiers.</p>` : ""}
      ${from.length ? h`<section><h3>Recette</h3>${from.map(small)}<p class="mini"><span>Assemblage</span><small class="n">${num(x.gold.base)} or</small></p></section>` : ""}
      ${into.length ? h`<section><h3>Sert à construire <small>${into.length}</small></h3>${into.map(small)}</section>` : ""}</div>`;
    };

    later(() => {
      const box = $("objets"), d = $("fiche"), wide = matchMedia("(min-width:1000px)");
      const mark = () => box.querySelectorAll("[data-i]").forEach((a) => { a.href = url({ id: a.dataset.i }); a.dataset.i === id ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current"); });
      const name = () => { document.title = `${id ? all[id].name : "Objets"} | Kairo`; };
      const draw = () => { $("shop").innerHTML = shelves(); };
      const show = () => { d.innerHTML = sheet(); d.scrollTop = 0; if (!d.open) wide.matches ? d.show() : d.showModal(); d.querySelector("[data-close]").focus({ preventScroll: true }); };
      const open = (i, at) => {
        const top = at?.getBoundingClientRect().top;
        history[id ? "replaceState" : "pushState"](null, "", url({ id: i }));
        id = last = i;
        show();
        mark();
        name();
        if (at?.isConnected && wide.matches) scrollBy({ top: at.getBoundingClientRect().top - top, behavior: "instant" });
      };
      const close = () => {
        if (!id) return;
        history.replaceState(null, "", url({ id: "" }));
        id = "";
        d.close();
        mark();
        name();
        (box.querySelector(`.tile[data-i="${last}"]`) || $("filtre")).focus({ preventScroll: true });
      };
      const back = last;
      if (id) { last = id; show(); } else if (back) { last = ""; box.querySelector(`.tile[data-i="${back}"]`)?.focus({ preventScroll: true }); }
      box.onclick = (e) => {
        if (e.target === d || e.target.closest("[data-close]")) return close();
        const a = e.target.closest("a");
        if (!a || e.ctrlKey || e.metaKey || e.shiftKey) return;
        e.preventDefault();
        e.stopPropagation();
        if (a.dataset.i) return open(a.dataset.i, a);
        const p = new URL(a.href).searchParams, n = [...box.querySelectorAll(".seg")].indexOf(a.parentElement), x = [...box.querySelectorAll(".seg")].map((s) => s.scrollLeft);
        f.groupe = p.get("groupe") || "";
        f.type = p.get("type") || "";
        history.replaceState(null, "", url());
        $("bars").innerHTML = bars();
        box.querySelectorAll(".seg").forEach((s, i) => { s.scrollLeft = x[i]; if (i === n) s.querySelector("[aria-current]").focus({ preventScroll: true }); });
        draw();
        mark();
      };
      box.onkeydown = (e) => { if (e.key === "Escape" && !e.target.matches("input,select")) { e.preventDefault(); close(); } };
      d.oncancel = (e) => { e.preventDefault(); close(); };
      wide.onchange = () => { if (id && d.isConnected) { d.close(); show(); } };
      $("filtre").oninput = (e) => { text = e.target.value; draw(); };
      $("tri").onchange = (e) => { f.tri = e.target.value; history.replaceState(null, "", url()); draw(); mark(); $("bars").innerHTML = bars(); };
    });
    return [id ? all[id].name : "Objets", h`<div id="objets"><div class="head"><div><h1>Objets</h1><p class="sub">Les ${list.length} objets de la Faille, patch ${k.S.patch}. Choisis-en un pour voir ses effets et sa recette.</p></div><div class="tools"><input class="field" id="filtre" type="search" placeholder="Chercher un objet" aria-label="Chercher un objet"><select id="tri" aria-label="Trier">${Object.entries(SORTS).map(([v, [l]]) => h`<option value="${v}" ${raw(v === f.tri ? "selected" : "")}>${l}</option>`)}</select></div></div><div class="tools" id="bars">${bars()}</div><div class="rayon"><div id="shop" aria-live="polite">${shelves()}</div><dialog id="fiche" aria-labelledby="fn"></dialog></div></div>`];
  };
};
