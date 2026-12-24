use crate::history::{cs, is_remake, kda, n, win, Game, Participant};
use crate::lol::*;
use crate::page_profile::score;
use crate::text::{fr, pct0};
use crate::{ms, on_ui, spawn, ss, with_app, App, WBar, WrapData};
use chrono::{Datelike, TimeZone, Timelike};
use std::collections::HashMap;
use std::sync::Mutex;

const PAGE: i64 = 100;
const MAX_GAMES: i64 = 1500;

#[derive(Clone, Debug, Default)]
pub struct Played {
    pub champ: i64,
    pub win: bool,
    pub at: i64,
    pub minutes: f64,
    pub role: String,
    pub k: i64,
    pub d: i64,
    pub a: i64,
    pub score: i64,
    pub mvp: bool,
    pub mates: Vec<(String, String, i64)>,
}

struct St {
    year: i32,
    puuid: String,
    list: Vec<Played>,
    kinds: Vec<&'static str>,
    page: usize,
    guess: i32,
}

static ST: Mutex<Option<St>> = Mutex::new(None);

fn local(ms: i64) -> chrono::DateTime<chrono::Local> {
    chrono::Local.timestamp_millis_opt(ms).single().unwrap_or_else(chrono::Local::now)
}

pub fn wrap_year() -> Option<i32> {
    let now = chrono::Local::now();
    match now.month() {
        12 => Some(now.year()),
        1 => Some(now.year() - 1),
        _ => None,
    }
}

fn role_of(p: &Participant) -> String {
    let t = &p.timeline;
    let lane = t["lane"].as_str().unwrap_or("");
    let role = t["role"].as_str().unwrap_or("");
    match lane {
        "TOP" => tr!("Haut", "Top"),
        "JUNGLE" => "Jungle",
        "MIDDLE" | "MID" => tr!("Milieu", "Mid"),
        "BOTTOM" | "BOT" if role.contains("SUPPORT") => "Support",
        "BOTTOM" | "BOT" => tr!("Bas", "Bot"),
        _ => "",
    }
    .to_string()
}

fn game_score(g: &Game, p: &Participant) -> i64 {
    let kp = |x: &Participant| (n(&x.stats, "kills") + n(&x.stats, "assists")) / g.participants.iter().filter(|y| y.team_id == x.team_id).map(|y| n(&y.stats, "kills")).sum::<f64>().max(1.0);
    let mut s = vec![score(g, p, &|x| kda(&x.stats) + kp(x) * 3.0 + n(&x.stats, "totalDamageDealtToChampions") / 10000.0), score(g, p, &|x| n(&x.stats, "damageDealtToObjectives"))];
    if g.map_id == 12 {
        s.push(score(g, p, &|x| n(&x.stats, "totalDamageTaken") + n(&x.stats, "damageSelfMitigated")));
    } else {
        s.push(score(g, p, &|x| cs(&x.stats)));
        s.push(score(g, p, &|x| n(&x.stats, "visionScore")));
    }
    s.iter().sum::<i64>() / s.len() as i64
}

pub fn played(g: &Game, puuid: &str) -> Option<Played> {
    let p = g.find(puuid).or_else(|| (g.participants.len() == 1).then(|| g.me()))?;
    let s = &p.stats;
    let full = g.participants.len() > 1;
    let sc = if full { game_score(g, p) } else { 0 };
    let mvp = full && g.participants.iter().all(|x| x.participant_id == p.participant_id || game_score(g, x) <= sc);
    let mates = g
        .participants
        .iter()
        .filter(|x| x.team_id == p.team_id && x.participant_id != p.participant_id)
        .filter_map(|x| g.who(x.participant_id).map(|w| (w.puuid.clone(), if w.game_name.is_empty() { w.summoner_name.clone() } else { w.game_name.clone() }, x.champion_id)))
        .filter(|m| !m.0.is_empty())
        .collect();
    Some(Played { champ: p.champion_id, win: win(p), at: g.game_creation, minutes: g.game_duration as f64 / 60.0, role: role_of(p), k: n(s, "kills") as i64, d: n(s, "deaths") as i64, a: n(s, "assists") as i64, score: sc, mvp, mates })
}

