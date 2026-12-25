use crate::lang::Tr;
use crate::history::{games_csv, parse_tft_games, tft_queue, tft_summary, tft_top, Game, TftGame};
use crate::lol::*;
use crate::opgg::RANK_FILTERS;
use crate::page_builds::fav_champs;
use crate::page_profile::copy_text;
use crate::store::{self, save_settings, settings, Settings};
use crate::text::*;
use crate::tft_api::*;
use crate::update;
use crate::valo_api::seen_players;
use crate::{good, ms, on_ui, opt, spawn, ss, stat, with_app, App};
use crate::{AvatarItem, AvatarSection, GameCard, KeyLine, Opt, Perf, OverlaysData, PickerData, RankRow, SearchOpt, SetRow, SettingsData, TftDeckV, TftDecksData, TftProfileData, TftRow, TftTraitV, TftUnitV};
use serde_json::Value;
use slint::{Color, ComponentHandle};
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
pub struct SearchState {
    pub q: String,
    pub sel: usize,
    pub focused: bool,
    pub keys: Vec<String>,
}

#[derive(Default)]
pub struct SettingsState {
    pub sub: String,
    pub riot: String,
    pub checked: bool,
    pub armed: String,
    pub migrated: bool,
}

#[derive(Default)]
pub struct TftState {
    pub data: Option<Arc<TftData>>,
    pub decks: Option<TftDecks>,
    pub held: Vec<String>,
    pub err: String,
    pub sum: Summoner,
    pub rank: Option<Queue>,
    pub games: Option<Vec<TftGame>>,
    pub more: String,
    pub ready: bool,
}

#[derive(Default)]
pub struct PickerState {
    pub platform: String,
    pub q: String,
    pub choice: String,
}

pub fn avatar() -> String {
    let v = store::get("rw-avatar").unwrap_or_default();
    match v.strip_prefix("http://ethone.localhost/") {
        Some(p) => format!("https://ethone.dev/avatars/library/{p}"),
        None => v,
    }
}

pub fn avatar_or(fallback: &str) -> String {
    let a = avatar();
    if a.is_empty() {
        fallback.to_string()
    } else {
        a
    }
}

pub fn render_games(a: &App) {
    let list = [
        ("lol", "League of Legends", tr!("Profil et builds", "Profile and builds")),
        ("valo", "VALORANT", tr!("Rangs et agents", "Ranks and agents")),
        ("tft", "Teamfight Tactics", tr!("Decks et objets", "Comps and items")),
        ("deadlock", "Deadlock", tr!("Héros et objets", "Heroes and items")),
        ("rivals", "Marvel Rivals", tr!("Tier list officielle", "Official tier list")),
        ("apex", "Apex Legends", tr!("Légendes, armes", "Legends, weapons")),
        ("cs2", "Counter-Strike 2", tr!("Skins et caisses", "Skins and cases")),
        ("fortnite", "Fortnite", tr!("Boutique, carte", "Shop, map")),
        ("dota", "Dota 2", tr!("Héros et joueurs", "Heroes and players")),
        ("rocket", "Rocket League", tr!("Parties en direct", "Live games")),
        ("tetrio", "TETR.IO", tr!("Rang et records", "Rank and records")),
        ("echecs", tr!("Échecs", "Chess"), tr!("Chess.com et Lichess", "Chess.com and Lichess")),
    ];
    let d = a.data();
    d.set_games(ms(list.iter().map(|(k, n, s)| GameCard { key: ss(k), name: ss(n), sub: ss(s), art: ss(format!("cover:{k}")), on: a.game == *k }).collect::<Vec<_>>()));
    d.set_lol_mark(ss(if crate::net::game_icon("lol").is_some() { "local:lol" } else { "" }));
    d.set_tft_mark(ss(if crate::net::game_icon("tft").is_some() { "local:tft" } else { "" }));
}

pub fn rerender_current(a: &mut App) {
    if (a.page() == "profil" || a.page() == "accueil") && a.profile.ready {
        crate::page_profile::render(a, true);
    }
}

fn run_search(a: &mut App) {
    let t = fold(a.search.q.trim());
    let q = a.search.q.trim().to_string();
    let mut opts: Vec<SearchOpt> = vec![];
    let mut keys: Vec<String> = vec![];
    if a.game == "valo" {
        let all = if a.search.focused { seen_players() } else { vec![] };
        let score = |n: &str| if fold(n).starts_with(&t) { 0 } else if fold(n).contains(&t) { 1 } else { 2 };
        let mut list: Vec<_> = all.into_iter().filter(|p| t.is_empty() || fold(&format!("{}#{}", p.name, p.tag)).contains(&t)).collect();
        if !t.is_empty() {
            list.sort_by_key(|p| score(&p.name));
        }
        if let Some(d) = a.valo.d.as_ref().filter(|_| !t.is_empty()) {
            let agents = d.agents.iter().map(|(k, x)| (format!("go:v-agent/{k}"), &x.name, tr!("Fiche de l'agent", "Agent page"), &x.icon));
            let maps = d.places.iter().map(|(k, x)| (format!("go:v-carte/{k}"), &x.name, tr!("Carte", "Map"), &x.icon));
            let mut found: Vec<_> = agents.chain(maps).filter(|x| fold(x.1).contains(&t)).collect();
            found.sort_by(|x, y| score(x.1).cmp(&score(y.1)).then(x.1.cmp(y.1)));
            for (k, name, sub, icon) in found.into_iter().take(4) {
                keys.push(k);
                opts.push(SearchOpt { label: ss(name), sub: ss(sub), icon: ss(icon), ..Default::default() });
            }
        }
        if crate::onboard::valid(&q) && !q.contains('/') {
            keys.push(format!("go:v-profil/gg:{}", q.trim()));
            opts.push(SearchOpt { label: ss(&q), sub: ss(tr!("Chercher ce joueur", "Look up this player")), letter: ss(q.chars().next().map(String::from).unwrap_or_default()), ..Default::default() });
        }
        for p in list.iter().take(8) {
            keys.push(format!("go:v-profil/{}", p.puuid));
            opts.push(SearchOpt { label: ss(&p.name), tag: ss(&p.tag), sub: ss(tf!("Croisé {}", "Met {}", ago(p.t))), letter: ss(p.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()), ..Default::default() });
        }
        a.data().set_search_empty(ss(if opts.is_empty() && a.search.focused {
            if t.is_empty() {
                tr!("Les joueurs de tes parties apparaîtront ici. Pour un autre joueur, écris Nom#TAG.", "Players from your games will show up here. For another player, type Name#TAG.")
            } else {
                tr!("Aucun agent, aucune carte ni joueur croisé avec ce nom. Pour un joueur, écris Nom#TAG.", "No agent, map or met player with this name. For a player, type Name#TAG.")
            }
        } else {
            ""
        }));
    } else {
        if q.contains('#') {
            keys.push(format!("lookup:{q}"));
            opts.push(SearchOpt { label: ss(&q), sub: ss(tr!("Chercher ce joueur", "Look up this player")), letter: ss(q.chars().next().map(String::from).unwrap_or_default()), ..Default::default() });
        }
        if let Some(d) = a.d.clone() {
            if !t.is_empty() {
                for (id, c) in d.champs.iter().filter(|(_, c)| fold(&c.name).contains(&t)).take(6) {
                    keys.push(format!("go:champion/{id}"));
                    opts.push(SearchOpt { label: ss(&c.name), sub: ss(tr!("Build méta du champion", "Champion meta build")), icon: ss(img_champ(&d, *id)), ..Default::default() });
                }
            } else {
                for id in fav_champs().into_iter().filter(|id| d.champs.contains_key(id)).take(5) {
                    keys.push(format!("go:champion/{id}"));
                    opts.push(SearchOpt { label: ss(&d.champs[&id].name), sub: ss(tr!("Favori", "Favorite")), icon: ss(img_champ(&d, id)), ..Default::default() });
                }
            }
        }
        let pinned: Vec<Value> = store::load("rw-pinned").unwrap_or_default();
        for p in pinned.iter().filter(|p| t.is_empty() || fold(p["name"].as_str().unwrap_or_default()).contains(&t)).take(6) {
            let name = p["name"].as_str().unwrap_or_default();
            keys.push(format!("go:profil/{}", p["puuid"].as_str().unwrap_or_default()));
            opts.push(SearchOpt { label: ss(name), sub: ss(tr!("Joueur épinglé", "Pinned player")), letter: ss(name.chars().next().map(String::from).unwrap_or_default()), ..Default::default() });
        }
        let recent: Vec<Value> = store::load("rw-recent").unwrap_or_default();
        for p in recent.iter().filter(|p| pinned.iter().all(|x| x["puuid"] != p["puuid"])).filter(|p| t.is_empty() || fold(p["name"].as_str().unwrap_or_default()).contains(&t)).take(4) {
            let name = p["name"].as_str().unwrap_or_default();
            keys.push(format!("go:profil/{}", p["puuid"].as_str().unwrap_or_default()));
            opts.push(SearchOpt { label: ss(name), sub: ss(tr!("Joueur récent", "Recent player")), letter: ss(name.chars().next().map(String::from).unwrap_or_default()), ..Default::default() });
        }
        a.data().set_search_empty(ss(if a.search.focused && !t.is_empty() && opts.is_empty() { tr!("Aucun champion trouvé. Pour un joueur, écris Nom#TAG.", "No champion found. For a player, type Name#TAG.") } else { "" }));
    }
    let sel = a.search.sel.min(opts.len().saturating_sub(1));
    a.search.sel = sel;
    for (i, o) in opts.iter_mut().enumerate() {
        o.on = i == sel;
        o.key = ss(format!("search-pick:{i}"));
    }
    a.search.keys = keys;
    let d = a.data();
    let open = a.search.focused && (!opts.is_empty() || !d.get_search_empty().is_empty());
    d.set_search_opts(ms(opts));
    d.set_search_open(open);
}

fn search_pick(a: &mut App, i: usize) {
    let Some(k) = a.search.keys.get(i).cloned() else { return };
    a.search.q.clear();
    a.search.sel = 0;
    a.search.focused = false;
    a.data().set_search_text(ss(""));
    a.data().set_search_open(false);
    if let Some(name) = k.strip_prefix("lookup:") {
        let name = name.to_string();
        spawn(async move {
            let r = find_player(&name).await;
            on_ui(move |a| match r {
                Ok(puuid) => {
                    let mut recent: Vec<Value> = store::load("rw-recent").unwrap_or_default();
                    recent.retain(|p| p["puuid"] != puuid.as_str());
                    recent.insert(0, serde_json::json!({"puuid": puuid, "name": name}));
                    recent.truncate(8);
                    store::save("rw-recent", &recent);
                    a.go(&format!("profil/{puuid}"));
                }
                Err(_) => a.toast(tf!("Joueur introuvable : {name}", "Player not found: {name}")),
            });
        });
    } else if let Some(r) = k.strip_prefix("go:") {
        a.go(r);
    }
}

fn demo_player(i: usize, name: &str, champ: i64) -> crate::ov_extra::Pl {
    let g = |k: usize| -> Game {
        serde_json::from_value(serde_json::json!({"gameId": 100 * [0, 1, 2, 2, 4, 5, 5, 7, 8, 8][i] + k, "gameDuration": 1800, "mapId": 11, "participants": [{"championId": if (k + i) % 3 == 0 { champ } else { 1 }, "stats": {"win": (k * 7 + i * 3) % 5 < 3 - i % 2, "kills": 4 + (k + i) % 7, "deaths": 3 + (k * i) % 5, "assists": 5 + (k + 2 * i) % 6, "totalMinionsKilled": 150 + 9 * ((i * 5 + k) % 9), "goldEarned": 11000 + 300 * i, "totalDamageDealtToChampions": 15000 + 1300 * i, "visionScore": 18 + 2 * i}}]})).unwrap_or_default()
    };
    let (tier, division) = [("EMERALD", "II"), ("PLATINUM", "I"), ("DIAMOND", "IV"), ("EMERALD", "IV"), ("GOLD", "I")][i % 5];
    crate::ov_extra::Pl {
        puuid: i.to_string(),
        name: name.into(),
        champ,
        ally: i < 5,
        me: i == 2,
        pos: ["top", "jungle", "middle", "bottom", "utility"][i % 5].into(),
        info: Some(crate::page_builds::PlayerInfo {
            name: name.into(),
            q: Some(crate::lol::Queue { queue_type: "RANKED_SOLO_5x5".into(), tier: tier.into(), division: division.into(), league_points: 12 + 7 * i as i64, wins: 48 + 3 * i as i64, losses: 52 - 2 * i as i64 }),
            games: (0..20).map(g).collect(),
            mastered: Some([(champ, 23_000 * (i as i64 + 1)), (1, 5000)].into()),
        }),
        done: true,
    }
}

