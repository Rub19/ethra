import json, sys, time, base64, random
out, phase, vphase = sys.argv[1], sys.argv[2], sys.argv[3]
aram_select = phase == "ARAM"
if aram_select:
    phase = "ChampSelect"
variant = sys.argv[4] if len(sys.argv) > 4 else ""
now = int(time.time() * 1000)
ids = [103, 238, 157, 64, 67, 22, 412, 54, 24, 89]
def stats(i, win, g):
    return {"win": win, "kills": 3 + i + g % 3, "deaths": 2 + (i % 4), "assists": 5 + i, "totalMinionsKilled": 120 + 12 * i, "neutralMinionsKilled": 4, "totalDamageDealtToChampions": 9000 + 1800 * i, "goldEarned": 9000 + 700 * i, "visionScore": 12 + i, "champLevel": 14, "damageDealtToObjectives": 2000 + 300 * i, "largestMultiKill": 2 + (i % 3), "largestCriticalStrike": 300, "totalHeal": 900,
            "item0": 3089, "item1": 3020, "item2": 3157, "item3": 4645, "item4": 0, "item5": 3135, "item6": 3340, "perk0": 8112, "perk1": 8126, "perk2": 8138, "perk3": 8135, "perk4": 8345, "perk5": 8347, "perkPrimaryStyle": 8100, "perkSubStyle": 8300, "statPerk0": 5008, "statPerk1": 5008, "statPerk2": 5002}
def full(gid, n):
    win = (n % 3 == 0 and n >= 3) if variant == "losing" else n % 3 != 2
    parts = []; idents = []
    for i in range(10):
        team = 100 if i < 5 else 200
        parts.append({"participantId": i + 1, "teamId": team, "championId": ids[i], "spell1Id": 4, "spell2Id": 11 if i in (1, 6) else 14, "stats": stats(i, win if team == 100 else not win, n), "timeline": dict(zip(("lane", "role"), [("MIDDLE", "SOLO"), ("JUNGLE", "NONE"), ("TOP", "SOLO"), ("BOTTOM", "CARRY"), ("BOTTOM", "DUO_SUPPORT")][i % 5]))})
        pu = "me" if i == 0 else f"p{i}"
        idents.append({"participantId": i + 1, "player": {"puuid": pu, "gameName": "Testeur" if i == 0 else f"Joueur{i}", "tagLine": "EUW", "summonerName": ""}})
    teams = [{"teamId": t, "towerKills": 6, "dragonKills": 2, "baronKills": 1, "riftHeraldKills": 1, "hordeKills": 3} for t in (100, 200)]
    return {"gameId": gid, "gameCreation": now - (n * 600_000 if n < 5 else n * 3600_000 * 5), "gameDuration": 1800 if n != 7 else 200, "queueId": 420 if n % 2 else 400, "mapId": 11, "participants": parts, "participantIdentities": idents, "teams": teams}
d = {"lcu:/lol-end-of-game/v1/eog-stats-block": {"gameId": 2000, "gameMode": "ARAM"}, "lcu:/lol-gameflow/v1/gameflow-phase": phase, "lcu:/lol-summoner/v1/current-summoner": {"puuid": "me", "gameName": "Testeur", "tagLine": "EUW", "summonerLevel": 120, "profileIconId": 29, "summonerId": 1}}
d["lcu:/lol-ranked/v1/ranked-stats/me"] = {"queueMap": {"RANKED_SOLO_5x5": {"tier": "GOLD", "division": "II", "leaguePoints": 40, "wins": 50, "losses": 45}, "RANKED_TFT": {"tier": "SILVER", "division": "I", "leaguePoints": 12, "wins": 5, "losses": 30}}}
d["lcu:/lol-game-queues/v1/queues"] = [{"id": 420, "description": "Classé Solo/Duo", "name": ""}, {"id": 400, "description": "Draft", "name": ""}, {"id": 450, "description": "ARAM", "name": ""}]
games = []
for n in range(20):
    f = full(1000 + n, n); d[f"lcu:/lol-match-history/v1/games/{1000 + n}"] = f
    f2 = dict(f); f2["participants"] = [f["participants"][0]]; f2["participantIdentities"] = [f["participantIdentities"][0]]; games.append(f2)
    d[f"lcu:/lol-match-history/v1/game-timelines/{1000 + n}"] = {"frames": [{"events": [{"type": "CHAMPION_KILL", "timestamp": m * 60000 + 5000, "killerId": 6, "victimId": 1 if (n % 3 == 2 and m in (4, 15)) or m == 20 else 2, "assistingParticipantIds": [], "position": {"x": 7000 + m * 100, "y": 7000}}] if m % 5 == 4 or m in (15, 20) else [{"type": "CHAMPION_KILL", "timestamp": m * 60000 + s * 4000, "killerId": k, "victimId": v, "assistingParticipantIds": [1] if k < 6 else [], "position": {"x": 9800, "y": 4400}} for s, (k, v) in enumerate([(2, 7), (3, 8), (9, 4), (2, 10)])] + [{"type": "ELITE_MONSTER_KILL", "timestamp": m * 60000 + 40000, "killerId": 2, "monsterType": "DRAGON", "monsterSubType": "FIRE_DRAGON"}] if m == 17 else [], "participantFrames": {str(i + 1): {"minionsKilled": m * (6 + i % 3), "jungleMinionsKilled": 0, "totalGold": 500 + m * 380 + i * 8, "xp": m * 420} for i in range(10)}} for m in range(24)]}
