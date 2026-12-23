set -u
o=$1
exe=$2
mkdir -p "$o/cfg" "$o/donnees" "$o/captures"
rm -f "$o/cfg/"* "$o/donnees/store.json" "$o/donnees/games/"* "$o/donnees/valo-suivi.json"
python -I -X utf8 tools/fixture.py "$(cygpath -w "$o/f.json")" None MENUS
moi=$(curl -s https://api.deadlock-api.com/v1/matches/active | python -I -c "import json,sys; print(next(p['account_id'] for m in json.load(sys.stdin) if len(m['players'])==12 for p in m['players']))")
KAIRO_STEAM_ID=${moi:-1} KAIRO_CS2_DIR="$(cygpath -w "$o/cfg")" KAIRO_FAKE="$(cygpath -w "$o/f.json")" KAIRO_DATA_DIR="$(cygpath -w "$o/donnees")" KAIRO_READONLY=1 KAIRO_OFFSCREEN=1 KAIRO_E2E="$(cygpath -w "$PWD/e2e/direct.txt")" KAIRO_E2E_LOG="$(cygpath -w "$o/journal.txt")" KAIRO_E2E_SNAP="$(cygpath -w "$o/captures")" timeout 150 "$exe" > "$o/out.txt" 2>&1 &
app=$!
f="$o/cfg/gamestate_integration_kairo.cfg"
while kill -0 $app 2>/dev/null; do
  if [ -f "$f" ]; then
    jeton=$(grep '"token"' "$f" | cut -d'"' -f4)
    curl -s -m 2 -X POST http://127.0.0.1:47931 -d '{"auth":{"token":"'"$jeton"'"},"provider":{"steamid":"1"},"map":{"name":"de_dust2","mode":"competitive","phase":"live","round":9,"team_ct":{"score":3},"team_t":{"score":6}},"round":{"phase":"live","bomb":"planted"},"player":{"steamid":"1","team":"T","match_stats":{"kills":12,"assists":3,"deaths":6,"mvps":2,"score":31},"state":{"health":84,"armor":100,"money":4150,"equip_value":4700,"round_kills":1},"weapons":{"weapon_0":{"name":"weapon_knife_t","state":"holstered"},"weapon_1":{"name":"weapon_glock","state":"holstered","ammo_clip":20,"ammo_reserve":120},"weapon_2":{"name":"weapon_ak47","state":"active","ammo_clip":27,"ammo_reserve":90}}}}'
  fi
  sleep 2
done
cat "$o/journal.txt"
