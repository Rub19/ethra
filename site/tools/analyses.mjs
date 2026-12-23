import assert from "node:assert";
import { badges, habits, trend, pool } from "../public/analyses.js";

const g = (o) => ({ at: "2026-12-01T12:00:00Z", sec: 1800, res: "WIN", champ: 1, k: 5, d: 3, a: 5, cs: 180, gold: 10000, teamGold: 50000, dmg: 20000, team: 20, multi: 1, spree: 2, wards: 9, place: 4, score: 6, line: Array(30).fill(5), ...o });
const names = (x) => badges(x).map((b) => b[0]);
assert.deepEqual(names(g({ place: 1, multi: 5, spree: 6 })), ["MVP", "Pentakill", "Duelliste"]);
assert.deepEqual(names(g({ multi: 0, d: 9 })), ["9 morts"]);
assert.deepEqual(names(g({ sec: 200, place: 1 })), []);
const many = Array.from({ length: 12 }, (_, i) => g({ at: new Date(Date.UTC(2026, 11, 1 + i, 12)).toISOString(), d: i % 2 ? 9 : 2, res: i % 2 ? "LOSE" : "WIN" }));
const top = habits(many)[0];
assert.deepEqual([top.a, top.x, top.y], ["Tu meurs 5 fois ou moins", [6, 6], [0, 6]]);
assert.equal(habits(many.slice(0, 6)).length, 0);
assert.equal(trend(many).length, 8);
assert.equal(trend(many.slice(0, 5)).length, 0);
assert.deepEqual([pool(many)[0].n, pool(many)[0].wr], [12, 0.5]);
console.log("ok");
