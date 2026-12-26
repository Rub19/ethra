const PAGES = ["accueil", "app", "tier-list", "champion", "duos", "pros", "meilleurs", "joueur", "esport", "patch", "multi", "objets", "nouveautes", "confidentialite", "cookies", "mentions-legales", "outils", "comparer", "ma-tier-list", "theorie", "strategie", "donnees", "profils", "faq"];
const HOST = /^(?=.{1,80}$)[a-z0-9-]+(\.[a-z0-9-]+)+$/;
const KEPT_DAYS = 760;
const SESSION = 8 * 3600;
const COOKIE = "__Host-kairo_admin";
const text = new TextEncoder();

const day = (t = Date.now()) => new Intl.DateTimeFormat("en-CA", { timeZone: "Europe/Paris" }).format(t);
const refuse = (erreur, status) => Response.json({ erreur }, { status, headers: { "cache-control": "no-store" } });
const same = (req) => req.headers.get("origin") === new URL(req.url).origin;
const ip = (req) => req.headers.get("cf-connecting-ip") || "";

let swept = "";
export function count(env, ctx, list) {
  if (!env.STATS || !list.length) return;
  const q = env.STATS.prepare("INSERT INTO compteurs (jour, type, nom, n) VALUES (?1, ?2, ?3, 1) ON CONFLICT (jour, type, nom) DO UPDATE SET n = n + 1");
  ctx.waitUntil(env.STATS.batch(list.map(([type, name]) => q.bind(day(), type, name))).catch((e) => console.log("compteurs", e.message)));
  if (swept === day()) return;
  swept = day();
  ctx.waitUntil(clean(env).catch((e) => console.log("nettoyage", e.message)));
}

export function seen(body, req) {
  if (body?.t === 1) return [["telechargement", "installeur"]];
  if (!PAGES.includes(body?.p)) return null;
  const out = [["page", body.p]];
  if (body.e === 1) {
    const from = typeof body.r === "string" ? body.r.toLowerCase().replace(/^www\./, "") : "";
    out.push(
      ["arrivee", "toutes"],
      ["pays", /^[A-Z]{2}$/.test(req.cf?.country || "") ? req.cf.country : "??"],
      ["appareil", /Mobi|Android/i.test(req.headers.get("user-agent") || "") ? "mobile" : "ordinateur"],
      ["origine", HOST.test(from) ? from : "directe"],
    );
  }
  return out;
}

async function view(req, env, ctx) {
  if (!same(req)) return refuse("Refusé", 403);
  if (req.headers.get("sec-gpc") === "1" || req.headers.get("dnt") === "1") return new Response(null, { status: 204 });
  if (env.LIMIT && !(await env.LIMIT.limit({ key: "vu:" + ip(req) })).success) return new Response(null, { status: 429 });
  const raw = await req.text();
  let body = null;
  try { body = raw.length < 300 ? JSON.parse(raw) : null; } catch {}
  const list = seen(body, req);
  if (!list) return refuse("Demande invalide", 400);
  count(env, ctx, list);
  return new Response(null, { status: 204 });
}

const hmac = (secret) => crypto.subtle.importKey("raw", text.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]);
const hex = (b) => [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, "0")).join("");
const bytes = (s) => new Uint8Array(s.match(/../g).map((x) => parseInt(x, 16)));
const ready = (env) => typeof env.ADMIN_KEY === "string" && env.ADMIN_KEY.length >= 16;

export async function ticket(env, now = Date.now()) {
  const end = Math.floor(now / 1000) + SESSION;
  return `${end}.${hex(await crypto.subtle.sign("HMAC", await hmac(env.ADMIN_KEY), text.encode("admin:" + end)))}`;
}

export async function valid(env, value, now = Date.now()) {
  const m = /^(\d{10})\.([0-9a-f]{64})$/.exec(value || "");
  if (!m || !ready(env) || +m[1] * 1000 < now) return false;
  return crypto.subtle.verify("HMAC", await hmac(env.ADMIN_KEY), bytes(m[2]), text.encode("admin:" + m[1]));
}

