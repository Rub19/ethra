use crate::annee::Past;
use crate::lang::Tr;
use crate::cs2::{mode as cs_mode, place, pretty, Played};
use crate::text::{ago, d1, d2, fr, now_ms, pct0, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, stat, store, App, GsData, GsGame, GsLine, GsList, GsMode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const DL: &str = "https://api.deadlock-api.com/v1";
const RELAY: &str = "https://kairo.ethone.dev/api/stats-";
const BASE_ID: i64 = 76_561_197_960_265_728;
const DAY: i64 = 86_400_000;

#[derive(Default)]
pub struct StatsState {
    game: String,
    data: HashMap<&'static str, Arc<Value>>,
    err: String,
    busy: bool,
    edit: bool,
    recent: bool,
    plat: String,
    msg: String,
    seq: u64,
    who: Option<i64>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Account {
    name: String,
    plat: String,
}

struct Guide {
    title: Tr,
    text: Tr,
    steps: [Tr; 3],
    link: &'static str,
    name: Tr,
    plats: &'static [(&'static str, &'static str)],
}

const STEAM: Guide = Guide {
    title: Tr("Tes vraies stats Counter-Strike", "Your real Counter-Strike stats"),
    text: Tr("Kairo lit déjà ces stats pour toi. Tu peux aussi utiliser ta propre clé Steam : il lit tes kills, ta précision, tes armes et tes cartes depuis tes débuts.", "Kairo already reads these stats for you. You can also use your own Steam key: it reads your kills, accuracy, weapons and maps since you started."),
    steps: [Tr("Ouvre la page des clés Steam et connecte-toi.", "Open the Steam key page and sign in."), Tr("Dans « Nom de domaine », écris kairo, puis valide.", "Under \"Domain Name\", type kairo, then confirm."), Tr("Copie la clé et colle-la ici. Ne la donne à personne.", "Copy the key and paste it here. Don't give it to anyone.")],
    link: "https://steamcommunity.com/dev/apikey",
    name: Tr("", ""),
    plats: &[],
};
const FORTNITE: Guide = Guide {
    title: Tr("Voir tes stats Fortnite", "See your Fortnite stats"),
    text: Tr("Écris ton pseudo Epic, c'est tout. Tes stats doivent être publiques dans Fortnite.", "Type your Epic name, that's all. Your stats must be public in Fortnite."),
    steps: [Tr("Dans Fortnite, ouvre les paramètres de confidentialité du compte.", "In Fortnite, open the account privacy settings."), Tr("Rends tes stats de carrière publiques.", "Make your career stats public."), Tr("Écris ton pseudo Epic ici. La clé n'est pas obligatoire.", "Type your Epic name here. The key is optional.")],
    link: "https://dash.fortnite-api.com/account",
    name: Tr("Ton pseudo Epic", "Your Epic name"),
    plats: &[("epic", "Epic"), ("psn", "PlayStation"), ("xbl", "Xbox")],
};
const APEX: Guide = Guide {
    title: Tr("Voir ton rang et tes légendes", "See your rank and legends"),
    text: Tr("Écris ton pseudo EA, c'est tout. Les stats viennent d'Apex Legends Status.", "Type your EA name, that's all. The stats come from Apex Legends Status."),
    steps: [Tr("Écris ton pseudo EA, même si tu joues sur Steam.", "Type your EA name, even if you play on Steam."), Tr("Choisis ta plateforme.", "Pick your platform."), Tr("La clé n'est pas obligatoire.", "The key is optional.")],
    link: "https://apexlegendsapi.com/auth",
    name: Tr("Ton pseudo EA", "Your EA name"),
    plats: &[("PC", "PC"), ("PS4", "PlayStation"), ("X1", "Xbox")],
};
const RIVALS: Guide = Guide {
    title: Tr("Voir ton rang et tes héros", "See your rank and heroes"),
    text: Tr("Écris ton pseudo, c'est tout. Les stats viennent de rivalstracker.com.", "Type your name, that's all. The stats come from rivalstracker.com."),
    steps: [Tr("Écris ton pseudo ou ton numéro de joueur.", "Type your name or your player number."), Tr("Ton profil doit être public dans le jeu.", "Your profile must be public in the game."), Tr("Kairo montre ton rang, tes héros et tes dernières parties.", "Kairo shows your rank, your heroes and your latest games.")],
    link: "",
    name: Tr("Ton pseudo ou ton numéro de joueur", "Your name or player number"),
    plats: &[],
};

const DOTA: Guide = Guide {
    title: Tr("Voir les stats d'un joueur Dota 2", "See a Dota 2 player's stats"),
    text: Tr("Sans rien écrire, Kairo prend le compte Steam de ce PC. Écris un pseudo pour chercher un autre joueur. Les stats viennent d'OpenDota.", "If you leave this empty, Kairo uses this PC's Steam account. Type a name to look for another player. The stats come from OpenDota."),
    steps: [Tr("Écris un pseudo Steam, un numéro d'ami Dota ou le lien d'un profil Steam.", "Type a Steam name, a Dota friend ID or a Steam profile link."), Tr("Si plusieurs joueurs ont ce pseudo, choisis le bon dans la liste.", "If several players share that name, pick the right one from the list."), Tr("Dans Dota 2, coche « Rendre disponibles les données des matchs publics » : sinon tes parties restent cachées.", "In Dota 2, turn on \"Expose Public Match Data\": otherwise your games stay hidden.")],
    link: "",
    name: Tr("Pseudo, numéro d'ami ou lien Steam", "Name, friend ID or Steam link"),
    plats: &[],
};

fn dota_target(who: Option<i64>, acc: &Account, me: Option<i64>) -> Option<i64> {
    who.or_else(|| crate::dota::number_of(&acc.name)).or_else(|| crate::dota::number_of(&acc.plat)).or(me.filter(|_| acc.name.is_empty()))
}

const TETRIO: Guide = Guide {
    title: Tr("Voir ton rang TETR.IO", "See your TETR.IO rank"),
    text: Tr("Écris ton pseudo TETR.IO, c'est tout. Ces données sont publiques.", "Type your TETR.IO name, that's all. This data is public."),
    steps: [Tr("Écris ton pseudo exact.", "Type your exact name."), Tr("Joue en Tetra League pour avoir un rang.", "Play Tetra League to get a rank."), Tr("Kairo montre ton rang, tes records et tes derniers duels.", "Kairo shows your rank, your records and your latest duels.")],
    link: "",
    name: Tr("Ton pseudo TETR.IO", "Your TETR.IO name"),
    plats: &[],
};

const CHESS: Guide = Guide {
    title: Tr("Voir ton classement d'échecs", "See your chess rating"),
    text: Tr("Écris ton pseudo Chess.com ou Lichess, c'est tout. Ces données sont publiques.", "Type your Chess.com or Lichess name, that's all. This data is public."),
    steps: [Tr("Choisis ton site.", "Pick your site."), Tr("Écris ton pseudo.", "Type your name."), Tr("Kairo montre ton classement, tes cadences et tes dernières parties.", "Kairo shows your rating, your time controls and your latest games.")],
    link: "",
    name: Tr("Ton pseudo", "Your name"),
    plats: &[("chesscom", "Chess.com"), ("lichess", "Lichess")],
};

fn guide(game: &str) -> Option<&'static Guide> {
    match game {
        "echecs" => Some(&CHESS),
        "tetrio" => Some(&TETRIO),
        "dota" => Some(&DOTA),
        "cs2" => Some(&STEAM),
        "fortnite" => Some(&FORTNITE),
        "apex" => Some(&APEX),
        "rivals" => Some(&RIVALS),
        _ => None,
    }
}

fn key_slot(game: &str) -> String {
    format!("rw-cle-{}", if game == "cs2" { "steam" } else { game })
}

fn account_slot(game: &str) -> String {
    format!("rw-joueur-{game}")
}

fn key_of(game: &str) -> Option<String> {
    store::get(&key_slot(game)).filter(|k| !k.is_empty())
}

fn account(game: &str) -> Account {
    store::load(&account_slot(game)).unwrap_or_default()
}

fn ready(game: &str) -> bool {
    if game == "dota" && crate::page_jeux::steam_id().is_some() {
        return true;
    }
    match guide(game) {
        Some(g) => g.name.is_empty() || !account(game).name.is_empty(),
        None => true,
    }
}

fn masked(key: &str) -> String {
    let n = key.chars().count();
    if n < 12 {
        return "••••".into();
    }
    format!("••••{}", key.chars().skip(n - 4).collect::<String>())
}

fn valid_key(key: &str) -> bool {
    (8..=200).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
}

enum Job {
    Keep(String),
    Json(reqwest::Url, Option<(&'static str, String)>),
    Profile(i64),
    Badges(i64, &'static str),
    Heroes,
    Chess(String, String),
}

struct Source {
    key: &'static str,
    disk: String,
    job: Job,
    must: bool,
}

fn address(base: &str, query: &[(&str, &str)]) -> Option<reqwest::Url> {
    reqwest::Url::parse_with_params(base, query).ok()
}

fn sources(st: &StatsState) -> Vec<Source> {
    let game = st.game.as_str();
    let me = crate::page_jeux::steam_id();
    let mut out = vec![];
    let keep = |key, url: String| Source { key, disk: format!("json:{url}"), job: Job::Keep(url), must: false };
    let mut json = |key: &'static str, disk: String, url: Option<reqwest::Url>, head: Option<(&'static str, String)>, must: bool| {
        if let Some(url) = url {
            out.push(Source { key, disk, job: Job::Json(url, head), must });
        }
    };
    let key = key_of(game).filter(|_| ready(game));
    let acc = account(game);
    match (game, me, &key) {
        ("echecs", _, _) if ready(game) => out.push(Source { key: "joueur", disk: format!("stats:echecs:{}:{}", acc.plat, acc.name), job: Job::Chess(acc.plat.clone(), acc.name.trim().to_string()), must: true }),
        ("deadlock", Some(id), _) => {
            let who = id.to_string();
            json("moi", format!("stats:dl:moi:{id}"), address(&format!("{DL}/players/steam"), &[("account_ids", who.as_str())]), None, false);
            json("rang", format!("stats:dl:rang:{id}"), address(&format!("{DL}/players/{id}/rank"), &[]), None, false);
            json("parties", format!("stats:dl:parties:{id}"), address(&format!("{DL}/players/{id}/match-history"), &[]), None, true);
            json("precision", format!("stats:dl:heros:{id}"), address(&format!("{DL}/players/hero-stats"), &[("account_ids", who.as_str())]), None, false);
            out.push(keep("heros", format!("{DL}/assets/heroes?language={}&only_active=true", crate::lang::full())));
            out.push(keep("rangs", format!("{DL}/assets/ranks?language={}", crate::lang::full())));
        }
        ("tetrio", _, _) if ready(game) => {
            let name = acc.name.trim().to_lowercase();
            let base = if crate::tetrio::valid(&name) { format!("{}/{name}", crate::tetrio::API) } else { format!("{}/-", crate::tetrio::API) };
            for (key, path, must) in [("joueur", "", true), ("ligue", "/summaries/league", true), ("sprint", "/summaries/40l", false), ("blitz", "/summaries/blitz", false), ("zenith", "/summaries/zenith", false), ("parties", "/records/league/recent?limit=20", false)] {
                json(key, format!("stats:tetrio:{key}:{name}"), address(&format!("{base}{path}"), &[]), None, must);
            }
        }
        ("dota", _, _) => {
            use crate::dota::API;
            if let Some(id) = dota_target(st.who, &acc, me) {
                let base = format!("{API}/players/{id}");
                let (span, query): (&str, Vec<(&str, &str)>) = if st.recent { ("30", vec![("significant", "0"), ("date", "30")]) } else { ("", vec![("significant", "0")]) };
                json("joueur", format!("stats:dota:joueur:{id}"), address(&base, &[]), None, true);
                let mut fields = vec![("limit", "20"), ("significant", "0")];
                fields.extend(["hero_id", "player_slot", "radiant_win", "game_mode", "kills", "deaths", "assists", "duration", "start_time", "item_0", "item_1", "item_2", "item_3", "item_4", "item_5"].map(|f| ("project", f)));
                json("parties", format!("stats:dota:liste:{id}"), address(&format!("{base}/matches"), &fields), None, false);
                for (key, path) in [("bilan", "wl"), ("miens", "heroes"), ("totaux", "totals"), ("modes", "counts")] {
                    json(key, format!("stats:dota:{key}:{id}:{span}"), address(&format!("{base}/{path}"), &query), None, key == "bilan");
                }
                out.push(keep("heros", format!("{API}/heroStats")));
                out.push(keep("objets", format!("{API}/constants/items")));
            } else if !acc.name.is_empty() {
                json("recherche", format!("stats:dota:recherche:{}", acc.name), address(&format!("{API}/search"), &[("q", acc.name.as_str())]), None, true);
            }
        }
        ("fortnite", _, Some(k)) => {
            let span = if st.recent { "season" } else { "lifetime" };
            json("joueur", format!("stats:fn:{}:{}:{span}", acc.plat, acc.name), address("https://fortnite-api.com/v2/stats/br/v2", &[("name", acc.name.as_str()), ("accountType", acc.plat.as_str()), ("timeWindow", span)]), Some(("Authorization", k.clone())), true);
        }
        ("fortnite", _, None) if ready(game) => {
            let span = if st.recent { "season" } else { "lifetime" };
            json("joueur", format!("stats:fn:{}:{}:{span}", acc.plat, acc.name), address(&format!("{RELAY}fortnite"), &[("name", acc.name.as_str()), ("plat", acc.plat.as_str()), ("span", span)]), None, true);
        }
        ("apex", _, None) if ready(game) => json("joueur", format!("stats:apex:{}:{}", acc.plat, acc.name), address(&format!("{RELAY}apex"), &[("name", acc.name.as_str()), ("plat", acc.plat.as_str())]), None, true),
        ("rivals", _, _) if ready(game) => {
            json("joueur", format!("stats:rivals:{}", acc.name), address(&format!("{RELAY}rivals"), &[("name", acc.name.as_str())]), None, true);
            out.push(Source { key: "heros", disk: "json:plus:rivals".into(), job: Job::Heroes, must: false });
        }
        ("cs2", Some(id), None) => {
            let who = (id + BASE_ID).to_string();
            for part in ["joueur", "heures"] {
                json(part, format!("stats:{}:{id}", if part == "joueur" { "cs2" } else { part }), address(&format!("{RELAY}cs2"), &[("id", who.as_str()), ("part", part)]), None, part == "joueur");
            }
        }
        ("apex", _, Some(k)) => json("joueur", format!("stats:apex:{}:{}", acc.plat, acc.name), address("https://api.apexlegendsstatus.com/bridge", &[("player", acc.name.as_str()), ("platform", acc.plat.as_str())]), Some(("Authorization", k.clone())), true),
        ("cs2", Some(id), Some(k)) => {
            let who = (id + BASE_ID).to_string();
            json("joueur", format!("stats:cs2:{id}"), address("https://api.steampowered.com/ISteamUserStats/GetUserStatsForGame/v2/", &[("appid", "730"), ("steamid", who.as_str())]), Some(("x-webapi-key", k.clone())), true);
            json("heures", format!("stats:heures:{id}"), address("https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/", &[("steamid", who.as_str()), ("include_played_free_games", "1")]), Some(("x-webapi-key", k.clone())), false);
        }
        _ => {}
    }
    if let Some(id) = me.filter(|_| ["cs2", "apex", "rivals"].contains(&game)) {
        out.push(Source { key: "steam", disk: format!("stats:steam:{id}"), job: Job::Profile(id), must: false });
        if game != "cs2" {
            let app = if game == "apex" { "1172470" } else { "2767030" };
            out.push(Source { key: "succes", disk: format!("stats:succes:{app}:{id}"), job: Job::Badges(id, app), must: false });
        } else {
            out.push(keep("armes", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/base_weapons.json".into()));
        }
    }
    out
}

fn client() -> &'static reqwest::Client {
    static WEB: OnceLock<reqwest::Client> = OnceLock::new();
    WEB.get_or_init(|| reqwest::Client::builder().user_agent("Kairo").redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(6)).timeout(Duration::from_secs(25)).build().unwrap_or_default())
}

async fn ask(url: reqwest::Url, head: Option<(&'static str, String)>) -> Result<String, String> {
    let mut req = client().get(url);
    if let Some((name, value)) = head {
        req = req.header(name, value);
    }
    let res = req.send().await.map_err(|_| "réseau".to_string())?;
    let status = res.status();
    if !status.is_success() {
        return Err(status.as_u16().to_string());
    }
    res.text().await.map_err(|_| "réseau".to_string())
}

async fn run(job: Job) -> Result<Value, String> {
    let bad = || "format".to_string();
    match job {
        Job::Keep(url) => crate::net::json_url(&url).await,
        Job::Chess(site, name) => {
            use crate::echecs;
            if !echecs::valid(&name) {
                return Err("404".into());
            }
            let page = |url: String, head| async move { ask(address(&url, &[]).ok_or_else(bad)?, head).await };
            let read = |t: String| serde_json::from_str::<Value>(&t).map_err(|_| bad());
            if site == "lichess" {
                let user = read(page(format!("https://lichess.org/api/user/{name}"), None).await?)?;
                let games = match address(&format!("https://lichess.org/api/games/user/{name}"), &[("max", "20"), ("moves", "true"), ("opening", "true")]) {
                    Some(u) => ask(u, Some(("accept", "application/x-ndjson".into()))).await.unwrap_or_default(),
                    None => String::new(),
                };
                return Ok(echecs::lichess(&user, &games));
            }
            let base = format!("https://api.chess.com/pub/player/{}", name.to_lowercase());
            let player = read(page(base.clone(), None).await?)?;
            let stats = read(page(format!("{base}/stats"), None).await?)?;
            let list = page(format!("{base}/games/archives"), None).await.ok().and_then(|t| read(t).ok()).unwrap_or_default();
            let mut months = vec![];
            for url in list["archives"].as_array().into_iter().flatten().rev().filter_map(Value::as_str).filter(|u| u.starts_with("https://api.chess.com/pub/player/")).take(2) {
                if let Some(m) = page(url.to_string(), None).await.ok().and_then(|t| read(t).ok()) {
                    months.push(m);
                }
                if months.iter().map(|m| m["games"].as_array().map_or(0, Vec::len)).sum::<usize>() >= 20 {
                    break;
                }
            }
            Ok(echecs::chesscom(&player, &stats, &months))
        }
        Job::Heroes => crate::jeux_plus::load("rivals").await,
        Job::Json(url, head) => {
            let v: Value = serde_json::from_str(&ask(url, head).await?).map_err(|_| bad())?;
            if v["Error"].is_string() { Err("404".into()) } else { Ok(v) }
        }
        Job::Profile(id) => {
            let url = address(&format!("https://steamcommunity.com/profiles/{}", id + BASE_ID), &[("xml", "1")]).ok_or_else(bad)?;
            steam_profile(&ask(url, None).await?).ok_or_else(bad)
        }
        Job::Badges(id, app) => {
            let url = address(&format!("https://steamcommunity.com/profiles/{}/stats/{app}", id + BASE_ID), &[("xml", "1")]).ok_or_else(bad)?;
            steam_badges(&ask(url, None).await?).ok_or_else(bad)
        }
    }
}

fn explain(game: &str, e: &str) -> String {
    match e.split(' ').next().unwrap_or_default() {
        "401" => tr!("La clé est refusée. Vérifie que tu l'as copiée en entier.", "The key was refused. Check that you copied all of it.").into(),
        "403" if game == "fortnite" => tr!("Tes stats Fortnite sont privées. Dans le jeu, ouvre les paramètres de confidentialité du compte et rends tes stats de carrière publiques.", "Your Fortnite stats are private. In the game, open the account privacy settings and make your career stats public.").into(),
        "403" if game == "cs2" => tr!("Steam refuse. Vérifie ta clé, et mets « Détails des jeux » en public dans la confidentialité de ton profil Steam.", "Steam refused. Check your key, and set \"Game details\" to public in your Steam profile privacy settings.").into(),
        "403" => tr!("Le site refuse ta clé. Vérifie-la, ou relie ton compte Discord au site s'il le demande.", "The site refused your key. Check it, or link your Discord account to the site if it asks for it.").into(),
        "404" => tr!("Joueur introuvable. Vérifie ton pseudo et ta plateforme.", "Player not found. Check your name and platform.").into(),
        "501" => tr!("Ces stats ne sont pas encore ouvertes sur le site Kairo. Tu peux mettre ta propre clé avec le bouton Modifier.", "These stats aren't available on the Kairo site yet. You can use your own key with the Edit button.").into(),
        "429" => tr!("Trop de demandes d'un coup. Attends une minute, puis réessaie.", "Too many requests at once. Wait a minute, then try again.").into(),
        "format" => tr!("Le site a répondu quelque chose d'inattendu. Réessaie plus tard.", "The site returned something unexpected. Try again later.").into(),
        c if c.len() == 3 && c.starts_with('5') => tr!("Le site des stats est en panne. Réessaie plus tard.", "The stats site is down. Try again later.").into(),
        "réseau" => tr!("Pas de réseau, ou le site ne répond pas.", "No network, or the site isn't responding.").into(),
        _ => tr!("Le chargement a échoué. Réessaie plus tard.", "Loading failed. Try again later.").into(),
    }
}

fn choose(who: Option<i64>) {
    let acc = account("dota");
    if let (Some(id), false) = (who, acc.name.is_empty()) {
        if dota_target(None, &acc, None).is_none() {
            store::save(&account_slot("dota"), &Account { plat: id.to_string(), ..acc });
        }
    }
}

pub fn open(a: &mut App, game: &str, who: Option<i64>) {
    if game == "dota" {
        choose(who);
    }
    let recent = a.gs.recent && a.gs.game == game;
    let acc = account(game);
    let plat = if acc.plat.is_empty() { guide(game).and_then(|g| g.plats.first()).map(|p| p.0.to_string()).unwrap_or_default() } else { acc.plat };
    a.gs = StatsState { game: game.into(), seq: a.gs.seq + 1, recent, plat, who, ..Default::default() };
    a.data().set_gs_key(ss(""));
    a.data().set_gs_name(ss(acc.name));
    load(a);
}

fn load(a: &mut App) {
    let list = sources(&a.gs);
    a.gs.busy = list.iter().any(|s| s.must);
    let (seq, game) = (a.gs.seq, a.gs.game.clone());
    render(a);
    if list.is_empty() {
        return;
    }
    spawn(async move {
        let disks: Vec<(&'static str, String)> = list.iter().map(|s| (s.key, s.disk.clone())).collect();
        let old = tokio::task::spawn_blocking(move || disks.into_iter().filter_map(|(k, d)| Some((k, crate::net::disk_json(&d)?))).collect::<Vec<_>>()).await.unwrap_or_default();
        on_ui(move |a| {
            if a.gs.seq == seq && !old.is_empty() {
                for (k, v) in old {
                    a.gs.data.entry(k).or_insert_with(|| Arc::new(v));
                }
                render(a);
            }
        });
        let mut set = tokio::task::JoinSet::new();
        for s in list {
            set.spawn(async move {
                let own = !matches!(s.job, Job::Keep(_) | Job::Heroes);
                let got = run(s.job).await;
                if let (true, Ok(v)) = (own, &got) {
                    let (path, v) = (crate::images::disk(&s.disk), v.clone());
                    let _ = tokio::task::spawn_blocking(move || crate::net::write_json(&path, &v)).await;
                }
                (s.key, s.must, got)
            });
        }
        let got = set.join_all().await;
        on_ui(move |a| {
            if a.gs.seq != seq {
                return;
            }
            a.gs.busy = false;
            let fine = got.iter().all(|x| !x.1 || x.2.is_ok());
            for (k, must, r) in got {
                match r {
                    Ok(v) => {
                        a.gs.data.insert(k, Arc::new(v));
                    }
                    Err(e) if must => a.gs.err = explain(&game, &e),
                    Err(_) => {}
                }
            }
            if fine {
                learn(&a.gs);
            }
            render(a);
        });
    });
}

pub fn owner(game: &str) -> Option<String> {
    let me = crate::page_jeux::steam_id();
    match game {
        "deadlock" => me.map(|i| i.to_string()),
        "cs2" => me.map(|i| (i + BASE_ID).to_string()),
        "dota" => dota_target(None, &account(game), me).map(|i| i.to_string()),
        _ => Some(account(game)).filter(|a| !a.name.is_empty()).map(|a| format!("{}:{}", a.plat, a.name.trim().to_lowercase())),
    }
}

fn past(game: &str, get: &dyn Fn(&str) -> Arc<Value>) -> Vec<(Past, String)> {
    let who = |v: &Value| if truth(v) { 1 } else { 2 };
    let int = |v: &Value| num(v) as i64;
    let named = |names: &HashMap<String, (String, String)>, m: &Value| names.get(&m["hero_id"].to_string()).cloned().unwrap_or_default();
    match game {
        "deadlock" => {
            let names = heroes(&get("heros"));
            list(&get("parties"))
                .filter(|m| dl_counts(m))
                .map(|m| {
                    let (name, icon) = named(&names, m);
                    (Past { at: int(&m["start_time"]) * 1000, win: if m["match_result"] == m["player_team"] { 1 } else { 2 }, name, k: int(&m["player_kills"]), d: int(&m["player_deaths"]), a: int(&m["player_assists"]), secs: int(&m["match_duration_s"]) }, icon)
                })
                .collect()
        }
        "dota" => {
            let names = crate::dota::heroes(&get("heros"));
            list(&get("parties"))
                .map(|m| {
                    let (name, icon) = named(&names, m);
                    (Past { at: int(&m["start_time"]) * 1000, win: if dota_won(m) { 1 } else { 2 }, name, k: int(&m["kills"]), d: int(&m["deaths"]), a: int(&m["assists"]), secs: int(&m["duration"]) }, icon)
                })
                .collect()
        }
        "rivals" => {
            let faces = get("heros");
            list(&get("joueur")["match_history"])
                .filter(|m| m.is_object())
                .map(|m| {
                    let x = &m["player_performance"];
                    let known = &faces["heroes"][x["hero_id"].as_i64().map(|i| i.to_string()).unwrap_or_else(|| text(&x["hero_id"]).to_string())];
                    let name = known["name"].as_str().map(String::from).unwrap_or_else(|| crate::jeux_plus::title_case(text(&x["hero_name"])));
                    (Past { at: int(&m["match_time_stamp"]) * 1000, win: who(&x["is_win"]), name, k: int(&x["kills"]), d: int(&x["deaths"]), a: int(&x["assists"]), secs: num(&m["match_duration"]).max(num(&m["duration"])) as i64 }, text(&known["image"]).to_string())
                })
                .collect()
        }
        "tetrio" => crate::tetrio::past(&get("joueur"), &get("parties")),
        "echecs" => {
            let v = get("joueur");
            let seen = if v["seen"].is_array() { &v["seen"] } else { &v["games"] };
            list(seen).map(|g| (Past { at: int(&g["at"]), win: int(&g["result"]), name: crate::echecs::speed(text(&g["mode"])).into(), ..Default::default() }, String::new())).collect()
        }
        _ => vec![],
    }
}

fn learn(st: &StatsState) {
    let game = st.game.as_str();
    let Some(who) = owner(game).filter(|_| st.who.is_none() && !st.data.contains_key("recherche")) else { return };
    let get = |k: &str| st.data.get(k).cloned().unwrap_or_default();
    if game == "fortnite" && !st.recent {
        let all = &get("joueur")["data"]["stats"]["all"]["overall"];
        crate::annee::totals(game, &who, [num(&all["matches"]) as i64, num(&all["wins"]) as i64]);
        return;
    }
    crate::annee::learn(game, &who, past(game, &get).into_iter().filter(|p| p.0.at > 0).collect());
}

async fn fetch(game: &'static str) {
    let st = StatsState { game: game.into(), plat: account(game).plat, ..Default::default() };
    let mut data = HashMap::new();
    for s in sources(&st).into_iter().filter(|s| s.must || ["parties", "heros"].contains(&s.key)) {
        match run(s.job).await {
            Ok(v) => {
                data.insert(s.key, Arc::new(v));
            }
            Err(_) if s.must => return,
            Err(_) => {}
        }
    }
    learn(&StatsState { data, ..st });
}

pub async fn dota_year(year: i32) {
    let Some(id) = owner("dota") else { return };
    let days = (now_ms() - chrono::NaiveDate::from_ymd_opt(year, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)).map_or(0, |d| d.and_utc().timestamp_millis())) / DAY + 1;
    let days = days.to_string();
    let mut fields = vec![("significant", "0"), ("date", days.as_str())];
    fields.extend(["hero_id", "player_slot", "radiant_win", "kills", "deaths", "assists", "duration", "start_time"].map(|f| ("project", f)));
    let Some(url) = address(&format!("{}/players/{id}/matches", crate::dota::API), &fields) else { return };
    let (all, names) = tokio::join!(run(Job::Json(url, None)), run(Job::Keep(format!("{}/heroStats", crate::dota::API))));
    let (Ok(all), Ok(names)) = (all, names) else { return };
    let (all, names) = (Arc::new(all), Arc::new(names));
    crate::annee::learn("dota", &id, past("dota", &|k| if k == "heros" { names.clone() } else { all.clone() }));
}

pub fn daily() {
    if ["KAIRO_E2E", "KAIRO_SCRIPT", "KAIRO_FAKE"].iter().any(|k| std::env::var(k).is_ok()) {
        return;
    }
    spawn(async {
        tokio::time::sleep(std::time::Duration::from_secs(90)).await;
        loop {
            crate::annee::sweep();
            for game in ["deadlock", "dota", "rivals", "echecs", "tetrio", "fortnite"] {
                if ready(game) && crate::annee::accounts(game) {
                    fetch(game).await;
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(12 * 3600)).await;
        }
    });
}

fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let s = &xml[from..];
    let s = s[..s.find(&format!("</{name}>"))?].trim();
    Some(s.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(s))
}

fn plain(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}

fn steam_profile(xml: &str) -> Option<Value> {
    let xml = &xml[xml.find("<profile>")?..];
    Some(json!({"name": plain(tag(xml, "steamID")?), "avatar": tag(xml, "avatarFull"), "public": tag(xml, "privacyState") == Some("public")}))
}

fn steam_badges(xml: &str) -> Option<Value> {
    let xml = &xml[xml.find("<playerstats>")?..];
    let all: Vec<Value> = xml
        .split("<achievement ")
        .skip(1)
        .filter_map(|p| Some(json!({"done": p.starts_with("closed=\"1\""), "icon": tag(p, "iconClosed"), "name": plain(tag(p, "name")?), "text": plain(tag(p, "description").unwrap_or_default()), "at": tag(p, "unlockTimestamp").and_then(|t| t.parse::<i64>().ok())})))
        .collect();
    Some(json!({"public": tag(xml, "privacyState") == Some("public"), "hours": tag(xml, "hoursPlayed").and_then(|h| h.replace(',', "").parse::<f64>().ok()), "all": all}))
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.replace(',', "").parse().ok())).or_else(|| v.get("value").map(num)).unwrap_or(0.0)
}

fn truth(v: &Value) -> bool {
    v.as_bool().or_else(|| v["is_win"].as_bool()).unwrap_or(false)
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Sum {
    n: f64,
    w: f64,
    k: f64,
    d: f64,
    a: f64,
}

impl Sum {
    fn add(&mut self, w: bool, k: f64, d: f64, a: f64) {
        self.n += 1.0;
        self.w += f64::from(u8::from(w));
        self.k += k;
        self.d += d;
        self.a += a;
    }

    fn wr(&self) -> f64 {
        self.w / self.n.max(1.0)
    }

    fn kd(&self) -> f64 {
        self.k / self.d.max(1.0)
    }

    fn kda(&self) -> f64 {
        (self.k + self.a) / self.d.max(1.0)
    }

    fn mode(&self, title: &str) -> GsMode {
        GsMode { title: ss(title), sub: ss(count(self.n, tr!("partie", "game"))), value: ss(pct0(self.wr())), label: ss(tr!("de victoires", "win rate")), tone: good(self.wr() >= 0.5), bar: self.wr() as f32, stats: ms(vec![stat(d2(self.kda()), "KDA", 0), stat(d1(self.k / self.n.max(1.0)), "Kills", 0), stat(d1(self.d / self.n.max(1.0)), tr!("Morts", "Deaths"), 0)]) }
    }
}

fn count(n: f64, word: &str) -> String {
    format!("{} {word}{}", fr(n as i64), crate::lang::s(n as usize))
}

fn sorted(all: Vec<(String, Sum)>) -> Vec<(String, Sum)> {
    let mut all = all;
    all.sort_by(|x, y| y.1.n.total_cmp(&x.1.n).then(x.0.cmp(&y.0)));
    all
}

fn group<T>(items: &[T], name: impl Fn(&T) -> String, add: impl Fn(&T, &mut Sum)) -> Vec<(String, Sum)> {
    let mut all: HashMap<String, Sum> = HashMap::new();
    for x in items {
        add(x, all.entry(name(x)).or_default());
    }
    sorted(all.into_iter().collect())
}

fn dl_mode(m: &Value) -> &'static str {
    match (m["game_mode"].as_i64(), m["match_mode"].as_i64()) {
        (Some(4), _) => tr!("Bagarre de rue", "Street Brawl"),
        (_, Some(4)) => tr!("Classé", "Ranked"),
        _ => "Normal",
    }
}

fn dl_counts(m: &Value) -> bool {
    !matches!(m["match_mode"].as_i64(), Some(2 | 3 | 5 | 6)) && m["player_match_outcome"] != 5
}

fn dl_add(m: &Value, s: &mut Sum) {
    s.add(m["match_result"] == m["player_team"], num(&m["player_kills"]), num(&m["player_deaths"]), num(&m["player_assists"]));
}

fn heroes(v: &Value) -> HashMap<String, (String, String)> {
    list(v).map(|h| (h["id"].to_string(), (text(&h["name"]).to_string(), text(&h["images"]["icon_image_small"]).to_string()))).collect()
}

fn deadlock(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, recent: bool, now: i64) {
    let (me, history, names, rank, ranks) = (get("moi"), get("parties"), heroes(&get("heros")), get("rang"), get("rangs"));
    out.name = ss(me[0]["personaname"].as_str().unwrap_or(tr!("Ton compte Steam", "Your Steam account")));
    out.avatar = ss(text(&me[0]["avatarfull"]));
    let badge = rank["badge"].as_i64().unwrap_or(0);
    if let Some(r) = list(&ranks).find(|r| badge > 0 && r["tier"].as_i64() == Some(badge / 10)) {
        out.rank = ss(format!("{} {}", text(&r["name"]), badge % 10));
        out.rank_sub = ss(tr!("Rang actuel", "Current rank"));
        out.badge = ss(text(&r["images"]["large"]));
    }
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis tes débuts", "All time"), !recent), opt("gs-span:30", tr!("30 derniers jours", "Last 30 days"), recent)]);
    let games: Vec<&Value> = list(&history).filter(|m| dl_counts(m) && (!recent || num(&m["start_time"]) as i64 * 1000 > now - 30 * DAY)).collect();
    if games.is_empty() {
        if history.is_array() {
            (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if recent { tr!("Rien sur les 30 derniers jours. Regarde depuis tes débuts.", "Nothing in the last 30 days. Try all time.") } else { tr!("deadlock-api.com ne connaît pas encore de partie pour ton compte Steam. Joue une partie, puis reviens.", "deadlock-api.com has no games for your Steam account yet. Play a game, then come back.") }));
        }
        return;
    }
    let mut all = Sum::default();
    games.iter().for_each(|m| dl_add(m, &mut all));
    let total = |k: &str| games.iter().map(|m| num(&m[k])).sum::<f64>();
    let minutes = (total("match_duration_s") / 60.0).max(1.0);
    out.sub = ss(tf!("{}, {} heures en partie", "{}, {} hours in game", count(all.n, tr!("partie", "game")), fr((minutes / 60.0) as i64)));
    out.big = stat(pct1(all.wr()), tr!("de victoires", "win rate"), good(all.wr() >= 0.5));
    let mut stats = vec![stat(d2(all.kda()), "KDA", 0), stat(format!("{} / {} / {}", d1(all.k / all.n), d1(all.d / all.n), d1(all.a / all.n)), tr!("Par partie", "Per game"), 0), stat(fr((total("net_worth") / minutes) as i64), tr!("Âmes par minute", "Souls per minute"), 0)];
    let shots = get("precision");
    let weight: f64 = list(&shots).map(|h| num(&h["matches_played"])).sum();
    if weight > 0.0 && !recent {
        stats.push(stat(pct0(list(&shots).map(|h| num(&h["accuracy"]) * num(&h["matches_played"])).sum::<f64>() / weight), tr!("Précision", "Accuracy"), 0));
    }
    out.stats = ms(stats);
    out.strip = ms(games.iter().take(20).map(|m| m["match_result"] == m["player_team"]).collect());
    out.modes = ms(group(&games, |m| dl_mode(m).into(), |m, s| dl_add(m, s)).iter().map(|(k, s)| s.mode(k)).collect());
    let by = group(&games, |m| m["hero_id"].to_string(), |m, s| dl_add(m, s));
    let top = by.first().map(|x| x.1.n).unwrap_or(1.0);
    out.right = ms(vec![GsList {
        title: ss(tr!("Tes héros", "Your heroes")),
        note: ss(tr!("Les plus joués d'abord.", "Most played first.")),
        lines: ms(by.iter().take(12).filter_map(|(id, s)| {
            let (name, icon) = names.get(id)?;
            Some(GsLine { icon: ss(icon), title: ss(name), sub: ss(format!("{}, KDA {}", count(s.n, tr!("partie", "game")), d2(s.kda()))), value: ss(pct0(s.wr())), note: ss(tr!("victoires", "wins")), tone: good(s.wr() >= 0.5), bar: (s.n / top) as f32, route: ss(format!("d-heros-fiche/{id}")), ..Default::default() })
        }).collect()),
    }]);
    let none = (String::from(tr!("Héros", "Hero")), String::new());
    out.games = ms(games.iter().take(20).map(|m| {
        let (id, won) = (m["hero_id"].to_string(), m["match_result"] == m["player_team"]);
        let (name, icon) = names.get(&id).unwrap_or(&none);
        let mut one = Sum::default();
        dl_add(m, &mut one);
        GsGame { icon: ss(icon), title: ss(name), sub: ss(format!("{}, {}", dl_mode(m), ago(num(&m["start_time"]) as i64 * 1000))), kda: ss(format!("{} / {} / {}", one.k, one.d, one.a)), kd: ss(format!("KDA {}", d2(one.kda()))), score: ss(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), result: good(won), result_text: ss(crate::text::mmss(num(&m["match_duration_s"]))), route: ss(format!("d-heros-fiche/{id}")), ..Default::default() }
    }).collect());
    out.note = ss(tr!("Données de deadlock-api.com, trouvées avec ton numéro Steam. Les parties privées et contre l'ordinateur ne comptent pas.", "Data from deadlock-api.com, found with your Steam number. Private games and games against bots don't count."));
}

fn dota_search(out: &mut GsData, found: &Value) {
    let lines: Vec<GsLine> = list(found)
        .filter_map(|p| Some((p["account_id"].as_i64()?, p)))
        .take(12)
        .map(|(id, p)| GsLine {
            icon: ss(text(&p["avatarfull"])),
            title: ss(p["personaname"].as_str().unwrap_or(tr!("Joueur", "Player"))),
            sub: ss(since(&p["last_match_time"]).map(|t| tf!("Dernière partie : {}", "Last game: {}", ago(t))).unwrap_or_else(|| tr!("Aucune partie connue", "No known games").into())),
            note: ss(format!("n° {id}")),
            route: ss(format!("o-stats/{id}")),
            ..Default::default()
        })
        .collect();
    if lines.is_empty() {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucun joueur trouvé", "No player found")), ss(tr!("Vérifie le pseudo Steam, ou écris le numéro d'ami affiché dans le profil Dota 2.", "Check the Steam name, or type the friend ID shown on the Dota 2 profile.")));
    } else {
        out.left = ms(vec![GsList { title: ss(tr!("Quel joueur cherches-tu ?", "Which player are you looking for?")), note: ss(tr!("Clique sur le bon compte.", "Click the right account.")), lines: ms(lines) }]);
    }
}

fn since(v: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.timestamp_millis())
}