fn year_of(ms: i64) -> i32 {
    local(ms).year()
}

pub fn open(a: &mut App) {
    let Some(year) = wrap_year().or_else(|| Some(chrono::Local::now().year())) else { return };
    let Some(me) = a.self_.clone() else {
        a.toast(tr!("Ouvre le client League pour voir ton Wrapped", "Open the League client to see your Wrapped"));
        return;
    };
    {
        let g = ST.lock().unwrap();
        if let Some(st) = g.as_ref().filter(|s| s.year == year && s.puuid == me.puuid) {
            let mut st2 = St { year, puuid: st.puuid.clone(), list: st.list.clone(), kinds: vec![], page: 0, guess: -1 };
            drop(g);
            finish(a, &mut st2);
            return;
        }
    }
    a.data().set_wrap(WrapData { show: true, loading: true, year: ss(year.to_string()), status: ss(tr!("Lecture de tes parties…", "Reading your games…")), ..Default::default() });
    let puuid = me.puuid.clone();
    spawn(async move {
        let mut games: Vec<Game> = crate::store::load(&format!("rw-games-{puuid}")).unwrap_or_default();
        let mut beg = 0;
        while beg < MAX_GAMES {
            let path = format!("/lol-match-history/v1/products/lol/{puuid}/matches?begIndex={beg}&endIndex={}", beg + PAGE - 1);
            let Ok(r) = crate::net::get(&path).await else { break };
            let page: Vec<Game> = serde_json::from_value(r["games"]["games"].clone()).unwrap_or_default();
            if page.is_empty() {
                break;
            }
            let old = page.iter().all(|g| year_of(g.game_creation) < year);
            games.extend(page);
            if old {
                break;
            }
            beg += PAGE;
        }
        let mut seen = std::collections::HashSet::new();
        games.retain(|g| seen.insert(g.game_id) && year_of(g.game_creation) == year && !is_remake(g));
        let total = games.len();
        let mut list = vec![];
        for (i, g) in games.iter().enumerate() {
            let full = match game_details(g.game_id).await {
                Ok(d) => (*d).clone(),
                Err(_) => g.clone(),
            };
            if let Some(p) = played(&full, &puuid).or_else(|| played(g, &puuid)) {
                list.push(p);
            }
            if i % 10 == 9 {
                let msg = tf!("{} parties lues sur {}", "{} games read out of {}", i + 1, total);
                on_ui(move |a| {
                    let mut w = a.data().get_wrap();
                    w.status = ss(msg);
                    a.data().set_wrap(w);
                });
            }
        }
        on_ui(move |a| {
            if !a.data().get_wrap().show {
                *ST.lock().unwrap() = Some(St { year, puuid: puuid.clone(), list, kinds: vec![], page: 0, guess: -1 });
                return;
            }
            let mut st = St { year, puuid, list, kinds: vec![], page: 0, guess: -1 };
            finish(a, &mut st);
        });
    });
}

fn finish(a: &mut App, st: &mut St) {
    let Some(d) = a.d.clone() else {
        let list = st.list.clone();
        let (year, puuid) = (st.year, st.puuid.clone());
        spawn(async move {
            if let Ok(d) = ddragon().await {
                on_ui(move |a| {
                    a.d = Some(d);
                    finish(a, &mut St { year, puuid, list, kinds: vec![], page: 0, guess: -1 });
                });
            }
        });
        return;
    };
    st.kinds = kinds(&st.list);
    st.page = 0;
    st.guess = -1;
    let name = a.self_.as_ref().map(|s| s.game_name.clone()).unwrap_or_default();
    let data = view(&d, st, &name);
    a.data().set_wrap(data);
    *ST.lock().unwrap() = Some(St { year: st.year, puuid: st.puuid.clone(), list: std::mem::take(&mut st.list), kinds: st.kinds.clone(), page: 0, guess: -1 });
}

