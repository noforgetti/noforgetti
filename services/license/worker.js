// Licence server for Noforgetti's business licence, a Cloudflare Worker.
//
// Stripe sells the annual subscription (Managed Payments, so Stripe handles VAT and invoices) and
// tells this Worker through signed webhooks. The Worker turns each paid period into a licence file
// signed with an ECDSA P-256 key; the app checks the signature offline. The Worker holds no Stripe
// API key: everything it needs arrives in the webhook payloads.
//
// KV keys: session:<checkout session> -> subscription id, sub:<subscription> -> licence record,
//          info:<subscription> -> name from checkout, email:<address> -> subscription ids (support).

const ENC = new TextEncoder();
const GRACE_DAYS = 30; // The app keeps showing "licensed" this long after the paid period ends.

const MAX_URL = 2000; // no real request here has a longer address
const MAX_WEBHOOK = 256 * 1024; // Stripe events are a few KB; anything bigger is not Stripe

// Every route: its method, and which rate limiter of wrangler.toml guards it (null: none, see the note at the webhook).
// The limits count per client IP and per Cloudflare location (the binding's own rule), and only hold when the
// binding exists, so tests and `wrangler dev` run without them.
const ROUTES = {
  "/stripe/webhook": { method: "POST", limiter: null, run: (c) => webhook(c.request, c.env) },
  "/license": { method: "GET", limiter: "RL_PAGE", run: (c) => licensePage(c.url, c.env, c.request) },
  "/license/file": { method: "GET", limiter: "RL_LOOKUP", run: (c) => licenseFile(c.url, c.env) },
  "/license/latest": { method: "GET", limiter: "RL_LOOKUP", run: (c) => latest(c.url, c.env) },
  "/buy": { method: "GET", limiter: "RL_PAGE", run: (c) => buy(c.env, c.request) },
  "/buy/go": { method: "GET", limiter: "RL_PAGE", run: (c) => buyGo(c.env, c.url) },
  "/portal": { method: "GET", limiter: "RL_PAGE", run: (c) => portal(c.env) },
  "/": { method: "GET", limiter: "RL_PAGE", run: () => redirect("https://noforgetti.com/#pricing") },
};

export default {
  async fetch(request, env) {
    return secure(await route(request, env));
  },
};

async function route(request, env) {
  const url = new URL(request.url);
  if (request.url.length > MAX_URL) return text("URI too long", 414);
  const r = Object.hasOwn(ROUTES, url.pathname) ? ROUTES[url.pathname] : null;
  if (!r) return text("Not found", 404);
  const head = request.method === "HEAD" && r.method === "GET";
  if (request.method !== r.method && !head) return text("Method not allowed", 405, { allow: r.method === "GET" ? "GET, HEAD" : r.method });
  if (r.limiter && !(await allowed(env, r.limiter, request))) return text("Too many requests. Please try again in a minute.", 429, { "retry-after": "60" });
  try {
    const res = await r.run({ request, url, env });
    return head ? new Response(null, res) : res;
  } catch (e) {
    console.error(e && e.stack ? e.stack : e);
    return text("Something went wrong. Please write to hello@noforgetti.com.", 500);
  }
}

// A broken or missing limiter must never lock paying customers out: fail open.
async function allowed(env, name, request) {
  const limiter = env[name];
  if (!limiter) return true;
  try {
    const ip = request.headers.get("cf-connecting-ip") || "unknown";
    return (await limiter.limit({ key: `${name}:${ip}` })).success;
  } catch (e) {
    console.error("rate limiter failed", e && e.message);
    return true;
  }
}

// The same headers on every answer. The CSP lets the pages use their own inline style and nothing else; the
// buy form may only lead to the shop (Chrome checks form-action along redirects, so the Stripe host is named).
function secure(res) {
  const out = new Response(res.body, res);
  const h = out.headers;
  if (!h.has("cache-control")) h.set("cache-control", "no-store");
  h.set("x-content-type-options", "nosniff");
  h.set("referrer-policy", "no-referrer"); // the licence page carries the checkout session in its address
  h.set("x-frame-options", "DENY");
  h.set("x-robots-tag", "noindex");
  h.set("strict-transport-security", "max-age=31536000");
  h.set("permissions-policy", "camera=(), microphone=(), geolocation=(), payment=()");
  h.set("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; form-action 'self' https://buy.stripe.com; base-uri 'none'; frame-ancestors 'none'");
  return out;
}

