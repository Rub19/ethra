use crate::lol::*;
use crate::{on_ui, spawn, ss, App, WelcomeData};
use slint::Model;
use std::cell::RefCell;
use std::time::Instant;

const FRESH_SECS: u64 = 20;
const TFT: &str = "https://cmsassets.rgpub.io/sanity/images/dsfx7636/news/";
pub const FORTNITE: &str = "https://cdn2.unrealengine.com/fr-fn-og-42-10-c1sx-egs-launcher-blade-2560x1440-2560x1440-0d73208cdcb5.jpg";

#[derive(Default)]
struct State {
    seen: Vec<String>,
    wait: Option<(String, Instant)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn tests() -> bool {
    std::env::var("KAIRO_E2E").is_ok() || std::env::var("KAIRO_SCRIPT").is_ok()
}

fn busy(a: &App) -> bool {
    a.data().get_onboard().show || a.phase.as_deref().is_some_and(|p| ["ChampSelect", "InProgress", "Reconnect", "GameStart"].contains(&p)) || matches!(a.vph.as_deref(), Some("PREGAME" | "INGAME"))
}

pub fn enter(a: &App) {
    if tests() || busy(a) || STATE.with(|s| s.borrow().seen.contains(&a.game)) {
        return;
    }
    open(a);
}

fn open(a: &App) {
    let game = a.game.clone();
    match game.as_str() {
        "lol" => start(a, true),
        "valo" | "tft" => STATE.with(|s| s.borrow_mut().wait = Some((game, Instant::now()))),
        _ => other(a),
    }
}

fn expected(a: &App, game: &str) -> bool {
    a.game == game && !busy(a) && STATE.with(|s| s.borrow().wait.as_ref().is_some_and(|(g, t)| g == game && t.elapsed().as_secs() < FRESH_SECS))
}

fn show(a: &App, w: WelcomeData) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.wait = None;
        s.seen.push(a.game.clone());
    });
    a.data().set_welcome(w);
}

pub fn close(a: &App) {
    let mut w = a.data().get_welcome();
    if w.show {
        w.show = false;
        a.data().set_welcome(w);
    }
}

fn light() -> slint::Color {
    slint::Color::from_rgb_u8(0xf3, 0xee, 0xe8)
}

pub fn valo(a: &App, agent: &str) {
    let p = a.data().get_vprofile();
    if !expected(a, "valo") || !p.me || p.ids_loading || !p.can_copy {
        return;
    }
    let ranked = !p.rank_name.is_empty();
    show(a, WelcomeData {
        show: true,
        splash: ss("hd:0:0:0:https://media.valorant-api.com/maps/7eaecc1b-4337-bbf6-6ab9-04b8f06b3319/splash.png"),
        figure: p.portrait.clone(),
        icon: ss(crate::page_misc::avatar_or("cover:valo")),
        logo: ss(""),
        name: p.name.clone(),
        tag: ss(format!("#{}", p.tag)),
        ranked: !p.rank_icon.is_empty(),
        emblem: p.rank_icon.clone(),
        rank: if ranked { p.rank_name.clone() } else { ss(tr!("Non classé", "Unranked")) },
        lp: p.rank_rr.clone(),
        color: if ranked { p.rank_color } else { light() },
        champ: ss(agent),
        points: ss(if agent.is_empty() { "" } else { tr!("ton agent le plus joué", "your most played agent") }),
    });
}

pub fn tft(a: &App) {
    let p = a.data().get_tft_profile();
    if !expected(a, "tft") || p.loading || p.name.is_empty() {
        return;
    }
    let top = p.top_units.row_data(0);
    show(a, WelcomeData {
        show: true,
        splash: ss(format!("hd:0:0:0:{}", tft_splash())),
        figure: ss(format!("{TFT}12210015038f15148d157c5a4facdd8bd5cb5e78-1232x978.png")),
        icon: p.avatar.clone(),
        name: p.name.clone(),
        tag: ss(format!("#{}", p.tag)),
        ranked: !p.rank.emblem.is_empty(),
        emblem: p.rank.emblem.clone(),
        rank: p.rank.value.clone(),
        color: p.rank.color,
        champ: top.as_ref().map(|t| t.title.clone()).unwrap_or_default(),
        points: ss(if top.is_some() { tr!("ton unité la plus jouée", "your most played unit") } else { "" }),
        ..Default::default()
    });
}

pub fn tft_splash() -> String {
    format!("{TFT}3b0ebb24308884cb9a4c05ab433ec804ee401081-3840x1458.png")
}

fn scene(game: &str) -> WelcomeData {
    let steam = |app: u32, x: u32| format!("hd:178:{x}:0:{}", crate::jeux_plus::banner(app));
    let logo = |app: u32| format!("logo:https://cdn.cloudflare.steamstatic.com/steam/apps/{app}/logo_2x.png");
    let (name, splash, icon, logo) = match game {
        "cs2" => ("Counter-Strike 2", steam(730, 100), String::new(), String::new()),
        "deadlock" => ("Deadlock", steam(1_422_450, 39), logo(1_422_450), String::new()),
        "apex" => ("Apex Legends", steam(1_172_470, 100), String::new(), logo(1_172_470)),
        "dota" => ("Dota 2", steam(570, 50), String::new(), logo(570)),
        "tetrio" => ("TETR.IO", "hd:178:72:0:cover:tetrio-fond".into(), String::new(), String::new()),
        "echecs" => (tr!("Échecs", "Chess"), "hd:178:72:0:cover:echecs-fond".into(), String::new(), String::new()),
        "rocket" => ("Rocket League", steam(252_950, 60), String::new(), logo(252_950)),
        "rivals" => ("Marvel Rivals", steam(2_767_030, 62), String::new(), logo(2_767_030)),
        _ => ("Fortnite", format!("hd:0:0:0:{FORTNITE}"), String::new(), String::new()),
    };
    WelcomeData { show: true, splash: ss(splash), icon: ss(icon), logo: ss(logo), name: ss(name), color: light(), ..Default::default() }
}

