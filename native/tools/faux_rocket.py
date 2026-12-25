import json
import pathlib
import socket
import sys
import time

dossier, port, duree = pathlib.Path(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])
dossier.mkdir(parents=True, exist_ok=True)
(dossier / "DefaultStatsAPI.ini").write_text(f"[TAGame.MatchStatsExporter_TA]\nPort={port}\nPacketSendRate=0\n")
noms = [("Testeur", "Steam|1|0", 0), ("Alix", "Epic|a|0", 0), ("Nova", "Epic|b|0", 1), ("Zed", "PS4|c|0", 1)]


def etat(guid, bleu, orange, reste, arene):
    joueurs = [{"Name": n, "PrimaryId": i, "TeamNum": t, "Score": 120 + 90 * k + 100 * (bleu if t == 0 else orange), "Goals": bleu if k == 0 else orange if k == 2 else 0, "Shots": 4 + k, "Assists": k % 2, "Saves": k, "Demos": k // 2} for k, (n, i, t) in enumerate(noms)]
    return {"Event": "UpdateState", "Data": {"MatchGuid": guid, "Players": joueurs, "Game": {"Teams": [{"TeamNum": 0, "Score": bleu}, {"TeamNum": 1, "Score": orange}], "TimeSeconds": reste, "bOvertime": False, "Arena": arene}}}


serveur = socket.create_server(("127.0.0.1", port))
serveur.settimeout(duree)
fin = time.time() + duree
try:
    client, _ = serveur.accept()
    dire = lambda m: client.sendall(json.dumps(m).encode())
    for n, (b, o, a) in enumerate([(3, 1, "EuroStadium_P"), (2, 4, "Stadium_P"), (5, 2, "cs_p")]):
        dire(etat(f"g{n}", b, o, 0, a))
        dire({"Event": "MatchEnded", "Data": {"MatchGuid": f"g{n}", "WinnerTeamNum": int(o > b)}})
        dire({"Event": "MatchDestroyed", "Data": {"MatchGuid": f"g{n}"}})
    reste = 200
    while time.time() < fin:
        dire(etat("direct", 2, 1, reste, "UtopiaStadium_Dusk_P"))
        reste -= 1
        time.sleep(1)
except OSError:
    pass
