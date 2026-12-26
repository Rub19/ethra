import { count, mesure } from "./mesure.js";
import { NAME as PUBG_NAME, PLATS, pubg } from "./pubg.js";

const ROLES = ["top", "jungle", "mid", "adc", "support"];
const REGIONS = ["euw", "eune", "na", "kr", "br", "tr", "jp", "lan", "las", "oce", "me", "vn", "sg", "tw"];
const LEAGUES = ["lec", "lck", "lpl", "lcs", "cblol", "lcp", "worlds", "msi"];
const TIER = "tier_info.{division,lp,tier}";
const PICK = "{ids[],pick_rate,play,win}";

export function parse(text) {
  const src = text.trim();
  if (src[0] === "{" || src[0] === "[") return JSON.parse(src);
  const cut = src.indexOf("\n\n");
  const classes = {};
  for (const l of src.slice(0, cut).split("\n")) {
    const m = /^class (\w+): (.*)$/.exec(l);
    if (m) classes[m[1]] = m[2].split(",");
  }
  let p = cut + 2;
  const ws = () => { while (/\s/.test(src[p] || "")) p++; };
  const list = (end) => {
    const out = [];
    for (ws(); src[p] !== end; ws()) {
      if (p >= src.length) throw new Error("liste coupée");
      out.push(value());
      ws();
      if (src[p] === ",") p++;
    }
    p++;
    return out;
  };
  const value = () => {
    ws();
    if (src[p] === "[") { p++; return list("]"); }
    const rest = /"(?:[^"\\]|\\.)*"|-?[\w.+-]+/y;
    rest.lastIndex = p;
    const m = rest.exec(src);
    if (!m) throw new Error("valeur inconnue");
    p = rest.lastIndex;
    const w = m[0];
    if (w[0] === '"') return w.slice(1, -1).replace(/\\n/g, "\n").replace(/\\(.)/g, "$1");
    if (src[p] === "(") {
      p++;
      const v = list(")");
      return Object.fromEntries((classes[w] || []).map((k, i) => [k, v[i] ?? null]));
    }
    return /^(null|None)$/.test(w) ? null : /^true$/i.test(w) ? true : /^false$/i.test(w) ? false : Number(w);
  };
  return value();
}

async function op(name, args) {
  const r = await fetch("https://mcp-api.op.gg/mcp", {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
    signal: AbortSignal.timeout(25000),
  });
  if (!r.ok) throw new Error("source " + r.status);
  const j = await r.json();
  const text = j.result?.content?.[0]?.text;
  if (!text || j.result.isError) throw new Error("introuvable");
  return parse(text);
}

class Bad extends Error {}
const one = (q, key, all, def) => {
  const v = q.get(key) || def;
  if (!all.includes(v)) throw new Bad(key);
  return v;
};
const word = (q, key, re) => {
  const v = (q.get(key) || "").trim();
  if (!re.test(v)) throw new Bad(key);
  return v;
};
const CHAMP = /^[A-Z_]{2,24}$/;

class Up extends Error {
  constructor(status) {
    super("source");
    this.status = status;
  }
}
export async function relay(env, slot, url, query, header, accept) {
  if (!env[slot]) throw new Up(501);
  const r = await fetch(url + (query ? "?" + new URLSearchParams(query) : ""), { headers: { [header]: env[slot], "user-agent": "Kairo", ...(accept && { accept }) }, redirect: "manual", signal: AbortSignal.timeout(20000) });
  if (!r.ok) console.log("source", slot, r.status);
  if (r.status === 401 || (r.status === 403 && slot === "APEX_KEY")) throw new Up(503);
  if (r.status === 400 && slot === "STEAM_KEY") throw new Up(403);
  if (!r.ok) throw new Up([403, 404, 429].includes(r.status) ? r.status : 502);
  const j = await r.json();
  if (typeof j?.Error === "string") throw new Up(404);
  return j;
}
const STEAM = "https://api.steampowered.com/";
const NAME = /^[^\p{C}]{1,64}$/u;