fn demo_live() -> serde_json::Value {
    let p = |id: &str, team: &str, champ: &str, pos: &str, k: [i64; 5], items: &[i64], dead: f64| serde_json::json!({"runes": {"keystone": {"id": 8010}, "primaryRuneTree": {"id": 8000}, "secondaryRuneTree": {"id": 8400}}, "summonerSpells": {"summonerSpellOne": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerFlash_DisplayName"}, "summonerSpellTwo": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerDot_DisplayName"}}, "riotId": id, "riotIdGameName": id.split('#').next(), "team": team, "championName": champ, "position": pos, "level": k[4], "isDead": dead > 0.0, "respawnTimer": dead, "items": items.iter().map(|i| serde_json::json!({"itemID": i, "count": 1})).collect::<Vec<_>>(), "scores": {"kills": k[0], "deaths": k[1], "assists": k[2], "creepScore": k[3], "wardScore": 14.0}});
    serde_json::json!({
        "gameData": {"gameTime": 1185.0, "mapNumber": 11, "gameMode": "CLASSIC"},
        "events": {"Events": [{"EventName": "DragonKill", "EventTime": 330.0, "KillerName": "me", "DragonType": "Fire"}, {"EventName": "DragonKill", "EventTime": 612.0, "KillerName": "x", "DragonType": "Air"}, {"EventName": "DragonKill", "EventTime": 912.0, "KillerName": "a", "DragonType": "Water"}, {"EventName": "InhibKilled", "EventTime": 1077.0, "InhibKilled": "Barracks_T2_C1"}]},
        "activePlayer": {"riotId": "me#1", "level": 13, "currentGold": 1240.0, "abilities": {"Q": {"abilityLevel": 5}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 4}, "R": {"abilityLevel": 2}}},
        "allPlayers": [p("me#1", "ORDER", "Ahri", "MIDDLE", [6, 2, 5, 158, 13], &[3118, 3020, 1052], 0.0), p("a#1", "ORDER", "Jinx", "BOTTOM", [11, 3, 4, 170, 12], &[], 0.0), p("x#1", "CHAOS", "Yasuo", "MIDDLE", [4, 5, 2, 149, 12], &[3006, 3153], 24.0), p("y#1", "CHAOS", "Thresh", "UTILITY", [6, 4, 9, 22, 10], &[], 11.0)]
    })
}

struct OvDef {
    key: &'static str,
    label: Tr,
    help: Tr,
    set: &'static str,
    locked: bool,
}

const fn ov(key: &'static str, label: Tr, help: Tr, set: &'static str, locked: bool) -> OvDef {
    OvDef { key, label, help, set, locked }
}

const OVERLAYS: [(Tr, &[OvDef]); 6] = [
    (Tr("Sélection des champions", "Champion select"), &[
        ov("runes", Tr("Runes et build", "Runes and build"), Tr("Les runes, sorts, compétences et objets de ton champion, à côté du client. Espace ou la croix pour le cacher.", "Your champion's runes, spells, abilities and items, next to the client. Space or the cross hides it."), "ovRunes", false),
        ov("draft", Tr("Conseil de draft", "Draft advice"), Tr("Les champions qui vont le mieux avec ton équipe et contre l'autre. Espace ou la croix pour le cacher.", "The champions that fit best with your team and against the other. Space or the cross hides it."), "ovDraft", false),
    ]),
    (Tr("Écran de chargement", "Loading screen"), &[ov("loading", Tr("Analyse au chargement", "Loading screen scouting"), Tr("Les 10 joueurs : nom, rang et tes stats choisies.", "All 10 players: name, rank and the stats you chose."), "ovLoading", true)]),
    (Tr("En jeu", "In game"), &[
        ov("top", Tr("Objectifs", "Objectives"), Tr("Dragon, larves, Héraut, Nashor, dragons pris et ennemis morts.", "Dragon, grubs, Herald, Baron, dragons taken and dead enemies."), "ovTimers", false),
        ov("perf", Tr("Performances", "Performance"), Tr("Tes stats en direct, comparées à ton adversaire ou à ta moyenne.", "Your live stats, compared with your opponent or your average."), "ovBench", false),
        ov("buy", Tr("Ordre d'achat", "Build order"), Tr("L'objet suivant de ton build et l'or qu'il te manque. Coupé de base.", "The next item in your build and the gold you still need. Off by default."), "ovItem", false),
        ov("skill", Tr("Prochain sort", "Next ability"), Tr("La case à monter, selon le build de ton champion.", "The slot to level up, based on your champion's build."), "ovSkill", true),
        ov("map", Tr("Timers de la minicarte", "Minimap timers"), Tr("Le retour de chaque inhibiteur, à sa place.", "When each inhibitor respawns, right on its spot."), "ovMinimap", true),
        ov("goal", Tr("Ton objectif", "Your goal"), Tr("L'objectif choisi sur l'accueil, et où tu en es. Sans objectif, rien ne s'affiche.", "The goal you picked on the home page, and where you stand. Without a goal, nothing shows."), "ovTarget", false),
        ov("duel", Tr("Carnet de duel", "Matchup notebook"), Tr("Ta note et ton bilan contre le champion en face. Seulement tes données.", "Your note and your record against the champion you face. Only your own data."), "ovDuel", false),
        ov("scout", Tr("Analyse d'un joueur", "Player scouting"), Tr("La fiche de ton adversaire de lane. Une touche l'ouvre et la ferme.", "Your lane opponent's card. One key opens and closes it."), "ovScout", true),
        ov("jungle", Tr("Trajet de jungle", "Jungle path"), Tr("Ton premier tour, camp par camp, si tu joues jungle.", "Your first clear, camp by camp, if you play jungle."), "ovJungle", false),
    ]),
    (Tr("Quand Tab est enfoncée", "While Tab is held"), &[
        ov("gold", Tr("Or du tableau des scores", "Scoreboard gold"), Tr("L'écart d'or entre chaque joueur et son adversaire : flèche verte pour nous, rouge pour eux.", "The gold gap between each player and their opponent: green arrow for us, red for them."), "ovWorth", true),
        ov("tab", Tr("Cartes des joueurs", "Player cards"), Tr("Le rang et deux stats, à côté de chaque ligne.", "The rank and two stats, next to each row."), "ovTab", true),
    ]),
    (Tr("ARAM du chaos", "ARAM: Mayhem"), &[
        ov("aram", Tr("Tier des augments", "Augment tiers"), Tr("La lettre S, A ou B en bas de chaque carte, selon ton champion.", "The letter S, A or B at the bottom of each card, based on your champion."), "ovAram", false),
        ov("relics", Tr("Soins de l'ARAM", "ARAM health packs"), Tr("Le temps avant le retour de chaque soin, sur la minicarte.", "Time until each health pack respawns, on the minimap."), "ovRelics", true),
    ]),
    (Tr("VALORANT", "VALORANT"), &[ov("valo", Tr("Joueurs de la partie", "Players in the game"), Tr("Ton équipe pendant la sélection, puis les 10 joueurs avec Tab. Attrape sa barre du haut pour le déplacer.", "Your team during agent select, then all 10 players with Tab. Grab its top bar to move it."), "ovValo", false)]),
];

fn ov_rows(sel: &str, s: &Settings) -> Vec<crate::OvRow> {
    use crate::ov_extra::{LOAD_MAX, LOAD_STATS};
    use crate::overlay::PERF_STATS;
    let seg = |label: &str, opts: Vec<Opt>| crate::OvRow { kind: 0, label: ss(label), opts: ms(opts), ..Default::default() };
    let two = |label: &str, key: &str, off: &str, on: &str, v: bool| seg(label, vec![opt(format!("ovset:{key}:0"), off, !v), opt(format!("ovset:{key}:1"), on, v)]);
    let sw = |label: &str, help: &str, key: &str, on: bool| crate::OvRow { kind: 1, label: ss(label), help: ss(help), key: ss(format!("ov:{key}")), on, ..Default::default() };
    let slide = |label: &str, key: &str, v: i64, low: f32, high: f32| crate::OvRow { kind: 2, label: ss(label), key: ss(key), value: v as f32, low, high, ..Default::default() };
    let hot = |label: &str, help: &str, key: &str, text: &str| crate::OvRow { kind: 3, label: ss(label), help: ss(help), key: ss(format!("ovkey:{key}")), text: ss(text.replace("Maj", tr!("Maj", "Shift"))), ..Default::default() };
    let picks = |all: &[(&str, Tr)], on: &[String], key: &str| {
        let of = |k: &str| all.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default();
        let row = |k: &str, l: &str, on: bool| crate::OvRow { kind: 4, label: ss(l), key: ss(format!("{key}:{k}")), on, ..Default::default() };
        on.iter().map(|k| row(k, &of(k), true)).chain(all.iter().filter(|x| !on.iter().any(|k| k == x.0)).map(|x| row(x.0, &x.1, false))).collect::<Vec<_>>()
    };
    let size = || slide(tr!("Taille", "Size"), &format!("ovsize:{sel}"), s.ov_size.get(sel).copied().unwrap_or(100), 70.0, 160.0);
    let when = || {
        let now = s.ov_show.get(sel).map(String::as_str).unwrap_or("always");
        let mut v = vec![seg(tr!("Quand il s'affiche", "When it shows"), [("always", tr!("Toujours", "Always")), ("tab", tr!("Avec Tab", "With Tab")), ("key", tr!("Avec une touche", "With a key"))].iter().map(|(k, l)| opt(format!("ovshow:{sel}:{k}"), l, now == *k)).collect())];
        if now == "key" {
            v.push(hot(tr!("Touche à garder appuyée", "Key to hold"), tr!("La même pour tous les blocs réglés ainsi.", "The same for every block set this way."), "show", &s.ov_show_key));
        }
        v
    };
    let hide = || {
        let help = if crate::overlay::HIDDEN.load(std::sync::atomic::Ordering::SeqCst) { tr!("Cachés en ce moment. Refais la touche en jeu pour les remettre.", "Hidden right now. Press the key again in game to bring them back.") } else { tr!("Une fois pour cacher, une fois pour remettre.", "Once to hide, once to bring back.") };
        hot(tr!("Tout masquer avec une touche", "Hide everything with a key"), help, "hide", &s.ov_hide_key)
    };
    let clock = || sw(tr!("Fond derrière les temps", "Background behind timers"), tr!("Remet le cadre sombre derrière chaque minuteur de la minicarte.", "Puts the dark frame back behind each minimap timer."), "ovClockBack", s.ov_clock_back);
    let only = || sw(tr!("En ARAM, seulement ces overlays", "In ARAM, only these overlays"), tr!("Cache objectifs, performances, ordre d'achat et compétence pendant une ARAM.", "Hides objectives, performance, build order and ability during an ARAM."), "ovAramOnly", s.ov_aram_only);
    let alert = || seg(tr!("Prévenir avant l'objectif", "Warn before the objective"), [30, 60, 90].iter().map(|k| opt(format!("ovalert:{k}"), format!("{k} s"), s.ov_alert_sec == *k)).collect());
    match sel {
        "top" => {
            let mut v = when();
            v.push(two("Timers", "soon", tr!("Tout", "All"), tr!("Bientôt", "Soon"), s.ov_soon));
            v.push(two(tr!("Ordre", "Order"), "next", tr!("Dragon d'abord", "Dragon first"), tr!("Le prochain d'abord", "Next one first"), s.ov_next_first));
            v.push(two(tr!("Équipes", "Teams"), "sides", tr!("Allié / ennemi", "Ally / enemy"), tr!("Bleu / rouge", "Blue / red"), s.ov_real_sides));
            v.push(alert());
            v.push(sw(tr!("Ennemis morts", "Dead enemies"), tr!("Dans combien de temps chaque adversaire mort revient.", "How long until each dead enemy comes back."), "ovDeaths", s.ov_deaths));
            v.push(size());
            v
        }
        "perf" => {
            let mut v = when();
            v.push(seg(tr!("Comparer avec", "Compare with"), vec![opt("ovgoal:lane", tr!("Mon adversaire", "My opponent"), s.ov_goal == "lane"), opt("ovgoal:avg", tr!("Ma moyenne", "My average"), s.ov_goal != "lane")]));
            v.push(two(tr!("Indicateur", "Metric"), "arrows", tr!("Tendance", "Trend"), tr!("Flèche", "Arrow"), s.ov_arrows));
            v.push(sw(tr!("En-tête", "Header"), "", "ovHead", s.ov_head));
            v.push(size());
            v.extend(picks(&PERF_STATS, &s.ov_perf, "ovperf"));
            v
        }
        "buy" | "jungle" | "aram" | "goal" | "duel" => {
            let mut v = when();
            if sel == "buy" {
                v.push(two(tr!("Objets", "Items"), "fixed", tr!("Selon la partie", "Based on the game"), tr!("Build fixe", "Fixed build"), s.ov_fixed));
            }
            if sel == "duel" && !matches!(s.ov_show.get("duel").map(String::as_str), Some("tab" | "key")) {
                v.push(two(tr!("Durée", "Duration"), "long", tr!("5 premières minutes", "First 5 minutes"), tr!("Toute la partie", "Whole game"), s.ov_duel_long));
            }
            if sel == "aram" {
                v.insert(0, sw(tr!("Fond derrière les lettres", "Background behind letters"), tr!("Remet le cadre sombre sous chaque carte.", "Puts the dark frame back under each card."), "ovCardsBack", s.ov_cards_back));
                v.push(only());
                v.push(sw(tr!("Liste des augments à gauche", "Augment list on the left"), tr!("Les meilleurs augments de ton champion, si Kairo ne lit pas les cartes.", "Your champion's best augments, if Kairo can't read the cards."), "ovAramList", s.ov_aram_list));
            }
            v.push(size());
            v
        }
        "relics" => vec![clock(), only()],
        "runes" | "draft" => vec![size()],
        "skill" => vec![seg(tr!("Couleur", "Color"), [("braise", tr!("Braise", "Ember")), ("blanc", tr!("Blanc", "White")), ("jaune", tr!("Jaune", "Yellow"))].iter().map(|(k, l)| opt(format!("ovcolor:{k}"), l, s.ov_skill_color == *k)).collect()), size()],
        "map" => vec![clock(), sw(tr!("Dragon et Nashor aussi", "Dragon and Baron too"), tr!("Leur retour, posé sur leur fosse.", "Their respawn, shown on their pit."), "ovMapEpic", s.ov_map_epic)],
        "scout" => vec![hot(tr!("Raccourci", "Shortcut"), "", "scout", &s.ov_scout_key)],
        "loading" => {
            let mut v = vec![two("Style", "strips", tr!("Grandes cartes", "Large cards"), tr!("Bandeaux", "Strips"), s.ov_strips)];
            v.push(crate::OvRow { kind: 5, label: ss(tr!("Stats affichées", "Stats shown")), help: ss(tf!("{} sur {LOAD_MAX}", "{} of {LOAD_MAX}", s.ov_load_stats.len())), ..Default::default() });
            v.extend(picks(&LOAD_STATS, &s.ov_load_stats, "ovload"));
            v
        }
        "tab" => {
            let mut v = vec![crate::OvRow { kind: 5, label: ss(tr!("Stats affichées", "Stats shown")), help: ss(tr!("Les deux premières de la liste.", "The first two of the list.")), ..Default::default() }];
            v.extend(picks(&LOAD_STATS, &s.ov_load_stats, "ovload"));
            v
        }
        "valo" => vec![
            sw(tr!("Activer les overlays", "Turn on overlays"), tr!("Ctrl Maj O les coupe ou les remet, même en jeu.", "Ctrl Shift O turns them off or back on, even in game."), "ovEnabled", s.ov_enabled),
            hide(),
            slide(tr!("Fond", "Background"), "ovbg", s.ov_bg, 20.0, 100.0),
            size(),
        ],
        "all" => vec![
            sw(tr!("Activer les overlays", "Turn on overlays"), tr!("Ctrl Maj O les coupe ou les remet, même en jeu.", "Ctrl Shift O turns them off or back on, even in game."), "ovEnabled", s.ov_enabled),
            slide(tr!("Fond", "Background"), "ovbg", s.ov_bg, 20.0, 100.0),
            sw(tr!("Magnétisme au déplacement", "Snap when moving"), tr!("Un bloc se colle aux bords et au milieu de l'écran.", "A block snaps to the edges and center of the screen."), "ovSnap", s.ov_snap),
            sw(tr!("Laisser la place au tableau des scores", "Make room for the scoreboard"), tr!("Les blocs disparaissent tant que tu gardes Tab appuyée.", "Blocks disappear as long as you hold Tab."), "ovYield", s.ov_yield),
            hide(),
        ],
        _ => vec![],
    }
}