function text(body, status, headers = {}) {
  return new Response(body, { status, headers: { "content-type": "text/plain; charset=utf-8", ...headers } });
}

// Response.redirect() gives immutable headers, which `secure` could not extend.
function redirect(location) {
  return new Response(null, { status: 302, headers: { location } });
}

// ---------- Stripe webhook ----------

// No rate limit here on purpose: the signature is one HMAC, and a limit could drop a genuine burst of events
// (many renewals on one day) that Stripe would then retry for days. Size and type are checked before any work.
async function webhook(request, env) {
  if (!/^application\/json\b/i.test(request.headers.get("content-type") || "")) return text("Unsupported media type", 415);
  const body = await readCapped(request, MAX_WEBHOOK);
  if (body === null) return text("Payload too large", 413);
  const ok = await verifyStripeSignature(body, request.headers.get("stripe-signature"), env.STRIPE_WEBHOOK_SECRET);
  if (!ok) return text("Bad signature", 400);
  let event;
  try {
    event = JSON.parse(body);
  } catch {
    return text("Bad request", 400);
  }
  const o = event && event.data && event.data.object;
  if (!o || typeof event.type !== "string") return text("Bad request", 400);
  switch (event.type) {
    case "checkout.session.completed":
      await onCheckoutCompleted(o, env);
      break;
    case "invoice.paid":
      await onInvoicePaid(o, env);
      break;
    case "customer.subscription.updated":
      await onSubscriptionUpdated(o, env);
      break;
    case "customer.subscription.deleted":
      await onSubscriptionDeleted(o, env);
      break;
  }
  return text("ok", 200);
}

// The body as text, or null when it is longer than `max` bytes (also when no Content-Length announces it).
async function readCapped(request, max) {
  if (Number(request.headers.get("content-length") || 0) > max) return null;
  if (!request.body) return "";
  const reader = request.body.getReader();
  const chunks = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > max) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
  return new TextDecoder().decode(await new Blob(chunks).arrayBuffer());
}

