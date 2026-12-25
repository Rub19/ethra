use crate::lang::Tr;
use crate::page_profile::{col, row, toned, txt};
use crate::text::{ago, d1, fr, now_ms, pct0, pct1};
use crate::{good, ms, on_ui, ss, stat, store, App, Cell, GsData, GsGame, GsLine, GsList, GsMode, JeuxCard, JeuxData};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PORT: u16 = 49123;
const SECTION: &str = "[TAGame.MatchStatsExporter_TA]";
const OWN: &str = "TAStatsAPI.ini";
const BASE: &str = "DefaultStatsAPI.ini";
const SAVED: &str = "rw-rocket-parties";
const ME: &str = "rw-rocket-moi";
const RANK: &str = "rw-rocket-rang";
const MAX: usize = 1 << 20;
const BLUE: u32 = 0x3f8fe0;
const ORANGE: u32 = 0xe0823c;

static NOW: Mutex<Option<(Instant, Match)>> = Mutex::new(None);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub team: i64,
    pub score: i64,
    pub goals: i64,
    pub assists: i64,
    pub saves: i64,
    pub shots: i64,
    pub demos: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Match {
    pub guid: String,
    pub start: i64,
    pub end: i64,
    pub arena: String,
    pub score: [i64; 2],
    pub left: i64,
    pub overtime: bool,
    pub winner: Option<i64>,
    pub players: Vec<Player>,
}

impl Match {
    pub fn find(&self, me: &str) -> Option<&Player> {
        self.players.iter().find(|p| !me.is_empty() && p.id == me)
    }

    fn side(&self) -> usize {
        (0..2).map(|t| self.players.iter().filter(|p| p.team == t).count()).max().unwrap_or(0)
    }

    fn mode(&self) -> String {
        match self.side() {
            0 => tr!("Partie", "Game").into(),
            n => tf!("{n} contre {n}", "{n} vs {n}"),
        }
    }

    fn won(&self, p: &Player) -> bool {
        self.winner == Some(p.team)
    }

    fn best(&self) -> Option<&Player> {
        self.players.iter().filter(|p| self.won(p)).max_by_key(|p| p.score)
    }
}

fn update(slot: &mut Option<Match>, v: &Value, now: i64) {
    let game = &v["Game"];
    let guid = v["MatchGuid"].as_str().unwrap_or_default();
    if guid.is_empty() || !game.is_object() || !game["Frame"].is_null() {
        return;
    }
    let n = |x: &Value| x.as_f64().unwrap_or(0.0) as i64;
    if slot.as_ref().is_none_or(|m| m.guid != guid) {
        *slot = Some(Match { guid: guid.into(), start: now, ..Default::default() });
    }
    let Some(m) = slot else { return };
    if m.winner.is_some() {
        return;
    }
    (m.end, m.left, m.overtime) = (now, n(&game["TimeSeconds"]), game["bOvertime"] == true);
    m.arena = game["Arena"].as_str().unwrap_or_default().into();
    for t in game["Teams"].as_array().into_iter().flatten() {
        if let Some(s) = usize::try_from(n(&t["TeamNum"])).ok().and_then(|i| m.score.get_mut(i)) {
            *s = n(&t["Score"]);
        }
    }
    for p in v["Players"].as_array().into_iter().flatten() {
        let one = Player {
            id: p["PrimaryId"].as_str().unwrap_or_default().into(),
            name: p["Name"].as_str().unwrap_or_default().into(),
            team: n(&p["TeamNum"]),
            score: n(&p["Score"]),
            goals: n(&p["Goals"]),
            assists: n(&p["Assists"]),
            saves: n(&p["Saves"]),
            shots: n(&p["Shots"]),
            demos: n(&p["Demos"]),
        };
        match m.players.iter_mut().find(|o| if one.id.is_empty() { o.name == one.name } else { o.id == one.id }) {
            Some(old) => *old = one,
            None => m.players.push(one),
        }
    }
}