fn dota_won(m: &Value) -> bool {
    (num(&m["player_slot"]) < 128.0) == (m["radiant_win"] == true)
}

fn dota(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, recent: bool, now: i64) {
    let (me, record, own, names) = (get("joueur"), get("bilan"), get("miens"), crate::dota::heroes(&get("heros")));
    if me.is_null() {
        return;
    }
    out.name = ss(me["profile"]["personaname"].as_str().unwrap_or(tr!("Joueur Dota 2", "Dota 2 player")));
    out.avatar = ss(text(&me["profile"]["avatarfull"]));
    let rank = me["rank_tier"].as_i64().unwrap_or(0);
    if let Some((name, sub)) = crate::dota::medal(rank, me["leaderboard_rank"].as_i64()) {
        (out.rank, out.rank_sub, out.badge) = (ss(name), ss(sub), ss(crate::dota::medal_image(rank)));
    }
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis les débuts", "All time"), !recent), opt("gs-span:30", tr!("30 derniers jours", "Last 30 days"), recent)]);
    out.note = ss(tr!("Données d'OpenDota, trouvées avec le numéro Steam du joueur. Les parties jouées avec l'option de partage coupée n'y sont pas.", "Data from OpenDota, found with the player's Steam number. Games played with match sharing turned off aren't included."));
    let (wins, losses) = (num(&record["win"]), num(&record["lose"]));
    let n = wins + losses;
    if n < 1.0 {
        if record.is_object() {
            (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie publique", "No public games")), ss(if recent { tr!("Rien sur les 30 derniers jours. Regarde depuis les débuts.", "Nothing in the last 30 days. Try all time.") } else { tr!("Dans les options de Dota 2, coche « Rendre disponibles les données des matchs publics ». Les prochaines parties apparaîtront ici.", "In the Dota 2 options, turn on \"Expose Public Match Data\". The next games will show up here.") }));
        }
        return;
    }
    let totals = get("totaux");
    let total = |k: &str| list(&totals).find(|t| t["field"] == k).map(|t| (num(&t["sum"]), num(&t["n"]))).unwrap_or_default();
    let mean = |k: &str| total(k).0 / total(k).1.max(1.0);
    let hours = total("duration").0 / 3600.0;
    out.sub = ss(if hours >= 1.0 { tf!("{}, {} heures en partie", "{}, {} hours in game", count(n, tr!("partie", "game")), fr(hours as i64)) } else { count(n, tr!("partie", "game")) });
    out.big = stat(pct1(wins / n), tr!("de victoires", "win rate"), good(wins / n >= 0.5));
    if total("kills").1 > 0.0 {
        let (k, d, a) = (total("kills").0, total("deaths").0, total("assists").0);
        out.stats = ms(vec![stat(crate::dota::ratio(k, d, a), "KDA", 0), stat(format!("{} / {} / {}", d1(mean("kills")), d1(mean("deaths")), d1(mean("assists"))), tr!("Par partie", "Per game"), 0), stat(fr(mean("gold_per_min") as i64), tr!("Or par minute", "Gold per minute"), 0), stat(fr(mean("last_hits") as i64), tr!("Derniers coups", "Last hits"), 0)]);
    }
    let kinds = get("modes");
    let mut modes: HashMap<&'static str, (f64, f64)> = HashMap::new();
    for (id, m) in kinds["game_mode"].as_object().into_iter().flatten() {
        let e = modes.entry(crate::dota::mode(id)).or_default();
        *e = (e.0 + num(&m["games"]), e.1 + num(&m["win"]));
    }
    let mut modes: Vec<(&str, f64, f64)> = modes.into_iter().map(|(k, (g, w))| (k, g, w)).filter(|m| m.1 > 0.0).collect();
    modes.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(y.0)));
    out.modes = ms(modes.iter().take(4).map(|(name, g, w)| GsMode { title: ss(name), sub: ss(count(*g, tr!("partie", "game"))), value: ss(pct0(w / g)), label: ss(tr!("de victoires", "win rate")), tone: good(w / g >= 0.5), bar: (w / g) as f32, stats: ms(vec![stat(fr(*w as i64), tr!("Victoires", "Wins"), 0), stat(fr((g - w) as i64), tr!("Défaites", "Losses"), 0)]) }).collect());
    let mut best: Vec<&Value> = list(&own).filter(|h| num(&h["games"]) > 0.0).collect();
    best.sort_by(|x, y| num(&y["games"]).total_cmp(&num(&x["games"])));
    let top = best.first().map(|h| num(&h["games"])).unwrap_or(1.0);
    let lines: Vec<GsLine> = best
        .iter()
        .filter_map(|h| {
            let (g, w) = (num(&h["games"]), num(&h["win"]));
            let (name, icon) = names.get(&h["hero_id"].to_string())?;
            Some(GsLine { icon: ss(icon), wide: true, title: ss(name), sub: ss(count(g, tr!("partie", "game"))), value: ss(pct0(w / g)), note: ss(tr!("victoires", "wins")), tone: good(w / g >= 0.5), bar: (g / top) as f32, route: ss(format!("o-heros-fiche/{}", h["hero_id"])), ..Default::default() })
        })
        .take(12)
        .collect();
    if !lines.is_empty() {
        out.right = ms(vec![GsList { title: ss(tr!("Héros les plus joués", "Most played heroes")), note: ss(tr!("Clique sur un héros pour voir sa fiche.", "Click a hero to see their page.")), lines: ms(lines) }]);
    }
    let all = get("parties");
    let games: Vec<&Value> = list(&all).filter(|m| !recent || num(&m["start_time"]) as i64 * 1000 > now - 30 * DAY).take(20).collect();
    let items = crate::dota::items(&get("objets"));
    out.strip = ms(games.iter().map(|m| dota_won(m)).collect());
    let none = (String::from(tr!("Héros", "Hero")), String::new());
    out.games = ms(games.iter().map(|m| {
        let (id, won) = (m["hero_id"].to_string(), dota_won(m));
        let (name, icon) = names.get(&id).unwrap_or(&none);
        let (k, d, s) = (num(&m["kills"]), num(&m["deaths"]), num(&m["assists"]));
        let bag = (0..6).filter_map(|i| items.get(&m[format!("item_{i}")].as_i64()?)).map(ss).collect();
        GsGame { items: ms(bag), icon: ss(icon), title: ss(name), sub: ss(format!("{}, {} min, {}", crate::dota::mode(&m["game_mode"].to_string()), (num(&m["duration"]) / 60.0).round(), ago(num(&m["start_time"]) as i64 * 1000))), kda: ss(format!("{k} / {d} / {s}")), kd: ss(format!("KDA {}", crate::dota::ratio(k, d, s))), score: ss(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), result: good(won), result_text: ss(crate::text::mmss(num(&m["duration"]))), route: ss(format!("o-heros-fiche/{id}")), ..Default::default() }
    }).collect());
}