const TRACKER = "https://api.rivalstracker.com/api/";
async function tracker(path, body) {
  const r = await fetch(TRACKER + path, { method: body ? "POST" : "GET", body: body && JSON.stringify(body), headers: { "content-type": "application/json", "user-agent": "Kairo" }, redirect: "manual", signal: AbortSignal.timeout(20000) });
  if (!r.ok) throw new Up([404, 429].includes(r.status) ? r.status : 502);
  return r.json();
}
const RANKS = ["Bronze", "Argent", "Or", "Platine", "Diamant", "Grand maître", "Céleste"];
export const rank = (n) => (!n || n < 1 ? "" : n <= 21 ? `${RANKS[Math.floor((n - 1) / 3)]} ${["III", "II", "I"][(n - 1) % 3]}` : n === 22 ? "Éternité" : "One Above All");
export function rivalsView(v) {
  const info = v.player?.info;
  if (!info) throw new Up(404);
  const see = v.visibility || {};
  const heroes = (x) => (see.career_stats === false ? [] : Object.entries(x || {}).map(([hero_id, h]) => ({ hero_id: +hero_id, matches: h.matches, wins: h.win, kills: h.kills, deaths: h.deaths, assists: h.assists, mvp: h.mvp })));
  const [ranked, quick] = [heroes(v.heroes_ranked), heroes(v.heroes_unranked)];
  const seasons = Object.keys(info).filter((k) => /^rank_game_1001\d{3}$/.test(k)).sort();
  let now = info[seasons.at(-1)];
  if (typeof now === "string") now = parse(now);
  const s = see.overview === false ? {} : v.stats || {};
  const side = (k, list) => ({ total_matches: s[k + "_matches"] || 0, total_wins: s[k + "_matches_wins"] || 0, ...s[k], total_mvp: s[k] ? list.reduce((n, h) => n + (h.mvp || 0), 0) : 0 });
  return {
    isPrivate: see.overview === false,
    player: { name: info.name, level: +info.level || 0, rank: { rank: see.overview === false ? "" : rank(now?.rank_game?.level) } },
    overall_stats: { ranked: side("ranked", ranked), unranked: side("unranked", quick) },
    heroes_ranked: ranked,
    heroes_unranked: quick,
    match_history: see.match_history === false ? [] : (v.match_history || []).map((m) => ({ match_time_stamp: m.match_time_stamp, game_mode_id: m.game_mode_id, match_duration: m.match_play_duration, player_performance: { hero_id: m.match_player?.player_hero?.hero_id, kills: m.match_player?.k, deaths: m.match_player?.d, assists: m.match_player?.a, is_win: m.match_player?.is_win === 1 } })),
  };
}
async function rivals(name) {
  let uid = /^\d{6,12}$/.test(name) && name;
  if (!uid) {
    const found = await tracker("find-player", { name });
    const same = (Array.isArray(found) ? found : []).filter((p) => p.name?.toLowerCase() === name.toLowerCase());
    uid = (same.find((p) => p.name === name) || same[0])?.aid;
  }
  if (!/^\d+$/.test(uid || "")) throw new Up(404);
  return rivalsView(await tracker("player/" + uid));
}