fn read(slot: &mut Option<Match>, msg: &Value, now: i64) -> Option<Match> {
    let own;
    let data = match &msg["Data"] {
        Value::String(s) => {
            own = serde_json::from_str(s).unwrap_or_default();
            &own
        }
        v => v,
    };
    match msg["Event"].as_str()? {
        "UpdateState" => update(slot, data, now),
        "MatchEnded" => {
            let m = slot.as_mut().filter(|m| m.winner.is_none() && data["MatchGuid"].as_str().is_none_or(|g| g == m.guid))?;
            m.winner = data["WinnerTeamNum"].as_i64().filter(|w| (0..2).contains(w));
            m.end = now;
            return m.winner.and(slot.clone());
        }
        "MatchDestroyed" => *slot = None,
        _ => {}
    }
    None
}

fn split(buf: &mut Vec<u8>) -> Vec<Value> {
    let (mut all, mut used) = (vec![], 0);
    let mut stream = serde_json::Deserializer::from_slice(buf).into_iter::<Value>();
    loop {
        match stream.next() {
            Some(Ok(v)) => {
                all.push(v);
                used = stream.byte_offset();
            }
            Some(Err(e)) if !e.is_eof() => {
                used = buf.len();
                break;
            }
            _ => break,
        }
    }
    buf.drain(..used);
    if buf.len() > MAX {
        buf.clear();
    }
    all
}

pub fn games() -> Vec<Match> {
    store::load(SAVED).unwrap_or_default()
}

fn add(all: &mut Vec<Match>, m: Match) -> bool {
    if all.iter().any(|o| o.guid == m.guid) {
        return false;
    }
    all.push(m);
    let extra = all.len().saturating_sub(500);
    all.drain(..extra);
    true
}

fn known(all: &[Match], steam: Option<i64>, saved: Option<String>) -> String {
    let seen = |id: &str| all.iter().any(|m| m.find(id).is_some());
    let own = steam.map(|i| format!("Steam|{}|0", i + 76_561_197_960_265_728)).filter(|id| seen(id));
    saved.filter(|s| !s.is_empty()).or(own).unwrap_or_default()
}

fn me(live: Option<&Match>) -> String {
    let mut all = games();
    all.extend(live.cloned());
    known(&all, crate::page_jeux::steam_id(), store::get(ME))
}

pub fn mine() -> String {
    me(None)
}

pub fn past() -> Vec<(crate::annee::Past, String)> {
    let who = mine();
    games()
        .iter()
        .filter_map(|m| {
            let p = m.find(&who)?;
            let win = if m.winner.is_none() { 0 } else if m.won(p) { 1 } else { 2 };
            Some((crate::annee::Past { at: m.start, win, name: arena(&m.arena), secs: (m.end - m.start) / 1000, ..Default::default() }, String::new()))
        })
        .collect()
}

fn documents() -> Option<PathBuf> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders").ok()?;
    key.get_value::<String, _>("Personal").ok().map(PathBuf::from)
}

fn epic() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var("ProgramData").ok()?).join("Epic/EpicGamesLauncher/Data/Manifests");
    std::fs::read_dir(dir).ok()?.flatten().find_map(|f| {
        let v: Value = serde_json::from_slice(&std::fs::read(f.path()).ok()?).ok()?;
        (v["AppName"] == "Sugar" || v["DisplayName"].as_str().is_some_and(|n| n.starts_with("Rocket League"))).then(|| v["InstallLocation"].as_str().map(PathBuf::from)).flatten()
    })
}

fn folder() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KAIRO_RL_DIR") {
        return Some(d.into()).filter(|d: &PathBuf| d.is_dir());
    }
    let steam = crate::cs2::steam_folders().into_iter().map(|d| d.join("steamapps/common/rocketleague"));
    steam.chain(epic()).map(|d| d.join("TAGame/Config")).find(|d| d.is_dir())
}

fn file() -> Option<PathBuf> {
    let dir = folder()?;
    let own = documents().filter(|_| std::env::var("KAIRO_RL_DIR").is_err()).map(|d| d.join("My Games/Rocket League/TAGame/Config").join(OWN));
    Some(own.into_iter().chain([dir.join(OWN)]).find(|f| f.is_file()).unwrap_or_else(|| dir.join(BASE)))
}

fn value(ini: &str, key: &str) -> Option<f64> {
    let mut on = false;
    for l in ini.lines().map(str::trim) {
        if l.starts_with('[') {
            on = l.eq_ignore_ascii_case(SECTION);
        } else if let Some((k, v)) = l.split_once('=').filter(|_| on) {
            if k.trim().eq_ignore_ascii_case(key) {
                return v.trim().parse().ok();
            }
        }
    }
    None
}

