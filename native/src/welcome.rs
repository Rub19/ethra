use crate::lol::*;
use crate::{on_ui, spawn, ss, App, WelcomeData};
use std::sync::atomic::{AtomicBool, Ordering};

static SHOWN: AtomicBool = AtomicBool::new(false);

pub fn points(p: i64) -> String {
    if p >= 1_000_000 {
        format!("{:.1}M points", p as f64 / 1e6).replace('.', ",")
    } else if p >= 1000 {
        format!("{}k points", p / 1000)
    } else {
        format!("{p} points")
    }
}

pub fn start(a: &App, force: bool) {
    if !force && (std::env::var("KAIRO_E2E").is_ok() || std::env::var("KAIRO_SCRIPT").is_ok()) {
        return;
    }
    if !force && a.data().get_onboard().show {
        return;
    }
    if SHOWN.swap(true, Ordering::SeqCst) && !force {
        return;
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
            splash: ss(champ.as_ref().map(|(c, _)| img_splash(&c.id)).unwrap_or_default()),
            icon: ss(img_icon(&dd, s.profile_icon_id)),
            name: ss(&s.game_name),
            tag: ss(format!("#{}", s.tag_line)),
            ranked: q.is_some(),
            emblem: ss(q.map(|q| img_emblem(&q.tier)).unwrap_or_default()),
            rank: ss(q.map(|q| format!("{} {}", title_tier(&q.tier), if tier_index(&q.tier) >= 7 { "" } else { q.division.as_str() }).trim().to_string()).unwrap_or_else(|| "Non classé".into())),
            lp: ss(q.map(|q| q.league_points.to_string()).unwrap_or_default()),
            color: q.map(|q| tier_color(&q.tier)).unwrap_or(slint::Color::from_rgb_u8(0xf3, 0xee, 0xe8)),
            champ: ss(champ.as_ref().map(|(c, _)| c.name.clone()).unwrap_or_default()),
            points: ss(champ.as_ref().map(|(_, p)| if *p > 0 { points(*p) } else { "le plus joué".into() }).unwrap_or_default()),
        };
        on_ui(move |a| a.data().set_welcome(data));
    });
}

pub fn xmas_on() -> bool {
    use chrono::Datelike;
    chrono::Local::now().month() == 12 && crate::store::get("rw-xmas").as_deref() != Some("off")
}

pub fn action(a: &mut App, key: &str) -> bool {
    match key {
        "xmas-toggle" => {
            let on = !xmas_on();
            crate::store::set("rw-xmas", if on { "on".into() } else { "off".into() });
            a.data().set_xmas(xmas_on());
            a.toast(if xmas_on() { "Thème de Noël activé" } else if on { "Le thème de Noël ne s'affiche qu'en décembre" } else { "Thème de Noël désactivé" });
        }
        "welcome" => start(a, true),
        "welcome-close" => {
            let mut w = a.data().get_welcome();
            w.show = false;
            a.data().set_welcome(w);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mastery_points() {
        assert_eq!(points(147_320), "147k points");
        assert_eq!(points(950), "950 points");
        assert_eq!(points(1_250_000), "1,2M points");
    }
}