fn other(a: &App) {
    show(a, scene(&a.game));
}

pub fn points(p: i64) -> String {
    if p >= 1_000_000 {
        crate::lang::dec(format!("{:.1}M points", p as f64 / 1e6))
    } else if p >= 1000 {
        format!("{}k points", p / 1000)
    } else {
        format!("{p} points")
    }
}

pub fn start(a: &App, force: bool) {
    if !force {
        return enter(a);
    }
    let Some(s) = a.self_.clone() else { return };
    spawn(async move {
        let (dd, ranks, mastery) = tokio::join!(ddragon(), ranked(&s.puuid), crate::net::get("/lol-champion-mastery/v1/local-player/champion-mastery"));
        let Ok(dd) = dd else { return };
        let top = mastery.ok().and_then(|v| v.as_array().and_then(|l| l.iter().max_by_key(|m| m["championPoints"].as_i64().unwrap_or(0)).map(|m| (m["championId"].as_i64().unwrap_or(0), m["championPoints"].as_i64().unwrap_or(0)))));
        let top = match top {
            Some(t) => Some(t),
            None => {
                let games = history(&s.puuid, 20).await.unwrap_or_default();
                let mut count: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
                for g in &games {
                    *count.entry(g.me().champion_id).or_default() += 1;
                }
                count.into_iter().max_by_key(|x| x.1).map(|(id, _)| (id, 0))
            }
        };
        let champ = top.and_then(|(id, p)| dd.champs.get(&id).map(|c| (c.clone(), p)));
        let ranks = ranks.unwrap_or_default();
        let q = ranks.get("RANKED_SOLO_5x5").filter(|q| has_rank(Some(q)));
        let data = WelcomeData {
            show: true,
            figure: ss(""),
            splash: ss(champ.as_ref().map(|(c, _)| img_splash(&c.id)).unwrap_or_default()),
            icon: ss(img_icon(&dd, s.profile_icon_id)),
            logo: ss(""),
            name: ss(&s.game_name),
            tag: ss(format!("#{}", s.tag_line)),
            ranked: true,
            emblem: ss(img_emblem(q.map_or("unranked", |q| q.tier.as_str()))),
            rank: ss(q.map(|q| format!("{} {}", title_tier(&q.tier), if tier_index(&q.tier) >= 7 { "" } else { q.division.as_str() }).trim().to_string()).unwrap_or_else(|| tr!("Non classé", "Unranked").into())),
            lp: ss(q.map(|q| format!("{} LP", q.league_points)).unwrap_or_default()),
            color: q.map(|q| tier_color(&q.tier)).unwrap_or(light()),
            champ: ss(champ.as_ref().map(|(c, _)| c.name.clone()).unwrap_or_default()),
            points: ss(champ.as_ref().map(|(_, p)| if *p > 0 { points(*p) } else { tr!("le plus joué", "most played").into() }).unwrap_or_default()),
        };
        on_ui(move |a| {
            if a.game == "lol" && !busy(a) {
                show(a, data);
            }
        });
    });
}

fn festive(month: u32, day: u32) -> bool {
    month == 12 || (month == 1 && day < 7)
}

pub fn xmas_on() -> bool {
    use chrono::Datelike;
    let now = chrono::Local::now();
    festive(now.month(), now.day()) && crate::store::get("rw-xmas").as_deref() != Some("off")
}

pub fn action(a: &mut App, key: &str) -> bool {
    match key {
        "xmas-toggle" => {
            let on = !xmas_on();
            crate::store::set("rw-xmas", if on { "on".into() } else { "off".into() });
            a.data().set_xmas(xmas_on());
            a.toast(if xmas_on() { tr!("Thème de Noël activé", "Christmas theme on") } else if on { tr!("Le thème de Noël s'affiche du 1er décembre au 6 janvier", "The Christmas theme shows from December 1 to January 6") } else { tr!("Thème de Noël désactivé", "Christmas theme off") });
        }
        "welcome" => {
            open(a);
            a.reload();
        }
        "welcome-close" => close(a),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn christmas_ends_on_january_7() {
        assert_eq!([(11, 30), (12, 1), (1, 6), (1, 7), (2, 1)].map(|(m, d)| festive(m, d)), [false, true, true, false, false]);
    }

    #[test]
    fn mastery_points() {
        assert_eq!(points(147_320), "147k points");
        assert_eq!(points(950), "950 points");
        assert_eq!(points(1_250_000), "1,2M points");
    }

    #[test]
    fn scenes_are_large() {
        for g in ["cs2", "deadlock", "apex", "rivals", "fortnite", "dota", "rocket", "echecs", "tetrio"] {
            let w = scene(g);
            assert!(w.splash.starts_with("hd:") && !w.icon.starts_with("cover:") && !w.name.is_empty());
        }
        assert!(scene("deadlock").logo.is_empty() && !scene("apex").logo.is_empty());
    }
}