fn fn_line(title: &str, v: &Value) -> Option<GsLine> {
    let (n, wins) = (num(&v["matches"]), num(&v["wins"]));
    (n > 0.0).then(|| GsLine { title: ss(title), sub: ss(format!("{}, {}", count(n, tr!("partie", "game")), count(wins, tr!("victoire", "win")))), value: ss(d2(num(&v["kd"]))), note: ss("K/D"), tone: good(num(&v["kd"]) >= 1.0), ..Default::default() })
}

fn fortnite(out: &mut GsData, v: &Value, recent: bool) {
    let d = &v["data"];
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis tes débuts", "All time"), !recent), opt("gs-span:30", tr!("Cette saison", "This season"), recent)]);
    if !d.is_object() {
        return;
    }
    out.name = ss(text(&d["account"]["name"]));
    let level = num(&d["battlePass"]["level"]);
    if level > 0.0 {
        out.rank = ss(tf!("Niveau {}", "Level {}", fr(level as i64)));
        out.rank_sub = ss(tr!("Passe de combat", "Battle pass"));
    }
    let all = &d["stats"]["all"];
    let o = &all["overall"];
    let n = num(&o["matches"]);
    if n < 1.0 {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if recent { tr!("Rien pour cette saison. Regarde depuis tes débuts.", "Nothing this season. Try all time.") } else { tr!("Ce compte n'a pas encore de stats en Battle Royale.", "This account has no Battle Royale stats yet.") }));
        return;
    }
    out.sub = ss(tf!("{}, {} heures de jeu", "{}, {} hours played", count(n, tr!("partie", "game")), fr((num(&o["minutesPlayed"]) / 60.0) as i64)));
    out.big = stat(fr(num(&o["wins"]) as i64), if num(&o["wins"]) >= 2.0 { tr!("Tops 1", "Wins") } else { tr!("Top 1", "Win") }, 0);
    out.stats = ms(vec![stat(pct1(num(&o["winRate"]) / 100.0), tr!("de victoires", "win rate"), 0), stat(d2(num(&o["kd"])), "K/D", good(num(&o["kd"]) >= 1.0)), stat(fr(num(&o["kills"]) as i64), "Kills", 0), stat(d1(num(&o["killsPerMatch"])), tr!("Kills par partie", "Kills per game"), 0), stat(fr(num(&o["playersOutlived"]) as i64), tr!("Joueurs battus", "Players beaten"), 0)]);
    let mut modes: Vec<(f64, GsMode)> = [("solo", "Solo", "top10", "Top 10"), ("duo", "Duo", "top5", "Top 5"), ("squad", tr!("Section", "Squad"), "top3", "Top 3")]
        .iter()
        .filter_map(|(k, title, top, label)| {
            let m = &all[*k];
            let (n, wr) = (num(&m["matches"]), num(&m["winRate"]) / 100.0);
            (n > 0.0).then(|| (n, GsMode { title: ss(title), sub: ss(count(n, tr!("partie", "game"))), value: ss(fr(num(&m["wins"]) as i64)), label: ss(tf!("tops 1, soit {}", "wins, or {}", pct1(wr))), tone: 0, bar: (num(&m[*top]) / n) as f32, stats: ms(vec![stat(fr(num(&m[*top]) as i64), label, 0), stat(d2(num(&m["kd"])), "K/D", 0), stat(fr(num(&m["kills"]) as i64), "Kills", 0)]) }))
        })
        .collect();
    modes.sort_by(|x, y| y.0.total_cmp(&x.0));
    out.modes = ms(modes.into_iter().map(|m| m.1).collect());
    let pads: Vec<GsLine> = [("keyboardMouse", tr!("Clavier et souris", "Keyboard and mouse")), ("gamepad", tr!("Manette", "Controller")), ("touch", tr!("Écran tactile", "Touchscreen"))].iter().filter_map(|(k, t)| fn_line(t, &d["stats"][*k]["overall"])).collect();
    if !pads.is_empty() {
        out.left = ms(vec![GsList { title: ss(tr!("Selon ta façon de jouer", "By input device")), note: ss(""), lines: ms(pads) }]);
    }
    out.note = ss(tr!("Données de fortnite-api.com. La barre d'un mode montre tes bons classements. Epic ne donne ni les armes ni les parties une par une.", "Data from fortnite-api.com. Each mode's bar shows your good placements. Epic shares neither weapons nor individual games."));
}

