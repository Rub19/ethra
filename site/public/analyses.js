const avg = (l, f) => (l.length ? l.reduce((a, x) => a + f(x), 0) / l.length : 0);
const won = (g) => g.res === "WIN";
const rate = (l) => avg(l, (g) => +won(g));
const min = (g) => Math.max(1, g.sec / 60);
const kda = (g) => (g.k + g.a) / Math.max(1, g.d);
const part = (g) => (g.team ? (g.k + g.a) / g.team : 0);
const at = (g, m) => g.line?.[m];
export const remake = (g) => g.sec < 600;

export function badges(g) {
  if (remake(g)) return [];
  const out = [], add = (ok, name, tone, why) => ok && out.push([name, tone, why]);
  const early = at(g, 14), low = g.line?.length ? Math.min(...g.line) : 5;
  add(g.place === 1, "MVP", "gold", "Meilleure note de la partie");
  add(g.multi >= 3, ["Triplé", "Quadruplé", "Pentakill"][Math.min(5, g.multi) - 3], "gold", `${g.multi} éliminations d'affilée`);
  add(g.spree >= 5, "Duelliste", "good", `${g.spree} éliminations sans mourir`);
  add(early >= 6.5, "Départ canon", "good", "Très bonne note à 14 minutes");
  add(won(g) && low < 4.2 && g.score >= 5.5, "Remontée", "good", "Mal parti, bien fini");
  add(g.team >= 8 && part(g) >= 0.7, "Partout", "good", "Au moins 70 % des éliminations de l'équipe");
  add(g.teamGold && g.gold / g.teamGold >= 0.25, "Crésus", "good", "Au moins un quart de l'or de l'équipe");
  add(g.cs / min(g) >= 8, "Farmeur", "good", "Au moins 8 CS par minute");
  add(g.wards / min(g) >= 1, "Vision", "good", "Au moins une balise par minute");
  add(g.d === 0, "Sans mourir", "good", "Aucune mort");
  add(g.d >= 8, `${g.d} morts`, "bad", "Beaucoup de morts");
  return out;
}

export function habits(games) {
  const l = games.filter((g) => !remake(g)).sort((a, b) => new Date(a.at) - new Date(b.at));
  const end = (g) => new Date(g.at).getTime() + g.sec * 1000;
  const prev = new Map(l.map((g, i) => [g, i && new Date(g.at) - end(l[i - 1]) < 5400000 ? l[i - 1] : null]));
  const hour = (g) => new Date(g.at).getHours();
  const mid = (f) => [...l].map(f).sort((a, b) => a - b)[Math.floor(l.length / 2)];
  const cs = l.filter((g) => g.role !== "SUPPORT"), pace = cs.length ? [...cs].map((g) => g.cs / min(g)).sort((a, b) => a - b)[Math.floor(cs.length / 2)] : 0;
  const long = mid((g) => g.sec);
  const tests = [
    ["Tu meurs 5 fois ou moins", "Tu meurs 6 fois ou plus", l, (g) => g.d <= 5, "Avant chaque combat, demande-toi par où tu repars."],
    ["Tu es là sur la moitié des éliminations", "Tu es loin des combats", l.filter((g) => g.team), (g) => part(g) >= 0.5, "Regarde la carte après chaque vague, et rejoins le combat le plus proche."],
    ["Bien noté à 14 minutes", "Mal noté à 14 minutes", l.filter((g) => at(g, 14) != null), (g) => at(g, 14) >= 5, "Joue la sécurité les dix premières minutes, l'avance viendra des erreurs d'en face."],
    [`Au moins ${pace.toFixed(1).replace(".", ",")} CS par minute`, "Moins de CS que ça", cs, (g) => g.cs / min(g) >= pace, "Récupère la vague qui arrive avant de partir ailleurs."],
    ["Juste après une victoire", "Juste après une défaite", l.filter((g) => prev.get(g)), (g) => won(prev.get(g)), "Après une défaite, fais une pause de dix minutes."],
    ["Première partie de la session", "Parties suivantes", l, (g) => !prev.get(g), "Tes parties changent quand tu enchaînes : limite-toi à trois."],
    ["Parties courtes", "Parties longues", l, (g) => g.sec < long, "Cherche à finir plus tôt, ou choisis un champion qui tient dans la durée."],
    ["Avant 20 heures", "Après 20 heures", l, (g) => hour(g) >= 6 && hour(g) < 20, "Garde tes parties classées pour ton meilleur moment."],
  ];
  return tests.map(([a, b, list, f, tip]) => {
    const x = list.filter(f), y = list.filter((g) => !f(g));
    return { a, b, tip, x: [x.filter(won).length, x.length], y: [y.filter(won).length, y.length], gap: rate(x) - rate(y) };
  }).filter((t) => t.x[1] >= 5 && t.y[1] >= 5 && Math.abs(t.gap) >= 0.1).sort((a, b) => Math.abs(b.gap) - Math.abs(a.gap));
}