fn enable(ini: &str) -> String {
    let end = if ini.contains("\r\n") || ini.is_empty() { "\r\n" } else { "\n" };
    let mut out: Vec<String> = vec![];
    let (mut on, mut found) = (false, false);
    for l in ini.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            on = t.eq_ignore_ascii_case(SECTION);
            out.push(l.into());
            if on && !found {
                out.push("PacketSendRate=2".into());
                found = true;
            }
        } else if !(on && t.split_once('=').is_some_and(|x| x.0.trim().eq_ignore_ascii_case("PacketSendRate"))) {
            out.push(l.into());
        }
    }
    if !found {
        out.extend([SECTION.to_string(), format!("Port={PORT}"), "PacketSendRate=2".into()]);
    }
    out.join(end) + end
}

fn port_of(ini: &str) -> Option<u16> {
    value(ini, "PacketSendRate").filter(|r| *r > 0.0)?;
    Some(value(ini, "Port").map(|p| p as u16).filter(|p| *p > 0).unwrap_or(PORT))
}

fn linked() -> Option<u16> {
    port_of(&std::fs::read_to_string(file()?).ok()?)
}

pub fn installed() -> bool {
    folder().is_some()
}

pub fn is_linked() -> bool {
    linked().is_some()
}

pub fn listen() {
    static ON: AtomicBool = AtomicBool::new(false);
    if linked().is_none() || ON.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| loop {
        if let Some(port) = linked() {
            let _ = follow(port);
        }
        if let Ok(mut n) = NOW.lock() {
            *n = None;
        }
        std::thread::sleep(Duration::from_secs(5));
    });
}

fn follow(port: u16) -> std::io::Result<()> {
    let to = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = std::net::TcpStream::connect_timeout(&to, Duration::from_secs(2))?;
    s.set_read_timeout(Some(Duration::from_secs(120)))?;
    let (mut buf, mut part, mut slot) = (vec![], [0u8; 16384], None);
    let mut drawn: Option<Instant> = None;
    loop {
        let n = s.read(&mut part)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&part[..n]);
        let mut saved = false;
        for msg in split(&mut buf) {
            if let Some(done) = read(&mut slot, &msg, now_ms()) {
                let mut all = games();
                if add(&mut all, done) {
                    store::save(SAVED, &all);
                    saved = true;
                }
            }
        }
        if let Ok(mut n) = NOW.lock() {
            *n = slot.clone().map(|m| (Instant::now(), m));
        }
        if saved || drawn.is_none_or(|t| t.elapsed() >= Duration::from_millis(900)) {
            drawn = Some(Instant::now());
            on_ui(move |a| match a.page().as_str() {
                "g-direct" => crate::page_jeux::render(a),
                "g-stats" if saved => crate::jeux_stats::render(a),
                _ => {}
            });
        }
    }
}

const ARENAS: [(&str, &str); 17] = [
    ("stadium", "DFH Stadium"),
    ("eurostadium", "Mannfield"),
    ("trainstation", "Urban Central"),
    ("park", "Beckwith Park"),
    ("utopiastadium", "Utopia Coliseum"),
    ("cs", "Champions Field"),
    ("underwater", "AquaDome"),
    ("neotokyo", "Neo Tokyo"),
    ("farm", "Farmstead"),
    ("wasteland", "Wasteland"),
    ("beach", "Salty Shores"),
    ("arc", "Starbase ARC"),
    ("chn", "Forbidden Temple"),
    ("ff", "Estadio Vida"),
    ("music", "Neon Fields"),
    ("outlaw", "Deadeye Canyon"),
    ("street", "Sovereign Heights"),
];

pub fn arena(name: &str) -> String {
    let low = name.to_lowercase();
    let first = low.split('_').next().unwrap_or_default();
    if let Some(a) = ARENAS.iter().find(|a| a.0 == first) {
        return a.1.into();
    }
    if first.is_empty() { tr!("Arène inconnue", "Unknown arena").into() } else { name.split('_').next().unwrap_or_default().into() }
}