fn by_champ(list: &[Played]) -> Vec<(i64, usize, usize)> {
    let mut m: HashMap<i64, (usize, usize)> = HashMap::new();
    for p in list {
        let e = m.entry(p.champ).or_default();
        e.0 += 1;
        e.1 += p.win as usize;
    }
    let mut v: Vec<(i64, usize, usize)> = m.into_iter().map(|(c, (g, w))| (c, g, w)).collect();
    v.sort_by_key(|x| (std::cmp::Reverse(x.1), std::cmp::Reverse(x.2), x.0));
    v
}

fn top_wins(list: &[Played]) -> Vec<(i64, usize, usize)> {
    let mut v = by_champ(list);
    v.retain(|x| x.2 > 0);
    v.sort_by_key(|x| (std::cmp::Reverse(x.2), std::cmp::Reverse(x.1), x.0));
    v.truncate(3);
    v
}

fn duo(list: &[Played]) -> Option<(String, String, usize, usize)> {
    let mut m: HashMap<String, (String, usize, usize)> = HashMap::new();
    for p in list {
        for (id, name, _) in &p.mates {
            let e = m.entry(id.clone()).or_insert_with(|| (name.clone(), 0, 0));
            e.1 += 1;
            e.2 += p.win as usize;
        }
    }
    m.into_iter().filter(|x| x.1 .1 >= 3).max_by(|a, b| (a.1 .1, a.1 .2, &b.0).cmp(&(b.1 .1, b.1 .2, &a.0))).map(|(id, (name, g, w))| (id, name, g, w))
}

fn night(h: u32) -> bool {
    h >= 22 || h < 5
}

pub fn kinds(list: &[Played]) -> Vec<&'static str> {
    let mut k = vec!["intro", "games"];
    if top_wins(list).len() == 3 {
        k.push("top");
        k.push("reveal");
    }
    if !list.is_empty() {
        k.push("champs");
    }
    if list.iter().filter(|p| !p.role.is_empty()).count() >= 3 {
        k.push("roles");
    }
    if duo(list).is_some() {
        k.push("duo");
    }
    if list.iter().any(|p| p.score > 0) {
        k.push("best");
    }
    if list.len() >= 5 {
        k.push("night");
    }
    k.push("final");
    k
}

fn bar(label: impl AsRef<str>, pic: impl AsRef<str>, value: f64, text: impl AsRef<str>, sub: impl AsRef<str>, hi: bool) -> WBar {
    WBar { label: ss(label), pic: ss(pic), value: value as f32, rate: 0.0, text: ss(text), sub: ss(sub), hi }
}

fn style(list: &[Played]) -> String {
    let mut hours = [0usize; 24];
    for p in list {
        hours[local(p.at).hour() as usize] += 1;
    }
    let nights: usize = (0..24).filter(|h| night(*h as u32)).map(|h| hours[h]).sum();
    if nights * 10 >= list.len().max(1) * 4 {
        return tr!("Oiseau de nuit", "Night owl").into();
    }
    let peak = (0..24).max_by_key(|h| hours[*h]).unwrap_or(20);
    match peak {
        5..=11 => tr!("Lève-tôt", "Early bird"),
        12..=17 => tr!("Joueur d'après-midi", "Afternoon player"),
        _ => tr!("Joueur du soir", "Evening player"),
    }
    .into()
}