const goals = (s) => s && { d: s.dragon_kill || 0, t: s.tower_kill || 0, b: s.baron_kill || 0 };
async function player(region, game_name, tag_line, full) {
  const who = { region, game_name, tag_line, lang: "fr_FR" };
  const s = "data.summoner.";
  const base = [s + "{game_name,tagline,level,profile_image_url,updated_at}", s + "ladder_rank.{rank,total}", s + "league_stats[].{game_type,is_hot_streak,lose,win}", s + "league_stats[]." + TIER, s + "most_champions.champion_stats[].{assist,champion_name,death,id,kill,play,win}"];
  if (!full) return (await op("lol_get_summoner_profile", { ...who, desired_output_fields: base })).data.summoner;
  const [a, b] = await Promise.all([
    op("lol_get_summoner_profile", { ...who, desired_output_fields: [...base, s + "previous_seasons[].season_id", s + "previous_seasons[]." + TIER] }),
    op("lol_list_summoner_matches", { ...who, limit: 20, desired_output_fields: ["data.game_history"] }).catch(() => null),
  ]);
  const games = (b?.data?.game_history || []).map((g) => {
    const me = g.participants?.[0];
    const t = (k) => g.teams?.find((x) => (x.key === me?.team_key) === k)?.game_stat;
    const st = me?.stats || {};
    return me && {
      at: g.created_at, type: g.game_type, sec: g.game_length_second, champ: me.champion_id, role: me.position, items: me.items, rune: me.rune, spells: me.spells,
      multi: st.largest_multi_kill || 0, spree: st.largest_killing_spree || 0, taken: st.total_damage_taken || 0, wards: st.ward_place || 0, teamGold: t(true)?.gold_earned,
      line: (st.op_score_timeline || []).map((x) => x.score), us: goals(t(true)), them: goals(t(false)),
      k: st.kill, d: st.death, a: st.assist, cs: (st.minion_kill || 0) + (st.neutral_minion_kill || 0), gold: st.gold_earned, dmg: st.total_damage_dealt_to_champions, lvl: st.champion_level, res: st.result, score: st.op_score, place: st.op_score_rank, team: t(true)?.champion_kill,
    };
  }).filter(Boolean);
  return { ...a.data.summoner, games };
}

const API = {
  meta: [1800, async () => (await op("lol_list_lane_meta_champions", { position: "all", desired_output_fields: ROLES.map((r) => `data.positions.${r}[].{ban_rate,champion,kda,pick_rate,play,rank,rank_prev,rank_prev_patch,role_rate,tier,win}`) })).data.positions],
  champion: [1800, async (q) => {
    const f = ["boots", "core_items", "starter_items", "summoner_spells"].map((k) => `data.${k}.${PICK}`).concat(["fourth_items", "fifth_items", "sixth_items"].map((k) => `data.${k}[].${PICK}`));
    return (await op("lol_get_champion_analysis", {
      game_mode: one(q, "mode", ["ranked", "aram"], "ranked"), champion: word(q, "name", CHAMP), position: one(q, "role", ROLES, "mid"), tier: one(q, "rank", ["all", "emerald_plus", "diamond_plus", "master_plus"], "emerald_plus"),
      desired_output_fields: [...f, "data.runes.{pick_rate,play,primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],win}", "data.skills.{order[],pick_rate,play,win}", "data.skill_masteries.{ids[],pick_rate,play,win}", "data.strong_counters[].{champion_id,play,win_rate}", "data.weak_counters[].{champion_id,play,win_rate}", "data.summary.average_stats.{ban_rate,kda,pick_rate,play,rank,tier,win_rate}", "data.summary.positions[].name", "data.summary.positions[].stats.{role_rate,win_rate}", "data.summary.positions[].counters[].{champion_id,play,win}"],
    })).data;
  }],
  duos: [3600, async (q) => (await op("lol_get_champion_synergies", { champion: word(q, "name", CHAMP), my_position: one(q, "role", ROLES, "mid"), synergy_position: one(q, "with", ROLES, "jungle"), desired_output_fields: ["data.synergies[].{play,score_rank,synergy_champion_id,win_rate}"] })).data.synergies],
  leaders: [1800, async (q) => (await op("lol_list_champion_leaderboard", { region: one(q, "region", REGIONS, "euw"), champion: word(q, "name", CHAMP), desired_output_fields: ["leaderboard[].rank", "leaderboard[].most_champion_stat.{assist,death,kill,play,win}", "leaderboard[].summoner.{game_name,level,profile_image_url,tagline}", "leaderboard[].summoner.league_stats[].game_type", "leaderboard[].summoner.league_stats[]." + TIER] })).leaderboard],
  player: [120, (q) => player(one(q, "region", REGIONS, "euw"), word(q, "name", /^.{2,24}$/u), word(q, "tag", /^[\p{L}\p{N} ]{2,8}$/u), q.get("court") !== "1")],
  esport: [900, async () => {
    const [next, past] = await Promise.all([op("lol_esports_list_schedules", { mode: "schedule" }), op("lol_esports_list_schedules", { mode: "result", limit: 30 })]);
    return { next, past };
  }],
  league: [3600, (q) => op("lol_esports_list_team_standings", { short_name: one(q, "name", LEAGUES, "lec") })],
  "stats-cs2": [600, (q, env) => {
    const steamid = word(q, "id", /^7656\d{13}$/);
    return one(q, "part", ["joueur", "heures"], "joueur") === "heures"
      ? relay(env, "STEAM_KEY", STEAM + "IPlayerService/GetOwnedGames/v1/", { steamid, include_played_free_games: 1 }, "x-webapi-key")
      : relay(env, "STEAM_KEY", STEAM + "ISteamUserStats/GetUserStatsForGame/v2/", { appid: 730, steamid }, "x-webapi-key");
  }],
  "stats-fortnite": [600, (q, env) => relay(env, "FORTNITE_KEY", "https://fortnite-api.com/v2/stats/br/v2", { name: word(q, "name", NAME), accountType: one(q, "plat", ["epic", "psn", "xbl"], "epic"), timeWindow: one(q, "span", ["lifetime", "season"], "lifetime") }, "authorization")],
  "stats-apex": [600, (q, env) => relay(env, "APEX_KEY", "https://api.apexlegendsstatus.com/bridge", { player: word(q, "name", NAME), platform: one(q, "plat", ["PC", "PS4", "X1"], "PC") }, "authorization")],
  "stats-pubg": [1800, (q, env) => {
    const [name, plat] = [word(q, "name", PUBG_NAME), one(q, "plat", PLATS, "steam")];
    const head = { ...env, PUBG_KEY: env.PUBG_KEY && "Bearer " + env.PUBG_KEY.trim() };
    return pubg((url, query) => relay(head, "PUBG_KEY", url, query, "authorization", "application/vnd.api+json"), name, plat);
  }],
  "stats-rivals": [600, (q) => rivals(word(q, "name", NAME))],
  pros: [1800, async (q, env, url) => {
    const list = await (await env.ASSETS.fetch(new URL("/data/pros.json", url))).json();
    const rows = await Promise.all(list.map((p) => player(p.region, p.jeu, p.tag, false).then((s) => ({ ...p, solo: s.league_stats?.find((l) => l.game_type === "SOLORANKED"), champs: (s.most_champions?.champion_stats || []).slice(0, 3).map((c) => c.id) })).catch(() => null)));
    return rows.filter((r) => r?.solo?.tier_info?.tier);
  }],
};