fn team(t: i64) -> &'static str {
    if t == 0 { tr!("Bleu", "Blue") } else { "Orange" }
}

fn tint(t: i64) -> slint::Color {
    let c = if t == 0 { BLUE } else { ORANGE };
    slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn clock(m: &Match) -> String {
    let t = crate::text::mmss(m.left.max(0) as f64);
    if m.overtime { tf!("prolongation, {t}", "overtime, {t}") } else { tf!("{t} restantes", "{t} left") }
}

pub const LINK_TITLE: Tr = Tr("Relier Rocket League", "Link Rocket League");

pub fn show(out: &mut JeuxData) {
    out.search = false;
    let ask = |out: &mut JeuxData, title: &str, text: &str, button: &str, key: &str| {
        (out.empty, out.error, out.button, out.key) = (ss(title), ss(text), ss(button), ss(key));
    };
    if !installed() {
        return ask(out, tr!("Rocket League n'est pas installé", "Rocket League isn't installed"), tr!("Installe le jeu avec Epic Games ou Steam, puis reviens ici.", "Install the game with Epic Games or Steam, then come back here."), tr!("Réessayer", "Retry"), "retry");
    }
    if !is_linked() {
        return ask(out, LINK_TITLE.get(), tr!("Kairo active un réglage du jeu prévu pour ça, « Stats API ». Le jeu envoie alors le score à ce PC, et rien ne part sur internet. Ferme Rocket League avant, puis relance-le.", "Kairo turns on a game setting made for this, \"Stats API\". The game then sends the score to this PC, and nothing goes online. Close Rocket League first, then start it again."), tr!("Relier le jeu", "Link the game"), "rl-link");
    }
    let live = NOW.lock().ok().and_then(|n| n.clone()).filter(|n| n.0.elapsed() < Duration::from_secs(60)).map(|n| n.1);
    match live {
        Some(m) => fill(out, &m, &me(Some(&m))),
        None => ask(out, tr!("Aucune partie en cours", "No game in progress"), tr!("Lance une partie en ligne : le score s'affiche ici tout seul. Si le jeu était ouvert quand tu l'as relié, redémarre-le.", "Start an online game: the score shows up here by itself. If the game was open when you linked it, restart it."), tr!("Réessayer", "Retry"), "retry"),
    }
}

fn fill(out: &mut JeuxData, m: &Match, me: &str) {
    let own = m.find(me);
    out.title = ss(tf!("Bleu {} à {} Orange", "Blue {} to {} Orange", m.score[0], m.score[1]));
    let state = match m.winner {
        Some(w) => tf!("victoire {}", "{} wins", team(w)),
        None => clock(m),
    };
    out.text = ss(format!("{}, {}, {state}", arena(&m.arena), m.mode()));
    if let Some(p) = own {
        out.stats = ms(vec![
            stat(p.score.to_string(), "Score", 0),
            stat(p.goals.to_string(), tr!("Buts", "Goals"), 0),
            stat(p.assists.to_string(), tr!("Passes", "Assists"), 0),
            stat(p.saves.to_string(), tr!("Arrêts", "Saves"), 0),
            stat(p.shots.to_string(), tr!("Tirs", "Shots"), 0),
            stat(p.demos.to_string(), tr!("Démolitions", "Demolitions"), 0),
        ]);
    }
    let mut all: Vec<&Player> = m.players.iter().collect();
    all.sort_by_key(|p| (p.team, std::cmp::Reverse(p.score)));
    out.cols = ms(vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Équipe", "Team"), 110.0), col("Score", 90.0), col(tr!("Buts", "Goals"), 80.0), col(tr!("Passes", "Assists"), 80.0), col(tr!("Arrêts", "Saves"), 80.0), col(tr!("Tirs", "Shots"), 80.0), col(tr!("Démolitions", "Demolitions"), 110.0)]);
    out.rows = ms(all
        .iter()
        .map(|p| {
            let n = |x: i64| txt(x.to_string());
            let name: Cell = if p.id == me && !me.is_empty() { toned(tf!("{} (toi)", "{} (you)", p.name), 1) } else { txt(&p.name) };
            row(vec![name, Cell { color: tint(p.team), use_color: true, ..txt(team(p.team)) }, n(p.score), n(p.goals), n(p.assists), n(p.saves), n(p.shots), n(p.demos)], "")
        })
        .collect());
    if own.is_none() {
        out.flat = true;
        out.cards = ms(all.iter().filter(|p| !p.id.is_empty()).map(|p| JeuxCard { title: ss(&p.name), value: ss(tr!("C'est toi ?", "Is this you?")), sub: ss(tr!("Suivre tes stats", "Track your stats")), color: tint(p.team), route: ss(format!("rl-me:{}", p.id)), ..Default::default() }).collect());
    }
}

fn sum(all: &[(&Match, &Player)], f: impl Fn(&Player) -> i64) -> f64 {
    all.iter().map(|x| f(x.1)).sum::<i64>() as f64
}

fn rank_name(r: usize) -> String {
    let tiers = [tr!("Bronze", "Bronze"), tr!("Argent", "Silver"), tr!("Or", "Gold"), tr!("Platine", "Platinum"), tr!("Diamant", "Diamond"), "Champion", tr!("Grand champion", "Grand Champion")];
    match tiers.get(r / 3) {
        Some(t) => format!("{t} {}", ["I", "II", "III"][r % 3]),
        None => "Supersonic Legend".into(),
    }
}

fn noted(list: &mut Vec<(i64, usize)>, r: usize, at: i64) {
    if r < 22 && list.last().is_none_or(|x| x.1 != r) {
        if list.last().is_some_and(|x| at - x.0 < 300_000) {
            list.pop();
        }
        list.push((at, r));
    }
}

fn ranks(out: &mut GsData, list: &[(i64, usize)]) {
    use slint::Model;
    let now = list.last().map(|x| x.1);
    out.rank_label = ss(now.map(|r| tf!("Ton rang : {}", "Your rank: {}", rank_name(r))).unwrap_or_else(|| tr!("Noter ton rang", "Log your rank").into()));
    out.ranks = ms((0..22).map(|r| crate::opt(format!("rl-rang:{r}"), rank_name(r), now == Some(r))).collect());
    if list.is_empty() {
        return;
    }
    let lines = (0..list.len())
        .rev()
        .take(10)
        .map(|i| {
            let (at, r) = list[i];
            let before = i.checked_sub(1).map(|b| list[b].1);
            let (tone, note) = match before {
                Some(b) if r > b => (1, tr!("monte", "up")),
                Some(b) if r < b => (2, tr!("descend", "down")),
                _ => (0, tr!("départ", "start")),
            };
            GsLine { title: ss(rank_name(r)), sub: ss(ago(at)), value: ss(before.map(|b| format!("{:+}", r as i64 - b as i64)).unwrap_or_default()), note: ss(note), tone, bar: (r + 1) as f32 / 22.0, ..Default::default() }
        })
        .collect();
    let list = GsList { title: ss(tr!("Ton rang", "Your rank")), note: ss(tr!("Noté par toi : le jeu ne le donne pas.", "Logged by you: the game doesn't share it.")), lines: ms(lines) };
    out.right = ms(std::iter::once(list).chain(out.right.iter()).collect());
}

pub fn stats(out: &mut GsData) {
    collect(out, &games(), &me(None));
    ranks(out, &store::load::<Vec<(i64, usize)>>(RANK).unwrap_or_default());
    if !installed() {
        (out.tip_title, out.tip_text) = (ss(tr!("Rocket League n'est pas installé", "Rocket League isn't installed")), ss(tr!("Installe le jeu avec Epic Games ou Steam, puis reviens ici.", "Install the game with Epic Games or Steam, then come back here.")));
    } else if !is_linked() {
        (out.tip_title, out.tip_text, out.tip_button, out.tip_key) = (ss(tr!("Suis tes parties une par une", "Track your games one by one")), ss(tr!("Relie le jeu : Kairo garde alors ton score, tes buts et tes arrêts après chaque partie en ligne. Ferme Rocket League avant, puis relance-le.", "Link the game: Kairo then keeps your score, goals and saves after each online game. Close Rocket League first, then start it again.")), ss(tr!("Relier le jeu", "Link the game")), ss("rl-link"));
    }
}

fn collect(out: &mut GsData, games: &[Match], me: &str) {
    out.note = ss(tr!("Chiffres envoyés par le jeu lui-même, gardés sur ce PC. Seules les parties en ligne finies avec Kairo ouvert comptent. Le jeu ne donne pas ton rang.", "Numbers sent by the game itself, kept on this PC. Only online games finished with Kairo open count. The game doesn't share your rank."));
    let mine: Vec<(&Match, &Player)> = games.iter().rev().filter_map(|m| Some((m, m.find(me)?))).collect();
    if mine.is_empty() {
        (out.tip_title, out.tip_text) = if let Some(m) = games.last() {
            let lines = m.players.iter().filter(|p| !p.id.is_empty()).map(|p| GsLine { title: ss(&p.name), sub: ss(team(p.team)), value: ss(p.score.to_string()), note: ss("score"), route: ss(format!("g-stats/{}", p.id)), ..Default::default() }).collect();
            out.left = ms(vec![GsList { title: ss(tr!("Lequel est ton pseudo ?", "Which name is yours?")), note: ss(tr!("Les joueurs de ta dernière partie.", "The players in your last game.")), lines: ms(lines) }]);
            (ss(tr!("Choisis ton pseudo une seule fois", "Pick your name just once")), ss(tr!("Le jeu ne dit pas lequel des joueurs est toi. Clique sur ton pseudo : tes parties déjà gardées comptent aussi.", "The game doesn't say which player is you. Click your name: games already kept count too.")))
        } else {
            (ss(tr!("Le jeu est relié", "The game is linked")), ss(tr!("Joue en ligne avec Kairo ouvert : ta partie s'ajoute ici dès qu'elle se termine.", "Play online with Kairo open: your game is added here as soon as it ends.")))
        };
        return;
    }
    let n = mine.len() as f64;
    let wins = mine.iter().filter(|(m, p)| m.won(p)).count() as f64;
    out.name = ss(&mine[0].1.name);
    out.sub = ss(tf!("{} parties gardées", "{} games kept", fr(mine.len() as i64)));
    out.big = stat(pct1(wins / n), tr!("de victoires", "win rate"), good(wins / n >= 0.5));
    let per = |f: fn(&Player) -> i64| d1(sum(&mine, f) / n);
    let (goals, shots) = (sum(&mine, |p| p.goals), sum(&mine, |p| p.shots));
    out.stats = ms(vec![stat(per(|p| p.score), tr!("Score moyen", "Average score"), 0), stat(per(|p| p.goals), tr!("Buts par partie", "Goals per game"), 0), stat(per(|p| p.assists), tr!("Passes par partie", "Assists per game"), 0), stat(per(|p| p.saves), tr!("Arrêts par partie", "Saves per game"), 0), stat(if shots > 0.0 { pct0(goals / shots) } else { "-".into() }, tr!("Tirs marqués", "Shots scored"), 0)]);
    out.strip = ms(mine.iter().take(20).map(|(m, p)| m.won(p)).collect());
    let split = |key: &dyn Fn(&Match) -> String| {
        let mut all: HashMap<String, (f64, f64)> = HashMap::new();
        for (m, p) in &mine {
            let e = all.entry(key(m)).or_default();
            *e = (e.0 + 1.0, e.1 + f64::from(u8::from(m.won(p))));
        }
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by(|x, y| y.1 .0.total_cmp(&x.1 .0).then(x.0.cmp(&y.0)));
        all
    };
    let many = |n: f64| tf!("{} parties", "{} games", fr(n as i64));
    out.modes = ms(split(&|m| m.mode()).iter().take(4).map(|(k, (n, w))| GsMode { title: ss(k), sub: ss(many(*n)), value: ss(pct0(w / n)), label: ss(tr!("de victoires", "win rate")), tone: good(w / n >= 0.5), bar: (w / n) as f32, stats: ms(vec![stat(fr(*w as i64), tr!("Victoires", "Wins"), 0), stat(fr((n - w) as i64), tr!("Défaites", "Losses"), 0)]) }).collect());
    out.games = ms(mine
        .iter()
        .take(20)
        .map(|(m, p)| {
            let (us, them) = (m.score[p.team.clamp(0, 1) as usize], m.score[1 - p.team.clamp(0, 1) as usize]);
            let mvp = m.best().is_some_and(|b| b.id == p.id);
            let sub = format!("{}, {}", m.mode(), ago(m.end));
            GsGame { title: ss(arena(&m.arena)), sub: ss(if mvp { format!("MVP, {sub}") } else { sub }), kda: ss(format!("{} / {} / {}", p.goals, p.assists, p.saves)), kd: ss(tr!("But, pas., arr.", "G, A, saves")), score: ss(tf!("{us} à {them}", "{us} to {them}")), result: good(m.won(p)), result_text: ss(if m.won(p) { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), ..Default::default() }
        })
        .collect());
    let top = |f: fn(&Player) -> i64| mine.iter().map(|x| f(x.1)).max().unwrap_or(0).to_string();
    let record = |title: &str, value: String| GsLine { title: ss(title), value: ss(value), ..Default::default() };
    let mvps = mine.iter().filter(|(m, p)| m.best().is_some_and(|b| b.id == p.id)).count();
    let maps = split(&|m| arena(&m.arena)).iter().take(8).map(|(k, (n, w))| GsLine { title: ss(k), sub: ss(many(*n)), value: ss(pct0(w / n)), note: ss(tr!("victoires", "wins")), tone: good(w / n >= 0.5), bar: (w / n) as f32, ..Default::default() }).collect();
    out.right = ms(vec![
        GsList { title: ss(tr!("Tes records", "Your records")), note: ss(tr!("Sur une seule partie.", "In a single game.")), lines: ms(vec![record("Score", top(|p| p.score)), record(tr!("Buts", "Goals"), top(|p| p.goals)), record(tr!("Arrêts", "Saves"), top(|p| p.saves)), record(tr!("Démolitions", "Demolitions"), top(|p| p.demos)), record(tr!("Fois MVP", "Times MVP"), mvps.to_string())]) },
        GsList { title: ss(tr!("Tes arènes", "Your arenas")), note: ss(tr!("Les plus jouées d'abord.", "Most played first.")), lines: ms(maps) },
    ]);
}

pub fn summary() -> Vec<crate::Stat> {
    use slint::Model;
    let mut out = GsData::default();
    collect(&mut out, &games(), &me(None));
    if out.big.value.is_empty() { vec![] } else { std::iter::once(out.big).chain(out.stats.iter()).collect() }
}

fn refresh(a: &mut App) {
    if a.page() == "g-stats" {
        crate::jeux_stats::render(a);
    } else {
        crate::page_jeux::render(a);
    }
}

pub fn choose(id: &str) {
    store::set(ME, id.to_string());
}

fn write(path: &Path) -> std::io::Result<()> {
    let old = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        r => r?,
    };
    if port_of(&old).is_some() { Ok(()) } else { std::fs::write(path, enable(&old)) }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(id) = key.strip_prefix("rl-me:") {
        choose(id);
        refresh(a);
        return true;
    }
    if let Some(r) = key.strip_prefix("rl-rang:").and_then(|r| r.parse().ok()) {
        let mut list: Vec<(i64, usize)> = store::load(RANK).unwrap_or_default();
        noted(&mut list, r, now_ms());
        store::save(RANK, &list);
        refresh(a);
        return true;
    }
    if key != "rl-link" {
        return false;
    }
    if crate::net::readonly() && std::env::var("KAIRO_RL_DIR").is_err() {
        return true;
    }
    if let Some(Err(e)) = file().map(|f| write(&f)) {
        a.toast(tf!("Impossible de changer le réglage du jeu : {e}", "Can't change the game setting: {e}"));
    }
    listen();
    refresh(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    fn state(guid: &str, goals: i64) -> Value {
        json!({"Event": "UpdateState", "Data": {"MatchGuid": guid, "Players": [
            {"Name": "Moi", "PrimaryId": "Steam|76561197960265733|0", "TeamNum": 1, "Score": 300, "Goals": goals, "Shots": 4, "Assists": 1, "Saves": 2, "Demos": 0},
            {"Name": "Lui", "PrimaryId": "Epic|x|0", "TeamNum": 0, "Score": 120, "Goals": 1, "Shots": 2, "Assists": 0, "Saves": 0, "Demos": 3}
        ], "Game": {"Teams": [{"TeamNum": 0, "Score": 1}, {"TeamNum": 1, "Score": goals}], "TimeSeconds": 61, "bOvertime": false, "Arena": "EuroStadium_Night_P"}}})
    }

    #[test]
    fn messages_are_cut_anywhere() {
        let raw = format!("{}{}\n{}", json!({"Event": "a"}), json!({"Event": "b"}), json!({"Event": "é"}));
        for at in 0..raw.len() {
            let mut buf = raw.as_bytes()[..at].to_vec();
            let mut got = split(&mut buf);
            buf.extend_from_slice(&raw.as_bytes()[at..]);
            got.extend(split(&mut buf));
            assert_eq!((got.len(), buf.len()), (3, 0), "{at}");
        }
        let mut bad = b"GET / {".to_vec();
        assert!(split(&mut bad).is_empty() && bad.is_empty());
    }

    #[test]
    fn ranks_are_logged_when_they_change() {
        let mut list = vec![];
        for (r, at) in [(6, 0), (7, 1000), (7, 900_000), (8, 1_800_000), (40, 9_000_000)] {
            noted(&mut list, r, at);
        }
        assert_eq!(list, [(1000, 7), (1_800_000, 8)]);
        assert_eq!((rank_name(0).as_str(), rank_name(20).as_str(), rank_name(21).as_str()), ("Bronze I", "Grand champion III", "Supersonic Legend"));
        let mut out = GsData::default();
        ranks(&mut out, &list);
        let first = out.right.row_data(0).unwrap().lines.row_data(0).unwrap();
        assert_eq!((out.ranks.row_count(), first.tone, first.value.as_str()), (22, 1, "+1"));
    }

    #[test]
    fn a_match_is_kept_once() {
        let mut slot = None;
        assert!(read(&mut slot, &state("", 1), 1).is_none() && slot.is_none());
        read(&mut slot, &state("g", 1), 10);
        read(&mut slot, &state("g", 3), 20);
        let end = json!({"Event": "MatchEnded", "Data": json!({"MatchGuid": "g", "WinnerTeamNum": 1}).to_string()});
        let m = read(&mut slot, &end, 30).unwrap();
        assert!(read(&mut slot, &end, 31).is_none());
        assert_eq!((m.start, m.end, m.score, m.players.len(), m.mode().as_str(), arena(&m.arena).as_str()), (10, 30, [1, 3], 2, "1 contre 1", "Mannfield"));
        let mut all = vec![];
        assert!(add(&mut all, m.clone()) && !add(&mut all, m.clone()));
        let me = known(&all, Some(5), None);
        assert_eq!((me.as_str(), known(&all, Some(6), None).as_str(), known(&all, Some(5), Some("Epic|x|0".into())).as_str()), ("Steam|76561197960265733|0", "", "Epic|x|0"));
        let mut out = GsData::default();
        collect(&mut out, &all, &me);
        assert_eq!((out.name.as_str(), out.big.value.as_str(), out.games.row_count()), ("Moi", "100,0%", 1));
        assert_eq!((out.games.row_data(0).unwrap().score.as_str(), out.stats.row_data(4).unwrap().value.as_str()), ("3 à 1", "75%"));
        let mut ask = GsData::default();
        collect(&mut ask, &all, "");
        assert_eq!(ask.left.row_data(0).unwrap().lines.row_count(), 2);
        let mut live = JeuxData::default();
        fill(&mut live, &m, "");
        assert_eq!((live.rows.row_count(), live.cards.row_count(), live.stats.row_count()), (2, 2, 0));
        read(&mut slot, &json!({"Event": "MatchDestroyed", "Data": {}}), 40);
        assert!(slot.is_none());
    }

    #[test]
    fn the_setting_changes_alone() {
        let ini = "[Autre]\r\nPacketSendRate=9\r\n[TAGame.MatchStatsExporter_TA]\r\nPort=5000\r\nPacketSendRate=0\r\n";
        assert_eq!(port_of(ini), None);
        let new = enable(ini);
        assert_eq!((port_of(&new), new.contains("[Autre]\r\nPacketSendRate=9\r\n"), new.matches("PacketSendRate").count()), (Some(5000), true, 2));
        assert_eq!(port_of(&enable("")), Some(PORT));
        assert_eq!(port_of("[Autre]\nPacketSendRate=9"), None);
    }
}