fn demo_perf(n: usize) -> Vec<slint::SharedString> {
    let wave = [[3.0, 4.0, 3.5, 5.0, 5.5, 6.5], [6.0, 5.0, 5.5, 4.0, 4.5, 3.5], [2.0, 2.5, 4.0, 4.2, 5.8, 6.0]];
    (0..n).map(|i| ss(crate::page_profile::spark(&wave[i % 3], 34.0, 14.0))).collect()
}

pub fn render_overlays(a: &mut App) {
    let mut s = settings();
    let valo = a.page() == "v-overlays";
    let mine = || OVERLAYS.into_iter().filter(|(head, _)| (head.get() == "VALORANT") == valo);
    let known = !a.ov_tab.is_empty() && (a.ov_tab == "all" || mine().any(|(_, list)| list.iter().any(|o| o.key == a.ov_tab)));
    let sel = if known { a.ov_tab.as_str() } else if valo { "valo" } else { "top" }.to_string();
    if valo && a.valo.d.is_none() && a.valo.err.is_empty() {
        crate::page_valo::vdata_ready(a, render_overlays);
    }
    let mut items = vec![];
    for (head, list) in mine() {
        items.push(crate::OvItem { head: true, label: ss(head), ..Default::default() });
        items.extend(list.iter().map(|o| crate::OvItem { head: false, key: ss(o.key), label: ss(o.label), on: *flag(&mut s, o.set).unwrap(), sel: o.key == sel }));
    }
    items.push(crate::OvItem { head: true, ..Default::default() });
    items.push(crate::OvItem { head: false, key: ss("all"), label: ss(tr!("Tous les overlays", "All overlays")), on: true, sel: sel == "all" });
    let def = OVERLAYS.iter().flat_map(|x| x.1).find(|o| o.key == sel);
    let valo_sel = sel == "valo";
    let aram = matches!(sel.as_str(), "aram" | "relics");
    let back = format!("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/content/src/leagueclient/gamemodeassets/{}/img/gameflow-background.jpg", if aram { "aram" } else { "classic_sru" });
    let back = if valo { "https://media.valorant-api.com/maps/7eaecc1b-4337-bbf6-6ab9-04b8f06b3319/splash.png".to_string() } else { back };
    a.data().set_overlays(OverlaysData {
        items: ms(items),
        sel: ss(&sel),
        title: ss(def.map(|o| o.label.get()).unwrap_or(tr!("Tous les overlays", "All overlays"))),
        help: ss(def.map(|o| o.help.get()).unwrap_or(tr!("Ces réglages valent pour chaque bloc.", "These settings apply to every block."))),
        key: ss(def.map(|o| format!("ov:{}", o.set)).unwrap_or_default()),
        on: def.is_some_and(|o| *flag(&mut s, o.set).unwrap()),
        locked: def.is_some_and(|o| o.locked),
        moved: crate::ov_extra::moved(&sel),
        undo: crate::ov_extra::can_undo(),
        back: ss(back),
        rows: ms(ov_rows(&sel, &s)),
    });
    if let Some(o) = def {
        *flag(&mut s, o.set).unwrap() = true;
    }
    let d = a.d.clone();
    let g = a.ui.global::<crate::OvG>();
    crate::overlay::apply_pos(&g);
    g.set_demo(true);
    let tab = matches!(sel.as_str(), "tab" | "gold");
    let mode = match sel.as_str() {
        "loading" => "loading",
        "runes" | "draft" => "select",
        "valo" => "valo",
        _ => "game",
    };
    if valo_sel {
        g.set_valo(crate::page_valo::demo_live(a.valo.d.as_deref()));
        g.set_valo_open(true);
    }
    g.set_mode(ss(mode));
    g.set_tab(tab);
    g.set_tab_cards(s.ov_tab);
    let gap = |v: f64| crate::overlay::gold_mark(v);
    crate::overlay::set_gold(&g, (tab && s.ov_worth).then(|| (vec![gap(-750.0), gap(800.0), gap(1500.0), gap(750.0), gap(-200.0)], 38400.0, 36300.0)));
    let names = [("Brume", 266), ("Kestrel", 64), (tr!("Toi", "You"), 103), ("Novembre", 222), ("Mirage", 412), ("Sable", 122), ("Corvus", 121), ("Azur", 157), ("Pixel", 51), ("Lierre", 89)];
    let list: Vec<_> = names.iter().enumerate().map(|(i, (n, c))| demo_player(i, n, *c)).collect();
    crate::overlay::fill_players(&g, d.as_deref(), &list);
    let mut frame = crate::overlay::Frame::default();
    let live = demo_live();
    if mode == "game" && !tab {
        let skills = crate::overlay::Skills { key: String::new(), order: vec![1, 3, 2, 1, 1, 4, 1, 3, 1, 3, 4, 3, 2], items: vec![3118, 3020, 4645, 3089, 3157], pool: vec![3165, 3135, 3102], ..Default::default() };
        let cfg = Settings { ov_enabled: true, ov_timers: s.ov_timers && !aram, ov_minimap: s.ov_minimap && !aram, ov_soon: false, ..s.clone() };
        let cfg = crate::overlay::in_map(cfg, if aram { 12 } else { 11 });
        frame = crate::overlay::build_frame(&live, d.as_deref(), Some(&skills), &list[2].info.as_ref().map(|i| i.games.clone()).unwrap_or_default(), &cfg).unwrap_or_default();
        if s.ov_target && !aram {
            frame.goal = crate::ov_carnet::goal_view(&crate::ov_carnet::demo_goal(), &live, false);
        }
        if s.ov_duel && !aram {
            frame.duel = d.as_deref().and_then(|d| crate::ov_carnet::duel_view(&crate::ov_carnet::demo_duel(103, 157), d));
        }
        if sel == "jungle" {
            frame.jungle_title = tr!("Jungle, si tu y joues", "Jungle, if you play it").into();
            frame.jungle = [tr!("Buff rouge", "Red Buff"), "Krugs", "Raptors", tr!("Loups", "Wolves"), tr!("Buff bleu", "Blue Buff"), "Gromp", tr!("Carapateur", "Scuttle")].iter().enumerate().map(|(i, n)| crate::OvStat { label: ss(n), value: ss(if i == 6 { "1:12" } else { "" }), goal: ss(if i == 6 { "C".to_string() } else { (i + 1).to_string() }), tone: 0 }).collect();
        }
    }
    g.set_trends(ms(demo_perf(frame.perf.len())));
    crate::overlay::fill(&g, frame);
    g.set_scout(d.as_deref().filter(|_| sel == "scout").map(|d| crate::ov_extra::scout(d, &live, &list)).unwrap_or_default());
    if mode == "select" {
        demo_select(&g, d.as_deref(), &s);
    }
    if !aram {
        g.set_augs(ms(vec![]));
        crate::overlay::set_marks(&g, "", "", vec![], vec![]);
        return;
    }
    let (champ, name) = d.as_ref().and_then(|d| if a.builds.champ > 0 { d.champs.get(&a.builds.champ).map(|c| (a.builds.champ, c.name.clone())) } else { None }).unwrap_or((103, "Ahri".into()));
    let mark = |x: f32, y: f32, text: &str, tone: i32| crate::OvMark { x, y, text: ss(text), tone };
    let area = crate::screen::minimap("", 16.0 / 9.0);
    let cards = if s.ov_aram && sel == "aram" { vec![mark(0.293, 0.8, "S", 1), mark(0.5, 0.8, "A", 2), mark(0.707, 0.8, "B", 3)] } else { vec![] };
    let relics = crate::screen::RELICS.iter().zip(["1:12", "0:48", "0:09", "0:31"]).map(|((x, y), t)| mark(area.x + x * area.w, area.y + (y + 0.065) * area.h, t, i32::from(t == "0:09"))).collect();
    let face = d.as_ref().map(|d| crate::lol::img_champ(d, champ)).unwrap_or_default();
    crate::overlay::set_marks(&g, &name, &face, cards, relics);
    if sel != "aram" || !s.ov_aram_list {
        g.set_augs(ms(vec![]));
        return;
    }
    spawn(async move {
        let (list, art) = tokio::join!(crate::ov_extra::augments(champ), crate::ov_extra::aug_art());
        on_ui(move |a| {
            if a.ov_tab == "aram" && settings().ov_aram_list {
                crate::overlay::set_augs(&a.ui.global::<crate::OvG>(), crate::ov_extra::aug_groups(&list, &art, 4));
            }
        });
    });
}

