use crate::store::{get, set, settings};
use crate::{ms, ss, App, Opt};

const DONE: &str = "rw-onboarded";
const RIOT: &str = "rw-riot-id";
const STEPS: i32 = 5;

pub fn start(a: &mut App, force: bool) {
    if !force && (get(DONE).is_some() || std::env::var("KAIRO_E2E").is_ok() || std::env::var("KAIRO_SCRIPT").is_ok()) {
        return;
    }
    let mut d = a.data().get_onboard();
    d.show = true;
    d.step = 0;
    d.riot = ss(get(RIOT).unwrap_or_default());
    a.data().set_onboard(d);
    render(a);
}

pub fn render(a: &mut App) {
    let mut d = a.data().get_onboard();
    if !d.show {
        return;
    }
    let s = settings();
    let o = |key: &str, label: &str, sub: &str, on: bool| Opt { key: ss(format!("ob-set:{key}")), label: ss(label), sub: ss(sub), on, ..Default::default() };
    d.steps = STEPS;
    match &a.self_ {
        Some(me) => {
            d.detected = true;
            d.name = ss(&me.game_name);
            d.tag = ss(format!("#{}", me.tag_line));
            d.icon = ss(a.d.as_ref().map(|dd| crate::lol::img_icon(dd, me.profile_icon_id)).unwrap_or_default());
        }
        None => d.detected = false,
    }
    d.riot_ok = valid(&d.riot);
    d.riot_game = ["lol", "tft", "valo"].contains(&a.game.as_str());
    d.game = ss(&a.game);
    d.runes = ms(vec![
        o("autoAccept", "Accepter la partie", "Dès qu'une partie League est trouvée. Tu as 2 secondes pour refuser.", s.auto_accept),
        o("autoRunes", "Importer les runes", "Une page « Kairo » dès que tu verrouilles ton champion.", s.auto_runes),
        o("autoSpells", "Importer les sorts", "Les sorts les plus joués avec ce champion.", s.auto_spells),
        o("autoItems", "Créer l'item set", "Ton build dans la boutique en jeu.", s.auto_items),
    ]);
    d.overlays = ms(vec![
        o("ovEnabled", "Activer les overlays", "Ctrl Maj O les montre ou les cache, même en jeu.", s.ov_enabled),
        o("ovLoading", "Écran de chargement", "League : les 10 joueurs en grand, avec leur rang.", s.ov_loading),
        o("ovTimers", "Timers des objectifs", "League : dragon, Nashor et inhibiteurs.", s.ov_timers),
        o("ovValo", "Joueurs de la partie", "VALORANT : rang, winrate et forme de chacun.", s.ov_valo),
    ]);
    let (installed, on) = crate::clips::status();
    d.clip_installed = installed;
    d.clip_state = ss(match (installed, on) {
        (_, true) => "Ethone Clip est lancé : tes parties sont déjà enregistrées.",
        (true, false) => "Ethone Clip est installé. Ouvre-le pour enregistrer tes parties.",
        _ => "Ethone Clip n'est pas installé. Tu pourras l'ajouter plus tard depuis la page Clips.",
    });
    a.data().set_onboard(d);
}

pub fn valid(id: &str) -> bool {
    id.split_once('#').is_some_and(|(n, t)| (3..=16).contains(&n.trim().chars().count()) && (2..=5).contains(&t.trim().chars().count()))
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "onboard" {
        start(a, true);
        return true;
    }
    if !key.starts_with("ob-") {
        return false;
    }
    let mut d = a.data().get_onboard();
    if let Some(k) = key.strip_prefix("ob-set:") {
        let mut s = settings();
        crate::page_misc::toggle_setting(&mut s, k);
        crate::store::save_settings(&s);
        crate::apply_look(&a.ui);
    } else if let Some(g) = key.strip_prefix("ob-game:") {
        a.switch_game(g);
    } else if let Some(t) = key.strip_prefix("ob-riot:") {
        d.riot = ss(t);
    } else {
        match key {
            "ob-next" if d.step == 1 && !d.detected && !d.riot.is_empty() && !valid(&d.riot) => {}
            "ob-next" if d.step + 1 < STEPS => {
                if d.step == 1 && !d.detected && valid(&d.riot) {
                    crate::public::use_id(a, "lol", d.riot.trim());
                    crate::public::use_id(a, "valo", d.riot.trim());
                }
                d.step += 1;
            }
            "ob-prev" if d.step > 0 => d.step -= 1,
            "ob-done" | "ob-skip" => {
                d.show = false;
                set(DONE, "1".to_string());
                a.reload();
            }
            _ => {}
        }
    }
    a.data().set_onboard(d);
    render(a);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn riot_id() {
        assert!(super::valid("Rub19#EUW"));
        assert!(!super::valid("Rub19"));
        assert!(!super::valid("ab#EUW"));
        assert!(!super::valid("Rub19#E"));
    }
}