export function trend(games) {
  const l = games.filter((g) => !remake(g)), n = Math.floor(l.length / 2);
  if (n < 4) return [];
  const now = l.slice(0, n), old = l.slice(n, n * 2);
  return [["Victoires", (g) => +won(g) * 100, 0, 1, " %"], ["KDA", kda, 2, 1, ""], ["Morts", (g) => g.d, 1, -1, ""], ["CS par min", (g) => g.cs / min(g), 1, 1, ""], ["Or par min", (g) => g.gold / min(g), 0, 1, ""], ["Dégâts par min", (g) => g.dmg / min(g), 0, 1, ""], ["Présence", (g) => part(g) * 100, 0, 1, " %"], ["Note", (g) => g.score, 1, 1, ""]]
    .map(([name, f, digits, way, unit]) => ({ name, now: avg(now, f), old: avg(old, f), digits, way, unit, n }));
}

export function pool(games) {
  const by = Map.groupBy ? Map.groupBy(games.filter((g) => !remake(g)), (g) => g.champ) : games.filter((g) => !remake(g)).reduce((m, g) => m.set(g.champ, [...(m.get(g.champ) || []), g]), new Map());
  return [...by].map(([id, l]) => ({ id, n: l.length, wr: rate(l), kda: avg(l, (g) => g.k + g.a) / Math.max(0.5, avg(l, (g) => g.d)), cs: avg(l, (g) => g.cs / min(g)), dmg: avg(l, (g) => g.dmg / min(g)), part: avg(l, part), score: avg(l, (g) => g.score || 0) })).sort((a, b) => b.n - a.n || b.wr - a.wr);
}