fn demo_select(g: &crate::OvG, d: Option<&DD>, s: &Settings) {
    let Some(d) = d else { return };
    let b = crate::opgg::Build { perks: vec![8112, 8139, 8140, 8106, 8226, 8210, 5008, 5008, 5001], spells: vec![4, 14], start: vec![1056, 2003], core: vec![3118, 3020, 4645], order: vec![3089, 3157], skills: vec![1, 3, 2, 1, 1, 4, 1, 3, 1, 3, 4, 3, 3, 2, 2], ..Default::default() };
    g.set_runes(if s.ov_runes { crate::ov_extra::runes_card(d, 103, "Mid", &b) } else { Default::default() });
    g.set_draft_title(ss(tr!("Champions conseillés, mid", "Recommended champions, mid")));
    let picks = [(103, 54), (61, 53), (112, 52), (134, 51), (99, 50)];
    g.set_draft(ms(if s.ov_draft { picks.iter().map(|(c, w)| crate::OvPart { icon: ss(crate::lol::img_champ(d, *c)), text: ss(d.champs.get(c).map(|c| c.name.clone()).unwrap_or_default()), state: *w }).collect() } else { vec![] }));
}

pub fn ov_action(a: &mut App, key: &str) -> bool {
    let mut s = settings();
    let v: Vec<&str> = key.split(':').collect();
    match v[..] {
        ["ovsel", k] => a.ov_tab = k.into(),
        ["ovpos", k, x, y] => crate::ov_extra::set_pos(k, x.parse().unwrap_or(0.5), y.parse().unwrap_or(0.5)),
        ["ovpos-reset", k] => crate::ov_extra::reset_pos(k),
        ["ov-undo"] => crate::ov_extra::undo_pos(),
        ["ov-reset"] => {
            crate::ov_extra::reset_all();
            s = reset_overlays(&s);
        }
        ["ovsize", k, n] => {
            s.ov_size.insert(k.into(), n.parse::<i64>().unwrap_or(100).clamp(70, 160));
        }
        ["ovbg", n] => s.ov_bg = n.parse::<i64>().unwrap_or(50).clamp(20, 100),
        ["ovshow", k, w] => {
            s.ov_show.insert(k.into(), w.into());
        }
        ["ovcolor", k] => s.ov_skill_color = k.into(),
        ["ovalert", n] => s.ov_alert_sec = n.parse().unwrap_or(60),
        ["ovgoal", k] => s.ov_goal = k.into(),
        ["ovload", k] => crate::ov_extra::pick(&mut s.ov_load_stats, k, crate::ov_extra::LOAD_MAX),
        ["ovperf", k] => crate::ov_extra::pick(&mut s.ov_perf, k, crate::overlay::PERF_MAX),
        ["ovup", "ovperf", k] => crate::ov_extra::move_up(&mut s.ov_perf, k),
        ["ovup", "ovload", k] => crate::ov_extra::move_up(&mut s.ov_load_stats, k),
        ["ovset", k, n] => {
            let on = n == "1";
            match k {
                "soon" => s.ov_soon = on,
                "next" => s.ov_next_first = on,
                "sides" => s.ov_real_sides = on,
                "arrows" => s.ov_arrows = on,
                "fixed" => s.ov_fixed = on,
                "long" => s.ov_duel_long = on,
                _ => s.ov_strips = on,
            }
        }
        ["ovkey", k, keys] => {
            if crate::ov_extra::parse_key(keys).is_none() {
                a.toast(tr!("Choisis Alt, Ctrl ou Maj avec une lettre ou un chiffre.", "Pick Alt, Ctrl or Shift with a letter or a number."));
                return true;
            }
            match k {
                "hide" => s.ov_hide_key = keys.into(),
                "scout" => s.ov_scout_key = keys.into(),
                _ => s.ov_show_key = keys.into(),
            }
        }
        ["ov", k] => toggle_setting(&mut s, k),
        _ => return false,
    }
    save_settings(&s);
    render_overlays(a);
    crate::overlay::refresh_pos();
    true
}

fn reset_overlays(s: &Settings) -> Settings {
    let (Ok(mut now), Ok(def)) = (serde_json::to_value(s), serde_json::to_value(Settings::default())) else { return s.clone() };
    if let (Some(n), Some(d)) = (now.as_object_mut(), def.as_object()) {
        for (k, v) in d.iter().filter(|(k, _)| k.starts_with("ov")) {
            n.insert(k.clone(), v.clone());
        }
    }
    serde_json::from_value(now).unwrap_or_else(|_| s.clone())
}

pub fn toggle_setting(s: &mut Settings, key: &str) {
    if let Some(f) = flag(s, key) {
        *f = !*f;
    }
}

fn flag<'a>(s: &'a mut Settings, key: &str) -> Option<&'a mut bool> {
    Some(match key {
        "ovMinimap" => &mut s.ov_minimap,
        "ovMapEpic" => &mut s.ov_map_epic,
        "ovScout" => &mut s.ov_scout,
        "ovRunes" => &mut s.ov_runes,
        "ovDraft" => &mut s.ov_draft,
        "ovValo" => &mut s.ov_valo,
        "ovHead" => &mut s.ov_head,
        "ovSnap" => &mut s.ov_snap,
        "ovYield" => &mut s.ov_yield,
        "ovTimers" => &mut s.ov_timers,
        "ovAlerts" => &mut s.ov_alerts,
        "ovSkill" => &mut s.ov_skill,
        "ovBench" => &mut s.ov_bench,
        "ovDeaths" => &mut s.ov_deaths,
        "ovItem" => &mut s.ov_item,
        "ovTarget" => &mut s.ov_target,
        "ovDuel" => &mut s.ov_duel,
        "ovJungle" => &mut s.ov_jungle,
        "ovLoading" => &mut s.ov_loading,
        "ovTab" => &mut s.ov_tab,
        "ovAram" => &mut s.ov_aram,
        "ovAramList" => &mut s.ov_aram_list,
        "ovRelics" => &mut s.ov_relics,
        "ovAramOnly" => &mut s.ov_aram_only,
        "ovCardsBack" => &mut s.ov_cards_back,
        "ovClockBack" => &mut s.ov_clock_back,
        "ovWorth" => &mut s.ov_worth,
        "flashLeft" => &mut s.flash_left,
        "focusLock" => &mut s.focus_lock,
        "autoUpdate" => &mut s.auto_update,
        "ovEnabled" => &mut s.ov_enabled,
        "autoOpenLive" => &mut s.auto_open_live,
        "followGame" => &mut s.follow_game,
        "autoOpenRecap" => &mut s.auto_open_recap,
        "autoAccept" => &mut s.auto_accept,
        "autoRunes" => &mut s.auto_runes,
        "autoSpells" => &mut s.auto_spells,
        "autoItems" => &mut s.auto_items,
        "closeToTray" => &mut s.close_to_tray,
        "tiltAdvice" => &mut s.tilt_advice,
        "reducedMotion" => &mut s.reduced_motion,
        "colorSafe" => &mut s.color_safe,
        "compact" => &mut s.compact,
        "homeNews" => &mut s.home_news,
        "homeGoal" => &mut s.home_goal,
        "homeTime" => &mut s.home_time,
        "homePerf" => &mut s.home_perf,
        "homeChamps" => &mut s.home_champs,
        "voice" => &mut s.voice,
        "discordRpc" => &mut s.discord_rpc,
        _ => return None,
    })
}

pub fn open_settings(a: &mut App, sub: Option<String>) {
    a.settings.armed.clear();
    a.settings.sub = sub.filter(|k| crate::SETTINGS_NAV.iter().any(|x| x.0 == k)).unwrap_or_else(|| "general".into());
    a.settings.riot = store::get("rw-riot-id").unwrap_or_default();
    if a.settings.sub == "enregistrement" || a.settings.sub == "video" {
        crate::clips::open(a);
    }
    render_settings(a);
}

fn ai_text(a: &App) -> Option<String> {
    let mine = a.self_.as_ref().filter(|me| a.profile.sum.puuid == me.puuid);
    let mut games: Vec<Game> = match (mine, &a.profile.games) {
        (Some(_), Some(g)) => g.clone(),
        _ => a.self_.as_ref().and_then(|me| store::load::<Vec<Game>>(&format!("rw-games-{}", me.puuid))).unwrap_or_default(),
    };
    if games.is_empty() {
        return None;
    }
    games.sort_by_key(|g| std::cmp::Reverse(g.game_creation));
    let mut out = String::from(tr!("Voici mes stats League of Legends, exportées par Kairo. Analyse-les et donne-moi trois conseils concrets pour progresser.\n\n", "Here are my League of Legends stats, exported by Kairo. Analyze them and give me three concrete tips to improve.\n\n"));
    if let Some(me) = &a.self_ {
        out += &tf!("Compte : {}#{}, niveau {}\n", "Account: {}#{}, level {}\n", me.game_name, me.tag_line, me.summoner_level);
    }
    if mine.is_some() {
        out += &tf!("Classé Solo/Duo : {}\n", "Ranked Solo/Duo: {}\n", rank_label(a.profile.ranks.get("RANKED_SOLO_5x5")));
        out += &tf!("Classé Flex : {}\n", "Ranked Flex: {}\n", rank_label(a.profile.ranks.get("RANKED_FLEX_SR")));
    }
    let d = a.d.clone();
    let queues = a.profile.queues.clone();
    out += &crate::history::games_ai(&games, |c| d.as_ref().and_then(|d| d.champs.get(&c)).map(|x| x.name.clone()).unwrap_or_else(|| format!("Champion {c}")), |q| queues.get(&q).cloned().unwrap_or_else(|| tf!("File {q}", "Queue {q}")), date_short);
    Some(out)
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn startup_enabled() -> bool {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>("Kairo")).is_ok()
}

fn set_startup(on: bool) -> Result<(), String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        k.set_value("Kairo", &format!("\"{}\"", exe.display())).map_err(|e| e.to_string())
    } else {
        k.delete_value("Kairo").map_err(|e| e.to_string())
    }
}

pub fn csv_path(name: &str) -> Option<std::path::PathBuf> {
    #[cfg(feature = "e2e")]
    if let Some(dir) = std::env::var_os("KAIRO_E2E_EXPORT") {
        return Some(std::path::PathBuf::from(dir).join(name));
    }
    rfd::FileDialog::new().set_file_name(name).add_filter("CSV", &["csv"]).save_file()
}

fn export_csv(a: &mut App) {
    let mut all: Vec<Game> = store::keys_with("rw-games-").iter().flat_map(|k| store::load::<Vec<Game>>(k).unwrap_or_default()).collect();
    all.sort_by_key(|g| std::cmp::Reverse(g.game_creation));
    let Some(path) = csv_path("kairo-parties.csv") else { return };
    let d = a.d.clone();
    let queues = a.profile.queues.clone();
    let text = games_csv(&all, |c| d.as_ref().and_then(|d| d.champs.get(&c)).map(|x| x.name.clone()).unwrap_or_else(|| c.to_string()), |q| queues.get(&q).cloned().unwrap_or_else(|| q.to_string()), date_long_time);
    match std::fs::write(&path, text) {
        Ok(()) => a.toast(tf!("{} parties exportées", "{} games exported", all.len())),
        Err(e) => a.toast(tf!("Export impossible : {e}", "Export failed: {e}")),
    }
}

fn kept_games() -> usize {
    store::keys_with("rw-games-").iter().map(|k| store::load::<Vec<Value>>(k).map(|l| l.len()).unwrap_or(0)).sum()
}

fn human(b: u64) -> String {
    crate::lang::dec(tf!("{:.1} Mo", "{:.1} MB", b as f64 / 1_048_576.0))
}

const SCALES: [i64; 4] = [90, 100, 110, 125];

fn zoom_step(now: i64, by: i64) -> i64 {
    match by {
        0 => 100,
        b if b > 0 => SCALES.into_iter().find(|s| *s > now).unwrap_or(now),
        _ => SCALES.into_iter().rev().find(|s| *s < now).unwrap_or(now),
    }
}

