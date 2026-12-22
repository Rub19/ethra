import assert from "node:assert";
import { parse } from "../worker.js";

const text = 'class A: data\nclass B: nom,liste,vide,oui\nclass C: x,y\n\nA(B("L\'\\"ami\\" (1), [2]",[C(1,-2.5),C(3)],null,true))';
assert.deepEqual(parse(text), { data: { nom: 'L\'"ami" (1), [2]', liste: [{ x: 1, y: -2.5 }, { x: 3, y: null }], vide: null, oui: true } });
assert.deepEqual(parse('{"a":[1]}'), { a: [1] });
assert.throws(() => parse("class A: b\n\nA([1,"));
console.log("ok");
