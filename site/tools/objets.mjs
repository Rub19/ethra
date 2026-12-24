import assert from "node:assert";
import { read, group } from "../public/objets.js";

const a = read("<mainText><stats><attention>+2.5%</attention> d'omnivampirisme<br><attention>18</attention> létalité</stats><br><br><passive>Flux</passive> (8 sec, max 4 charges)<br>Inflige <magicDamage>1.5 dégâts</magicDamage>.<br><br><active>Pause</active> (0 sec)<br>Stase.</mainText>");
assert.deepEqual(a.stats, [["+2,5\u00a0%", "Omnivampirisme"], ["18", "Létalité"]]);
assert.deepEqual(a.effects.map((e) => [e.title, e.active, e.note]), [["Flux", false, "8 sec, max 4 charges"], ["Pause", true, ""]]);
assert.deepEqual(a.effects[0].text, [["Inflige ", ""], ["1,5 dégâts", "mag"], [".", ""]]);
assert.equal(a.unknown, false);
assert.equal(read("<mainText><stats></stats><br><br>Rend <healing>0 PV</healing>.</mainText>").unknown, true);
assert.equal(read("<mainText><stats></stats><br><br>Rend 120 PV à 10%.</mainText>").unknown, false);
assert.deepEqual(read("").effects, []);

const it = (tags, total, from, into) => ({ tags, gold: { total }, from, into });
const all = { 1: it(["Boots"], 300, undefined, ["2"]) };
assert.equal(group(it(["AttackSpeed"], 1100, ["1"]), all), "bottes");
assert.equal(group(it(["Damage", "Lane"], 350, undefined, ["5", "6"]), all), "composants");
assert.equal(group(it(["Health", "Lane"], 450), all), "depart");
assert.equal(group(it(["Consumable", "Lane"], 50), all), "consommables");
assert.equal(group(it(["Health"], 2250, ["9"], ["8"]), all), "legendaires");
assert.equal(group(it(["Health"], 2500), all), "autres");
console.log("ok");
