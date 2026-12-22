import json, pathlib, urllib.request
from concurrent.futures import ThreadPoolExecutor

OUT = pathlib.Path(__file__).resolve().parent.parent / "public" / "data"
DD = "https://ddragon.leagueoflegends.com"
LANG = "fr_FR"
STATS = {"hp": "PV", "hpperlevel": "PV par niveau", "mp": "Mana", "mpperlevel": "Mana par niveau", "movespeed": "Vitesse", "armor": "Armure", "armorperlevel": "Armure par niveau", "spellblock": "Résistance magique", "spellblockperlevel": "RM par niveau", "attackrange": "Portée", "hpregen": "Régénération PV", "hpregenperlevel": "Régénération PV par niveau", "mpregen": "Régénération mana", "attackdamage": "Attaque", "attackdamageperlevel": "Attaque par niveau", "attackspeed": "Vitesse d'attaque", "attackspeedperlevel": "Vitesse d'attaque par niveau"}
PROS = {
    "euw": ["Caps", "Razork", "Upset", "Vladi", "Jackies", "Hans Sama", "Labrov", "SkewMond", "BrokenBlade", "Canna", "Yike", "Caliste", "Targamas", "Naak Nako", "Carzzy", "Myrwn", "Elyoya", "Jojopyun", "Supa", "Alvaro", "Noah", "Jun", "Oscarinin", "Humanoid", "Mikyx", "Lot", "Isma", "Patrik", "Rekkles"],
    "kr": ["Faker", "Oner", "Doran", "Keria", "Gumayusi", "Chovy", "Canyon", "Ruler", "Kiin", "Duro", "Zeus", "Peanut", "Zeka", "Viper", "Delight", "ShowMaker", "Lucid", "Siwoo", "Aiming", "BeryL", "Bdd", "Cuzz", "PerfecT", "Deokdam"],
}


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=60) as r:
        return json.load(r)


def pair(a, b):
    return {"de": a, "a": b} if a != b else None


def patch_diff(old, new):
    a, b = (get(f"{DD}/cdn/{v}/data/{LANG}/championFull.json")["data"] for v in (old, new))
    champs = []
    for k, c in b.items():
        o = a.get(k)
        if not o:
            champs.append({"id": k, "nom": c["name"], "nouveau": True, "lignes": []})
            continue
        rows = [{"ou": "Base", "quoi": STATS[s], **pair(o["stats"][s], c["stats"][s])} for s in STATS if o["stats"].get(s) != c["stats"].get(s)]
        for i, (x, y) in enumerate(zip(o["spells"], c["spells"])):
            for f, label in (("cooldownBurn", "Délai"), ("costBurn", "Coût"), ("rangeBurn", "Portée")):
                if x[f] != y[f]:
                    rows.append({"ou": "QWER"[i], "icone": y["image"]["full"], "quoi": label, **pair(x[f], y[f])})
        if rows:
            champs.append({"id": k, "nom": c["name"], "lignes": rows})
    x, y = (get(f"{DD}/cdn/{v}/data/{LANG}/item.json")["data"] for v in (old, new))
    items = []
    for k, i in y.items():
        if not i["maps"].get("11") or not i["gold"]["purchasable"]:
            continue
        o = x.get(k)
        if not o:
            items.append({"id": k, "nom": i["name"], "nouveau": True, "lignes": []})
            continue
        rows = [{"quoi": "Prix", **pair(o["gold"]["total"], i["gold"]["total"])}] if o["gold"]["total"] != i["gold"]["total"] else []
        if rows:
            items.append({"id": k, "nom": i["name"], "lignes": rows})
    skins = [{"champ": c["name"], "nom": s["name"], "image": f"{k}_{s['num']}"} for k, c in b.items() for s in c["skins"] if s["num"] and s["id"] not in {z["id"] for z in a.get(k, {"skins": []})["skins"]}]
    return {"version": new, "champions": champs, "objets": items, "skins": skins}


def pro(region, name):
    body = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "lol_get_pro_player_riot_id", "arguments": {"player_name": name, "region": region}}}
    req = urllib.request.Request("https://mcp-api.op.gg/mcp", json.dumps(body).encode(), {"Content-Type": "application/json", "Accept": "application/json, text/event-stream", "User-Agent": "Mozilla/5.0"})
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            p = json.loads(json.load(r)["result"]["content"][0]["text"])["data"]["player"]
        team = p["team"] or {}
        if p["nickname"].lower() != name.lower() or not team.get("short_name"):
            return None
        return {"nom": p["nickname"], "region": region, "jeu": p["riot_id"]["game_name"], "tag": p["riot_id"]["tagline"]}
    except Exception:
        return None


def patches():
    seen, out = set(), []
    for v in get(f"{DD}/api/versions.json"):
        k = ".".join(v.split(".")[:2])
        if k not in seen:
            seen.add(k)
            out.append(v)
        if len(out) == 5:
            return out


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    v = patches()
    with ThreadPoolExecutor(4) as p:
        diffs = list(p.map(lambda i: patch_diff(v[i + 1], v[i]), range(4)))
        pros = [x for x in p.map(lambda a: pro(*a), [(r, n) for r, l in PROS.items() for n in l]) if x]
    (OUT / "patchs.json").write_text(json.dumps(diffs, ensure_ascii=False, separators=(",", ":")), encoding="utf8")
    (OUT / "pros.json").write_text(json.dumps(pros, ensure_ascii=False, separators=(",", ":")), encoding="utf8")
    for d in diffs:
        print(d["version"], len(d["champions"]), "champions", len(d["objets"]), "objets", len(d["skins"]), "skins")
    print(len(pros), "pros :", ", ".join(x["nom"] for x in pros))