fn fields(v: &Value) -> Vec<(String, f64)> {
    let one = |key: &str, x: &Value| {
        let name = x["name"].as_str().map(String::from).unwrap_or_else(|| key.replace('_', " "));
        (num(x) > 0.0 && key != "ImgAssets").then(|| (name, num(x)))
    };
    let v = if v["data"].is_null() { v } else { &v["data"] };
    let mut out: Vec<(String, f64)> = match v {
        Value::Array(l) => l.iter().filter_map(|x| one("", x)).collect(),
        Value::Object(m) => m.iter().filter_map(|(k, x)| one(k, x)).collect(),
        _ => vec![],
    };
    out.retain(|x| !x.0.is_empty());
    out.sort_by(|x, y| y.1.total_cmp(&x.1));
    out
}

const APEX_WORDS: [(&str, Tr); 14] = [("BR Kills", Tr("Kills", "Kills")), ("Kills", Tr("Kills", "Kills")), ("BR Damage", Tr("Dégâts", "Damage")), ("Damage", Tr("Dégâts", "Damage")), ("BR Wins", Tr("Victoires", "Wins")), ("Wins", Tr("Victoires", "Wins")), ("Games played", Tr("Parties", "Games")), ("Headshots", Tr("Tirs à la tête", "Headshots")), ("Top 3", Tr("Top 3", "Top 3")), ("Revives", Tr("Réanimations", "Revives")), ("Executions", Tr("Exécutions", "Executions")), ("KD", Tr("K/D", "K/D")), ("Arenas Kills", Tr("Kills en arène", "Arena kills")), ("Winning Kills", Tr("Kills gagnants", "Winning kills"))];

