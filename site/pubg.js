const HOST = "https://api.pubg.com/shards/";
export const PLATS = ["steam", "psn", "xbox"];
export const NAME = /^[\p{L}\p{N}_. -]{3,32}$/u;
const ID = /^[\w.-]{1,90}$/;
const DAY = 43200000;
const MATCHES = 12;
const seasons = {};

export function modes(all, ranked) {
  const keep = ranked
    ? ["currentTier", "currentRankPoint"]
    : ["roundsPlayed", "wins", "top10s", "kills", "damageDealt", "headshotKills", "longestKill", "roundMostKills"];
  return Object.fromEntries(Object.entries(all || {}).map(([mode, s]) => [mode, Object.fromEntries(keep.map((k) => [k, s?.[k]]))]));
}

export async function pubg(ask, name, plat) {
  const shard = HOST + plat;
  const me = (await ask(shard + "/players", { "filter[playerNames]": name }))?.data?.[0];
  if (!ID.test(me?.id || "")) throw new Error("joueur");
  let season = seasons[plat];
  if (!season || Date.now() - season.at > DAY) {
    const id = (await ask(shard + "/seasons"))?.data?.find((s) => s.attributes?.isCurrentSeason)?.id;
    if (!ID.test(id || "")) throw new Error("saison");
    season = seasons[plat] = { id, at: Date.now() };
  }
  const base = `${shard}/players/${me.id}/seasons/`;
  const [now, life, ranked] = await Promise.all([ask(base + season.id), ask(base + "lifetime"), ask(`${base}${season.id}/ranked`).catch(() => null)]);
  return {
    id: me.id,
    name: me.attributes?.name || name,
    season: modes(now?.data?.attributes?.gameModeStats),
    life: modes(life?.data?.attributes?.gameModeStats),
    ranked: modes(ranked?.data?.attributes?.rankedGameModeStats, true),
    matches: (me.relationships?.matches?.data || []).map((m) => m.id).filter((m) => ID.test(m)).slice(0, MATCHES),
  };
}