#[test]
fn zoom_steps() {
    assert_eq!((zoom_step(100, 1), zoom_step(125, 1), zoom_step(90, -1), zoom_step(105, -1), zoom_step(125, 0)), (110, 125, 90, 100, 100));
}

pub fn render_settings(a: &mut App) {
    let s = settings();
    let gopt = |key: &str, label: &str, help: &str, on: bool| Opt { key: ss(format!("set:{key}")), label: ss(label), sub: ss(help), on, ..Default::default() };
    let source_label = match s.source.as_str() {
        "opgg" => tr!("Toujours la méta OP.GG", "Always OP.GG meta"),
        "otp" => tr!("Toujours les spécialistes", "Always specialists"),
        "toi" => tr!("Toujours tes parties", "Always your games"),
        "riot" => tr!("Toujours la recommandation Riot", "Always Riot recommendation"),
        _ => "Auto",
    };
    let rank_lbl = RANK_FILTERS.iter().find(|x| x.0 == s.rank_filter).map(|x| x.1.get()).unwrap_or("");
    let games = kept_games();
    let lp = store::keys_with("rw-lp-").len();
    let recent = store::load::<Vec<Value>>("rw-recent").map(|l| l.len()).unwrap_or(0);
    let seen = seen_players().len();
    let armed = a.settings.armed.clone();
    let setrow = |title: String, help: String, btn: &str, key: &str, enabled: bool| SetRow { title: ss(title), help: ss(help), btn: ss(if armed == key { tr!("Confirmer", "Confirm") } else { btn }), key: ss(key), enabled, armed: armed == key };
    let up = update::latest_info(a);
    let acc = a.self_.as_ref();
    let solo = acc.filter(|m| a.profile.sum.puuid == m.puuid).and_then(|_| a.profile.ranks.get("RANKED_SOLO_5x5")).map(|q| rank_label(Some(q)));
    let d = SettingsData {
        general: ms(vec![
            gopt("followGame", tr!("Suivre le jeu lancé", "Follow the running game"), tr!("Quand tu ouvres un jeu, Kairo passe tout seul sur sa page.", "When you open a game, Kairo switches to its page on its own."), s.follow_game),
            gopt("autoOpenLive", tr!("Ouvrir la partie en cours automatiquement", "Open the live game automatically"), tr!("Kairo passe sur la page de la partie dès la sélection des champions ou des agents.", "Kairo switches to the game page as soon as champion or agent select starts."), s.auto_open_live),
            gopt("autoOpenRecap", tr!("Ouvrir le récap à la fin de la partie", "Open the recap at the end of the game"), tr!("Dès la fin d'une partie League (ARAM compris), Kairo affiche ton récap : stat phare, KDA, objets et tableau des scores.", "As soon as a League game ends (ARAM included), Kairo shows your recap: key stat, KDA, items and scoreboard."), s.auto_open_recap),
            gopt("autoAccept", tr!("Accepter la partie automatiquement", "Accept games automatically"), tr!("Kairo accepte à ta place quand une partie League est trouvée. Tu as 2 secondes pour refuser.", "Kairo accepts for you when a League game is found. You have 2 seconds to decline."), s.auto_accept),
            gopt("startup", tr!("Lancer Kairo avec Windows", "Start Kairo with Windows"), tr!("Kairo démarre à l'ouverture de ta session.", "Kairo starts when you sign in."), startup_enabled()),
            gopt("autoUpdate", tr!("Mises à jour automatiques", "Automatic updates"), tr!("Au lancement, Kairo installe la nouvelle version puis redémarre. Jamais pendant une partie.", "At startup, Kairo installs the new version then restarts. Never during a game."), s.auto_update),
            gopt("closeToTray", tr!("Réduire dans la zone de notification", "Minimize to the notification area"), tr!("Fermer la fenêtre garde Kairo actif près de l'horloge, pour les overlays et l'import auto.", "Closing the window keeps Kairo running near the clock, for overlays and auto import."), s.close_to_tray),
        ]),
        sub: ss(&a.settings.sub),
        onboard: setrow(tr!("Écran de bienvenue", "Welcome screen").into(), tr!("Revoir le premier lancement : compte, runes, overlays et clips.", "Go through the first launch again: account, runes, overlays and clips.").into(), tr!("Revoir", "Replay"), "onboard", true),
        theme_opts: ms(crate::THEMES.iter().map(|(k, l)| opt(format!("settheme:{k}"), l, s.theme == *k)).collect()),
        home: ms(vec![
            gopt("homeNews", tr!("Nouveautés", "What's new"), "", s.home_news),
            gopt("homeGoal", tr!("Un seul objectif", "One goal"), "", s.home_goal),
            gopt("homeTime", tr!("J'ai le temps ?", "Do I have time?"), "", s.home_time),
            gopt("homePerf", "Performance", "", s.home_perf),
            gopt("homeChamps", "Champions", "", s.home_champs),
        ]),
        logo_label: ss(crate::logo::label()),
        logo_opts: ms(crate::logo::options()),
        accent_label: ss(crate::ACCENTS.iter().find(|x| x.0 == s.accent).unwrap_or(&crate::ACCENTS[0]).1),
        accent_opts: ms(crate::ACCENTS.iter().map(|(k, l)| opt(format!("setaccent:{k}"), l, s.accent == *k)).collect()),
        lang_opts: ms([("fr", "Français"), ("en", "English")].iter().map(|(k, l)| opt(format!("setlang:{k}"), l, crate::lang::code() == *k)).collect()),
        scale_opts: ms(SCALES.iter().map(|k| opt(format!("setscale:{k}"), tf!("{k} %", "{k}%"), s.ui_scale == *k)).collect()),
        look: ms(vec![gopt("reducedMotion", tr!("Animations réduites", "Reduced motion"), tr!("Coupe les fondus et les glissements. Kairo suit aussi le réglage de Windows.", "Turns off fades and slides. Kairo also follows the Windows setting."), s.reduced_motion), gopt("colorSafe", tr!("Couleurs pour daltoniens", "Colorblind-friendly colors"), tr!("Les victoires et les bons chiffres passent du vert au bleu.", "Wins and good numbers turn from green to blue."), s.color_safe), gopt("compact", tr!("Tableaux serrés", "Compact tables"), tr!("Des lignes moins hautes, pour en voir plus d'un coup.", "Shorter rows, to see more at once."), s.compact)]),
        acc_on: acc.is_some(),
        acc_name: ss(acc.map(|m| m.game_name.clone()).unwrap_or_default()),
        acc_tag: ss(acc.map(|m| format!("#{}", m.tag_line)).unwrap_or_default()),
        acc_sub: ss(acc.map(|m| tf!("Niveau {}{}", "Level {}{}", m.summoner_level, solo.map(|r| format!(", {r}")).unwrap_or_default())).unwrap_or_default()),
        acc_avatar: ss(acc.zip(a.d.as_ref()).map(|(m, d)| img_icon(d, m.profile_icon_id)).unwrap_or_default()),
        riot: ss(&a.settings.riot),
        riot_ok: crate::onboard::valid(&a.settings.riot),
        riot_saved: ss(store::get("rw-riot-id").unwrap_or_default()),
        ai: setrow(tr!("Exporter mes stats pour une IA", "Export my stats for an AI").into(), tr!("Copie dans le presse-papier un texte avec ton rang, tes champions et tes 20 dernières parties. Colle-le dans Claude, ChatGPT ou une autre IA.", "Copies a text with your rank, your champions and your last 20 games to the clipboard. Paste it into Claude, ChatGPT or another AI.").into(), tr!("Copier", "Copy"), "ai-copy", true),
        discord: ms(vec![gopt("discordRpc", "Rich Presence", crate::discord::status(), s.discord_rpc)]),
        lol: ms(vec![
            gopt("tiltAdvice", tr!("Conseil de pause", "Break advice"), tr!("Après 3 défaites d'affilée, la session du jour propose une pause.", "After 3 losses in a row, today's session suggests a break."), s.tilt_advice),
            gopt("voice", tr!("Annoncer dragon et Nashor à voix haute", "Announce Dragon and Baron out loud"), tr!("La voix de Windows prévient juste avant leur arrivée, quand l'overlay des objectifs est actif.", "The Windows voice warns you just before they spawn, when the objectives overlay is on."), s.voice),
            gopt("autoRunes", tr!("Importer les runes", "Import runes"), tr!("Crée une page « Kairo : Champion Rôle » dès que tu verrouilles ton champion.", "Creates a \"Kairo: Champion Role\" page as soon as you lock in your champion."), s.auto_runes),
            gopt("autoSpells", tr!("Importer les sorts d'invocateur", "Import summoner spells"), tr!("Applique les sorts les plus joués avec ce champion.", "Applies the most played spells with this champion."), s.auto_spells),
            gopt("flashLeft", tr!("Flash sur la touche D", "Flash on D"), tr!("Quand Kairo importe tes sorts. Coupé, le Flash va sur F.", "When Kairo imports your spells. If off, Flash goes on F."), s.flash_left),
            gopt("focusLock", tr!("Montrer Kairo après le verrouillage", "Show Kairo after lock-in"), tr!("La fenêtre passe devant dès que ton champion est choisi, pour voir ton build.", "The window comes to the front as soon as your champion is picked, so you can see your build."), s.focus_lock),
            gopt("autoItems", tr!("Créer l'item set", "Create the item set"), tr!("Ajoute ton build dans la boutique en jeu.", "Adds your build to the in-game shop."), s.auto_items),
        ]),
        source_label: ss(source_label),
        source_opts: ms([("auto", "Auto"), ("opgg", tr!("Toujours la méta OP.GG", "Always OP.GG meta")), ("otp", tr!("Toujours les spécialistes", "Always specialists")), ("toi", tr!("Toujours tes parties", "Always your games")), ("riot", tr!("Toujours la recommandation Riot", "Always Riot recommendation"))].iter().map(|(k, l)| opt(format!("setsrc:{k}"), l, s.source == *k)).collect()),
        rank_label: ss(rank_lbl),
        rank_opts: ms(RANK_FILTERS.iter().map(|(k, l)| opt(format!("setrank:{k}"), l, s.rank_filter == *k)).collect()),
        seen: setrow(tr!("Joueurs croisés", "Players met").into(), tf!("{seen} joueurs mémorisés pour la recherche. Ils restent sur ce PC.", "{seen} players remembered for the search. They stay on this PC."), tr!("Oublier", "Forget"), "clear:seen", seen > 0),
        keys: ms([(tr!("Ctrl K ou Ctrl F", "Ctrl K or Ctrl F"), tr!("Rechercher un joueur ou un champion", "Search for a player or a champion")), (tr!("Ctrl 1 à 9", "Ctrl 1 to 9"), tr!("Changer de jeu", "Switch game")), (tr!("Ctrl T et Ctrl W", "Ctrl T and Ctrl W"), tr!("Ouvrir et fermer un onglet", "Open and close a tab")), (tr!("Ctrl Maj T", "Ctrl Shift T"), tr!("Rouvrir le dernier onglet fermé", "Reopen the last closed tab")), ("Ctrl Tab", tr!("Onglet suivant", "Next tab")), (tr!("Page haut et bas", "Page Up and Down"), tr!("Faire défiler la page", "Scroll the page")), (tr!("Début et Fin", "Home and End"), tr!("Aller en haut ou en bas de la page", "Go to the top or bottom of the page")), (tr!("Ctrl + molette", "Ctrl + wheel"), tr!("Agrandir ou réduire l'interface", "Make the interface bigger or smaller")), ("Ctrl 0", tr!("Remettre la taille normale", "Back to normal size")), ("F11", tr!("Agrandir la fenêtre", "Maximize the window")), (tr!("Alt ← et Alt →", "Alt ← and Alt →"), tr!("Page précédente et suivante", "Previous and next page")), (tr!("Boutons latéraux", "Side buttons"), tr!("Page précédente et suivante", "Previous and next page")), (tr!("Ctrl Maj O", "Ctrl Shift O"), tr!("Montrer ou cacher les overlays, même en jeu", "Show or hide the overlays, even in game")), ("F5", tr!("Recharger la page", "Reload the page"))].iter().map(|(k, t)| KeyLine { key: ss(k), text: ss(t) }).collect()),
        data_rows: ms(vec![
            setrow(tr!("Ce que Kairo lit sur ce PC", "What Kairo reads on this PC").into(), tr!("Le client League et VALORANT en local, les stats que CS2 et Rocket League envoient eux-mêmes, et ton numéro Steam. Jamais la mémoire d'un jeu. Tes données restent ici.", "The local League and VALORANT clients, the stats CS2 and Rocket League send themselves, and your Steam number. Never a game's memory. Your data stays here.").into(), tr!("Voir le code", "See the code"), "open-code", true),
            setrow(tr!("Temps de jeu", "Play time").into(), crate::temps::text(s.play_limit), &crate::temps::limit_label(s.play_limit), "play-limit", true),
            setrow(tr!("Sauvegarder mes données", "Back up my data").into(), tr!("Réglages, historique, notes et courbes dans un seul fichier, pour les retrouver sur un autre PC. Tes clés n'y sont pas.", "Settings, history, notes and graphs in a single file, to get them back on another PC. Your keys aren't included.").into(), tr!("Sauvegarder", "Back up"), "backup-save", true),
            setrow(tr!("Restaurer une sauvegarde", "Restore a backup").into(), tr!("Remplace les données de ce PC par celles du fichier. Kairo garde une copie des anciennes.", "Replaces the data on this PC with the file's. Kairo keeps a copy of the old data.").into(), tr!("Restaurer", "Restore"), "clear:restore", true),
            setrow(tr!("Cache TFT", "TFT cache").into(), tr!("Noms et icônes du set en cours, rechargés une fois par jour.", "Names and icons of the current set, reloaded once a day.").into(), tr!("Vider", "Clear"), "clear:tft", true),
            setrow("Images".into(), tf!("{} d'images gardées sur ce PC pour aller plus vite.", "{} of images kept on this PC to go faster.", human(crate::images::disk_cache_size())), tr!("Vider", "Clear"), "clear:images", true),
            setrow(tr!("Parties conservées", "Saved games").into(), tf!("{games} parties League gardées sur ce PC, au-delà des 20 du client.", "{games} League games kept on this PC, beyond the client's 20."), tr!("Effacer", "Delete"), "clear:games", games > 0),
            setrow(tr!("Récap de l'année", "Yearly recap").into(), tr!("Résumé de tes parties dans chaque jeu, gardé sur ce PC pour ton Wrapped. Kairo le complète deux fois par jour pour les jeux dont tu as déjà ouvert les stats.", "Summary of your games in each game, kept on this PC for your Wrapped. Kairo updates it twice a day for games whose stats you have already opened.").into(), tr!("Effacer", "Delete"), "clear:recap", !store::keys_with("rw-annee-").is_empty() || !store::keys_with("rw-temps-annee-").is_empty()),
            setrow(tr!("Exporter mes parties", "Export my games").into(), tr!("Enregistre tes parties conservées dans un fichier CSV pour Excel.", "Saves your kept games to a CSV file for Excel.").into(), tr!("Exporter", "Export"), "export-csv", games > 0),
            setrow(tr!("Exporter mes parties VALORANT", "Export my VALORANT games").into(), tf!("{} chargées dans Kairo, dans un fichier CSV pour Excel.", "{} loaded in Kairo, to a CSV file for Excel.", a.valo.by_id.len()), tr!("Exporter", "Export"), "export-vcsv", !a.valo.by_id.is_empty()),
            setrow(tr!("Historique LP", "LP history").into(), if lp > 0 { tr!("La courbe de LP de tes comptes repart de zéro si tu l'effaces.", "Your accounts' LP graph starts from zero if you delete it.").into() } else { tr!("Aucune courbe enregistrée.", "No graph saved.").to_string() }, tr!("Effacer", "Delete"), "clear:lp", lp > 0),
            setrow(tr!("Recherches récentes", "Recent searches").into(), tf!("{recent} joueur{} proposé{} dans la recherche.", "{recent} player{} suggested{:.0} in the search.", crate::lang::s(recent as usize), crate::lang::s(recent as usize)), tr!("Oublier", "Forget"), "clear:recent", recent > 0),
        ]),
        version: ss(update::VERSION),
        update_note: ss(match &up {
            Some(u) => tf!("{} disponible", "{} available", u.0),
            None if a.settings.checked => tr!("à jour", "up to date").to_string(),
            None => tr!("vérification…", "checking…").to_string(),
        }),
        update_tone: if up.is_some() { 1 } else { 4 },
        update_url: ss(up.as_ref().map(|u| u.1.clone()).unwrap_or_default()),
        update_label: ss(up.as_ref().map(|u| tf!("Télécharger la version {}", "Download version {}", u.0)).unwrap_or_default()),
        migrated: ss(""),
    };
    a.data().set_settings(d);
}

