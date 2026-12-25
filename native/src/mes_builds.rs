use crate::lol::*;
use crate::opgg::{pos_label, Build};
use crate::store;
use crate::text::date_short;
use crate::{ms, opt, ss, App, ItemStep, Opt, SavedCard};
use serde::{Deserialize, Serialize};

const KEY: &str = "rw-mes-builds";
const NAME_MAX: usize = 28;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Saved {
    pub id: i64,
    pub name: String,
    pub champ: i64,
    pub role: String,
    pub aram: bool,
    pub source: String,
    pub at: i64,
    pub primary: i64,
    pub sub: i64,
    pub perks: Vec<i64>,
    pub spells: Vec<i64>,
    pub start: Vec<i64>,
    pub boots: Vec<i64>,
    pub order: Vec<i64>,
    pub core: Vec<i64>,
    pub skills: Vec<i64>,
}

impl Saved {
    fn same(&self, other: &Saved) -> bool {
        let bare = |s: &Saved| Saved { id: 0, name: String::new(), at: 0, source: String::new(), ..s.clone() };
        bare(self) == bare(other)
    }

    fn items(&self) -> Vec<i64> {
        let mut out: Vec<i64> = vec![];
        for id in self.order.iter().chain(&self.core) {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        out.truncate(6);
        out
    }
}

pub fn all() -> Vec<Saved> {
    store::load(KEY).unwrap_or_default()
}

pub fn get(id: i64) -> Option<Saved> {
    all().into_iter().find(|s| s.id == id)
}

pub fn id_of(src: &str) -> Option<i64> {
    src.strip_prefix("perso:")?.parse().ok()
}

fn clean_name(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(NAME_MAX).collect::<String>().trim().to_string()
}

fn free_name(list: &[Saved], champ: i64, base: &str) -> String {
    let taken = |n: &str| list.iter().any(|s| s.champ == champ && s.name == n);
    let base = clean_name(base);
    if !taken(&base) {
        return base;
    }
    let short: String = base.chars().take(NAME_MAX - 4).collect();
    (2..).map(|i| format!("{} {i}", short.trim())).find(|n| !taken(n)).unwrap_or(base)
}

fn add(list: &mut Vec<Saved>, mut s: Saved) -> Result<String, String> {
    if let Some(old) = list.iter().find(|x| x.same(&s)) {
        return Err(old.name.clone());
    }
    s.id = list.iter().map(|x| x.id).max().unwrap_or(0) + 1;
    s.name = free_name(list, s.champ, &s.name);
    let name = s.name.clone();
    list.insert(0, s);
    Ok(name)
}

fn rename(list: &mut [Saved], id: i64, text: &str) -> bool {
    let name = clean_name(text);
    let Some(s) = list.iter_mut().find(|s| s.id == id).filter(|s| !name.is_empty() && s.name != name) else { return false };
    s.name = name;
    true
}

fn snapshot(b: &Build, champ: i64, role: &str, aram: bool, variant: usize) -> Saved {
    let extra = b.extra.as_deref();
    let slot = |k: &String| ["Q", "W", "E", "R"].iter().position(|x| x == k).map_or(0, |i| i as i64 + 1);
    let role = if b.position.is_empty() { role } else { b.position.as_str() };
    Saved {
        champ,
        role: if aram { String::new() } else { role.into() },
        aram,
        source: b.source.into(),
        primary: b.primary,
        sub: b.sub,
        perks: b.perks.clone(),
        spells: b.spells.clone(),
        start: b.start.clone(),
        boots: extra.map(|x| x.boots.clone()).unwrap_or_else(|| b.boots.clone()),
        order: b.order.clone(),
        core: b.core.clone(),
        skills: extra.and_then(|x| x.skill_builds.get(variant)).map(|v| v.order.iter().map(slot).collect()).unwrap_or_else(|| b.skills.clone()),
        ..Default::default()
    }
}

pub fn build(s: &Saved) -> Build {
    Build {
        source: "perso",
        title: s.name.clone(),
        primary: s.primary,
        sub: s.sub,
        perks: s.perks.clone(),
        spells: s.spells.clone(),
        start: s.start.clone(),
        boots: s.boots.clone(),
        order: s.order.clone(),
        core: s.core.clone(),
        skills: s.skills.clone(),
        position: s.role.clone(),
        ..Default::default()
    }
}

fn origin(s: &Saved) -> &'static str {
    match s.source.as_str() {
        "opgg" => tr!("Méta OP.GG", "OP.GG meta"),
        "otp" => tr!("Spécialistes", "Specialists"),
        "toi" => tr!("Tes parties", "Your games"),
        "riot" => tr!("Reco Riot", "Riot picks"),
        _ => "",
    }
}