fn apex_word(name: &str) -> String {
    APEX_WORDS.iter().find(|w| w.0.eq_ignore_ascii_case(name)).map(|w| w.1.to_string()).unwrap_or_else(|| name.to_string())
}

fn https(url: &str) -> String {
    url.replacen("http://", "https://", 1)
}

fn apex(out: &mut GsData, v: &Value) {
    let g = &v["global"];
    if !g.is_object() {
        return;
    }
    out.name = ss(text(&g["name"]));
    let r = &g["rank"];
    let name = text(&r["rankName"]);
    if !name.is_empty() {
        let fr_name = [("Rookie", tr!("Débutant", "Rookie")), ("Bronze", "Bronze"), ("Silver", tr!("Argent", "Silver")), ("Gold", tr!("Or", "Gold")), ("Platinum", tr!("Platine", "Platinum")), ("Diamond", tr!("Diamant", "Diamond")), ("Master", tr!("Maître", "Master")), ("Apex Predator", tr!("Prédateur", "Predator")), ("Unranked", tr!("Non classé", "Unranked"))].iter().find(|x| x.0 == name).map_or(name, |x| x.1);
        let div = num(&r["rankDiv"]) as i64;
        out.rank = ss(if div > 0 { format!("{fr_name} {div}") } else { fr_name.into() });
        out.rank_sub = ss(format!("{} points", fr(num(&r["rankScore"]) as i64)));
        out.badge = ss(https(text(&r["rankImg"])));
    }
    let selected = v["realtime"]["selectedLegend"].as_str().unwrap_or(text(&v["legends"]["selected"]["LegendName"]));
    out.sub = ss(if selected.is_empty() { String::new() } else { tf!("Légende choisie : {selected}", "Selected legend: {selected}") });
    out.big = stat(fr(num(&g["level"]) as i64), tr!("Niveau", "Level"), 0);
    let total = fields(&v["total"]);
    let mut seen: Vec<String> = vec![];
    out.stats = ms(total.iter().filter_map(|(n, x)| {
        let word = APEX_WORDS.iter().find(|w| w.0.eq_ignore_ascii_case(n))?.1.get();
        if seen.iter().any(|s| s == word) {
            return None;
        }
        seen.push(word.into());
        Some(stat(if word == "K/D" { d2(*x) } else { fr(*x as i64) }, word, 0))
    }).take(5).collect());
    let mut legends: Vec<(f64, GsLine)> = v["legends"]["all"].as_object().into_iter().flatten().filter_map(|(name, l)| {
        let f = fields(l);
        let main = f.iter().find(|x| apex_word(&x.0) == "Kills").or(f.first())?;
        let rest = f.iter().filter(|x| x.0 != main.0).take(3).map(|x| format!("{} {}", apex_word(&x.0), fr(x.1 as i64))).collect::<Vec<_>>().join(", ");
        Some((main.1, GsLine { icon: ss(https(text(&l["ImgAssets"]["icon"]))), title: ss(name), sub: ss(rest), value: ss(fr(main.1 as i64)), note: ss(apex_word(&main.0)), ..Default::default() }))
    }).collect();
    legends.sort_by(|x, y| y.0.total_cmp(&x.0));
    if !legends.is_empty() {
        out.left = ms(vec![GsList { title: ss(tr!("Tes légendes", "Your legends")), note: ss(tr!("Apex montre seulement les compteurs affichés sur ta bannière. Change-les dans le jeu pour en voir plus.", "Apex only exposes the trackers shown on your banner. Change them in game to see more.")), lines: ms(legends.into_iter().take(16).map(|l| l.1).collect()) }]);
    }
}

fn rivals(out: &mut GsData, v: &Value, faces: &Value) {
    let p = &v["player"];
    if !p.is_object() {
        return;
    }
    out.name = ss(p["name"].as_str().unwrap_or(text(&v["name"])));
    if truth(&v["isPrivate"]) || truth(&p["isPrivate"]) {
        (out.tip_title, out.tip_text) = (ss(tr!("Profil privé", "Private profile")), ss(tr!("Rends ton profil public dans les réglages de Marvel Rivals, puis réessaie.", "Make your profile public in the Marvel Rivals settings, then try again.")));
    }
    let rank = text(&p["rank"]["rank"]);
    if !rank.is_empty() && !rank.starts_with("Invalid") {
        out.rank = ss(rank);
        out.rank_sub = ss(tr!("Rang actuel", "Current rank"));
    }
    let o = &v["overall_stats"];
    let one = |k: &str| {
        let s = &o[k];
        Sum { n: num(&s["total_matches"]), w: num(&s["total_wins"]), k: num(&s["total_kills"]), d: num(&s["total_deaths"]), a: num(&s["total_assists"]) }
    };
    let (ranked, quick) = (one("ranked"), one("unranked"));
    let all = Sum { n: ranked.n + quick.n, w: ranked.w + quick.w, k: ranked.k + quick.k, d: ranked.d + quick.d, a: ranked.a + quick.a };
    let level = num(&p["level"]) as i64;
    out.sub = ss(if level > 0 { tf!("Niveau {level}, {}", "Level {level}, {}", count(all.n, tr!("partie", "game"))) } else { count(all.n, tr!("partie", "game")) });
    if all.n > 0.0 {
        out.big = stat(pct1(all.wr()), tr!("de victoires", "win rate"), good(all.wr() >= 0.5));
        out.stats = ms(vec![stat(d2(all.kda()), "KDA", 0), stat(fr(all.k as i64), "Kills", 0), stat(fr(all.a as i64), tr!("Aides", "Assists"), 0), stat(fr((num(&o["ranked"]["total_mvp"]) + num(&o["unranked"]["total_mvp"])) as i64), "MVP", 0)]);
    }
    out.modes = ms(sorted(vec![(tr!("Classé", "Ranked").into(), ranked), (tr!("Partie rapide", "Quick Match").into(), quick)]).iter().filter(|m| m.1.n > 0.0).map(|(k, s)| s.mode(k)).collect());
    let face = |h: &Value| {
        let known = &faces["heroes"][h["hero_id"].as_i64().map(|i| i.to_string()).unwrap_or_else(|| text(&h["hero_id"]).to_string())];
        (known["name"].as_str().map(String::from).unwrap_or_else(|| crate::jeux_plus::title_case(text(&h["hero_name"]))), text(&known["image"]).to_string())
    };
    let mut by: HashMap<String, (Sum, String)> = HashMap::new();
    for h in list(&v["heroes_ranked"]).chain(list(&v["heroes_unranked"])).filter(|h| h.is_object()) {
        let (name, icon) = face(h);
        let e = by.entry(name).or_insert_with(|| (Sum::default(), icon));
        e.0.n += num(&h["matches"]);
        e.0.w += num(&h["wins"]);
        e.0.k += num(&h["kills"]);
        e.0.d += num(&h["deaths"]);
        e.0.a += num(&h["assists"]);
    }
    let icons: HashMap<String, String> = by.iter().map(|(k, x)| (k.clone(), x.1.clone())).collect();
    let by = sorted(by.into_iter().map(|(k, x)| (k, x.0)).filter(|x| x.1.n > 0.0).collect());
    let top = by.first().map(|x| x.1.n).unwrap_or(1.0);
    let lines: Vec<GsLine> = by.iter().take(12).map(|(name, s)| GsLine { icon: ss(&icons[name]), title: ss(name), sub: ss(format!("{}, KDA {}", count(s.n, tr!("partie", "game")), d2(s.kda()))), value: ss(pct0(s.wr())), note: ss(tr!("victoires", "wins")), tone: good(s.wr() >= 0.5), bar: (s.n / top) as f32, ..Default::default() }).collect();
    let games: Vec<&Value> = list(&v["match_history"]).filter(|m| m.is_object()).collect();
    out.strip = ms(games.iter().take(20).map(|m| truth(&m["player_performance"]["is_win"])).collect());
    out.games = ms(games.iter().take(20).map(|m| {
        let x = &m["player_performance"];
        let (name, icon) = face(x);
        let won = truth(&x["is_win"]);
        let mut s = Sum::default();
        s.add(won, num(&x["kills"]), num(&x["deaths"]), num(&x["assists"]));
        let long = num(&m["match_duration"]).max(num(&m["duration"]));
        let kind = match m["game_mode_id"].as_i64() {
            Some(1) => tr!("Partie rapide", "Quick Match"),
            Some(2) => tr!("Classé", "Ranked"),
            _ => tr!("Partie", "Game"),
        };
        GsGame { icon: ss(icon), title: ss(name), sub: ss(format!("{kind}, {}", ago(num(&m["match_time_stamp"]) as i64 * 1000))), kda: ss(format!("{} / {} / {}", s.k, s.d, s.a)), kd: ss(format!("KDA {}", d2(s.kda()))), score: ss(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), result: good(won), result_text: ss(if long > 0.0 { crate::text::mmss(long) } else { String::new() }), ..Default::default() }
    }).collect());
    if !lines.is_empty() {
        let card = vec![GsList { title: ss(tr!("Tes héros", "Your heroes")), note: ss(tr!("Les plus joués d'abord.", "Most played first.")), lines: ms(lines) }];
        if games.is_empty() {
            out.left = ms(card);
        } else {
            out.right = ms(card);
        }
    }
}