fn backup_path(save: bool) -> Option<std::path::PathBuf> {
    #[cfg(feature = "e2e")]
    if let Some(dir) = std::env::var_os("KAIRO_E2E_EXPORT") {
        return Some(std::path::PathBuf::from(dir).join("kairo-sauvegarde.json"));
    }
    let d = rfd::FileDialog::new().set_file_name("kairo-sauvegarde.json").add_filter("Kairo", &["json"]);
    if save { d.save_file() } else { d.pick_file() }
}

fn restore_backup(a: &mut App) {
    let Some(path) = backup_path(false) else { return };
    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| store::restore(&t)) {
        Ok(_) => {
            crate::apply_look(&a.ui);
            a.toast(tr!("Sauvegarde restaurée. Relance Kairo pour tout retrouver.", "Backup restored. Restart Kairo to get everything back."));
        }
        Err(e) => a.toast(tf!("Restauration impossible : {e}", "Restore failed: {e}")),
    }
}

fn clear_data(a: &mut App, what: &str) {
    match what {
        "restore" => restore_backup(a),
        "seen" => {
            store::remove(&["rw-vseen".to_string()]);
            a.toast(tr!("Joueurs croisés oubliés", "Players met forgotten"));
        }
        "tft" => {
            store::remove(&["rw-tft".to_string()]);
            a.toast(tr!("Cache TFT vidé, il sera rechargé", "TFT cache cleared, it will be reloaded"));
        }
        "images" => {
            let n = crate::images::clear_disk_cache();
            a.toast(tf!("{} d'images effacés", "{} of images deleted", human(n)));
        }
        "games" => {
            store::remove(&store::keys_with("rw-games-"));
            a.toast(tr!("Parties conservées effacées", "Saved games deleted"));
        }
        "recap" => {
            store::remove(&store::keys_with("rw-annee-"));
            store::remove(&store::keys_with("rw-temps-annee-"));
            a.toast(tr!("Récap de l'année effacé", "Yearly recap deleted"));
        }
        "lp" => {
            store::remove(&store::keys_with("rw-lp-"));
            a.toast(tr!("Historique LP effacé", "LP history deleted"));
        }
        _ => {
            store::remove(&["rw-recent".to_string()]);
            a.toast(tr!("Recherches récentes oubliées", "Recent searches forgotten"));
        }
    }
    a.settings.armed.clear();
    render_settings(a);
}

fn tft_color(cost: i64) -> Color {
    Color::from_argb_encoded(
        0xff000000
            | match cost {
                1 => 0x8f97a8,
                2 => 0x2fbf71,
                3 => 0x3d8bff,
                4 => 0xc158ff,
                5 => 0xf6c867,
                _ => 0x262d44,
            },
    )
}

