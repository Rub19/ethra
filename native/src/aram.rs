use crate::lol::{img_champ, DD};
use crate::{on_ui, spawn, ss};
use serde_json::{json, Value};
use slint::SharedString;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

static TIERS: Mutex<Option<HashMap<i64, i64>>> = Mutex::new(None);
static BUSY: Mutex<Option<HashSet<i64>>> = Mutex::new(None);

pub struct Pick {
    pub icon: SharedString,
    pub name: SharedString,
    pub letter: &'static str,
    pub rank: usize,
}

pub fn letter(tier: i64) -> (&'static str, usize) {
    match tier {
        0 | 1 => ("S", 1),
        2 => ("A", 2),
        3 => ("B", 3),
        4 => ("C", 4),
        _ => ("D", 5),
    }
}

pub fn ask(ids: &[i64]) {
    let todo: Vec<i64> = ids.iter().filter(|id| !TIERS.lock().unwrap().as_ref().is_some_and(|t| t.contains_key(id))).filter(|id| BUSY.lock().unwrap().get_or_insert_with(Default::default).insert(**id)).copied().collect();
    if todo.is_empty() {
        return;
    }
    spawn(async move {
        let Ok(d) = crate::lol::ddragon().await else { return };
        let mut set = tokio::task::JoinSet::new();
        for id in todo {
            let Some(c) = d.champs.get(&id) else { continue };
            let args = json!({"game_mode": "aram", "champion": crate::meta_tabs::board_key(&c.id), "position": "mid", "desired_output_fields": ["data.summary"]});
            set.spawn(async move { (id, crate::opgg::call("lol_get_champion_analysis", args).await.unwrap_or(Value::Null)["data"]["summary"]["average_stats"]["tier"].as_i64()) });
        }
        while let Some(r) = set.join_next().await {
            let Ok((id, tier)) = r else { continue };
            BUSY.lock().unwrap().get_or_insert_with(Default::default).remove(&id);
            if let Some(t) = tier {
                TIERS.lock().unwrap().get_or_insert_with(Default::default).insert(id, t);
            }
        }
        on_ui(|a| {
            if a.phase.as_deref() == Some("ChampSelect") {
                crate::page_builds::render_live(a);
            }
        });
    });
}

pub fn picks(d: &DD, ids: &[i64]) -> Vec<Pick> {
    let tiers = TIERS.lock().unwrap();
    let mut out: Vec<Pick> = ids
        .iter()
        .filter_map(|id| {
            let c = d.champs.get(id)?;
            let (letter, rank) = tiers.as_ref().and_then(|t| t.get(id)).map(|t| letter(*t)).unwrap_or(("", 9));
            Some(Pick { icon: ss(img_champ(d, *id)), name: ss(&c.name), letter, rank })
        })
        .collect();
    out.sort_by_key(|x| x.rank);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_and_letters() {
        let s = json!({"localPlayerCellId": 1, "myTeam": [{"cellId": 0, "championId": 5}, {"cellId": 1, "championId": 9}], "benchChampions": [{"championId": 7}, {"championId": 5}, {"championId": 0}]});
        assert_eq!(crate::page_builds::bench_of(&s), vec![9, 7, 5]);
        assert_eq!([0, 1, 2, 3, 4, 5].map(|t| letter(t).0), ["S", "S", "A", "B", "C", "D"]);
        let mut d = DD::default();
        for id in [900001, 900002] {
            d.champs.insert(id, crate::lol::Champ { name: id.to_string(), ..Default::default() });
        }
        TIERS.lock().unwrap().get_or_insert_with(Default::default).insert(900002, 1);
        let p = picks(&d, &[900001, 900002, 3]);
        assert_eq!(p.iter().map(|x| (x.name.as_str(), x.letter)).collect::<Vec<_>>(), vec![("900002", "S"), ("900001", "")]);
    }
}