pub fn origin_line(s: &Saved) -> String {
    let place = if s.aram { "ARAM" } else { pos_label(&s.role) };
    let day = date_short(s.at);
    [place, origin(s), day.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub fn cards(d: &DD, champ: i64, armed: i64) -> Vec<SavedCard> {
    all()
        .iter()
        .filter(|s| s.champ == champ)
        .map(|s| SavedCard {
            id: ss(s.id.to_string()),
            name: ss(&s.name),
            sub: ss(origin_line(s)),
            runes: ms([s.perks.first().copied().unwrap_or(0), s.sub].iter().filter(|x| **x != 0).map(|x| ss(img_rune(d, *x))).collect()),
            spells: ms(s.spells.iter().map(|x| ss(img_spell(d, *x))).collect()),
            items: ms(s.items().iter().map(|x| ItemStep { icon: ss(img_item(d, *x)), arrow: false, name: ss(d.items.get(x).map(|i| i.name.clone()).unwrap_or_default()) }).collect()),
            armed: armed == s.id,
        })
        .collect()
}

pub fn choices(champ: i64, aram: bool, src: &str) -> (Vec<Opt>, String) {
    let list: Vec<Opt> = all().iter().filter(|s| s.champ == champ && s.aram == aram).map(|s| opt(format!("mb-open:{}", s.id), &s.name, id_of(src) == Some(s.id))).collect();
    let label = list.iter().find(|o| o.on).map(|o| o.label.to_string()).unwrap_or_else(|| tf!("Mes builds ({})", "My builds ({})", list.len()));
    (list, label)
}

fn keep(a: &mut App) {
    let Some(b) = a.builds.b.clone().filter(|b| b.source != "perso") else { return };
    let Some(d) = a.d.clone() else { return };
    let aram = a.builds.mode == "aram";
    let mut s = snapshot(&b, a.builds.champ, &a.builds.role, aram, a.builds.sb);
    s.name = crate::build_data::build_title(&d, a.builds.champ, &b, &a.builds.role, aram);
    s.at = crate::text::now_ms();
    let mut list = all();
    let msg = match add(&mut list, s) {
        Ok(name) => {
            store::save(KEY, &list);
            tf!("« {name} » enregistré dans Mes builds", "\"{name}\" saved to My builds")
        }
        Err(name) => tf!("Déjà dans Mes builds : « {name} »", "Already in My builds: \"{name}\""),
    };
    a.toast(msg);
    crate::page_builds::render_builds(a);
}

fn open(a: &mut App, id: i64) {
    let Some(s) = get(id) else { return };
    a.builds.src = format!("perso:{id}");
    a.builds.mode = if s.aram { "aram" } else { "ranked" }.into();
    a.builds.tab = if s.aram { "aram" } else { "build" }.into();
    if !s.role.is_empty() {
        a.builds.role = s.role;
    }
    crate::page_builds::load_builds(a);
}

fn discard(a: &mut App, id: i64) {
    if a.builds.armed != id {
        a.builds.armed = id;
        crate::page_builds::render_builds(a);
        return;
    }
    a.builds.armed = 0;
    let mut list = all();
    if let Some(i) = list.iter().position(|s| s.id == id) {
        let gone = list.remove(i);
        store::save(KEY, &list);
        a.toast(tf!("« {} » supprimé", "\"{}\" deleted", gone.name));
    }
    if id_of(&a.builds.src) == Some(id) {
        a.builds.src = "opgg".into();
        crate::page_builds::load_builds(a);
    } else {
        crate::page_builds::render_builds(a);
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(rest) = key.strip_prefix("mb-") else { return false };
    let (verb, arg) = rest.split_once(':').unwrap_or((rest, ""));
    let id = arg.split(':').next().and_then(|x| x.parse().ok()).unwrap_or(0);
    match verb {
        "save" => keep(a),
        "open" => open(a, id),
        "drop" => discard(a, id),
        "name" => {
            let mut list = all();
            if rename(&mut list, id, arg.split_once(':').map(|x| x.1).unwrap_or_default()) {
                if let Ok(text) = serde_json::to_string(&list) {
                    store::set_later(KEY, text);
                }
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opgg::{OpggExtra, SkillBuild};

    fn opgg() -> Build {
        Build {
            source: "opgg",
            games: 1200,
            wins: 640,
            primary: 8100,
            sub: 8300,
            perks: vec![1, 2, 3, 4, 5, 6, 7, 8, 9],
            spells: vec![4, 14],
            start: vec![1056],
            order: vec![10, 20, 30],
            core: vec![30, 40, 50, 60, 70],
            skills: vec![1, 2, 3],
            position: "mid".into(),
            extra: Some(Box::new(OpggExtra { boots: vec![3020], skill_builds: vec![SkillBuild::default(), SkillBuild { order: vec!["E".into(), "R".into()], ..Default::default() }], ..Default::default() })),
            ..Default::default()
        }
    }

    #[test]
    fn keeps_everything_but_the_stats() {
        let s = Saved { name: "Burst".into(), ..snapshot(&opgg(), 103, "top", false, 1) };
        assert_eq!((s.role.as_str(), s.boots.clone(), s.skills.clone()), ("mid", vec![3020], vec![3, 4]));
        assert_eq!(s.items(), vec![10, 20, 30, 40, 50, 60]);
        let b = build(&s);
        assert_eq!((b.source, b.title.as_str(), b.games, b.extra.is_none()), ("perso", "Burst", 0, true));
        assert_eq!((b.perks.len(), b.order.clone(), b.boots.clone(), b.position.as_str()), (9, vec![10, 20, 30], vec![3020], "mid"));
        assert!(snapshot(&opgg(), 103, "mid", true, 0).role.is_empty());
        let again: Saved = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(again, s);
    }

    #[test]
    fn several_builds_with_their_own_name() {
        let mut list = vec![];
        let one = Saved { name: "Ahri Mid".into(), ..snapshot(&opgg(), 103, "", false, 0) };
        let two = Saved { spells: vec![4, 12], ..one.clone() };
        assert_eq!(add(&mut list, one.clone()), Ok("Ahri Mid".into()));
        assert_eq!(add(&mut list, one), Err("Ahri Mid".into()));
        assert_eq!(add(&mut list, two), Ok("Ahri Mid 2".into()));
        assert_eq!(list.iter().map(|s| s.id).collect::<Vec<_>>(), vec![2, 1]);
        assert!(rename(&mut list, 1, "  Contre   les assassins "));
        assert!(!rename(&mut list, 1, "   ") && !rename(&mut list, 9, "x"));
        assert_eq!(list[1].name, "Contre les assassins");
        assert!(rename(&mut list, 2, &"é".repeat(80)));
        assert_eq!(list[0].name.chars().count(), NAME_MAX);
    }

    #[test]
    fn source_keys() {
        assert_eq!((id_of("perso:12"), id_of("opgg"), id_of("perso:x")), (Some(12), None, None));
        let s = Saved { role: "mid".into(), source: "opgg".into(), at: 1_700_000_000_000, ..Default::default() };
        assert!(origin_line(&s).starts_with("Mid · Méta OP.GG · "));
    }
}