async function equal(env, given) {
  const key = await hmac(env.ADMIN_KEY);
  return crypto.subtle.verify("HMAC", key, await crypto.subtle.sign("HMAC", key, text.encode(given)), text.encode(env.ADMIN_KEY));
}

const cookie = (value, age) => `${COOKIE}=${value}; Path=/; Max-Age=${age}; HttpOnly; Secure; SameSite=Strict`;
const sent = (req) => (req.headers.get("cookie") || "").split(/;\s*/).find((c) => c.startsWith(COOKIE + "="))?.slice(COOKIE.length + 1);

async function releases() {
  const r = await fetch("https://api.github.com/repos/Rub19/kairo/releases?per_page=30", { headers: { "user-agent": "Kairo", accept: "application/vnd.github+json" }, cf: { cacheTtl: 600, cacheEverything: true }, signal: AbortSignal.timeout(8000) });
  if (!r.ok) throw new Error("github " + r.status);
  const sum = (v, f) => v.assets.filter(f).reduce((n, a) => n + a.download_count, 0);
  return (await r.json()).filter((v) => !v.draft).map((v) => ({ version: v.tag_name, date: v.published_at, installeurs: sum(v, (a) => a.name.endsWith(".exe")), verifications: sum(v, (a) => a.name === "latest.json") }));
}

async function numbers(req, env) {
  if (!env.STATS) return refuse("La base des compteurs n'est pas reliée.", 501);
  const span = Math.min(Math.max(parseInt(new URL(req.url).searchParams.get("jours")) || 30, 1), 365);
  const now = Date.now();
  const since = day(now - (span - 1) * 864e5), before = day(now - (2 * span - 1) * 864e5);
  const [days, top, old] = await env.STATS.batch([
    env.STATS.prepare("SELECT jour, type, SUM(n) AS n FROM compteurs WHERE jour >= ?1 AND type IN ('page', 'arrivee', 'telechargement') GROUP BY jour, type").bind(since),
    env.STATS.prepare("SELECT type, nom, SUM(n) AS n FROM compteurs WHERE jour >= ?1 GROUP BY type, nom ORDER BY n DESC").bind(since),
    env.STATS.prepare("SELECT type, SUM(n) AS n FROM compteurs WHERE jour >= ?1 AND jour < ?2 GROUP BY type").bind(before, since),
  ]);
  const list = Array.from({ length: span }, (_, i) => day(now - (span - 1 - i) * 864e5));
  return Response.json({ jours: list, parJour: days.results, noms: top.results, avant: old.results, versions: await releases().catch(() => null) }, { headers: { "cache-control": "no-store" } });
}

async function admin(req, env, path) {
  if (!ready(env)) return refuse("La clé d'admin n'est pas encore réglée sur le serveur.", 501);
  if (req.method === "POST") {
    if (!same(req)) return refuse("Refusé", 403);
    if (path === "sortir") return new Response(null, { status: 204, headers: { "set-cookie": cookie("", 0) } });
    if (path !== "entrer") return refuse("inconnu", 404);
    if (env.ADMIN_LIMIT && !(await env.ADMIN_LIMIT.limit({ key: ip(req) })).success) return refuse("Trop d'essais. Attends une minute.", 429);
    if (!(await equal(env, (await req.text()).slice(0, 200)))) return refuse("Clé incorrecte.", 401);
    return new Response(null, { status: 204, headers: { "set-cookie": cookie(await ticket(env), SESSION) } });
  }
  if (req.method !== "GET" || path !== "stats") return refuse("inconnu", 404);
  if (!(await valid(env, sent(req)))) return refuse("Connecte-toi.", 401);
  return numbers(req, env);
}

export function mesure(req, env, ctx) {
  const path = new URL(req.url).pathname;
  if (path === "/api/vu") return req.method === "POST" ? view(req, env, ctx) : refuse("inconnu", 404);
  if (path.startsWith("/api/admin/")) return admin(req, env, path.slice(11));
  return null;
}

export const clean = async (env) => env.STATS?.prepare("DELETE FROM compteurs WHERE jour < ?1").bind(day(Date.now() - KEPT_DAYS * 864e5)).run();