fn view(d: &DD, st: &St, name: &str) -> WrapData {
    let list = &st.list;
    let champ = |id: i64| d.champs.get(&id).cloned();
    let cname = |id: i64| champ(id).map(|c| c.name).unwrap_or_default();
    let splash = |id: i64| champ(id).map(|c| img_splash(&c.id)).unwrap_or_default();
    let loading = |id: i64| champ(id).map(|c| img_loading(&c.id)).unwrap_or_default();
    let total = list.len();
    let wins = list.iter().filter(|p| p.win).count();
    let mut days: HashMap<(u32, u32), usize> = HashMap::new();
    for p in list {
        let t = local(p.at);
        *days.entry((t.month(), t.day())).or_default() += 1;
    }
    let busy = days.iter().max_by_key(|x| (x.1, std::cmp::Reverse(*x.0))).map(|((m, dd), c)| tf!("Jour le plus chargé : {dd} {}, {c} parties.", "Busiest day: {} {dd}, {c} games.", crate::text::MONTHS[(*m as usize).saturating_sub(1).min(11)])).unwrap_or_default();
    let champs = by_champ(list);
    let top = top_wins(list);
    let first = top.first().copied().unwrap_or_default();
    let mut choices: Vec<i64> = vec![first.0];
    choices.extend(champs.iter().map(|c| c.0).filter(|c| !top.iter().any(|t| t.0 == *c)).take(2));
    for c in champs.iter().map(|c| c.0) {
        if choices.len() >= 3 {
            break;
        }
        if !choices.contains(&c) {
            choices.push(c);
        }
    }
    choices.sort();
    let rest_g = total.saturating_sub(first.1);
    let rest_w = wins.saturating_sub(first.2);
    let rate1 = first.2 as f64 / first.1.max(1) as f64;
    let rate_rest = rest_w as f64 / rest_g.max(1) as f64;
    let diff = ((rate1 - rate_rest) * 100.0).round() as i64;
    let top3_share = champs.iter().take(3).map(|c| c.1).sum::<usize>() as f64 / total.max(1) as f64;
    let maxg = champs.first().map(|c| c.1).unwrap_or(1).max(1) as f64;
    let mut roles: HashMap<String, (usize, usize)> = HashMap::new();
    for p in list.iter().filter(|p| !p.role.is_empty()) {
        let e = roles.entry(p.role.clone()).or_default();
        e.0 += 1;
        e.1 += p.win as usize;
    }
    let mut roles: Vec<(String, usize, usize)> = roles.into_iter().map(|(r, (g, w))| (r, g, w)).collect();
    roles.sort_by_key(|r| std::cmp::Reverse(r.1));
    let rmax = roles.first().map(|r| r.1).unwrap_or(1).max(1) as f64;
    let duo = duo(list);
    let (duo_g, duo_w) = duo.as_ref().map(|x| (x.2, x.3)).unwrap_or((0, 0));
    let alone: Vec<&Played> = list.iter().filter(|p| duo.as_ref().is_none_or(|x| !p.mates.iter().any(|m| m.0 == x.0))).collect();
    let alone_rate = alone.iter().filter(|p| p.win).count() as f64 / alone.len().max(1) as f64;
    let with: Vec<&Played> = list.iter().filter(|p| duo.as_ref().is_some_and(|x| p.mates.iter().any(|m| m.0 == x.0))).collect();
    let mut my_in_duo: HashMap<i64, usize> = HashMap::new();
    let mut friend_champ: HashMap<i64, usize> = HashMap::new();
    for p in &with {
        *my_in_duo.entry(p.champ).or_default() += 1;
        if let Some(m) = p.mates.iter().find(|m| duo.as_ref().is_some_and(|x| x.0 == m.0)) {
            *friend_champ.entry(m.2).or_default() += 1;
        }
    }
    let most = |m: &HashMap<i64, usize>| m.iter().max_by_key(|x| (*x.1, -*x.0)).map(|x| *x.0).unwrap_or(0);
    let mut best: Vec<&Played> = list.iter().filter(|p| p.score > 0).collect();
    best.sort_by_key(|p| (std::cmp::Reverse(p.score), std::cmp::Reverse(p.k + p.a), p.d));
    let b0 = best.first().copied().cloned().unwrap_or_default();
    let mut hours = [0usize; 24];
    let (mut nw, mut ng, mut dw, mut dg) = (0, 0, 0, 0);
    for p in list {
        let h = local(p.at).hour();
        hours[h as usize] += 1;
        if night(h) {
            ng += 1;
            nw += p.win as usize;
        } else {
            dg += 1;
            dw += p.win as usize;
        }
    }
    let hmax = *hours.iter().max().unwrap_or(&1).max(&1) as f64;
    let minutes: f64 = list.iter().map(|p| p.minutes).sum();
    let date = |at: i64| {
        let t = local(at);
        tf!("{} {}", "{1} {0}", t.day(), crate::text::MONTHS[t.month0() as usize])
    };
    let kind = st.kinds.get(st.page).copied().unwrap_or("intro");
    WrapData {
        show: true,
        loading: false,
        error: ss(if total == 0 { tf!("Aucune partie trouvée en {} sur ce compte.", "No games found in {} on this account.", st.year) } else { String::new() }),
        status: ss(""),
        page: st.page as i32,
        pages: st.kinds.len() as i32,
        kind: ss(kind),
        year: ss(st.year.to_string()),
        name: ss(name),
        games: ss(fr(total as i64)),
        busy: ss(busy),
        top: ms(top.iter().map(|t| bar(cname(t.0), loading(t.0), t.2 as f64, tf!("{} victoires", "{} wins", t.2), tf!("{} parties", "{} games", t.1), false)).collect()),
        guess: ms(choices.iter().map(|c| bar(cname(*c), img_champ(d, *c), 0.0, "", "", *c == first.0)).collect()),
        guessed: st.guess,
        guess_ok: choices.get(st.guess.max(0) as usize) == Some(&first.0) && st.guess >= 0,
        first_name: ss(cname(first.0)),
        first_splash: ss(splash(first.0)),
        first_pct: ss(format!("{}", (rate1 * 100.0).round() as i64)),
        first_wl: ss(format!("{} / {}", first.2, first.1 - first.2)),
        first_text: ss(tf!("de victoires en {} parties, {} {} que tes autres champions.", "win rate in {} games, {} {} than your other champions.", first.1, diff.abs(), if diff >= 0 { tr!("points de plus", "points higher") } else { tr!("points de moins", "points lower") })),
        champ_count: ss(champs.len().to_string()),
        champ_word: ss(if champs.len() > 1 { "champions," } else { "champion," }),
        champ_lead: ss(match champs.len() { 1 => tr!("un seul pour tout", "one above all"), 2 => tr!("deux en tête", "two in the lead"), _ => tr!("trois en tête", "three in the lead") }),
        champ_share_text: ss(match champs.len() { 1 => tr!("de tes parties avec lui", "of your games with them"), 2 => tr!("de tes parties sur ces deux", "of your games on these two"), _ => tr!("de tes parties sur ces trois", "of your games on these three") }),
        top3_share: ss(format!("{}", (top3_share * 100.0).round() as i64)),
        champs: ms(champs.iter().take(8).enumerate().map(|(i, c)| bar(cname(c.0), img_champ(d, c.0), c.1 as f64 / maxg, c.1.to_string(), "", i < 3)).collect()),
        role_name: ss(roles.first().map(|r| r.0.clone()).unwrap_or_default()),
        roles: ms(roles.iter().map(|r| WBar { rate: (r.2 as f64 / r.1.max(1) as f64) as f32, ..bar(&r.0, img_role(&role_key(&r.0)), r.1 as f64 / rmax, pct0(r.2 as f64 / r.1.max(1) as f64), tf!("{} parties", "{} games", r.1), false) }).collect()),
        duo_name: ss(duo.as_ref().map(|x| x.1.clone()).unwrap_or_default()),
        duo_pct: ss(format!("{}", (duo_w as f64 / duo_g.max(1) as f64 * 100.0).round() as i64)),
        duo_text: ss(tf!("{} sans ton duo. {} parties ensemble, {} V / {} D.", "{} without your duo. {} games together, {} W / {} L.", pct0(alone_rate), duo_g, duo_w, duo_g - duo_w)),
        duo_a: ss(splash(most(&my_in_duo))),
        duo_b: ss(splash(most(&friend_champ))),
        best_splash: ss(splash(b0.champ)),
        best_k: ss(b0.k.to_string()),
        best_d: ss(b0.d.to_string()),
        best_a: ss(b0.a.to_string()),
        best_text: ss(format!("{}, {}.", cname(b0.champ), date(b0.at))),
        best_score: ss(b0.score.to_string()),
        best_mvp: b0.mvp,
        night_pct: ss(format!("{}", (ng as f64 / total.max(1) as f64 * 100.0).round() as i64)),
        night_text: ss(tf!("de tes parties lancées après 22 h. Tu en as gagné {}, contre {} le reste de la journée.", "of your games started after 10 pm. You won {} of them, vs {} the rest of the day.", pct0(nw as f64 / ng.max(1) as f64), pct0(dw as f64 / dg.max(1) as f64))),
        hours: ms(hours.iter().enumerate().map(|(h, c)| bar(format!("{h:02}"), "", *c as f64 / hmax, c.to_string(), "", night(h as u32))).collect()),
        style: ss(style(list)),
        final_splash: ss(splash(champs.first().map(|c| c.0).unwrap_or(0))),
        final_champs: ms(champs.iter().take(5).map(|c| bar(cname(c.0), "", 0.0, tf!("{} parties", "{} games", c.1), "", false)).collect()),
        final_best: ms(best.iter().take(3).map(|p| bar(cname(p.champ), "", 0.0, p.score.to_string(), format!("{} min", p.minutes.round() as i64), p.mvp)).collect()),
        winrate: ss(pct0(wins as f64 / total.max(1) as f64)),
        hours_played: ss(format!("{}", (minutes / 60.0).round() as i64)),
        share_msg: ss(""),
    }
}