aram = full(2000, 0)
aram.update({"queueId": 450, "mapId": 12, "gameDuration": 596})
aram["participants"][0]["stats"].update({"totalHeal": 1932, "timeCCingOthers": 36, "totalDamageTaken": 21000})
d["lcu:/lol-match-history/v1/games/2000"] = aram
for count in (19, 99):
    d[f"lcu:/lol-match-history/v1/products/lol/me/matches?begIndex=0&endIndex={count}"] = {"games": {"games": games}}
tft = [{"metadata": {"match_id": f"T{i}"}, "json": {"game_datetime": now - i * 7200_000, "game_length": 1800.5, "queue_id": 1100, "participants": [{"puuid": "me", "placement": 1 + i % 8, "level": 8, "units": [{"characterId": "TFT15_Ahri", "tier": 2, "rarity": 2}], "traits": [{"name": "TFT15_Mage", "num_units": 3, "style": 2}]}]}} for i in range(20)]
d["lcu:/lol-match-history/v1/products/tft/me/matches?begin=0&count=20"] = {"games": tft}
d["lcu:/lol-match-history/v1/products/tft/me/matches?begin=20&count=20"] = {"games": []}
for i in range(1, 10):
    d[f"lcu:/lol-summoner/v2/summoners/puuid/p{i}"] = {"puuid": f"p{i}", "gameName": f"Joueur{i}", "tagLine": "EUW", "summonerLevel": 50, "profileIconId": 29}
    d[f"lcu:/lol-ranked/v1/ranked-stats/p{i}"] = {"queueMap": {"RANKED_SOLO_5x5": {"tier": "PLATINUM", "division": "III", "leaguePoints": 10, "wins": 10, "losses": 5}}}
    d[f"lcu:/lol-match-history/v1/products/lol/p{i}/matches?begIndex=0&endIndex=19"] = {"games": {"games": [games[1], games[2]] if i in (1, 2) else [dict(g, gameId=g["gameId"] + 1000 * i) for g in games]}}
d["lcu:/lol-summoner/v2/summoners/puuid/me"] = d["lcu:/lol-summoner/v1/current-summoner"]
d["lcu:/lol-champ-select/v1/session"] = {"localPlayerCellId": 0, "myTeam": [{"cellId": i, "puuid": "me" if i == 0 else f"p{i}", "championId": ids[i], "assignedPosition": ["middle", "jungle", "top", "bottom", "utility"][i], "gameName": ""} for i in range(5)], "theirTeam": [{"cellId": 5 + i, "puuid": "", "championId": ids[5 + i], "assignedPosition": "", "gameName": ""} for i in range(5)]}
d["lcu:/lol-champ-select/v1/current-champion"] = 103
if variant == "roles":
    d["lcu:/lol-champ-select/v1/session"]["theirTeam"][2]["championId"] = 50
    for m, role in zip(d["lcu:/lol-champ-select/v1/session"]["theirTeam"], ["bottom", "jungle", "middle", "top", "utility"]):
        m["assignedPosition"] = role