fn badges(v: &Value) -> Option<GsList> {
    let all: Vec<&Value> = list(&v["all"]).collect();
    let mut done: Vec<&Value> = all.iter().copied().filter(|x| x["done"] == true).collect();
    if all.is_empty() || done.is_empty() {
        return None;
    }
    done.sort_by_key(|x| std::cmp::Reverse(x["at"].as_i64().unwrap_or(0)));
    let lines = done.iter().take(10).map(|x| GsLine { icon: ss(text(&x["icon"])), title: ss(text(&x["name"])), sub: ss(text(&x["text"])), note: ss(x["at"].as_i64().map(|t| ago(t * 1000)).unwrap_or_default()), ..Default::default() }).collect();
    let played = num(&v["hours"]);
    let lately = if played > 0.0 { tf!(" {} heures de jeu ces 2 semaines.", " {} hours played these 2 weeks.", d1(played)) } else { String::new() };
    Some(GsList { title: ss(tf!("Succès Steam : {} sur {}", "Steam achievements: {} of {}", done.len(), all.len())), note: ss(tf!("Les derniers débloqués. Les textes sont en anglais.{lately}", "The latest unlocked.{lately}")), lines: ms(lines) })
}

fn hours(v: &Value, app: i64) -> Option<(f64, f64)> {
    list(&v["response"]["games"]).find(|g| g["appid"].as_i64() == Some(app)).map(|g| (num(&g["playtime_forever"]) / 60.0, num(&g["playtime_2weeks"]) / 60.0))
}

const NOT_GUNS: [&str; 6] = ["headshot", "enemy_weapon", "enemy_blinded", "knife_fight", "against_zoomed_sniper", "decoy"];

fn cs_numbers(v: &Value) -> HashMap<String, f64> {
    list(&v["playerstats"]["stats"]).map(|s| (text(&s["name"]).to_string(), num(&s["value"]))).collect()
}

fn cs_sane(n: &HashMap<String, f64>) -> bool {
    let at = |k: &str| n.get(k).copied().unwrap_or(0.0);
    at("total_wins") <= at("total_rounds_played")
}

fn cs_guns(n: &HashMap<String, f64>) -> Vec<(String, f64, Option<f64>)> {
    let mut out: Vec<(String, f64, Option<f64>)> = n
        .iter()
        .filter_map(|(k, kills)| {
            let gun = k.strip_prefix("total_kills_").filter(|g| !NOT_GUNS.contains(g) && *kills > 0.0)?;
            let shots = n.get(&format!("total_shots_{gun}")).copied().filter(|s| *s > 0.0);
            Some((gun.to_string(), *kills, shots.map(|s| n.get(&format!("total_hits_{gun}")).copied().unwrap_or(0.0) / s)))
        })
        .collect();
    out.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    out
}

fn cs_maps(n: &HashMap<String, f64>) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = n.iter().filter_map(|(k, rounds)| k.strip_prefix("total_rounds_map_").filter(|_| *rounds >= 10.0).map(|m| (m.to_string(), *rounds, n.get(&format!("total_wins_map_{m}")).copied().unwrap_or(0.0)))).filter(|m| m.2 <= m.1).collect();
    out.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    out
}

pub fn outcome(p: &Played) -> i32 {
    match p.us.cmp(&p.them) {
        _ if p.mode == "deathmatch" || p.mode.starts_with("gungame") => 0,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Less => 2,
        std::cmp::Ordering::Equal => 0,
    }
}

fn counter_strike(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, games: &[Played]) {
    let n = cs_numbers(&get("joueur"));
    let icons: HashMap<String, String> = list(&get("armes")).filter_map(|w| Some((text(&w["id"]).strip_prefix("base_weapon-weapon_")?.to_string(), text(&w["image"]).to_string()))).collect();
    let at = |k: &str| n.get(k).copied().unwrap_or(0.0);
    let gun_line = |gun: &str, kills: f64, top: f64, sub: String| {
        let gun = gun.trim_start_matches("weapon_");
        GsLine { icon: ss(icons.get(gun).map(String::as_str).unwrap_or_default()), wide: true, title: ss(pretty(gun)), sub: ss(sub), value: ss(fr(kills as i64)), note: ss("kills"), bar: (kills / top.max(1.0)) as f32, ..Default::default() }
    };
    let add = |p: &Played, s: &mut Sum| s.add(outcome(p) == 1, p.kills as f64, p.deaths as f64, p.assists as f64);
    let mut own = Sum::default();
    games.iter().for_each(|p| add(p, &mut own));
    let time = hours(&get("heures"), 730);
    let (mut left, mut right) = (vec![], vec![]);
    if n.is_empty() {
        if own.n > 0.0 {
            let decided = games.iter().filter(|p| outcome(p) != 0).count() as f64;
            out.sub = ss(tf!("{} suivie{} par Kairo", "{} tracked{:.0} by Kairo", count(own.n, tr!("partie", "game")), crate::lang::s(own.n as usize)));
            out.big = stat(d2(own.kd()), "K/D", good(own.kd() >= 1.0));
            let mut stats = vec![stat(d1(own.k / own.n), tr!("Kills par partie", "Kills per game"), 0), stat(d1(own.a / own.n), tr!("Aides par partie", "Assists per game"), 0)];
            if decided > 0.0 {
                stats.insert(0, stat(pct0(own.w / decided), tr!("de victoires", "win rate"), good(own.w / decided >= 0.5)));
            }
            let known: Vec<&Played> = games.iter().filter(|p| p.heads.is_some() && p.kills > 0).collect();
            if !known.is_empty() {
                let (heads, kills) = (known.iter().filter_map(|p| p.heads).sum::<i64>() as f64, known.iter().map(|p| p.kills).sum::<i64>() as f64);
                stats.push(stat(pct0((heads / kills).min(1.0)), tr!("Tirs à la tête", "Headshots"), 0));
            }
            out.stats = ms(stats);
        }
    } else {
        let (kills, deaths) = (at("total_kills"), at("total_deaths").max(1.0));
        out.sub = ss(match time {
            Some((all, two)) => tf!("{} heures de jeu, dont {} ces 2 semaines", "{} hours played, including {} these 2 weeks", fr(all as i64), d1(two)),
            None => tf!("{} manches jouées", "{} rounds played", fr(at("total_rounds_played") as i64)),
        });
        let sane = cs_sane(&n);
        let mut stats = vec![stat(pct0(at("total_kills_headshot") / kills.max(1.0)), tr!("Tirs à la tête", "Headshots"), 0), stat(pct0(at("total_shots_hit") / at("total_shots_fired").max(1.0)), tr!("Précision", "Accuracy"), 0), stat(fr(at("total_mvps") as i64), "MVP", 0)];
        if sane {
            out.big = stat(d2(kills / deaths), "K/D", good(kills >= deaths));
            stats.insert(0, stat(fr(kills as i64), "Kills", 0));
            stats.push(stat(pct0(at("total_wins") / at("total_rounds_played").max(1.0)), tr!("Manches gagnées", "Rounds won"), 0));
        } else {
            out.big = stat(fr(kills as i64), "Kills", 0);
        }
        out.stats = ms(stats);
        if at("last_match_rounds") > 0.0 {
            let (k, d) = (at("last_match_kills"), at("last_match_deaths"));
            right.push(GsList { title: ss(tr!("Ta dernière partie", "Your last game")), note: ss(tr!("D'après Steam.", "From Steam.")), lines: ms(vec![
                GsLine { title: ss(tr!("Kills et morts", "Kills and deaths")), sub: ss(format!("K/D {}", d2(k / d.max(1.0)))), value: ss(format!("{k} / {d}")), tone: good(k >= d), ..Default::default() },
                GsLine { title: ss(tr!("Dégâts par manche", "Damage per round")), sub: ss(count(at("last_match_rounds"), tr!("manche", "round"))), value: ss(fr((at("last_match_damage") / at("last_match_rounds")) as i64)), ..Default::default() },
                GsLine { title: ss("MVP"), value: ss(at("last_match_mvps").to_string()), ..Default::default() },
            ]) });
        }
        let guns = cs_guns(&n);
        let top = guns.first().map(|g| g.1).unwrap_or(1.0);
        left.push(GsList { title: ss(tr!("Tes armes", "Your weapons")), note: ss(tr!("Depuis tes débuts, d'après Steam.", "All time, from Steam.")), lines: ms(guns.iter().take(12).map(|(g, k, hit)| gun_line(g, *k, top, hit.map(|h| tf!("Précision {}", "Accuracy {}", pct0(h))).unwrap_or_default())).collect()) });
        let maps = cs_maps(&n);
        if !maps.is_empty() {
            right.push(GsList { title: ss(tr!("Tes cartes", "Your maps")), note: ss(tr!("Part des manches gagnées.", "Share of rounds won.")), lines: ms(maps.iter().take(10).map(|(m, rounds, wins)| GsLine { title: ss(place(m)), sub: ss(count(*rounds, tr!("manche", "round"))), value: ss(pct0(wins / rounds)), tone: good(wins / rounds >= 0.5), bar: (wins / rounds) as f32, ..Default::default() }).collect()) });
        }
    }
    if !games.is_empty() {
        out.strip = ms(games.iter().rev().filter(|p| outcome(p) != 0).take(20).map(|p| outcome(p) == 1).collect());
        out.modes = ms(group(games, |p| cs_mode(&p.mode).to_string(), add).iter().take(4).map(|(k, s)| {
            let free = games.iter().filter(|p| cs_mode(&p.mode) == k).all(|p| outcome(p) == 0);
            let mut m = s.mode(k);
            if free {
                (m.value, m.label, m.tone, m.bar) = (ss(d2(s.kd())), ss("K/D"), 0, (s.kd() / 2.0) as f32);
            }
            m
        }).collect());
        out.games = ms(games.iter().rev().take(20).map(|p| {
            let (kd, end) = (p.kills as f64 / p.deaths.max(1) as f64, outcome(p));
            GsGame { title: ss(place(&p.map)), sub: ss(format!("{}, {}", cs_mode(&p.mode), ago(p.end))), kda: ss(format!("{} / {} / {}", p.kills, p.deaths, p.assists)), kd: ss(format!("K/D {}", d2(kd))), kd_tone: good(kd >= 1.0), score: ss(if p.us + p.them > 0 { tf!("{} à {}", "{} to {}", p.us, p.them) } else { String::new() }), result: end, result_text: ss(match end { 1 => tr!("Victoire", "Victory"), 2 => tr!("Défaite", "Defeat"), _ if p.mode == "deathmatch" => "", _ => tr!("Égalité", "Tie") }), ..Default::default() }
        }).collect());
        let mut held: HashMap<&str, i64> = HashMap::new();
        games.iter().flat_map(|p| &p.weapons).for_each(|(w, k)| *held.entry(w).or_default() += k);
        let mut held: Vec<(&str, i64)> = held.into_iter().collect();
        held.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(y.0)));
        if let Some(top) = held.first().map(|h| h.1 as f64).filter(|_| n.is_empty()) {
            right.push(GsList { title: ss(tr!("Tes armes", "Your weapons")), note: ss(tr!("L'arme en main au moment du kill, dans les parties suivies par Kairo.", "The weapon in hand at the time of the kill, in games tracked by Kairo.")), lines: ms(held.iter().take(10).map(|(w, k)| gun_line(w, *k as f64, top, String::new())).collect()) });
        }
    }
    let bans = cs_bans(games);
    if !bans.is_empty() {
        right.insert(0, GsList { title: ss(tr!("Quelle carte bannir ?", "Which map to ban?")), note: ss(tr!("Tes victoires en Premier et en Compétitif, avec Kairo ouvert. 3 parties au moins par carte.", "Your Premier and Competitive wins, with Kairo open. At least 3 games per map.")), lines: ms(bans) });
    }
    (out.left, out.right) = (ms(left), ms(right));
    out.note = ss(if n.is_empty() || cs_sane(&n) {
        tr!("Le jeu ne donne pas ton rang ni ta note Premier. Les parties récentes sont celles jouées avec Kairo ouvert.", "The game doesn't share your rank or Premier rating. Recent games are the ones played with Kairo open.")
    } else {
        tr!("Certains compteurs Steam de ce compte se contredisent : Kairo cache le K/D et les victoires calculés avec. Le jeu ne donne pas ton rang ni ta note Premier.", "Some Steam counters of this account contradict each other: Kairo hides the K/D and wins computed from them. The game doesn't share your rank or Premier rating.")
    });
}