export default (k) => {
  const { h, raw, pct, num, champ } = k;
  const dec = (v, d = 1) => v.toFixed(d).replace(".", ",");
  const curve = (line, label) => {
    if (!line || line.length < 3) return "";
    const W = 600, H = 120, x = (i) => ((i / (line.length - 1)) * W).toFixed(1), y = (v) => (H - (v / 10) * H).toFixed(1);
    return h`<svg class="curve" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="${label}"><path class="mid" d="M0 ${H / 2}H${W}"/><path d="M${raw(line.map((v, i) => `${x(i)} ${y(v)}`).join("L"))}"/></svg>`;
  };
  const marks = (g) => { const l = badges(g); return l.length ? h`<div class="marks">${l.map(([n, t, w]) => h`<span class="${t}" title="${w}">${n}</span>`)}</div>` : ""; };
  const none = (t) => h`<section class="box"><p class="muted">${t}</p></section>`;

  const debrief = (g) => {
    const say = [], m = min(g), e = at(g, 14), peak = g.line?.length ? g.line.indexOf(Math.max(...g.line)) : 0;
    let drop = 0, when = 0;
    (g.line || []).forEach((v, i) => { const d = (g.line[i - 3] ?? v) - v; if (d > drop) { drop = d; when = i; } });
    if (e != null) say.push(e >= 5.5 ? ["good", "Bon début", `Note de ${dec(e)} sur 10 à 14 minutes.`] : e < 4.5 ? ["bad", "Début difficile", `Note de ${dec(e)} sur 10 à 14 minutes.`] : ["", "Début équilibré", `Note de ${dec(e)} sur 10 à 14 minutes.`]);
    if (drop >= 0.6) say.push(["bad", `Le moment qui coûte : vers ${when} min`, `La note perd ${dec(drop)} point en trois minutes.`]);
    if (g.line?.length) say.push(["", `Meilleur moment : vers ${peak} min`, `Note de ${dec(g.line[peak])} sur 10.`]);
    if (g.d >= 6) say.push(["bad", `${g.d} morts`, `Une toutes les ${dec(m / g.d, 0)} minutes.`]);
    if (g.team) say.push([part(g) >= 0.5 ? "good" : "", `Présent sur ${pct(part(g))} des éliminations`, `${g.k + g.a} sur ${g.team}.`]);
    if (g.us && g.them) say.push([g.us.d >= g.them.d ? "good" : "bad", `Dragons ${g.us.d} à ${g.them.d}, tours ${g.us.t} à ${g.them.t}`, `Barons ${g.us.b} à ${g.them.b}.`]);
    return h`<div class="more">${curve(g.line, "Note de la partie, minute par minute")}<div class="says">${say.map(([t, a, b]) => h`<div><b class="${t}">${a}</b><small>${b}</small></div>`)}</div><p class="muted n">${num(g.dmg)} dégâts, ${num(g.taken)} subis, ${num(g.gold)} or, ${g.wards} balises, niveau ${g.lvl}</p></div>`;
  };

  const tabs = {
    habitudes: (G) => {
      const l = habits(G);
      if (!l.length) return none("Rien ne ressort sur ces parties. Il faut cinq parties de chaque côté et dix points d'écart pour en parler.");
      return h`<p class="sub">Ce qui change vraiment le résultat, sur les ${G.length} dernières parties. C'est peu : vois-y une piste, pas une certitude.</p><div class="habits">${l.map((t) => {
        const side = (n, [w, c], best) => h`<div class="hab"><span>${n}</span><b class="n ${best ? "good" : "bad"}">${pct(w / c)}</b><small>${w}V ${c - w}D</small><span class="meter"><i style="width:${(w / c) * 100}%"></i></span></div>`;
        return h`<section class="box">${side(t.a, t.x, t.gap > 0)}${side(t.b, t.y, t.gap < 0)}${t.gap > 0 ? h`<p class="tip">${t.tip}</p>` : ""}</section>`;
      })}</div>`;
    },
    progression: (G) => {
      const l = trend(G), s = G.filter((g) => !remake(g) && g.score != null).map((g) => g.score).reverse();
      if (!l.length) return none("Il faut au moins huit parties pour comparer.");
      return h`<section class="box" style="margin-bottom:18px"><h2>Note de chaque partie <small>De la plus ancienne à la plus récente, sur 10</small></h2>${curve(s, "Note des dernières parties")}</section><p class="sub">Les ${l[0].n} dernières parties, face aux ${l[0].n} d'avant.</p><div class="tiles">${l.map((t) => {
        const d = t.now - t.old, flat = Math.abs(d) < 0.5 * 10 ** -t.digits;
        return h`<section class="box"><small>${t.name}</small><b class="n">${t.digits ? dec(t.now, t.digits) : num(t.now)}${t.unit}</b><small class="${flat ? "" : d * t.way > 0 ? "good" : "bad"}">${flat ? "stable" : h`${d > 0 ? "+" : "−"}${t.digits ? dec(Math.abs(d), t.digits) : num(Math.abs(d))}${t.unit ? " pts" : ""}`}</small></section>`;
      })}</div>`;
    },
    champions: (G) => h`<div class="scroll"><table class="tbl"><thead><tr><th class="l">Champion</th><th>Parties</th><th>Victoires</th><th>KDA</th><th class="hide">CS/min</th><th class="hide">Dégâts/min</th><th class="hide">Présence</th><th>Note</th></tr></thead><tbody>${pool(G).map((c) => h`<tr><td class="l">${champ(k.S.byId[c.id])}</td><td class="n">${c.n}</td><td class="n ${c.n >= 3 ? (c.wr >= 0.5 ? "good" : "bad") : ""}">${pct(c.wr)}</td><td class="n">${dec(c.kda, 2)}</td><td class="n hide">${dec(c.cs)}</td><td class="n hide">${num(c.dmg)}</td><td class="n hide">${pct(c.part)}</td><td class="n">${dec(c.score)}</td></tr>`)}</tbody></table></div>`,
  };
  return { marks, debrief, tabs };
};