fn role_key(r: &str) -> String {
    match r {
        "Haut" | "Top" => "top",
        "Jungle" => "jungle",
        "Milieu" | "Mid" => "mid",
        "Bas" | "Bot" => "adc",
        _ => "support",
    }
    .into()
}

fn rerender(a: &mut App) {
    let Some(d) = a.d.clone() else { return };
    let name = a.self_.as_ref().map(|s| s.game_name.clone()).unwrap_or_default();
    let g = ST.lock().unwrap();
    let Some(st) = g.as_ref() else { return };
    let mut data = view(&d, st, &name);
    data.share_msg = ss("");
    drop(g);
    a.data().set_wrap(data);
}

fn share(a: &mut App, save: bool) {
    use slint::ComponentHandle;
    use slint::winit_030::{winit, WinitWindowAccessor};
    let win = match crate::WrapShareWindow::new() {
        Ok(w) => w,
        Err(e) => return msg(a, &tf!("Image impossible : {e}", "Image failed: {e}")),
    };
    win.global::<crate::Api>().on_img(|u, _| crate::images::img(&u));
    win.set_w(a.data().get_wrap());
    crate::OVERLAY_NEXT.store(true, std::sync::atomic::Ordering::SeqCst);
    win.window().set_position(slint::PhysicalPosition::new(-20000, -20000));
    let _ = win.show();
    crate::OVERLAY_NEXT.store(false, std::sync::atomic::Ordering::SeqCst);
    win.window().with_winit_window(|w: &winit::window::Window| w.set_cursor_hittest(false).ok());
    msg(a, "…");
    let keep = std::cell::RefCell::new(Some(win));
    slint::Timer::single_shot(std::time::Duration::from_millis(900), move || {
        let Some(win) = keep.borrow_mut().take() else { return };
        let shot = win.window().take_snapshot().map_err(|e| e.to_string());
        let _ = win.hide();
        with_app(|a| {
            let r = shot.and_then(|b| {
                if save {
                    let dir = dirs_pictures();
                    let kind = a.data().get_wrap().kind.to_string();
                    let path = dir.join(format!("Kairo Wrapped {} {kind}.png", a.data().get_wrap().year));
                    image::save_buffer(&path, b.as_bytes(), b.width(), b.height(), image::ColorType::Rgba8).map(|_| tf!("Image enregistrée dans {}", "Image saved to {}", dir.display())).map_err(|e| e.to_string())
                } else {
                    crate::page_profile::copy_rgba(b.width() as usize, b.height() as usize, b.as_bytes()).map(|_| tr!("Image copiée, colle-la sur Discord", "Image copied, paste it on Discord").to_string())
                }
            });
            match r {
                Ok(m) => msg(a, &m),
                Err(e) => msg(a, &tf!("Image impossible : {e}", "Image failed: {e}")),
            }
        });
    });
}