export async function verifyStripeSignature(body, header, secret, now = Date.now()) {
  if (!header || !secret || header.length > 1000) return false;
  let t = null;
  const v1 = [];
  for (const kv of header.split(",")) {
    const [k, v] = kv.split("=");
    if (k === "t") t = v;
    if (k === "v1") v1.push(v);
  }
  if (!t || v1.length === 0) return false;
  if (Math.abs(now / 1000 - Number(t)) > 300) return false; // replay window from Stripe's docs
  const key = await crypto.subtle.importKey("raw", ENC.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const mac = hex(new Uint8Array(await crypto.subtle.sign("HMAC", key, ENC.encode(`${t}.${body}`))));
  return v1.some((s) => timingSafeEqual(s, mac));
}

async function onCheckoutCompleted(session, env) {
  if (session.mode !== "subscription" || !session.subscription) return;
  const sub = session.subscription;
  const company = (session.custom_fields || []).find((f) => f.key === "company");
  const details = session.customer_details || {};
  const name = (company && company.text && company.text.value) || details.business_name || details.name || "";
  await env.LICENSES.put(`session:${session.id}`, sub);
  if (name) await env.LICENSES.put(`info:${sub}`, name);
  // invoice.paid may have come first and used the card holder's name: reissue with the company name.
  const rec = await getJson(env, `sub:${sub}`);
  if (rec && name && rec.name !== name) await issue(env, { ...rec, name });
}

async function onInvoicePaid(inv, env) {
  const sub = subscriptionOf(inv);
  if (!sub) return;
  const line = (inv.lines && inv.lines.data || []).find((l) => l.quantity) || {};
  const end = line.period && line.period.end;
  if (!end) return;
  const known = await getJson(env, `sub:${sub}`);
  const name = (await env.LICENSES.get(`info:${sub}`)) || (known && known.name) || inv.customer_name || inv.customer_email || "";
  await issue(env, {
    subscription: sub,
    name,
    seats: line.quantity || 1,
    periodEnd: end,
    email: inv.customer_email || (known && known.email) || "",
  });
}

async function onSubscriptionUpdated(s, env) {
  const rec = await getJson(env, `sub:${s.id}`);
  if (!rec) return;
  const item = (s.items && s.items.data || [])[0] || {};
  const seats = item.quantity || rec.seats;
  const periodEnd = item.current_period_end || s.current_period_end || rec.periodEnd;
  if (seats !== rec.seats || periodEnd !== rec.periodEnd) await issue(env, { ...rec, seats, periodEnd });
}

async function onSubscriptionDeleted(s, env) {
  const rec = await getJson(env, `sub:${s.id}`);
  if (rec) await env.LICENSES.put(`sub:${s.id}`, JSON.stringify({ ...rec, ended: true }));
}

function subscriptionOf(inv) {
  // API versions since 2025 moved the subscription under parent.subscription_details.
  return inv.subscription || (inv.parent && inv.parent.subscription_details && inv.parent.subscription_details.subscription) || null;
}

// ---------- licences ----------

async function issue(env, { subscription, name, seats, periodEnd, email }) {
  const validUntil = new Date((periodEnd + GRACE_DAYS * 86400) * 1000).toISOString().slice(0, 10);
  const payload = {
    id: await licenceId(subscription),
    name,
    seats,
    plan: "professional",
    issued: new Date().toISOString().slice(0, 10),
    validUntil,
  };
  const file = await signLicence(payload, env.LICENSE_PRIVATE_KEY);
  await env.LICENSES.put(`sub:${subscription}`, JSON.stringify({ subscription, name, seats, periodEnd, email, file }));
  await env.LICENSES.put(`id:${payload.id}`, subscription);
  if (email) {
    const list = new Set(JSON.parse((await env.LICENSES.get(`email:${email.toLowerCase()}`)) || "[]"));
    list.add(subscription);
    await env.LICENSES.put(`email:${email.toLowerCase()}`, JSON.stringify([...list]));
  }
  return file;
}

export async function signLicence(payload, pem) {
  const license = b64url(ENC.encode(JSON.stringify(payload)));
  const key = await crypto.subtle.importKey("pkcs8", pemToDer(pem), { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
  // WebCrypto signs as IEEE P1363 (r || s), the same format .NET's ECDsa.VerifyData expects by default.
  const sig = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, key, ENC.encode(license));
  return JSON.stringify({ format: "noforgetti-license/1", license, signature: b64url(new Uint8Array(sig)) }, null, 2) + "\n";
}

async function licenceId(subscription) {
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", ENC.encode(subscription)));
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  let s = "";
  for (let i = 0; i < 10; i++) s += alphabet[h[i] % alphabet.length];
  return `NF-${s.slice(0, 5)}-${s.slice(5)}`;
}

async function recordForSession(url, env) {
  const id = url.searchParams.get("session_id") || "";
  if (!/^cs_[A-Za-z0-9_]+$/.test(id)) return null;
  const sub = await env.LICENSES.get(`session:${id}`);
  return sub ? getJson(env, `sub:${sub}`) : null;
}

async function licenseFile(url, env) {
  const rec = await recordForSession(url, env);
  if (!rec) return text("Not ready yet", 404);
  return new Response(rec.file, {
    headers: {
      "content-type": "application/json; charset=utf-8",
      "content-disposition": 'attachment; filename="noforgetti-license.json"',
      "cache-control": "no-store",
    },
  });
}

// The app asks for the newest file shortly before its licence runs out, sending only the licence ID
// (which is in the file anyway). A renewal thus reaches every PC without anyone acting; a seat change shows with the next renewal, or at once when the file is downloaded again.
async function latest(url, env) {
  const id = url.searchParams.get("id") || "";
  const sub = /^NF-[A-Z2-9]{5}-[A-Z2-9]{5}$/.test(id) ? await env.LICENSES.get(`id:${id}`) : null;
  const rec = sub ? await getJson(env, `sub:${sub}`) : null;
  if (!rec) return text("Not found", 404);
  return new Response(rec.file, { headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" } });
}

// ---------- pages ----------

async function licensePage(url, env, request) {
  const de = (request.headers.get("accept-language") || "").toLowerCase().startsWith("de");
  const T = (en, deText) => (de ? deText : en);
  const rec = await recordForSession(url, env);
  if (!rec) {
    // The webhook usually lands within seconds of the redirect; keep the page polling for a while.
    return page(
      T("Creating your licence", "Deine Lizenz wird erstellt"),
      `<p>${T("Thank you! Your licence is being created. This page refreshes by itself.", "Danke! Deine Lizenz wird gerade erstellt. Die Seite lädt sich von selbst neu.")}</p>
       <p class="small">${T("Still nothing after a minute? Write to", "Nach einer Minute immer noch nichts? Schreib an")} <a href="mailto:hello@noforgetti.com">hello@noforgetti.com</a>.</p>`,
      `<meta http-equiv="refresh" content="3">`,
    );
  }
  const file = `/license/file?session_id=${encodeURIComponent(url.searchParams.get("session_id"))}`;
  const until = new Date(rec.periodEnd * 1000).toISOString().slice(0, 10);
  return page(
    T("Your Noforgetti licence", "Deine Noforgetti-Lizenz"),
    `<p>${T("Thank you for supporting Noforgetti!", "Danke, dass du Noforgetti unterstützt!")}</p>
     <dl><dt>${T("Licensed to", "Lizenziert für")}</dt><dd>${esc(rec.name || "–")}</dd>
     <dt>${T("Seats", "Plätze")}</dt><dd>${rec.seats}</dd>
     <dt>${T("Paid until", "Bezahlt bis")}</dt><dd>${until}</dd></dl>
     <p><a class="button" href="${file}">${T("Download licence file", "Lizenzdatei herunterladen")}</a></p>
     <ol><li>${T("Open Noforgetti, then <b>General</b> → <b>Licence</b>.", "Öffne Noforgetti, dann <b>Allgemein</b> → <b>Lizenz</b>.")}</li>
     <li>${T("Click <b>Load licence file</b> and pick the downloaded file.", "Klick auf <b>Lizenzdatei laden</b> und wähle die heruntergeladene Datei.")}</li>
     <li>${T("For several seats: give the same file to each person, or let IT place it in", "Für mehrere Plätze: gib allen dieselbe Datei, oder die IT legt sie nach")} <code>C:\\ProgramData\\Noforgetti\\license.json</code>.</li></ol>
     <p>${T("Renewals reach the app by themselves. Seats, invoices and cancelling:", "Verlängerungen kommen von selbst in der App an. Plätze, Rechnungen und Kündigung:")} <a href="/portal">${T("customer portal", "Kundenportal")}</a>.</p>
     <p class="small">${T("Keep this page or the file: it is your proof of licence.", "Bewahre diese Seite oder die Datei auf, sie ist dein Lizenznachweis.")}</p>`,
  );
}

// The business licence is sold to businesses only (§ 14 BGB), so the checkout comes after a plain notice and a
// checkbox that is not ticked in advance; Stripe's checkout cannot show its own text with Managed Payments.
// Stripe's Managed Payments terms (3.2) want price, period, automatic renewal and how to cancel stated before the purchase.
function buy(env, request) {
  const de = (request.headers.get("accept-language") || "").toLowerCase().startsWith("de");
  const T = (en, deText) => (de ? deText : en);
  if (env.BUY_URL) {
    return page(
      T("Buy Noforgetti Business", "Noforgetti Business kaufen"),
      `<p>${T("39 € per person and year, plus VAT where it applies. One licence file for the whole team; seats can be changed any time.",
              "39 € pro Person und Jahr, zuzüglich Umsatzsteuer, wo sie anfällt. Eine Lizenzdatei fürs ganze Team, Plätze jederzeit änderbar.")}</p>
       <p>${T("The subscription renews every year at the same price until you cancel. Cancel any time in the customer portal; it then ends with the paid year.",
              "Das Abo verlängert sich jedes Jahr zum selben Preis, bis du kündigst. Kündigen geht jederzeit im Kundenportal, es endet dann mit dem bezahlten Jahr.")}</p>
       <p>${T("The business licence is for organisations with 250 or more people, organisations that hand Noforgetti out to their people, and the self-employed. For yourself, privately or at work in an organisation with fewer than 250 people, you need no licence.",
              "Die Business-Lizenz ist für Organisationen ab 250 Personen, für Organisationen, die Noforgetti an ihre Leute verteilen, und für Selbstständige. Für dich selbst, privat oder im Job in einer Organisation mit weniger als 250 Personen, brauchst du keine Lizenz.")}</p>
       <form action="/buy/go" method="get">
         <label class="check"><input type="checkbox" name="business" value="yes" required>
           <span>${T("I am buying as a business or for my self-employed work (§ 14 BGB), not as a consumer.",
                     "Ich kaufe als Unternehmen oder für meine selbstständige Tätigkeit (§ 14 BGB), nicht als Verbraucher.")}</span></label>
         <button class="button" type="submit">${T("Continue to checkout", "Weiter zur Kasse")}</button>
       </form>
       <p class="small">${T("Terms:", "Bedingungen:")} <a href="https://github.com/noforgetti/noforgetti/blob/main/COMMERCIAL-LICENSE.md">${T("business licence", "Business-Lizenz")}</a>.
       ${T("The checkout is Link's, Stripe's checkout, which takes the payment and handles VAT and invoices; the licence is granted by us.", "Die Kasse ist die von Link, der Kasse von Stripe, die die Zahlung annimmt und Umsatzsteuer und Rechnung übernimmt; die Lizenz erteilen wir.")}
       ${T("Questions about buying for a company:", "Fragen zum Kauf für eine Firma:")} <a href="mailto:hello@noforgetti.com">hello@noforgetti.com</a>.</p>`,
    );
  }
  return page(
    de ? "Bald erhältlich" : "Coming soon",
    de
      ? "<p>Die Business-Lizenz ist in wenigen Tagen erhältlich. Bis dahin darfst du Noforgetti auch geschäftlich kostenlos nutzen.</p>"
      : "<p>The business licence goes on sale in a few days. Until then you may use Noforgetti in your business for free.</p>",
  );
}

function buyGo(env, url) {
  if (env.BUY_URL && url.searchParams.get("business") === "yes") return redirect(env.BUY_URL);
  return redirect(new URL("/buy", url).toString());
}

function portal(env) {
  return redirect(env.PORTAL_URL || "https://noforgetti.com/#pricing");
}

function page(title, body, head = "") {
  const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex">${head}<title>${esc(title)} · Noforgetti</title>
<style>
:root{color-scheme:light dark;--a:#362344;--l:#D7F477;--v:#6A428D}
body{font:16px/1.55 system-ui,-apple-system,"Segoe UI",sans-serif;margin:0;background:#faf8fc;color:#1c1424}
@media (prefers-color-scheme:dark){body{background:#17111c;color:#eee7f3} a{color:var(--l)!important} .button{background:var(--l)!important;color:var(--a)!important}}
main{max-width:560px;margin:8vh auto;padding:0 20px}
h1{font-size:1.6rem;margin:.2em 0 .6em} .mark{display:inline-block;width:14px;height:14px;border-radius:50%;background:var(--l);box-shadow:0 0 0 5px var(--a);margin-right:12px}
dl{display:grid;grid-template-columns:auto 1fr;gap:.3em 1em} dt{opacity:.7}
.button{display:inline-block;background:var(--a);color:#fff;padding:.7em 1.2em;border-radius:10px;text-decoration:none;font-weight:600}
.small{font-size:.9rem;opacity:.75} a{color:var(--v)} code{font-size:.85em}
form{margin:1.4em 0} .check{display:flex;gap:.7em;align-items:flex-start;margin-bottom:1.1em;cursor:pointer} .check input{width:1.2em;height:1.2em;margin-top:.2em;flex:none}
button.button{border:0;font:inherit;font-weight:600;cursor:pointer}
footer{margin-top:3em;padding-top:1em;border-top:1px solid #8884;font-size:.85rem;opacity:.8}footer a{margin-right:1.2em}
</style></head><body><main><h1><span class="mark"></span>${esc(title)}</h1>${body}
<footer><a href="https://noforgetti.com/#imprint">Legal notice</a><a href="https://noforgetti.com/#privacy">Privacy</a><a href="https://noforgetti.com/de/#imprint">Impressum</a><a href="https://noforgetti.com/de/#privacy">Datenschutz</a></footer></main></body></html>`;
  return new Response(html, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" } });
}

// ---------- helpers ----------

async function getJson(env, key) {
  const v = await env.LICENSES.get(key);
  return v ? JSON.parse(v) : null;
}

function pemToDer(pem) {
  const b64 = pem.replace(/-----[^-]+-----/g, "").replace(/\s+/g, "");
  return Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
}

function b64url(bytes) {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function hex(bytes) {
  return [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function timingSafeEqual(a, b) {
  if (a.length !== b.length) return false;
  let r = 0;
  for (let i = 0; i < a.length; i++) r |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return r === 0;
}

function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}