d["lcu:/lol-gameflow/v1/session"] = {"map": {"id": 11}, "gameData": {"teamOne": [{"puuid": "me" if i == 0 else f"p{i}", "championId": ids[i]} for i in range(5)], "teamTwo": [{"puuid": f"p{i}", "championId": ids[i]} for i in range(5, 10)]}}
if aram_select:
    s = d["lcu:/lol-champ-select/v1/session"]
    s["benchEnabled"] = True
    s["benchChampions"] = [{"championId": c, "isPriority": False} for c in (110, 48, 131, 32, 6)]
    s["trades"] = [{"id": 11, "cellId": 1, "state": "AVAILABLE"}, {"id": 12, "cellId": 2, "state": "RECEIVED"}, {"id": 13, "cellId": 3, "state": "SENT"}]
    s["theirTeam"] = []
    for m in s["myTeam"]:
        m["assignedPosition"] = ""
    d["lcu:/lol-gameflow/v1/session"]["map"]["id"] = 12
    for i in range(5):
        d[f"lcu:/lol-champion-mastery/v1/{'me' if i == 0 else f'p{i}'}/champion-mastery"] = [{"championId": c, "championPoints": 147000 - 21000 * k, "championLevel": 9 - k} for k, c in enumerate((ids[i], 99, 51))]