fn cs_bans(games: &[Played]) -> Vec<GsLine> {
    let mut maps: std::collections::BTreeMap<&str, (f64, f64)> = Default::default();
    for p in games.iter().filter(|p| ["premier", "competitive"].contains(&p.mode.as_str()) && outcome(p) != 0) {
        let m = maps.entry(p.map.as_str()).or_default();
        *m = (m.0 + 1.0, m.1 + f64::from(u8::from(outcome(p) == 1)));
    }
    let mut maps: Vec<(&str, f64, f64)> = maps.into_iter().filter(|x| x.1 .0 >= 3.0).map(|(k, (n, w))| (k, n, w / n)).collect();
    if maps.len() < 2 {
        return vec![];
    }
    maps.sort_by(|a, b| a.2.total_cmp(&b.2).then(b.1.total_cmp(&a.1)));
    let (low, high) = (maps[0].2, maps[maps.len() - 1].2);
    maps.iter()
        .enumerate()
        .map(|(i, (map, n, rate))| {
            let word = if low == high { "" } else if i == 0 { tr!("à bannir", "ban it") } else if *rate == high { tr!("à garder", "keep it") } else { "" };
            GsLine { title: ss(place(map)), sub: ss(count(*n, tr!("partie", "game"))), value: ss(pct0(*rate)), note: ss(word), tone: good(*rate >= 0.5), bar: *rate as f32, ..Default::default() }
        })
        .collect()
}

fn setup(out: &mut GsData, st: &StatsState, g: &Guide) {
    let key = key_of(&st.game);
    out.setup = st.edit || !ready(&st.game);
    out.can_edit = !out.setup;
    out.can_cancel = st.edit;
    out.setup_title = ss(g.title);
    out.setup_text = ss(g.text);
    out.steps = ms(g.steps.iter().map(ss).collect());
    out.link = ss(g.link);
    out.link_text = ss(g.link.trim_start_matches("https://"));
    out.ask_name = !g.name.is_empty();
    out.name_hint = ss(g.name);
    out.platforms = ms(g.plats.iter().map(|(k, l)| opt(format!("gs-plat:{k}"), l, *k == st.plat)).collect());
    out.key_saved = ss(key.map(|k| masked(&k)).unwrap_or_default());
    out.setup_error = ss(&st.msg);
    out.setup_foot = ss(if st.game == "tetrio" { tr!("Ton pseudo va seulement à TETR.IO.", "Your name only goes to TETR.IO.") } else if st.game == "echecs" { tr!("Ton pseudo va seulement au site choisi.", "Your name only goes to the site you pick.") } else if st.game == "dota" { tr!("Le pseudo ou le numéro va seulement à OpenDota.", "The name or number only goes to OpenDota.") } else { "" });
}

pub fn banner(game: &str) -> String {
    if game == "echecs" || game == "tetrio" {
        return format!("hd:500:70:50:cover:{game}-fond");
    }
    crate::jeux_plus::steam_app(game).map(|app| format!("hd:500:50:30:{}", crate::jeux_plus::banner(app))).unwrap_or_else(|| format!("hd:500:50:42:{}", crate::welcome::FORTNITE))
}

fn build(st: &StatsState) -> GsData {
    let get = |k: &str| st.data.get(k).cloned().unwrap_or_default();
    let game = st.game.as_str();
    let mut out = GsData { title: ss(tr!("Mes stats", "My stats")), banner: ss(banner(game)), error: ss(&st.err), ..Default::default() };
    let steam = get("steam");
    out.name = ss(steam["name"].as_str().unwrap_or(match game {
        "fortnite" => "Fortnite",
        "cs2" => "Counter-Strike 2",
        "apex" => "Apex Legends",
        "rivals" => "Marvel Rivals",
        "dota" => "Dota 2",
        "rocket" => "Rocket League",
        "echecs" => tr!("Échecs", "Chess"),
        "tetrio" => "TETR.IO",
        _ => "Deadlock",
    }));
    out.avatar = ss(text(&steam["avatar"]));
    match game {
        "deadlock" => deadlock(&mut out, &get, st.recent, now_ms()),
        "fortnite" => fortnite(&mut out, &get("joueur"), st.recent),
        "dota" if st.data.contains_key("recherche") => dota_search(&mut out, &get("recherche")),
        "dota" => dota(&mut out, &get, st.recent, now_ms()),
        "rocket" => crate::rocket::stats(&mut out),
        "tetrio" => crate::tetrio::stats(&mut out, &get),
        "echecs" => crate::echecs::stats(&mut out, &get("joueur"), &account(game).plat),
        "apex" => apex(&mut out, &get("joueur")),
        "rivals" => rivals(&mut out, &get("joueur"), &get("heros")),
        _ => {
            let me = crate::page_jeux::steam_id().map(|i| (i + BASE_ID).to_string()).unwrap_or_default();
            let games: Vec<Played> = crate::cs2::games().into_iter().filter(|p| me.is_empty() || p.who == me).collect();
            counter_strike(&mut out, &get, &games);
            if crate::cs2::installed() && !crate::cs2::is_linked() {
                (out.tip_title, out.tip_text, out.tip_button, out.tip_key) = (ss(tr!("Suis tes parties une par une", "Track your games one by one")), ss(tr!("Relie le jeu : Kairo garde alors ton score, tes kills et tes tirs à la tête après chaque partie. C'est la méthode officielle de Valve. Redémarre le jeu ensuite.", "Link the game: Kairo then keeps your score, kills and headshots after each game. This is Valve's official method. Restart the game afterwards.")), ss(tr!("Relier le jeu", "Link the game")), ss("cs2-link"));
            } else if games.is_empty() && crate::cs2::is_linked() {
                (out.tip_title, out.tip_text) = (ss(tr!("Le jeu est relié", "The game is linked")), ss(tr!("Joue avec Kairo ouvert : ta partie s'ajoute ici dès qu'elle se termine.", "Play with Kairo open: your game is added here as soon as it ends.")));
            }
        }
    }
    if let Some(card) = badges(&get("succes")) {
        use slint::Model;
        if out.left.row_count() == 0 && out.games.row_count() == 0 {
            out.left = ms(vec![card]);
        } else {
            out.right = ms(out.right.iter().chain([card]).collect());
        }
    }
    if ["apex", "rivals"].contains(&game) {
        let steam_closed = steam["public"] == false;
        out.note = ss(match (game, steam_closed) {
            (_, true) => tr!("Ton profil Steam est privé : Kairo ne peut pas lire tes succès.", "Your Steam profile is private: Kairo can't read your achievements."),
            ("apex", _) => tr!("Données d'Apex Legends Status et de Steam. Les parties une par une ne sont pas ouvertes au public.", "Data from Apex Legends Status and Steam. Individual games aren't publicly available."),
            _ => tr!("Données de rivalstracker.com et de Steam.", "Data from rivalstracker.com and Steam."),
        });
    }
    if let Some(g) = guide(game) {
        setup(&mut out, st, g);
    } else if game != "rocket" && crate::page_jeux::steam_id().is_none() {
        out.error = ss(tr!("Ouvre Steam une première fois sur ce PC pour que Kairo trouve ton compte.", "Open Steam once on this PC so Kairo can find your account."));
    }
    let main = if game == "deadlock" { "parties" } else { "joueur" };
    out.loading = st.busy && !st.data.contains_key(main) && !st.data.contains_key("recherche");
    out
}

pub fn render(a: &mut App) {
    let out = build(&a.gs);
    a.data().set_gs(out);
}

fn save(a: &mut App) {
    let game = a.gs.game.clone();
    let Some(g) = guide(&game) else { return };
    let key = a.data().get_gs_key().trim().to_string();
    let name = a.data().get_gs_name().trim().to_string();
    let own = game == "dota" && name.is_empty() && crate::page_jeux::steam_id().is_some();
    a.gs.msg = if !g.name.is_empty() && !own && (name.is_empty() || name.chars().count() > 64) {
        tr!("Écris ton pseudo.", "Type your name.").into()
    } else if !key.is_empty() && !valid_key(&key) {
        tr!("Cette clé n'a pas la bonne forme. Copie-la en entier, sans espace.", "This key doesn't have the right format. Copy all of it, without spaces.").into()
    } else {
        String::new()
    };
    if !a.gs.msg.is_empty() {
        return render(a);
    }
    if !key.is_empty() {
        store::set(&key_slot(&game), key);
    }
    if !g.name.is_empty() {
        store::save(&account_slot(&game), &Account { name, plat: if game == "dota" { String::new() } else { a.gs.plat.clone() } });
    }
    if game == "dota" && a.route() != "o-stats" {
        return a.go("o-stats");
    }
    open(a, &game, None);
}