export default {
  async fetch(req, env, ctx) {
    const url = new URL(req.url);
    const own = mesure(req, env, ctx);
    if (own) return own;
    const hit = API[url.pathname.replace("/api/", "")];
    if (!url.pathname.startsWith("/api/")) return env.ASSETS.fetch(req);
    if (!hit || req.method !== "GET") return Response.json({ erreur: "inconnu" }, { status: 404 });
    url.searchParams.sort();
    const key = new Request(url.toString());
    const old = await caches.default.match(key);
    if (old) return old;
    if (url.pathname.startsWith("/api/stats-") && env.LIMIT && !(await env.LIMIT.limit({ key: req.headers.get("cf-connecting-ip") || "" })).success) return Response.json({ erreur: "Trop de demandes" }, { status: 429 });
    const name = url.pathname.slice(5);
    try {
      const data = await hit[1](url.searchParams, env, url);
      count(env, ctx, [["source", name]]);
      const r = Response.json(data, { headers: { "cache-control": `public, max-age=${hit[0]}` } });
      ctx.waitUntil(caches.default.put(key, r.clone()));
      return r;
    } catch (e) {
      const bad = e instanceof Bad;
      if (!bad && ![403, 404].includes(e.status)) count(env, ctx, [["erreur", name]]);
      if (e instanceof Up) return Response.json({ erreur: "Donnée introuvable" }, { status: e.status });
      return Response.json({ erreur: bad ? "Demande invalide" : "Donnée introuvable" }, { status: bad ? 400 : 502 });
    }
  },
};