J, O = "add6443a-41bd-e414-f6ad-e58d267f4e95", "eb93336a-449b-9c1b-0a54-a891f7921d69"
priv = base64.b64encode(json.dumps({"matchPresenceData": {"sessionLoopState": vphase}, "partyPresenceData": {"partyId": "party1"}}).encode()).decode()
d["valo:session:"] = {"puuid": "vme", "region": "eu", "shard": "eu"}
d["valo:local:/chat/v4/presences"] = {"presences": [{"puuid": "vme", "product": "valorant", "private": priv}, {"puuid": "v1", "product": "valorant", "private": priv}]}
AG = [J, "569fdd95-4d10-43ab-ca70-79becc718b46", "5f8d3a7f-467b-97f3-062c-13acf203c006", "8e253930-4c05-31dd-1b6c-968525494517", "320b2a48-4d9b-a075-30f1-1f93a9b638fa", O, "a3bfb853-43b2-7238-a4f1-ad90e9e46bcc", "707eab51-4836-f488-046a-cda6bf494859", "f94c3b30-42be-e959-889c-5aa313dba261", "1e58de9c-4950-5125-93e9-a0aee9f98746"]
MAPS = [("Ascent/Ascent", 5200, -4600), ("Duality/Duality", 5500, 2000), ("Triad/Triad", 4200, -6500), ("Jam/Jam", 7000, 3500), ("Ascent/Ascent", 5200, -4600), ("Juliett/Juliett", 0, 0)]
GUNS = ["9c82e19d-4575-0200-1a81-3eacf00cf872", "ee8e8d15-496b-07ac-e5f6-8fae5d4c7b1a", "e336c6b8-418d-9340-d77f-7a9e4cfe0702"]
ACTS = ["d816f426-48ea-f052-117f-9697a155b319", "8102cd81-43a0-d0d7-bd59-47b8fe9bed1b"]
def vmatch(i):
    rnd = random.Random(i)
    path, cx, cy = MAPS[i % 6]
    won = i % 6 != 5 and i % 4 != 3
    blue, total = (13, 13 + 5 + i % 6) if won else (5 + i % 6, 13 + 5 + i % 6)
    wins = ["Blue"] * blue + ["Red"] * (total - blue)
    last = wins.pop(0 if won else -1); rnd.shuffle(wins); wins.append(last)
    subs = ["vme"] + [f"v{k}" for k in range(1, 10)]
    agents = [AG[(k + (i // 3 if k == 0 else 0)) % 10] for k in range(10)]
    tally = {x: [0, 0, 0] for x in subs}
    rounds = []
    for r, w in enumerate(wins):
        dead, stats, t = set(), {x: {"subject": x, "score": rnd.choice([0, 40, 120, 210, 260, 380, 520]), "kills": [], "damage": [], "economy": {"spent": rnd.choice([800, 1900, 3900]), "loadoutValue": 800 if r in (0, 12) else rnd.choice([1500, 2900, 4100, 4500])}} for x in subs}, 12000
        lose, win = (subs[5:], subs[:5]) if w == "Blue" else (subs[:5], subs[5:])
        order = [(rnd.choice(win), v) for v in lose] + [(rnd.choice(lose), v) for v in rnd.sample(win, rnd.randint(0, 4))]
        rnd.shuffle(order)
        for k, v in order:
            if k in dead or v in dead: continue
            dead.add(v); t += rnd.randint(1500, 9000)
            mates = [x for x in (subs[:5] if k in subs[:5] else subs[5:]) if x != k and x not in dead]
            helpers = [rnd.choice(mates)] if mates and rnd.random() < 0.35 else []
            tally[k][0] += 1; tally[v][1] += 1
            for x in helpers: tally[x][2] += 1
            kind = rnd.random()
            stats[k]["kills"].append({"killer": k, "victim": v, "roundTime": t, "assistants": helpers, "victimLocation": {"x": cx + rnd.randint(-2600, 2600), "y": cy + rnd.randint(-2600, 2600)}, "finishingDamage": {"damageType": "Ability", "damageItem": "x"} if kind < 0.08 else {"damageType": "Melee", "damageItem": ""} if kind < 0.1 else {"damageType": "Weapon", "damageItem": rnd.choice(GUNS).upper()}})
            stats[k]["damage"].append({"damage": rnd.randint(110, 190), "headshots": rnd.randint(0, 2), "bodyshots": rnd.randint(1, 4), "legshots": rnd.randint(0, 1)})
        res = rnd.choice(["Eliminated", "Eliminated", "Bomb detonated" if (w == "Blue") == (r >= 12) else "Bomb defused", "Round timer expired" if (w == "Blue") != (r >= 12) else "Eliminated"])
        plant = r % 3 == 2 or res.startswith("Bomb")
        rounds.append({"roundNum": r, "winningTeam": w, "roundResult": res, "bombPlanter": rnd.choice(subs[5:] if r < 12 else subs[:5]) if plant else None, "plantSite": "A" if plant else None, "plantRoundTime": 40000 if plant else None, "playerStats": list(stats.values())})
    pl = [{"subject": x, "partyId": {0: "ga", 1: "ga", 2: "gb", 3: "gb", 6: "gc", 7: "gc", 8: "gd", 9: "gd"}.get(k, f"seul-{k}"), "gameName": "" if k else "TesteurV", "tagLine": "" if k else "EUW", "teamId": "Blue" if k < 5 else "Red", "characterId": agents[k], "competitiveTier": 13 + k % 4 if k else 15, "stats": {"score": tally[x][0] * 230 + tally[x][2] * 40 + 400, "roundsPlayed": len(wins), "kills": tally[x][0], "deaths": tally[x][1], "assists": tally[x][2]}, "scores": {"TempValueF": 262 + (i * 37 + k * 29) % 220, "TempValueG": 240 + (i * 53 + k * 31) % 230, "TempValueH": 180 + (i * 41 + k * 17) % 240, "TempValueL": {"TempValueP": {"damage": "up", "killImpact": "double_up", "deathImpact": "down", "trades": "neutral"}, "TempValueQ": {"assists": "neutral", "plants": "up", "defuses": "neutral", "utilityUsage": "double_down"}}}} for k, x in enumerate(subs)]
    return {"matchInfo": {"matchId": f"m{i}", "mapId": "/Game/Maps/" + path, "gameLengthMillis": 2100000, "gameStartMillis": now - i * 3600_000 * 6, "seasonId": ACTS[0] if i < 14 else ACTS[1], "queueID": "competitive"}, "players": pl, "teams": [{"teamId": "Blue", "won": won, "roundsWon": blue, "roundsPlayed": total}, {"teamId": "Red", "won": not won, "roundsWon": total - blue, "roundsPlayed": total}], "roundResults": rounds}
hist = [{"MatchID": f"m{i}"} for i in range(20)]
for pu in ["vme"] + [f"v{k}" for k in range(1, 10)]:
    d[f"valo:pd:/match-history/v1/history/{pu}?startIndex=0&endIndex=20"] = {"History": hist}
    for queue in ("competitive", "unrated", "swiftplay", "deathmatch", "premier"):
        d[f"valo:pd:/match-history/v1/history/{pu}?startIndex=0&endIndex=20&queue={queue}"] = {"History": hist if queue == "competitive" else []}
    d[f"valo:pd:/mmr/v1/players/{pu}"] = {"QueueSkills": {"competitive": {"SeasonalInfoBySeasonID": {ACTS[0]: {"CompetitiveTier": 15, "RankedRating": 44, "NumberOfWinsWithPlacements": 12, "NumberOfGames": 20, "WinsByTier": {"15": 3, "14": 2, "18": 1}}, ACTS[1]: {"CompetitiveTier": 13, "RankedRating": 71, "NumberOfWinsWithPlacements": 31, "NumberOfGames": 58, "WinsByTier": {"13": 20, "12": 11}}}}}}
    d[f"valo:pd:/mmr/v1/players/{pu}/competitiveupdates?startIndex=0&endIndex=20&queue=competitive"] = {"Matches": [{"MatchID": f"m{i}", "RankedRatingEarned": 18 if i % 6 != 5 and i % 4 != 3 else -14, "TierBeforeUpdate": 15, "TierAfterUpdate": 15, "IsPlacementMatch": False, "RankedRatingAfterUpdate": max(0, 44 - 7 * (i % 7)), "MatchStartTime": now - i * 3600_000 * 6} for i in range(20)]}
for i in range(20):
    d[f"valo:pd:/match-details/v1/matches/m{i}"] = vmatch(i)
d["valo:shared:/content-service/v3/content"] = {"Seasons": [{"ID": ACTS[0], "Type": "act", "IsActive": True}]}
d["valo:pd:/name-service/v2/players"] = [{"Subject": "vme", "GameName": "TesteurV", "TagLine": "EUW"}] + [{"Subject": f"v{k}", "GameName": f"Valo{k}", "TagLine": "000"} for k in range(1, 10)]
d["valo:glz:/pregame/v1/players/vme"] = {"MatchID": "live"}
d["valo:glz:/parties/v1/players/vme"] = {"CurrentPartyID": "party1"}
d["valo:glz:/parties/v1/parties/party1"] = {"Members": [{"Subject": "vme"}, {"Subject": "v1"}]}
SKIN, CARD, TITLE, SPRAY, BUDDY, CHROMA, FLEX, AGENT = "e7c63390-eda7-46e0-bb7a-a6abdacd2433", "3f296c07-64c3-494c-923b-fe692a4fa1bd", "de7caa6b-adf7-4588-bbd1-143831e786c6", "d5f120f8-ff8c-4aac-92ea-f2b5acbe9475", "dd3bf334-87f3-40bd-b043-682a57a8dc3a", "3ad1b2b2-acdb-4524-852f-954a76ddae0a", "03a572de-4234-31ed-d344-ababa488f981", "01bb38e1-da47-4e6a-9b3d-945fe4655707"
VP, RP, KC = "85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741", "e59aa87c-4cbf-517a-5983-6e81511be9b7", "85ca954a-41f2-ce94-9b45-8ca3dd39a00d"
VANDAL, ARAXYS, SHERIFF, OPERATOR, CLASSIC = "4e435234-49a2-1444-4640-908692c855b8", "60fc4e39-4af2-328b-2a1f-59834681dd57", "d58e1881-4126-9c75-347d-67bab6b98fb2", "69459ac3-481b-db7d-e4ba-ac8cdd30c5c9", "21a9e425-46dd-d68d-9d36-91834000f6d3"
CARDS, TITRE, GRAFF, CHARM = ["1711d20d-4b1c-c64a-14be-d4ae58a457c6", "c8b2f5fd-4331-b172-f3b7-c8a26f356a1f"], "0c478a50-4f0d-0e67-a6fd-2fbdfbbd57ed", ["3d2bcfc5-442b-812e-3c08-9180d6b36077", "81c68821-46d3-9176-294c-abba0bc64e0b", "06351c4a-4a93-793e-f5c9-2fa675359a93", "0eb56d06-474d-fbec-372f-069286388bc5"], "d8d95c6b-403c-3e7e-6682-a396bf4b3c96"
d["valo:glz:/pregame/v1/matches/live"] = {"ID": "live", "AllyTeam": {"TeamID": "Blue", "Players": [{"Subject": "vme" if k == 0 else f"v{k}", "CharacterID": J, "CharacterSelectionState": "locked" if k < 3 else "selected", "PlayerIdentity": {"AccountLevel": 80, "Incognito": k == 4, "PlayerCardID": CARDS[k % 2], "PlayerTitleID": TITRE}} for k in range(5)]}, "MapID": "/Game/Maps/Triad/Triad", "QueueID": "competitive"}
MISSIONS = [("9d0b4767-4157-22fb-2bc8-6791b9907ba7", 42), ("f0a7a453-4594-9d85-1c67-fd9cdadf8054", 150), ("c3603d86-4ac3-2999-d500-e19ec8bc0998", 2)]
def offre(i, prix): return {"OfferID": i, "Cost": {VP: prix}, "Rewards": [{"ItemTypeID": SKIN, "ItemID": i}]}
def extra(t, i, prix): return {"Offer": {"OfferID": i, "Cost": {KC: prix}, "Rewards": [{"ItemTypeID": t, "ItemID": i}]}}
jour = [offre(ARAXYS, 2175), offre(SHERIFF, 2175), offre(OPERATOR, 1775), offre(CLASSIC, 1775)]
d["valo:pd:/store/v3/storefront/vme"] = {
    "FeaturedBundle": {"Bundles": [{"ID": "pack1", "DataAssetID": "285ce9b7-4eff-19af-8370-7fb2e62b05c5", "DurationRemainingInSeconds": 500000, "TotalBaseCost": {VP: 3200}, "TotalDiscountedCost": {VP: 2340}, "Items": [{"Item": {"ItemTypeID": CARD, "ItemID": CARDS[0]}, "BasePrice": 375, "DiscountedPrice": 375}, {"Item": {"ItemTypeID": SPRAY, "ItemID": GRAFF[0]}, "BasePrice": 325, "DiscountedPrice": 325}]}]},
    "SkinsPanelLayout": {"SingleItemOffers": [x["OfferID"] for x in jour], "SingleItemStoreOffers": jour, "SingleItemOffersRemainingDurationInSeconds": 25000},
    "AccessoryStore": {"AccessoryStoreOffers": [extra(CARD, CARDS[1], 4500), extra(SPRAY, GRAFF[1], 4000), extra(BUDDY, CHARM, 5500)], "AccessoryStoreRemainingDurationInSeconds": 200000},
    "BonusStore": {"BonusStoreOffers": [{"Offer": offre(VANDAL, 2175), "DiscountPercent": 35, "DiscountCosts": {VP: 1413}}], "BonusStoreRemainingDurationInSeconds": 540000}}
d["valo:pd:/store/v1/wallet/vme"] = {"Balances": {VP: 1250, RP: 80, KC: 2398}}
def possede(t, ids): d[f"valo:pd:/store/v1/entitlements/vme/{t}"] = {"ItemTypeID": t, "Entitlements": [{"ItemID": x, "InstanceID": f"exemplaire-{k}"} for k, x in enumerate(ids)]}
possede(SKIN, [VANDAL, "524ebe7d-4a3b-cf50-ed55-1092d82cebf9", CLASSIC]); possede(CHROMA, ["700f04e0-41dd-7e10-4103-ab9af60d3447"]); possede(CARD, CARDS); possede(TITLE, [TITRE]); possede(SPRAY, GRAFF); possede(BUDDY, [CHARM]); possede(FLEX, ["fc33f376-4a58-687c-6961-bd8a7e529346"]); possede(AGENT, [J])
def arme(i, s, l, c): return {"ID": i, "SkinID": s, "SkinLevelID": l, "ChromaID": c, "Attachments": []}
d["valo:pd:/personalization/v3/players/vme/playerloadout"] = {"Subject": "vme", "Version": 7, "Incognito": False, "Identity": {"PlayerCardID": CARDS[0], "PlayerTitleID": TITRE, "HideAccountLevel": True},
    "ActiveExpressions": [{"TypeID": SPRAY, "AssetID": x} for x in GRAFF],
    "Guns": [arme(GUNS[0], "27f21d97-4c4b-bd1c-1f08-31830ab0be84", "1ab72e66-4da3-33a0-164f-908113e075a4", "19629ae1-4996-ae98-7742-24a240d41f99"), arme(GUNS[1], "337cb216-4a6e-d85d-88c2-f29ab317784c", "871e73ed-452d-eb5a-3d6b-1d87060f35ce", "52221ba2-4e4c-ec76-8c81-3483506d5242"), arme(GUNS[2], "1ef6ba68-4dbe-30c7-6bc8-93a6c6f13f04", "feaf05a1-492f-d154-a9f5-0eb1fe9a603e", "5a59bd61-48a9-af61-c00f-4aa21deca9a8"), arme("29a0cfab-485b-f5d5-779a-b59f85e204a8", "7da50c2f-4358-98b6-b0fd-c6afb207f391", CLASSIC, "c3fecd19-4484-6c32-7255-9c89fdcde00d")]}
d["valo:glz:/parties/v1/parties/party1"] = {"ID": "party1", "State": "DEFAULT", "Accessibility": "CLOSED", "InviteCode": "KAIRO1", "MatchmakingData": {"QueueID": "competitive"}, "EligibleQueues": ["competitive", "unrated", "swiftplay", "deathmatch"], "Members": [{"Subject": "vme", "IsOwner": True, "IsReady": True, "PlayerIdentity": {"PlayerCardID": CARDS[0]}}, {"Subject": "v1", "IsReady": False, "PlayerIdentity": {"PlayerCardID": CARDS[1]}}]}
menus = base64.b64encode(json.dumps({"matchPresenceData": {"sessionLoopState": "MENUS"}}).encode()).decode()
d["valo:local:/chat/v4/presences"]["presences"].append({"puuid": "ami1", "product": "valorant", "private": menus})
d["valo:local:/chat/v4/friends"] = {"friends": [{"puuid": "ami1", "game_name": "AmiPrêt", "game_tag": "EUW"}, {"puuid": "v1", "game_name": "Valo1", "game_tag": "000"}, {"puuid": "ami2", "game_name": "AmiAbsent", "game_tag": "FR"}]}
d["valo:pd:/account-xp/v1/players/vme"] = {"Progress": {"Level": 214, "XP": 3200}}
d["valo:pd:/daily-ticket/v1/vme"] = {"DailyRewards": {"RemainingLifetimeSeconds": 25000, "Milestones": [{"Progress": 4, "BonusApplied": True}, {"Progress": 2, "BonusApplied": False}, {"Progress": 0, "BonusApplied": False}, {"Progress": 0, "BonusApplied": False}]}}
d["valo:pd:/contracts/v1/contracts/vme"] = {"Contracts": [{"ContractDefinitionID": "d18b7d8f-4971-2f89-5613-248257830e11", "ProgressionLevelReached": 21, "ProgressionTowardsNextLevel": 9000}], "Missions": [{"ID": x, "Objectives": {"o": n}, "Complete": False} for x, n in MISSIONS]}
def bonsai(i, *v): return {"BonsaiID": i, "Flourish": dict(zip(("ShortLevel", "LongLevel", "Points"), v))}
d["valo:pd:/bloomline/v0/players/vme"] = {"Bonsais": [bonsai(AG[0], 11, 22, 241665), bonsai(AG[1], 6, 8, 66813), bonsai(AG[2], 1, 1, 6428), bonsai(AG[3], 0, 0, 1231), bonsai(AG[4])]}
d["valo:pd:/accolades/v1/players/vme"] = {"tempS": {ACTS[0]: {"tempA": {"745b27f0-4bc2-13a4-4ee7-77be323155c2": {"tempC": 4, "tempB": 500}, "2c8b6129-4384-230d-c7e5-cda12019533c": {"tempC": 7, "tempB": 0.5}}}}}
PRISE = "bcef87d6-209b-46c6-8b19-fbe40bd95abc"
PRISE_CHROMA, PRISE_CHARM = "3ad1b2b2-acdb-4524-852f-954a76ddae0a", "dd3bf334-87f3-40bd-b043-682a57a8dc3a"
def porte(s, c, b=""): return {"Sockets": {PRISE: {"Item": {"ID": s}}, PRISE_CHROMA: {"Item": {"ID": c}}, PRISE_CHARM: {"Item": {"ID": b}}}}
RESTE = [["63e6c2b6-4a8e-869c-3d4c-e38355226584", "f454efd1-49cb-372f-7096-d394df615308", "2f93861d-4b2f-2175-af0c-3ba0c736e257"], ["55d8a0f4-4274-ca67-fe2c-06ab45efdf58", "80bb82f9-4891-7340-c8d8-7daac5567ee2", "c1b58212-4352-d213-3a3c-7ba98d5789af"], ["8db0a1bf-4a50-832a-4566-faaaa6d250ca", "61d99a36-4033-0fa9-2c94-71aaf901e120", "44b01f26-4569-0161-681f-e2a677f317ff"], ["ae3de142-4d85-2547-dd26-4e90bed35cf7", "ffb2f24f-43bd-8735-f9bd-36bde08d86cb", "fd1427ec-416d-8256-8ce2-ccaaa817e4a4"], ["ec845bf4-4f79-ddda-a3da-0db3774b2794", "acd26127-48ff-8b9e-7ba6-b989af8a4b24", "b71ae8d6-44bb-aa4c-0d2a-dc9ed9e66410"], ["910be174-449b-c412-ab22-d0873436b21b", "949e3298-4875-c495-9978-ec87f3a85118", "caa2cec8-4f09-5a38-bc86-f09d3786bfc4"], ["44d4e95c-4157-0037-81b2-17841bf2e8e3", "29c91578-4aea-6177-2d0f-469f77ca9616", "6aaa16cc-4d97-5d17-3a52-79aaa2d465c1"], ["410b2e0b-4ceb-1321-1727-20858f7f3477", "ff766c80-4c4a-269d-2164-3ebb341de27a", "fd2f03bd-4de4-653b-a33a-46800191601c"], ["1baa85b4-4c70-1284-64bb-6481dfc3bb4e", "a9d11586-488a-c93e-c3cc-1ca5d9b6faa9", "7486c55a-4f30-9228-96a7-53844b0d7a33"], ["42da8ccc-40d5-affc-beec-15aa47b42eda", "30635237-4877-4ea4-5ac4-239474d3a662", "701655f9-43d8-1c72-f567-acac565fd353"], ["a03b24d3-4319-996d-0f8c-94bbfba1dfc7", "614758af-4dab-57e0-f6f1-29af113093ef", "5afc7d90-4d07-9da8-7350-6b91bfcf754e"], ["4ade7faa-4cf1-8376-95ef-39884480959b", "3bf1e8e0-47e8-f27a-6054-929575f41a54", "0f934388-418a-a9e7-42a7-21b27402e46c"], ["5f0aaf7a-4289-3998-d5ff-eb9a5cf7ef5c", "04b1d687-4e86-1011-56a4-a9816cf3f5e0", "12120d07-41f2-d2c4-f476-82a5687f1e62"], ["c4883e50-4494-202c-3ec3-6b8a9284f00b", "1c560472-4c65-616f-07e6-f98ad73c37c6", "0bd9ccd6-4d24-4004-e713-7da14c86e422"], ["462080d1-4035-2937-7c09-27aa2a5c27a7", "f01d1307-4299-42f5-2c5e-7dab7e69ab19", "a9aaccca-4cdc-02ea-1d7e-89bbacecc0e2"], ["f7e1b454-4ad4-1063-ec0a-159e56b58941", "e1888a19-4ad6-e406-0002-0bb1ad411168", "caaaf3de-46cd-35bb-7ad7-d080c5b69365"], ["2f59173c-4bed-b6c3-2191-dea9b58be9c7", "987e847d-47d2-6ab3-2369-0497b6c39a7e", "73bd2862-42bf-3ab2-5546-0e93c6ab74b3"]]
def tenue(k): return {"CharacterID": AG[k], "Loadout": {"Subject": "vme" if k == 0 else f"v{k}", "Expressions": {"AESSelections": [{"AssetID": x} for x in GRAFF]}, "Items": {GUNS[0]: porte("e5490f71-455b-74ad-f762-f5a876d4dff9", "700f04e0-41dd-7e10-4103-ab9af60d3447", CHARM), GUNS[1]: porte(*(("1cb0bdf7-46e1-92d5-b400-988c99f25d81", "38655ca2-49a3-1b90-a555-62bbacb09ffa") if k % 3 else ("337cb216-4a6e-d85d-88c2-f29ab317784c", "52221ba2-4e4c-ec76-8c81-3483506d5242"))), GUNS[2]: porte("1ef6ba68-4dbe-30c7-6bc8-93a6c6f13f04", "5a59bd61-48a9-af61-c00f-4aa21deca9a8"), "29a0cfab-485b-f5d5-779a-b59f85e204a8": porte("7da50c2f-4358-98b6-b0fd-c6afb207f391", "c3fecd19-4484-6c32-7255-9c89fdcde00d"), **{g: porte(s, c) for g, s, c in RESTE}}}}
d["valo:glz:/pregame/v1/matches/live/loadouts"] = {"Loadouts": [tenue(k)["Loadout"] for k in range(5)]}
d["valo:glz:/core-game/v1/players/vme"] = {"MatchID": "live"}
d["valo:glz:/core-game/v1/matches/live"] = {"MatchID": "live", "MapID": "/Game/Maps/Triad/Triad", "MatchmakingData": {"QueueID": "competitive"}, "Players": [{"Subject": "vme" if k == 0 else f"v{k}", "TeamID": "Blue" if k < 5 else "Red", "CharacterID": AG[k], "PlayerIdentity": {"AccountLevel": 60 + k * 9, "Incognito": k == 7, "PlayerCardID": CARDS[k % 2], "PlayerTitleID": TITRE}} for k in range(10)]}
d["valo:glz:/core-game/v1/matches/live/loadouts"] = {"Loadouts": [tenue(k) for k in range(10)]}
if vphase == "INGAME":
    d["valo:local:/chat/v4/presences"]["presences"] = [{"puuid": "vme", "product": "valorant", "private": base64.b64encode(json.dumps({"matchPresenceData": {"sessionLoopState": "INGAME"}, "partyPresenceData": {"partyOwnerMatchScoreAllyTeam": 7, "partyOwnerMatchScoreEnemyTeam": 5}}).encode()).decode()}]
json.dump(d, open(out, "w"))