pub fn action(a: &mut App, key: &str) -> bool {
    let (game, who) = (a.gs.game.clone(), a.gs.who);
    match key {
        "gs-save" => save(a),
        "gs-edit" => {
            a.gs.edit = true;
            render(a);
        }
        "gs-cancel" => open(a, &game, who),
        "gs-forget" => {
            store::remove(&[key_slot(&game)]);
            a.toast(tr!("Clé effacée de ce PC", "Key deleted from this PC"));
            open(a, &game, who);
        }
        _ => {
            if let Some(p) = key.strip_prefix("gs-plat:") {
                a.gs.plat = p.into();
                render(a);
            } else if let Some(s) = key.strip_prefix("gs-span:") {
                a.gs.recent = !s.is_empty();
                if ["fortnite", "dota"].contains(&game.as_str()) {
                    open(a, &game, who);
                } else {
                    render(a);
                }
            } else {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn cs_compteurs_impossibles() {
        let n = |wins: f64| HashMap::from([("total_wins".to_string(), wins), ("total_rounds_played".to_string(), 935.0), ("total_deaths".to_string(), 876.0), ("total_rounds_map_a".to_string(), 25.0), ("total_wins_map_a".to_string(), 115.0)]);
        assert!(cs_sane(&n(400.0)) && !cs_sane(&n(5307.0)));
        assert!(cs_maps(&n(400.0)).is_empty());
    }

    #[test]
    fn keys_stay_hidden() {
        assert_eq!((masked("abcd"), masked("0123456789abcdef")), ("••••".into(), "••••cdef".into()));
        assert!(valid_key("0123-4567") && !valid_key("court") && !valid_key("avec un espace"));
        assert!(address("https://api.steampowered.com/x", &[("steamid", "1")]).unwrap().as_str().ends_with("?steamid=1"));
    }

    #[test]
    fn steam_pages_are_read() {
        let p = steam_profile("<?xml?><profile>\n<steamID64>1</steamID64><steamID><![CDATA[A &amp; B]]></steamID><privacyState>public</privacyState><avatarFull><![CDATA[u]]></avatarFull></profile>").unwrap();
        assert_eq!(p, json!({"name": "A & B", "avatar": "u", "public": true}));
        assert!(steam_profile("<html></html>").is_none());
        let s = steam_badges("<playerstats><privacyState>public</privacyState><stats><hoursPlayed>1.5</hoursPlayed></stats><achievements><achievement closed=\"1\"><iconClosed><![CDATA[i]]></iconClosed><name><![CDATA[Un]]></name><description><![CDATA[x]]></description><unlockTimestamp>5</unlockTimestamp></achievement><achievement closed=\"0\"><name><![CDATA[Deux]]></name></achievement></achievements></playerstats>").unwrap();
        assert_eq!((s["hours"].as_f64(), s["all"][0]["at"].as_i64()), (Some(1.5), Some(5)));
        let card = badges(&s).unwrap();
        assert_eq!((card.title.as_str(), card.lines.row_count()), ("Succès Steam : 1 sur 2", 1));
    }

    #[test]
    fn deadlock_counts_real_games() {
        let game = |mode: i64, won: bool, at: i64| json!({"hero_id": 1, "game_mode": 1, "match_mode": mode, "match_result": 1, "player_team": i32::from(won), "player_kills": 6, "player_deaths": 2, "player_assists": 4, "net_worth": 30000, "match_duration_s": 1800, "start_time": at});
        let data = HashMap::from([("parties", json!([game(4, true, 100), game(1, false, 100), game(2, true, 100)])), ("heros", json!([{"id": 1, "name": "Abrams", "images": {"icon_image_small": "i"}}])), ("rang", json!({"badge": 116})), ("rangs", json!([{"tier": 11, "name": "Éternus", "images": {"large": "r"}}]))]);
        let get = |k: &str| Arc::new(data.get(k).cloned().unwrap_or_default());
        let mut out = GsData::default();
        deadlock(&mut out, &get, false, 0);
        assert_eq!((out.big.value.as_str(), out.rank.as_str(), out.modes.row_count(), out.games.row_count()), ("50,0%", "Éternus 6", 2, 2));
        assert_eq!(out.right.row_data(0).unwrap().lines.row_data(0).unwrap().title, "Abrams");
        let mut late = GsData::default();
        deadlock(&mut late, &get, true, 100 * DAY);
        assert_eq!(late.games.row_count(), 0);
    }

    #[test]
    fn dota_player() {
        let game = |slot: i64, radiant: bool, at: i64| json!({"item_0": 1, "item_1": 0, "item_2": 77, "hero_id": 1, "player_slot": slot, "radiant_win": radiant, "game_mode": 22, "kills": 6, "deaths": 2, "assists": 4, "duration": 1800, "start_time": at});
        let data = HashMap::from([
            ("joueur", json!({"profile": {"personaname": "J", "avatarfull": "a"}, "rank_tier": 42, "leaderboard_rank": null})),
            ("bilan", json!({"win": 3, "lose": 1})),
            ("miens", json!([{"hero_id": 2, "games": 1, "win": 0}, {"hero_id": 1, "games": 3, "win": 3}, {"hero_id": 9, "games": 0, "win": 0}])),
            ("totaux", json!([{"field": "kills", "n": 4, "sum": 20}, {"field": "deaths", "n": 4, "sum": 10}, {"field": "assists", "n": 4, "sum": 30}, {"field": "duration", "n": 4, "sum": 7200}])),
            ("modes", json!({"game_mode": {"1": {"games": 1, "win": 1}, "22": {"games": 2, "win": 1}, "23": {"games": 1, "win": 1}}})),
            ("parties", json!([game(0, true, 100), game(130, true, 100), game(130, false, 100)])),
            ("objets", json!({"blink": {"id": 1, "img": "/apps/dota2/images/dota_react/items/blink.png?t=1"}, "x": {"id": 5}})),
            ("heros", json!([{"id": 1, "name": "npc_dota_hero_axe", "localized_name": "Axe"}, {"id": 2, "name": "npc_dota_hero_lina", "localized_name": "Lina"}])),
        ]);
        let get = |k: &str| Arc::new(data.get(k).cloned().unwrap_or_default());
        let mut out = GsData::default();
        dota(&mut out, &get, false, 0);
        assert_eq!((out.name.as_str(), out.rank.as_str(), out.big.value.as_str(), out.stats.row_data(0).unwrap().value.as_str()), ("J", "Archon 2", "75,0%", "5,00"));
        assert_eq!((out.modes.row_count(), out.modes.row_data(0).unwrap().sub.as_str()), (2, "3 parties"));
        assert_eq!(out.right.row_data(0).unwrap().lines.row_data(0).unwrap().title, "Axe");
        assert_eq!(out.strip.iter().collect::<Vec<_>>(), [true, false, true]);
        assert!(out.games.row_data(0).unwrap().items.iter().eq([slint::SharedString::from("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/items/blink.png")]));
        let mut late = GsData::default();
        dota(&mut late, &get, true, 100 * DAY);
        assert_eq!(late.games.row_count(), 0);
        let mut hidden = GsData::default();
        dota(&mut hidden, &|k: &str| Arc::new(match k { "joueur" => json!({"profile": {"personaname": null}, "rank_tier": null}), "bilan" => json!({"win": 0, "lose": 0}), _ => Value::Null }), false, 0);
        assert!(!hidden.tip_title.is_empty() && hidden.rank.is_empty() && hidden.big.value.is_empty());
    }

    #[test]
    fn dota_search_and_choice() {
        let mut out = GsData::default();
        dota_search(&mut out, &json!([{"account_id": 7, "personaname": "A", "last_match_time": "2026-12-24T12:47:41.000Z"}, {"personaname": "sans numéro"}, {"account_id": 8, "personaname": "A"}]));
        let l = out.left.row_data(0).unwrap().lines;
        assert_eq!((l.row_count(), l.row_data(0).unwrap().route.as_str(), l.row_data(1).unwrap().sub.as_str()), (2, "o-stats/7", "Aucune partie connue"));
        let mut none = GsData::default();
        dota_search(&mut none, &json!([]));
        assert_eq!((none.left.row_count(), none.tip_title.is_empty()), (0, false));
        let acc = |name: &str, plat: &str| Account { name: name.into(), plat: plat.into() };
        assert_eq!(dota_target(None, &acc("", ""), Some(5)), Some(5));
        assert_eq!(dota_target(None, &acc("Pseudo", ""), Some(5)), None);
        assert_eq!(dota_target(None, &acc("Pseudo", "9"), Some(5)), Some(9));
        assert_eq!(dota_target(Some(3), &acc("Pseudo", "9"), Some(5)), Some(3));
    }

    #[test]
    fn fortnite_modes() {
        let m = json!({"matches": 100, "wins": 10, "winRate": 10.0, "kd": 1.5, "kills": 135, "killsPerMatch": 1.35, "minutesPlayed": 600, "top10": 40});
        let mut out = GsData::default();
        fortnite(&mut out, &json!({"data": {"account": {"name": "Joueur"}, "battlePass": {"level": 42}, "stats": {"all": {"overall": m, "solo": m, "duo": null}, "gamepad": {"overall": m}, "touch": null}}}), false);
        assert_eq!((out.name.as_str(), out.rank.as_str(), out.big.value.as_str(), out.modes.row_count(), out.left.row_count()), ("Joueur", "Niveau 42", "10", 1, 1));
    }

    #[test]
    fn apex_reads_both_shapes() {
        assert_eq!(fields(&json!({"data": [{"name": "BR Kills", "value": 12}, {"name": "X", "value": 0}]})), vec![("BR Kills".to_string(), 12.0)]);
        assert_eq!(fields(&json!({"kills": "7", "ImgAssets": {"icon": "i"}})), vec![("kills".to_string(), 7.0)]);
        let mut out = GsData::default();
        apex(&mut out, &json!({"global": {"name": "A", "level": 78, "rank": {"rankName": "Gold", "rankDiv": 2, "rankScore": 5400}}, "legends": {"all": {"Wraith": {"data": {"kills": {"name": "Kills", "value": 24}}, "ImgAssets": {"icon": "http://x/i.png"}}, "Octane": {"ImgAssets": {}}}}, "total": {"kills": {"name": "Kills", "value": 24}}}));
        assert_eq!((out.rank.as_str(), out.stats.row_count(), out.left.row_data(0).unwrap().lines.row_count()), ("Or 2", 1, 1));
        assert_eq!(out.left.row_data(0).unwrap().lines.row_data(0).unwrap().icon, "https://x/i.png");
    }

    #[test]
    fn rivals_joins_ranked_and_quick() {
        let hero = json!({"hero_id": 1018, "hero_name": "doctor strange", "matches": 10, "wins": 6, "kills": 50, "deaths": 20, "assists": 30});
        let side = json!({"total_matches": 10, "total_wins": 6, "total_kills": 50, "total_deaths": 20, "total_assists": 30, "total_mvp": 2});
        let mut out = GsData::default();
        rivals(&mut out, &json!({"player": {"name": "J", "level": "30", "rank": {"rank": "Gold 2"}}, "overall_stats": {"ranked": side, "unranked": side}, "heroes_ranked": [hero], "heroes_unranked": [hero, "x"], "match_history": [{"match_time_stamp": 1, "game_mode_id": 2, "player_performance": {"hero_id": 1018, "kills": 5, "deaths": 1, "assists": 2, "is_win": {"score": 1, "is_win": true}}}]}), &json!({"heroes": {"1018": {"name": "Doctor Strange", "image": "f"}}}));
        let line = out.right.row_data(0).unwrap().lines.row_data(0).unwrap();
        assert_eq!((line.title.as_str(), line.icon.as_str(), line.sub.as_str()), ("Doctor Strange", "f", "20 parties, KDA 4,00"));
        assert_eq!((out.big.value.as_str(), out.games.row_data(0).unwrap().result), ("60,0%", 1));
    }

    #[test]
    fn the_map_to_ban_is_the_one_lost_most() {
        let play = |map: &str, mode: &str, us: i64| Played { map: map.into(), mode: mode.into(), us, them: 10, ..Default::default() };
        let mut games = vec![play("de_nuke", "premier", 13), play("de_nuke", "premier", 13), play("de_nuke", "competitive", 5)];
        assert!(cs_bans(&games).is_empty());
        games.extend([play("de_mirage", "premier", 3), play("de_mirage", "premier", 13), play("de_mirage", "premier", 4)]);
        games.extend([play("de_dust2", "premier", 1), play("de_mirage", "casual", 13), play("de_mirage", "premier", 10)]);
        let l = cs_bans(&games);
        assert_eq!(l.iter().map(|x| (x.value.to_string(), x.note.to_string(), x.tone)).collect::<Vec<_>>(), [("33 %".into(), "à bannir".into(), 2), ("67 %".into(), "à garder".into(), 1)]);
    }

    #[test]
    fn counter_strike_uses_steam_then_own_games() {
        let v = json!({"playerstats": {"stats": [{"name": "total_kills", "value": 200}, {"name": "total_deaths", "value": 100}, {"name": "total_kills_headshot", "value": 80}, {"name": "total_kills_ak47", "value": 90}, {"name": "total_shots_ak47", "value": 1000}, {"name": "total_hits_ak47", "value": 200}, {"name": "total_rounds_map_de_nuke", "value": 40}, {"name": "total_wins_map_de_nuke", "value": 22}]}});
        let n = cs_numbers(&v);
        assert_eq!((cs_guns(&n), cs_maps(&n)), (vec![("ak47".to_string(), 90.0, Some(0.2))], vec![("de_nuke".to_string(), 40.0, 22.0)]));
        let mut out = GsData::default();
        counter_strike(&mut out, &|k: &str| Arc::new(if k == "joueur" { v.clone() } else { Value::Null }), &[]);
        assert_eq!((out.big.value.as_str(), out.left.row_count(), out.right.row_count()), ("2,00", 1, 1));
        let p = Played { map: "de_nuke".into(), mode: "premier".into(), us: 13, them: 7, kills: 20, deaths: 10, heads: Some(10), weapons: [("weapon_ak47".to_string(), 12)].into(), ..Default::default() };
        let mut own = GsData::default();
        counter_strike(&mut own, &|_: &str| Arc::new(Value::Null), &[p]);
        assert_eq!((own.big.value.as_str(), own.games.row_data(0).unwrap().score.as_str(), own.right.row_count()), ("2,00", "13 à 7", 1));
        assert_eq!(hours(&json!({"response": {"games": [{"appid": 730, "playtime_forever": 6000}]}}), 730), Some((100.0, 0.0)));
    }
}