pub fn open_tft_decks(a: &mut App) {
    a.tft.err.clear();
    a.data().set_tft_decks(TftDecksData { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let (t, r) = tokio::join!(tft_data(), tft_decks());
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match (t, r) {
                (Ok(t), Ok(r)) => {
                    a.tft.data = Some(t);
                    a.tft.decks = Some(r);
                    render_decks(a);
                }
                (Err(e), _) | (_, Err(e)) => a.data().set_tft_decks(TftDecksData { error: ss(crate::text::friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

fn parse_iso_date(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis())
}

pub fn deck_view(k: &Value, t: &TftData) -> TftDeckV {
    let s = &k["stat"]["label"];
    let f = |x: &str| s[x].as_f64().unwrap_or(0.0);
    let mut units: Vec<&Value> = k["units"].as_array().map(|l| l.iter().collect()).unwrap_or_default();
    units.sort_by_key(|u| t.units.get(u["key"].as_str().unwrap_or_default()).map(|x| x.cost).unwrap_or(0));
    let uv: Vec<TftUnitV> = units
        .iter()
        .map(|u| {
            let key = u["key"].as_str().unwrap_or_default();
            let info = t.units.get(key);
            TftUnitV {
                icon: ss(info.map(|x| x.icon.clone()).unwrap_or_default()),
                name: ss(info.map(|x| x.name.clone()).unwrap_or_else(|| key.replace("DA_", "").trim_end_matches(|c: char| c.is_ascii_digit()).to_string())),
                stars: ss("★".repeat(u["tier"].as_i64().unwrap_or(1).max(1) as usize)),
                color: tft_color(info.map(|x| x.cost).unwrap_or(0)),
                core: u["isCore"] == true,
                items: ms(u["items"].as_array().into_iter().flatten().filter_map(|i| t.items.get(i.as_str().unwrap_or_default())).filter(|x| !x.icon.is_empty()).map(|x| ss(&x.icon)).collect()),
            }
        })
        .collect();
    let mut traits: Vec<(&str, i64)> = k["traits"].as_object().map(|l| l.iter().map(|(key, n)| (key.as_str(), n.as_i64().unwrap_or(0))).filter(|x| x.1 > 0).collect()).unwrap_or_default();
    traits.sort_by_key(|x| std::cmp::Reverse(x.1));
    let tv: Vec<TftTraitV> = traits
        .iter()
        .map(|&(key, n)| {
            let info = t.traits.get(key);
            TftTraitV { icon: ss(info.map(|i| i.icon.clone()).unwrap_or_default()), n: ss(n.to_string()), name: ss(info.map(|i| i.name.clone()).unwrap_or_else(|| key.to_string())), style: 0 }
        })
        .collect();
    let badge = |key: &str| k["badge"].as_array().into_iter().flatten().find(|b| b["key"] == key).and_then(|b| b["value"].as_i64()).unwrap_or(0);
    let mut tags = vec![];
    if badge("difficulty") > 0 {
        tags.push(ss(tf!("Difficulté {}/5", "Difficulty {}/5", badge("difficulty"))));
    }
    if badge("reroll") > 0 {
        tags.push(ss(tf!("Reroll niveau {}", "Reroll level {}", badge("reroll"))));
    }
    let tier = k["stat"]["opTier"].as_str().unwrap_or_default();
    TftDeckV {
        tier: ss(tier),
        tier_tone: match tier.to_lowercase().as_str() {
            "op" => 1,
            "s" => 2,
            "a" => 3,
            _ => 0,
        },
        name: ss(k["name"][crate::lang::riot()].as_str().or(k["name"]["en_US"].as_str()).unwrap_or_default()),
        tags: ms(tags),
        stats: ms(vec![stat(d2(f("avgPlacement")), tr!("Place moyenne", "Average place"), 0), stat(pct1(f("top4Rate")), "Top 4", good(f("top4Rate") >= 0.5)), stat(pct1(f("winRate")), tr!("1re place", "1st place"), 0), stat(pct1(f("pickRate")), tr!("Popularité", "Pick rate"), 0)]),
        units: ms(uv.chunks(9).map(|c| ms(c.to_vec())).collect()),
        traits: ms(tv.chunks(2).map(|c| ms(c.to_vec())).collect()),
    }
}

fn deck_items(k: &Value) -> Vec<&str> {
    k["units"].as_array().into_iter().flatten().flat_map(|u| u["items"].as_array().into_iter().flatten()).filter_map(Value::as_str).collect()
}

fn with_items<'a>(decks: &'a [Value], held: &[String]) -> Vec<&'a Value> {
    decks
        .iter()
        .filter(|k| {
            let mut has = deck_items(k);
            held.iter().all(|h| has.iter().position(|x| x == h).map(|i| has.swap_remove(i)).is_some())
        })
        .collect()
}

fn hold(held: &mut Vec<String>, key: &str) {
    if key.is_empty() {
        held.clear();
    } else if let Some(i) = held.iter().position(|x| x == key) {
        held.remove(i);
    } else if held.len() < 3 {
        held.push(key.into());
    }
}

fn render_decks(a: &mut App) {
    let (Some(t), Some(r)) = (a.tft.data.clone(), a.tft.decks.as_ref()) else { return };
    let held = &a.tft.held;
    let name = |k: &str| t.items.get(k).map(|i| i.name.clone()).filter(|n| !n.is_empty());
    let mut items: Vec<(String, &str)> = r.decks.iter().flat_map(deck_items).filter_map(|k| Some((name(k)?, k))).collect();
    items.sort_by_cached_key(|x| (crate::text::fold(&x.0), x.1));
    items.dedup();
    let mut opts = vec![opt("tft-objet:", tr!("Tous les decks", "All comps"), held.is_empty())];
    opts.extend(items.iter().map(|(n, k)| opt(format!("tft-objet:{k}"), n, held.iter().any(|h| h == k))));
    let label = if held.is_empty() { tr!("J'ai ces objets : jusqu'à 3", "I have these items: up to 3").to_string() } else { held.iter().filter_map(|k| name(k)).collect::<Vec<_>>().join(", ") };
    let decks = with_items(&r.decks, held);
    let date = parse_iso_date(&r.at).map(|x| tf!(", mises à jour le {}", ", updated {}", date_long(x))).unwrap_or_default();
    a.data().set_tft_decks(TftDecksData {
        loading: false,
        error: ss(""),
        sub: ss(format!("Set {}", t.set)),
        text: ss(tf!("Les meilleures compositions du moment d'après OP.GG, sur {} compositions jouées en classé{date}. Les unités encadrées sont les carrys à équiper en priorité.", "The best comps right now from OP.GG, over {} comps played in ranked{date}. Outlined units are the carries to itemize first.", fr(r.games))),
        held: ms(opts),
        held_label: ss(label),
        none: decks.is_empty(),
        decks: ms(decks.into_iter().map(|k| deck_view(k, &t)).collect()),
    });
}

pub fn open_tft_profile(a: &mut App) {
    a.tft.games = None;
    a.tft.more = "idle".into();
    a.data().set_tft_profile(TftProfileData { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async {
        if let Ok(t) = tft_data().await {
            on_ui(move |a| {
                a.tft.data = Some(t);
                if a.page() == "t-profil" {
                    render_tft_profile(a);
                }
            });
        }
    });
    spawn(async move {
        let r: Result<_, String> = async {
            let s = me().await?;
            let (q, raw, dd) = tokio::join!(ranked(&s.puuid), tft_history(&s.puuid, 0, 20), ddragon());
            Ok((s, q.unwrap_or_default(), raw?, dd?))
        }
        .await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match r {
                Ok((s, mut q, raw, dd)) => {
                    let list = parse_tft_games(&raw, &s.puuid);
                    if list.len() < 20 {
                        a.tft.more = "end".into();
                    }
                    a.tft.rank = q.remove("RANKED_TFT");
                    crate::annee::tactics(&s.puuid, &list);
                    a.tft.sum = s;
                    a.tft.games = Some(list);
                    a.d = Some(dd);
                    render_tft_profile(a);
                }
                Err(e) => a.data().set_tft_profile(TftProfileData { error: ss(crate::text::friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

fn trim_prefix(s: &str) -> String {
    let t = s.strip_prefix("TFT").unwrap_or(s);
    let t = t.strip_prefix("Set").unwrap_or(t);
    let t = t.trim_start_matches(|c: char| c.is_ascii_digit());
    t.strip_prefix('_').unwrap_or(t).to_string()
}

fn render_tft_profile(a: &mut App) {
    let (Some(d), Some(games)) = (a.d.clone(), a.tft.games.as_ref()) else { return };
    let t = a.tft.data.clone();
    let s = tft_summary(games);
    let mut quick = vec![];
    if s.games > 0 {
        quick = vec![stat(d2(s.average), tr!("Place moyenne", "Average place"), good(s.average <= 4.5)), stat(pct0(s.top4), "Top 4", good(s.top4 >= 0.5)), stat(s.wins.to_string(), tr!("1res places", "1st places"), 0), stat(s.games.to_string(), tr!("Parties analysées", "Games analyzed"), 0)];
    }
    let q = a.tft.rank.as_ref();
    let placed = has_rank(q);
    let rows: Vec<TftRow> = games
        .iter()
        .map(|g| {
            let mut units = g.units.clone();
            units.sort_by_key(|u| (std::cmp::Reverse(u.rarity), std::cmp::Reverse(u.tier)));
            let mut traits = g.traits.clone();
            traits.sort_by_key(|x| (std::cmp::Reverse(x.style), std::cmp::Reverse(x.num_units)));
            traits.truncate(6);
            TftRow {
                place: ss(g.placement.to_string()),
                top: g.placement <= 4,
                queue: ss(tft_queue(g.queue_id)),
                when: ss(format!("{}, {}", mmss(g.seconds), ago(g.at))),
                level: ss(tf!("Niveau {}", "Level {}", g.level)),
                units: ms(units
                    .iter()
                    .map(|u| {
                        let info = t.as_ref().and_then(|x| x.units.get(&u.character_id));
                        TftUnitV { icon: ss(info.map(|i| i.icon.clone()).unwrap_or_default()), name: ss(info.map(|i| i.name.clone()).unwrap_or_else(|| trim_prefix(&u.character_id))), stars: ss("★".repeat(u.tier.max(1) as usize)), color: tft_color(info.map(|i| i.cost).unwrap_or(0)), core: false, items: ms(vec![]) }
                    })
                    .collect()),
                traits: ms(traits
                    .iter()
                    .map(|x| {
                        let info = t.as_ref().and_then(|y| y.traits.get(&x.name));
                        TftTraitV { icon: ss(info.map(|i| i.icon.clone()).unwrap_or_default()), n: ss(x.num_units.to_string()), name: ss(info.map(|i| i.name.clone()).unwrap_or_else(|| trim_prefix(&x.name))), style: x.style as i32 }
                    })
                    .collect()),
            }
        })
        .collect();
    let more = a.tft.more.clone();
    a.data().set_tft_profile(TftProfileData {
        loading: false,
        error: ss(""),
        avatar: ss(img_icon(&d, a.tft.sum.profile_icon_id)),
        level: ss(a.tft.sum.summoner_level.to_string()),
        name: ss(&a.tft.sum.game_name),
        tag: ss(&a.tft.sum.tag_line),
        quick: ms(quick),
        rank: RankRow {
            emblem: ss(img_emblem(q.filter(|_| placed).map_or("unranked", |q| q.tier.as_str()))),
            has: placed,
            label: ss(tr!("Classé TFT", "TFT rank")),
            value: ss(rank_label(q)),
            color: if placed { tier_color(&q.unwrap().tier) } else { crate::lol::plain_color() },
            sub: ss(q.filter(|x| x.wins + x.losses > 0).map(|x| tf!("{} top 1, {} parties", "{} top 1, {} games", x.wins, x.wins + x.losses)).unwrap_or_default()),
        },
        top_traits: ms(tft_top(games, |g| g.traits.iter().map(|x| x.name.clone()).collect())
            .iter()
            .take(5)
            .map(|(k, n, avg)| {
                let info = t.as_ref().and_then(|y| y.traits.get(k));
                Perf { icon: ss(info.map(|i| i.icon.clone()).unwrap_or_default()), title: ss(info.map(|i| i.name.clone()).unwrap_or_else(|| trim_prefix(k))), sub: ss(tf!("{n} parties", "{n} games")), right: ss(format!("{avg:.2}")), right_sub: ss(tr!("place moy.", "avg place")), tone: good(*avg <= 4.5), route: ss("") }
            })
            .collect()),
        top_units: ms(tft_top(games, |g| g.units.iter().map(|x| x.character_id.clone()).collect())
            .iter()
            .take(5)
            .map(|(k, n, avg)| {
                let info = t.as_ref().and_then(|y| y.units.get(k));
                Perf { icon: ss(info.map(|i| i.icon.clone()).unwrap_or_default()), title: ss(info.map(|i| i.name.clone()).unwrap_or_else(|| trim_prefix(k))), sub: ss(tf!("{n} parties", "{n} games")), right: ss(format!("{avg:.2}")), right_sub: ss(tr!("place moy.", "avg place")), tone: good(*avg <= 4.5), route: ss("") }
            })
            .collect()),
        empty: games.is_empty(),
        games: ms(rows),
        more: ss(if games.is_empty() || more == "end" {
            ""
        } else if more == "loading" {
            tr!("Chargement…", "Loading…")
        } else {
            tr!("Voir plus de parties", "Show more games")
        }),
        more_enabled: more == "idle",
    });
    crate::welcome::tft(a);
}

fn tft_more(a: &mut App) {
    if a.tft.more != "idle" {
        return;
    }
    let Some(len) = a.tft.games.as_ref().map(|g| g.len()) else { return };
    a.tft.more = "loading".into();
    render_tft_profile(a);
    let (puuid, gen) = (a.tft.sum.puuid.clone(), a.gen);
    spawn(async move {
        let r = tft_history(&puuid, len, 20).await;
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match r {
                Ok(raw) => {
                    let games = a.tft.games.get_or_insert_with(Vec::new);
                    let next: Vec<TftGame> = parse_tft_games(&raw, &puuid).into_iter().filter(|g| !games.iter().any(|x| x.id == g.id)).collect();
                    a.tft.more = if next.is_empty() { "end".into() } else { "idle".into() };
                    games.extend(next);
                }
                Err(_) => a.tft.more = "idle".into(),
            }
            render_tft_profile(a);
        });
    });
}

fn catalog() -> &'static Vec<Value> {
    static C: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    C.get_or_init(|| serde_json::from_str(include_str!("../assets/avatars.json")).unwrap_or_default())
}

const AV_BASE: &str = "https://ethone.dev/avatars/library/";

fn render_picker(a: &mut App, open: bool) {
    let all = catalog();
    if a.picker.platform.is_empty() {
        a.picker.platform = all.first().and_then(|c| c["id"].as_str()).unwrap_or_default().to_string();
    }
    let st = &a.picker;
    let fallback = a.self_.as_ref().zip(a.d.as_ref()).map(|(s, d)| img_icon(d, s.profile_icon_id)).unwrap_or_default();
    let total: usize = all.iter().map(|c| c["items"].as_array().map(|l| l.len()).unwrap_or(0)).sum();
    let words: Vec<String> = fold(&st.q).split_whitespace().map(String::from).collect();
    let mut groups: Vec<(String, Vec<(String, String)>)> = vec![];
    if let Some(col) = all.iter().find(|c| c["id"] == st.platform.as_str()) {
        for it in col["items"].as_array().into_iter().flatten() {
            let (name, series, path) = (it[0].as_str().unwrap_or_default(), it[1].as_str().unwrap_or_default(), it[2].as_str().unwrap_or_default());
            let hay = fold(&format!("{name} {series}"));
            if words.iter().all(|w| hay.contains(w)) {
                let url = format!("{AV_BASE}{path}");
                match groups.iter_mut().find(|g| g.0 == series) {
                    Some(g) => g.1.push((name.to_string(), url)),
                    None => groups.push((series.to_string(), vec![(name.to_string(), url)])),
                }
            }
        }
    }
    let per_row = 9;
    let sections: Vec<AvatarSection> = groups
        .iter()
        .take(40)
        .map(|(title, items)| {
            let cells: Vec<AvatarItem> = items.iter().map(|(n, u)| AvatarItem { name: ss(n), url: ss(u), on: *u == st.choice }).collect();
            AvatarSection { title: ss(title), count: ss(items.len().to_string()), rows: ms(cells.chunks(per_row).map(|c| ms(c.to_vec())).collect()) }
        })
        .collect();
    let tabs: Vec<Opt> = all.iter().map(|c| opt(format!("picker-tab:{}", c["id"].as_str().unwrap_or_default()), c["label"].as_str().unwrap_or_default(), c["id"] == st.platform.as_str())).collect();
    a.data().set_picker(PickerData { open, choice: ss(if st.choice.is_empty() { fallback } else { st.choice.clone() }), count: ss(tf!("Bibliothèque ETHONE, {total} avatars", "ETHONE library, {total} avatars")), tabs: ms(tabs), sections: ms(sections) });
}

fn picker_file(a: &mut App) {
    let picked = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"]).pick_file();
    let Some(path) = picked else { return };
    match avatar_from_file(&path) {
        Ok(url) => {
            a.picker.choice = url;
            render_picker(a, true);
        }
        Err(e) => a.toast(tf!("Image illisible : {e}", "Can't read the image: {e}")),
    }
}

pub fn avatar_from_file(path: &std::path::Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    avatar_from_bytes(&bytes)
}

pub fn avatar_from_bytes(bytes: &[u8]) -> Result<String, String> {
    use base64::Engine;
    let im = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let s = im.width().min(im.height());
    let out = im.crop_imm((im.width() - s) / 2, (im.height() - s) / 2, s, s).resize_exact(256, 256, image::imageops::FilterType::Triangle).to_rgba8();
    let mut png = std::io::Cursor::new(vec![]);
    out.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.get_ref())))
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("search:") {
        a.search.q = k.into();
        a.search.sel = 0;
        run_search(a);
    } else if key == "search-focus" {
        a.search.focused = true;
        run_search(a);
    } else if key == "search-blur" {
        a.search.focused = false;
        a.data().set_search_open(false);
    } else if key == "search-down" {
        a.search.sel = (a.search.sel + 1).min(a.search.keys.len().saturating_sub(1));
        run_search(a);
    } else if key == "search-up" {
        a.search.sel = a.search.sel.saturating_sub(1);
        run_search(a);
    } else if key == "search-enter" {
        search_pick(a, a.search.sel);
    } else if let Some(k) = key.strip_prefix("search-pick:") {
        search_pick(a, k.parse().unwrap_or(0));
    } else if key == "ov-tab" && std::env::var("KAIRO_SNAP").is_ok() {
        crate::overlay::set_tab(true);
    } else if key == "ov-scout" && std::env::var("KAIRO_SNAP").is_ok() {
        crate::ov_extra::SCOUT.store(true, std::sync::atomic::Ordering::SeqCst);
    } else if key.starts_with("ov") && ov_action(a, key) {
    } else if key == "set:startup" {
        if let Err(e) = set_startup(!startup_enabled()) {
            a.toast(tf!("Réglage impossible : {e}", "Setting failed: {e}"));
        }
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("tft-objet:") {
        hold(&mut a.tft.held, k);
        render_decks(a);
    } else if key == "open-code" {
        let _ = crate::net::open_url("https://github.com/Rub19/kairo");
    } else if key == "play-limit" {
        let mut s = settings();
        s.play_limit = crate::temps::next(s.play_limit);
        save_settings(&s);
        render_settings(a);
    } else if key == "backup-save" {
        if let Some(path) = backup_path(true) {
            match std::fs::write(&path, store::pack()) {
                Ok(()) => a.toast(tr!("Données sauvegardées", "Data backed up")),
                Err(e) => a.toast(tf!("Sauvegarde impossible : {e}", "Backup failed: {e}")),
            }
        }
    } else if key == "export-csv" {
        export_csv(a);
    } else if key == "export-vcsv" {
        crate::page_valo::export_csv(a);
    } else if let Some(k) = key.strip_prefix("set:") {
        let mut s = settings();
        toggle_setting(&mut s, k);
        save_settings(&s);
        crate::apply_look(&a.ui);
        render_settings(a);
        if a.page() == "partie" {
            crate::page_builds::render_live(a);
        }
    } else if let Some(k) = key.strip_prefix("setsrc:") {
        let mut s = settings();
        s.source = k.into();
        save_settings(&s);
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("settheme:") {
        let mut s = settings();
        s.theme = k.into();
        save_settings(&s);
        crate::apply_look(&a.ui);
        render_settings(a);
    } else if let Some(by) = key.strip_prefix("zoom:").and_then(|k| k.parse::<i64>().ok()) {
        let mut s = settings();
        let next = zoom_step(s.ui_scale, by);
        if next != s.ui_scale {
            s.ui_scale = next;
            save_settings(&s);
            crate::apply_look(&a.ui);
            render_settings(a);
        }
        a.toast(tf!("Taille de l'interface : {next} %", "Interface size: {next}%"));
    } else if let Some(k) = key.strip_prefix("setaccent:") {
        let mut s = settings();
        s.accent = k.into();
        save_settings(&s);
        crate::apply_look(&a.ui);
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("setlogo:") {
        crate::logo::choose(a, k);
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("setscale:") {
        let mut s = settings();
        s.ui_scale = k.parse().unwrap_or(100);
        save_settings(&s);
        crate::apply_look(&a.ui);
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("set-riot:") {
        a.settings.riot = k.into();
        render_settings(a);
    } else if key == "riot-save" {
        let id = a.settings.riot.trim().to_string();
        if crate::onboard::valid(&id) {
            crate::public::use_id(a, "lol", &id);
            a.toast(tr!("Riot ID enregistré", "Riot ID saved"));
        }
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("me-id:") {
        a.settings.riot = k.into();
    } else if key == "me-go" {
        let id = a.settings.riot.trim().to_string();
        if crate::onboard::valid(&id) {
            let game = if a.game == "valo" { "valo" } else { "lol" };
            crate::public::use_id(a, game, &id);
            a.reload();
        } else {
            a.toast(tr!("Écris ton pseudo avec le tag, par exemple Nom#EUW", "Type your name with the tag, for example Name#EUW"));
        }
    } else if key == "riot-forget" {
        store::remove(&["rw-riot-id".to_string()]);
        a.settings.riot.clear();
        a.toast(tr!("Riot ID oublié", "Riot ID forgotten"));
        render_settings(a);
    } else if key == "ai-copy" {
        match (ai_text(a), std::env::var("KAIRO_SNAP")) {
            (None, _) => a.toast(tr!("Aucune partie à exporter : ouvre d'abord ton profil", "No games to export: open your profile first")),
            (Some(text), Ok(dir)) => {
                let _ = std::fs::write(format!("{dir}/ia.txt"), text);
            }
            (Some(text), _) => copy_text(a, &text, tr!("Texte pour l'IA", "Text for the AI")),
        }
    } else if let Some(k) = key.strip_prefix("setrank:") {
        let mut s = settings();
        s.rank_filter = k.into();
        save_settings(&s);
        render_settings(a);
    } else if let Some(k) = key.strip_prefix("clear:") {
        let needs_confirm = k == "games" || k == "lp";
        if needs_confirm && a.settings.armed != key {
            a.settings.armed = key.to_string();
            render_settings(a);
            let armed = key.to_string();
            slint::Timer::single_shot(Duration::from_secs(3), move || {
                with_app(|a| {
                    if a.settings.armed == armed {
                        a.settings.armed.clear();
                        render_settings(a);
                    }
                });
            });
        } else {
            clear_data(a, k);
        }
    } else if let Some(u) = key.strip_prefix("open:") {
        if crate::net::open_url(u).is_err() {
            a.toast(tr!("Impossible d'ouvrir le lien", "Can't open the link"));
        }
    } else if let Some(xy) = key.strip_prefix("click:").filter(|_| std::env::var("KAIRO_SNAP").is_ok()) {
        use slint::platform::{PointerEventButton, WindowEvent};
        let at = |xy: &str| {
            let (x, y) = xy.split_once(',').unwrap_or(("0", "0"));
            slint::LogicalPosition::new(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0))
        };
        let (from, to) = xy.split_once('>').unwrap_or((xy, xy));
        let (position, end) = (at(from), at(to));
        let win = a.ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(1), move || {
            if let Some(ui) = win.upgrade() {
                ui.window().dispatch_event(WindowEvent::PointerMoved { position });
                ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
                ui.window().dispatch_event(WindowEvent::PointerMoved { position: end });
                ui.window().dispatch_event(WindowEvent::PointerReleased { position: end, button: PointerEventButton::Left });
            }
        });
    } else if key == "tmore" {
        tft_more(a);
    } else if key == "picker-open" {
        a.picker.choice = avatar();
        a.picker.q.clear();
        a.data().set_avatar_q(ss(""));
        render_picker(a, true);
    } else if key == "picker-close" {
        render_picker(a, false);
    } else if let Some(k) = key.strip_prefix("picker-tab:") {
        a.picker.platform = k.into();
        render_picker(a, true);
    } else if let Some(k) = key.strip_prefix("picker-q:") {
        a.picker.q = k.into();
        render_picker(a, true);
    } else if let Some(k) = key.strip_prefix("picker-pick:") {
        a.picker.choice = k.into();
        render_picker(a, true);
    } else if key == "picker-reset" {
        a.picker.choice.clear();
        render_picker(a, true);
    } else if key == "picker-use" {
        if a.picker.choice.is_empty() {
            store::remove(&["rw-avatar".to_string()]);
        } else {
            store::set("rw-avatar", a.picker.choice.clone());
        }
        render_picker(a, false);
        a.render_shell();
        if (a.page() == "profil" || a.page() == "accueil") && a.profile.ready {
            crate::page_profile::render(a, false);
        }
    } else if key == "picker-file" {
        picker_file(a);
    } else {
        let _ = copy_text;
        return false;
    }
    true
}

pub fn start_script() {
    let (Ok(dir), steps) = (std::env::var("KAIRO_SNAP"), with_app(|a| std::mem::take(&mut a.script)).unwrap_or_default()) else { return };
    run_script(dir, steps, 0);
}

fn run_script(dir: String, steps: Vec<String>, i: usize) {
    let wait = std::env::var("KAIRO_SNAP_WAIT").ok().and_then(|x| x.parse().ok()).unwrap_or(5000);
    slint::Timer::single_shot(Duration::from_millis(wait), move || {
        with_app(|a| {
            if let Some(s) = steps.get(i) {
                let name = s.replace(['/', ':'], "_");
                if let Ok(b) = a.ui.window().take_snapshot() {
                    let _ = image::save_buffer(format!("{dir}/{i:02}_{name}.png"), b.as_bytes(), b.width(), b.height(), image::ColorType::Rgba8);
                }
            }
            if let Some(next) = steps.get(i + 1) {
                crate::dispatch_pub(a, next);
            }
        });
        if i + 1 < steps.len() {
            run_script(dir, steps, i + 1);
        } else {
            crate::overlay::snapshot_overlay(&format!("{dir}/overlay.png"));
            if let Some(ex) = crate::overlay::overlay_styles() {
                let _ = std::fs::write(format!("{dir}/overlay_exstyle.txt"), format!("{ex:#x}"));
            }
            let _ = slint::quit_event_loop();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decks_need_every_held_item() {
        let decks = [serde_json::json!({"units": [{"items": ["a", "b"]}, {"items": ["a"]}]}), serde_json::json!({"units": [{"items": ["a"]}]})];
        let n = |h: &[&str]| with_items(&decks, &h.iter().map(|x| x.to_string()).collect::<Vec<_>>()).len();
        assert_eq!((n(&[]), n(&["a"]), n(&["a", "b"]), n(&["a", "a"]), n(&["c"])), (2, 2, 1, 1, 0));
        let mut held = vec![];
        ["a", "b", "c", "d", "a"].iter().for_each(|k| hold(&mut held, k));
        assert_eq!(held, ["b", "c"]);
        hold(&mut held, "");
        assert!(held.is_empty());
    }

    #[test]
    fn overlay_reset_keeps_the_rest() {
        let s = Settings { ov_bg: 85, ov_scout: false, theme: "light".into(), ..Default::default() };
        let r = reset_overlays(&s);
        assert_eq!((r.ov_bg, r.ov_scout, r.theme.as_str()), (50, true, "light"));
    }

    #[test]
    fn every_overlay_has_a_switch() {
        let mut s = Settings::default();
        assert!(OVERLAYS.iter().flat_map(|x| x.1).all(|o| flag(&mut s, o.set).is_some()));
    }

    use serde_json::json;
    use slint::Model;

    #[test]
    fn avatars_catalog_loads() {
        assert!(catalog().len() >= 2);
        assert!(catalog()[0]["items"].as_array().unwrap().len() > 10);
    }

    #[test]
    fn photo_is_cropped() {
        let mut out = std::io::Cursor::new(vec![]);
        image::RgbaImage::new(400, 200).write_to(&mut out, image::ImageFormat::Png).unwrap();
        let url = avatar_from_bytes(out.get_ref()).unwrap();
        let back = crate::images::parse_data_url(&url).unwrap();
        let im = image::load_from_memory(&back).unwrap();
        assert_eq!((im.width(), im.height()), (256, 256));
    }

    #[test]
    fn deck() {
        let t = TftData::default();
        let k = json!({"name": {"fr_FR": "Deck"}, "stat": {"opTier": "S", "label": {"avgPlacement": 3.5, "top4Rate": 0.6, "winRate": 0.2, "pickRate": 0.1}}, "units": [{"key": "A", "tier": 2, "items": [], "isCore": true}], "traits": {"T": 3, "Z": 0}, "badge": [{"key": "difficulty", "value": 3}]});
        let v = deck_view(&k, &t);
        assert_eq!(v.tier_tone, 2);
        assert_eq!(v.name.as_str(), "Deck");
        assert_eq!(v.stats.row_data(0).unwrap().value.as_str(), "3,50");
        assert_eq!(v.traits.row_data(0).unwrap().row_count(), 1);
    }

    #[test]
    fn prefixes() {
        assert_eq!(trim_prefix("TFT15_Ahri"), "Ahri");
        assert_eq!(trim_prefix("Set15_Mage"), "Mage");
    }
}