fn dirs_pictures() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("KAIRO_SNAP") {
        return dir.into();
    }
    let base = std::env::var("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Pictures");
    let _ = std::fs::create_dir_all(&base);
    base
}

fn msg(a: &mut App, m: &str) {
    let mut w = a.data().get_wrap();
    w.share_msg = ss(m);
    a.data().set_wrap(w);
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "wrapped" {
        open(a);
        return true;
    }
    if !key.starts_with("wrap-") {
        return false;
    }
    match key {
        "wrap-close" => {
            let mut w = a.data().get_wrap();
            w.show = false;
            a.data().set_wrap(w);
            return true;
        }
        "wrap-copy" => {
            share(a, false);
            return true;
        }
        "wrap-save" => {
            share(a, true);
            return true;
        }
        _ => {}
    }
    {
        let mut g = ST.lock().unwrap();
        let Some(st) = g.as_mut() else { return true };
        let kind = st.kinds.get(st.page).copied().unwrap_or("");
        match key {
            "wrap-next" if kind == "top" && st.guess < 0 => {}
            "wrap-next" if st.page + 1 < st.kinds.len() => st.page += 1,
            "wrap-prev" if st.page > 0 => {
                st.page -= 1;
                if st.kinds.get(st.page) == Some(&"reveal") {
                    st.page -= 1;
                }
            }
            "wrap-again" => {
                st.page = 0;
                st.guess = -1;
            }
            k => {
                if let Some(i) = k.strip_prefix("wrap-guess:").and_then(|x| x.parse().ok()) {
                    if kind == "top" {
                        st.guess = i;
                        st.page += 1;
                    }
                }
            }
        }
    }
    rerender(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(champ: i64, win: bool, at: i64, role: &str, score: i64, mate: Option<&str>) -> Played {
        Played { champ, win, at, minutes: 30.0, role: role.into(), k: 5, d: 2, a: 3, score, mvp: score > 80, mates: mate.map(|m| vec![(m.to_string(), m.to_string(), 7)]).unwrap_or_default() }
    }

    #[test]
    fn year_cards() {
        let t = chrono::Local.with_ymd_and_hms(2026, 12, 1, 23, 0, 0).unwrap().timestamp_millis();
        let list = vec![p(1, true, t, "Jungle", 90, Some("ami")), p(1, true, t, "Jungle", 50, Some("ami")), p(1, false, t, "Jungle", 40, Some("ami")), p(2, true, t, "Milieu", 60, None), p(2, true, t, "Milieu", 30, None), p(3, true, t, "Bas", 20, None)];
        assert_eq!(top_wins(&list).iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 2, 3]);
        let k = kinds(&list);
        assert_eq!(k, vec!["intro", "games", "top", "reveal", "champs", "roles", "duo", "best", "night", "final"]);
        let d = duo(&list).unwrap();
        assert_eq!((d.2, d.3), (3, 2));
        assert_eq!(style(&list), "Oiseau de nuit");
        assert_eq!(wrap_year().is_some(), [12, 1].contains(&chrono::Local::now().month()));
    }
}
