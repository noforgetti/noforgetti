// Licence server for Noforgetti, a Cloudflare Worker: supporter licences and the licence files of support packages.
//
// Stripe sells the supporter licence (Managed Payments, so Stripe handles VAT and invoices), sends the yearly
// invoices of the support packages, and tells this Worker through signed webhooks. The Worker turns each paid period into a licence file
// signed with an ECDSA P-256 key; the app checks the signature offline. Licences need no Stripe API key: everything
// arrives in the webhook payloads. Only ordering a package (order.js) uses one, restricted to customers, subscriptions
// and invoices.
//
// KV keys: session:<checkout session> -> subscription id, sub:<subscription> -> licence record,
//          info:<subscription> -> name from checkout,
//          cancelled:<subscription> -> "1" when a package was cancelled before it was paid, email:<address> -> subscription ids (support).

import { licenceMail, orderConfirm, orderForm, orderPlace, orderSend, remind } from "./order.js";

const ENC = new TextEncoder();
const GRACE_DAYS = 30; // The app keeps showing "licensed" this long after the paid period ends.
const FORGET_DAYS = 120; // An ended licence is deleted this long after it: the app asks for a renewed file until day 90.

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
  "/order": { method: "GET", limiter: "RL_PAGE", run: (c) => orderForm(c.url, c.env, c.request) },
  "/order/send": { method: "POST", limiter: "RL_ORDER", run: (c) => orderSend(c.request, c.env) },
  "/order/confirm": { method: "GET", limiter: "RL_LOOKUP", run: (c) => orderConfirm(c.url, c.env, c.request) },
  "/order/place": { method: "POST", limiter: "RL_ORDER", run: (c) => orderPlace(c.request, c.env) },
  "/buy": { method: "GET", limiter: "RL_PAGE", run: (c) => buy(c.request) },
  "/portal": { method: "GET", limiter: "RL_PAGE", run: (c) => portal(c.env) },
  "/support": { method: "GET", limiter: "RL_PAGE", run: (c) => support(c.env, c.request) },
  "/support/m3": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "m3") },
  "/support/m10": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "m10") },
  "/support/m15": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "m15") },
  "/support/o10": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "o10") },
  "/support/o20": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "o20") },
  "/support/o30": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "o30") },
  "/support/mx": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "mx") },
  "/support/ox": { method: "GET", limiter: "RL_PAGE", run: (c) => supportGo(c.env, c.url, "ox") },
  "/": { method: "GET", limiter: "RL_PAGE", run: () => redirect("https://noforgetti.com/#pricing") },
};

export default {
  async fetch(request, env) {
    return secure(await route(request, env));
  },
  async scheduled(event, env) {
    await remind(env);
    await forget(env);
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
  if (!h.has("content-security-policy")) h.set("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; form-action 'self' https://buy.stripe.com; base-uri 'none'; frame-ancestors 'none'");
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
export async function readCapped(request, max) {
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

// The one-time supporter licence: never expires (the app shows a thank-you and stops asking).
const SUPPORTER_END = 4102444800; // 2100-01-01

async function onCheckoutCompleted(session, env) {
  if (session.mode === "payment" && session.payment_status === "paid") return onSupporterPaid(session, env);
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

// A supporter licence is keyed like a subscription ("pay_" + session), so the licence page and download work the same.
async function onSupporterPaid(session, env) {
  const key = `pay_${session.id}`;
  const details = session.customer_details || {};
  if (await env.LICENSES.get(`sub:${key}`)) return; // Stripe may send the event twice
  await issue(env, { subscription: key, name: details.name || "", seats: 1, periodEnd: SUPPORTER_END, email: details.email || "", plan: "supporter" });
  await env.LICENSES.put(`session:${session.id}`, key);
}

async function onInvoicePaid(inv, env) {
  const sub = subscriptionOf(inv);
  if (!sub) return;
  const lines = (inv.lines && inv.lines.data) || [];
  const line = lines.find((l) => l.quantity) || {};
  // An offer may hold something paid once beside the package, and that line's period is over the same day.
  const end = Math.max(0, ...lines.map((l) => (l.period && l.period.end) || 0));
  if (!end) return;
  const known = await getJson(env, `sub:${sub}`);
  const name = (await env.LICENSES.get(`info:${sub}`)) || (known && known.name) || inv.customer_name || inv.customer_email || "";
  // The monthly supporter link sets subscription_data.metadata.plan; Stripe copies it onto every invoice.
  const meta = (inv.parent && inv.parent.subscription_details && inv.parent.subscription_details.metadata) || {};
  // Everything sold by invoice is a support package. One we set up by hand in Stripe, such as an accepted offer, carries no
  // metadata: the language then follows from the country, and the size, which nothing depends on, is a generous one.
  const pack = inv.collection_method === "send_invoice";
  const cancelled = pack && (known ? !!known.cancelled : (await env.LICENSES.get(`cancelled:${sub}`)) === "1");
  const german = ["DE", "AT", "CH"].includes(inv.customer_address && inv.customer_address.country);
  await issue(env, {
    ...(pack ? { package: true, cancelled, lang: meta.lang || (german ? "de" : "en") } : {}),
    plan: meta.plan === "supporter" ? "supporter" : (known && known.plan) || "professional",
    subscription: sub,
    name,
    seats: people(meta) || (pack ? 1000 : line.quantity) || 1,
    periodEnd: end,
    email: inv.customer_email || (known && known.email) || "",
  });
  if (pack && !known && inv.customer_email) {
    // A failed email must not make Stripe repeat the event: the licence is there, and we can send it by hand.
    await licenceMail(env, await getJson(env, `sub:${sub}`)).catch((e) => console.error("licence not emailed", e && e.message));
  }
}

async function onSubscriptionUpdated(s, env) {
  const rec = await getJson(env, `sub:${s.id}`);
  if (!rec) {
    // Cancelled before the first invoice was paid: there is no licence yet, but the reminder must know once there is one.
    if (s.collection_method === "send_invoice") await env.LICENSES.put(`cancelled:${s.id}`, s.cancel_at_period_end || s.cancel_at ? "1" : "0");
    return;
  }
  const item = (s.items && s.items.data || [])[0] || {};
  const seats = people(s.metadata) || item.quantity || rec.seats;
  const periodEnd = item.current_period_end || s.current_period_end || rec.periodEnd;
  const cancelled = !!(s.cancel_at_period_end || s.cancel_at);
  // The new period of a package counts once its invoice is paid, not when Stripe has written it.
  if (rec.package) await env.LICENSES.put(`sub:${s.id}`, JSON.stringify({ ...rec, cancelled }));
  else if (seats !== rec.seats || periodEnd !== rec.periodEnd) await issue(env, { ...rec, seats, periodEnd });
}

async function onSubscriptionDeleted(s, env) {
  const rec = await getJson(env, `sub:${s.id}`);
  if (rec) await env.LICENSES.put(`sub:${s.id}`, JSON.stringify({ ...rec, ended: true }));
}

// Runs every day. The privacy notice promises it: once a subscription is over and the app has stopped asking, its name,
// email address and licence file go. The invoices stay with Stripe for as long as tax law wants them.
export async function forget(env, now = Date.now() / 1000) {
  const gone = new Set();
  for (const name of await names(env, "sub:")) {
    const rec = await getJson(env, name);
    if (!rec || !rec.ended || now < rec.periodEnd + FORGET_DAYS * 86400) continue;
    const sub = name.slice("sub:".length);
    if (rec.email) {
      const key = `email:${rec.email.toLowerCase()}`;
      const rest = ((await getJson(env, key)) || []).filter((s) => s !== sub);
      if (rest.length) await env.LICENSES.put(key, JSON.stringify(rest));
      else await env.LICENSES.delete(key);
    }
    for (const key of [`id:${await licenceId(sub)}`, `info:${sub}`, `cancelled:${sub}`]) await env.LICENSES.delete(key);
    // Last, so that a failure on the way is made up for tomorrow.
    await env.LICENSES.delete(name);
    gone.add(sub);
  }
  if (!gone.size) return;
  for (const name of await names(env, "session:")) {
    if (gone.has(await env.LICENSES.get(name))) await env.LICENSES.delete(name);
  }
}

async function names(env, prefix) {
  const found = [];
  let cursor;
  do {
    const list = await env.LICENSES.list({ prefix, cursor });
    found.push(...list.keys.map((k) => k.name));
    cursor = list.list_complete ? undefined : list.cursor;
  } while (cursor);
  return found;
}

// A support package is one flat price (quantity 1) for a whole company; its size stands in the metadata.
function people(meta) {
  const n = Number(meta && meta.people);
  return Number.isInteger(n) && n > 0 ? n : 0;
}

function subscriptionOf(inv) {
  // API versions since 2025 moved the subscription under parent.subscription_details.
  return inv.subscription || (inv.parent && inv.parent.subscription_details && inv.parent.subscription_details.subscription) || null;
}

// ---------- licences ----------

async function issue(env, rec) {
  const { subscription, name, seats, periodEnd, email, plan = "professional" } = rec;
  const validUntil = new Date((periodEnd + GRACE_DAYS * 86400) * 1000).toISOString().slice(0, 10);
  const payload = {
    id: await licenceId(subscription),
    name,
    seats,
    plan,
    issued: new Date().toISOString().slice(0, 10),
    validUntil,
  };
  const file = await signLicence(payload, env.LICENSE_PRIVATE_KEY);
  await env.LICENSES.put(`sub:${subscription}`, JSON.stringify({ ...rec, plan, file }));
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
  // WebCrypto signs as IEEE P1363 (r || s), the raw format the app's p256 check expects.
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
      "content-disposition": 'attachment; filename="noforgetti.nflicense"',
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

// The website says which language its page has (?lang=de); without it the browser's counts.
export const langOf = (url, request) => ((url.searchParams.get("lang") || request.headers.get("accept-language") || "").toLowerCase().startsWith("de") ? "de" : "en");

async function licensePage(url, env, request) {
  const lang = langOf(url, request);
  const T = (en, deText) => (lang === "de" ? deText : en);
  const rec = await recordForSession(url, env);
  if (!rec) {
    // The webhook usually lands within seconds of the redirect; keep the page polling for a while.
    return page(
      T("Creating your licence", "Deine Lizenz wird erstellt"),
      `<p>${T("Thank you! Your licence is being created. This page refreshes by itself.", "Danke! Deine Lizenz wird gerade erstellt. Die Seite lädt sich von selbst neu.")}</p>
       <p class="small">${T("Still nothing after a minute? Write to", "Nach einer Minute immer noch nichts? Schreib an")} <a href="mailto:hello@noforgetti.com">hello@noforgetti.com</a>.</p>`,
      `<meta http-equiv="refresh" content="3">`,
      lang,
    );
  }
  const file = `/license/file?session_id=${encodeURIComponent(url.searchParams.get("session_id"))}`;
  if (rec.plan === "supporter") {
    return page(
      T("Thank you!", "Danke!"),
      `<p>${rec.periodEnd === SUPPORTER_END
        ? T("Thank you for supporting Noforgetti! Your supporter licence never runs out.", "Danke, dass du Noforgetti unterstützt! Deine Unterstützer-Lizenz läuft nie ab.")
        : T("Thank you for supporting Noforgetti every month! The app renews your supporter licence by itself; cancel any time in the", "Danke, dass du Noforgetti jeden Monat unterstützt! Die App verlängert deine Unterstützer-Lizenz von selbst; kündigen geht jederzeit im") + ` <a href="/portal">${T("customer portal", "Kundenportal")}</a>.`}</p>
       <p><a class="button" href="${file}">${T("Download supporter licence", "Unterstützer-Lizenz herunterladen")}</a></p>
       <p>${T("Double-click the file, or load it in Noforgetti under <b>Settings</b> → <b>Licence</b>. The app then says thank you and stops asking.", "Doppelklick auf die Datei, oder lade sie in Noforgetti unter <b>Einstellungen</b> → <b>Lizenz</b>. Die App sagt dann Danke und fragt nicht mehr.")}</p>
       <p class="small">${T("The invoice comes from Link by email. Noforgetti stays free and open source; the licence unlocks nothing.", "Die Rechnung kommt von Link per E-Mail. Noforgetti bleibt kostenlos und Open Source; die Lizenz schaltet nichts frei.")}</p>`,
      "",
      lang,
    );
  }
  const until = new Date(rec.periodEnd * 1000).toISOString().slice(0, 10);
  return page(
    T("Your Noforgetti licence", "Deine Noforgetti-Lizenz"),
    `<p>${T("Thank you for supporting Noforgetti!", "Danke, dass du Noforgetti unterstützt!")}</p>
     <dl><dt>${T("Licensed to", "Lizenziert für")}</dt><dd>${esc(rec.name || "–")}</dd>
     <dt>${T("People", "Personen")}</dt><dd>${rec.seats}</dd>
     <dt>${T("Paid until", "Bezahlt bis")}</dt><dd>${until}</dd></dl>
     <p><a class="button" href="${file}">${T("Download licence file", "Lizenzdatei herunterladen")}</a></p>
     <ol><li>${T("Open Noforgetti, then <b>Settings</b> → <b>Licence</b>.", "Öffne Noforgetti, dann <b>Einstellungen</b> → <b>Lizenz</b>.")}</li>
     <li>${T("Click <b>Load licence file</b> and pick the downloaded file.", "Klick auf <b>Lizenzdatei laden</b> und wähle die heruntergeladene Datei.")}</li>
     <li>${T("For several people: give everyone the same file, or let IT place it in", "Für mehrere Personen: gib allen dieselbe Datei, oder die IT legt sie nach")} <code>C:\\ProgramData\\Noforgetti\\license.json</code> (Mac: <code>/Library/Application Support/Noforgetti/license.json</code>).</li></ol>
     <p>${T("Renewals reach the app by themselves. Invoices and cancelling:", "Verlängerungen kommen von selbst in der App an. Rechnungen und Kündigung:")} <a href="/portal">${T("customer portal", "Kundenportal")}</a>.</p>
     <p class="small">${T("Keep this page or the file: it is your proof of licence.", "Bewahre diese Seite oder die Datei auf, sie ist dein Lizenznachweis.")}</p>`,
    "",
    lang,
  );
}

// Old links to the shop lead to the page with the prices of the support packages.
function buy(request) {
  return redirect(`https://noforgetti.com/${langOf(new URL(request.url), request) === "de" ? "de/firmen" : "business"}/#packages`);
}

// Supporting Noforgetti, open to everyone: monthly or once, three amounts or your own each. Each buys a
// supporter licence (Managed Payments sells digital goods, not donations). The app's buttons go straight to
// /support/<key>. SUPPORT_LINKS (wrangler.toml) maps each key to its Stripe payment link; "mx" is 1 € a month with an
// adjustable quantity (Stripe has no free amount for subscriptions), "ox" a price the buyer sets.
const MONTHLY = [["m3", "3 €"], ["m10", "10 €"], ["m15", "15 €"]];
const ONCE = [["o10", "10 €"], ["o20", "20 €"], ["o30", "30 €"]];

function supportLinks(env) {
  try {
    return JSON.parse(env.SUPPORT_LINKS || "{}");
  } catch {
    return {};
  }
}

function support(env, request) {
  const lang = langOf(new URL(request.url), request);
  const T = (en, deText) => (lang === "de" ? deText : en);
  const links = supportLinks(env);
  const own = T("Your amount", "Eigener Betrag");
  const chips = (list, ownKey) =>
    list.filter(([key]) => links[key]).map(([key, label]) => `<a class="amount" href="/support/${key}">${label}</a>`).join("") +
    (links[ownKey] ? `<a class="amount own" href="/support/${ownKey}">${own}</a>` : "");
  const monthly = chips(MONTHLY, "mx");
  const once = chips(ONCE, "ox");
  const choose = monthly || once
    ? `${monthly ? `<div class="box dark"><div class="box-head"><b>${T("Monthly", "Monatlich")}</b><span>${T("cancel any time", "jederzeit kündbar")}</span></div><div class="amounts">${monthly}</div></div>` : ""}
       ${once ? `<div class="box"><div class="box-head"><b>${T("Once", "Einmalig")}</b><span>${T("no subscription", "ohne Abo")}</span></div><div class="amounts">${once}</div></div>` : ""}`
    : `<div class="box"><p><b>${T("Supporting opens in a few days.", "Unterstützen geht in wenigen Tagen.")}</b> ${T("Until then, a star on", "Bis dahin hilft ein Stern auf")} <a href="https://github.com/noforgetti/noforgetti">GitHub</a> ${T("or a word to people Noforgetti would help goes a long way.", "oder ein Hinweis an Leute, denen Noforgetti nützt.")}</p></div>`;
  return page(
    T("Support Noforgetti", "Noforgetti unterstützen"),
    `<p class="lead">${T("I build Noforgetti on my own: no start-up, no investors, no corporation behind it. It stays free and open source, for everyone. If it saves you time, chip in.", "Ich baue Noforgetti allein: kein Start-up, keine Investoren, kein Konzern dahinter. Es bleibt kostenlos und Open Source, für alle. Wenn es dir Zeit spart, hilf mit.")}</p>
     ${choose}
     <p class="small">${T("For a company there are", "Für Firmen gibt es")} <a href="${T("https://noforgetti.com/business/#packages", "https://noforgetti.com/de/firmen/#packages")}">${T("support packages with help and an invoice", "Support-Pakete mit Hilfe und Rechnung")}</a>.</p>
     <div class="band"><h2>${T("What it pays for", "Wofür das Geld ist")}</h2>
     <ul class="costs"><li>${T("The licence server", "Der Lizenz-Server")}</li><li>${T("The code-signing certificate, so Windows stops warning", "Das Zertifikat, damit Windows nicht mehr warnt")}</li><li>${T("The Apple developer account for the Mac version", "Das Apple-Entwicklerkonto für die Mac-Version")}</li><li>${T("The tools I build and test with", "Die Werkzeuge, mit denen ich entwickle und teste")}</li></ul></div>
     <p class="small">${T("You get a supporter licence: the app says thank you and stops asking. It unlocks nothing, because nothing is locked. Card, Apple Pay, Google Pay and more; the invoice comes from Link, Stripe's checkout, by email. Monthly amounts are cancelled in the", "Du bekommst eine Unterstützer-Lizenz: Die App sagt Danke und fragt nicht mehr. Freigeschaltet wird nichts, weil nichts gesperrt ist. Karte, Apple Pay, Google Pay und mehr; die Rechnung kommt von Link, der Kasse von Stripe, per E-Mail. Monatliches kündigst du im")} <a href="/portal">${T("customer portal", "Kundenportal")}</a>. ${T("Thank you!", "Danke!")}</p>`,
    "",
    lang,
  );
}

function supportGo(env, url, key) {
  return redirect(supportLinks(env)[key] || new URL("/support", url).toString());
}

function portal(env) {
  return redirect(env.PORTAL_URL || "https://noforgetti.com/#pricing");
}

// The logo of the website (aubergine circle, lime bars), inline: the content security policy allows no images.
const LOGO = `<svg class="on-light" viewBox="0 0 512 512" aria-hidden="true"><path d="M256 16C440 16 496 72 496 256C496 440 440 496 256 496C72 496 16 440 16 256C16 72 72 16 256 16Z" fill="#362344"/><rect x="149" y="194" width="38" height="124" rx="19" fill="#D7F477"/><rect x="207" y="148" width="38" height="216" rx="19" fill="#D7F477"/><rect x="267" y="118" width="38" height="276" rx="19" fill="#D7F477"/><rect x="325" y="194" width="38" height="124" rx="19" fill="#D7F477"/></svg><svg class="on-dark" viewBox="0 0 512 512" aria-hidden="true"><rect x="8" y="8" width="496" height="496" rx="118" fill="#D7F477"/><rect x="149" y="194" width="38" height="124" rx="19" fill="#362344"/><rect x="207" y="148" width="38" height="216" rx="19" fill="#362344"/><rect x="267" y="118" width="38" height="276" rx="19" fill="#362344"/><rect x="325" y="194" width="38" height="124" rx="19" fill="#362344"/></svg>`;

// Every page looks like the website: its colours, its type, the logo with the name at the top.
export function page(title, body, head = "", lang = "en", status = 200) {
  const html = `<!doctype html><html lang="${lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex">${head}<title>${esc(title)} · Noforgetti</title>
<style>
:root{color-scheme:light dark;--bg:#F6F5EF;--card:#fff;--line:#E1DFD6;--ink:#1F1F1C;--ink2:#3D3D38;--mute:#6B6B65;--lime:#D7F477;--soft:#EEF8CB;--btn:#1F1F1C;--on:#FCFCF8;--shadow:0 1px 2px rgba(31,31,28,.05),0 18px 48px -20px rgba(31,31,28,.22)}
@media (prefers-color-scheme:dark){:root{--bg:#1C1C1B;--card:#292929;--line:#3a3a38;--ink:#F6F6F2;--ink2:#D9D9D3;--mute:#A3A39D;--soft:#393D25;--btn:#EAEBE5;--on:#1F1F1C;--shadow:0 1px 2px rgba(0,0,0,.3),0 18px 48px -20px rgba(0,0,0,.6)}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.6 "Segoe UI Variable Text","Segoe UI Variable",-apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;-webkit-font-smoothing:antialiased}
main{max-width:600px;margin:0 auto;padding:28px 20px 40px}
.brand{display:inline-flex;align-items:center;gap:10px;color:var(--ink);text-decoration:none;font-weight:650;font-size:17px;letter-spacing:-.01em}
.brand svg{width:30px;height:30px} .on-dark{display:none} @media (prefers-color-scheme:dark){.on-light{display:none} .on-dark{display:block}}
h1{font:650 clamp(1.8rem,5vw,2.4rem)/1.1 "Segoe UI Variable Display","Segoe UI Variable",-apple-system,"SF Pro Display","Segoe UI",system-ui,sans-serif;letter-spacing:-.03em;margin:1.4em 0 .5em}
h2{font-size:1rem;margin:1.8em 0 .5em}
p{margin:0 0 1em;color:var(--ink2)} .lead{font-size:1.1rem}
a{color:var(--ink);text-underline-offset:3px}
dl{display:grid;grid-template-columns:auto 1fr;gap:.3em 1em} dt{color:var(--mute)}
.button{display:inline-block;background:var(--btn);color:var(--on);padding:.75em 1.3em;border-radius:999px;text-decoration:none;font-weight:600}
button.button{border:0;font:inherit;font-weight:600;cursor:pointer}
.box{background:var(--card);border-radius:24px;padding:26px;margin:16px 0;box-shadow:var(--shadow)}
.box.dark{background:#292929;color:#F6F6F2;box-shadow:0 30px 60px -36px rgba(31,31,28,.55)}
@media (prefers-color-scheme:dark){.box.dark{box-shadow:inset 0 0 0 1.5px var(--lime)}}
.box-head{display:flex;justify-content:space-between;align-items:baseline;gap:1em;margin-bottom:16px}
.box-head b{font:650 1.5rem/1.1 "Segoe UI Variable Display","Segoe UI Variable",-apple-system,"Segoe UI",system-ui,sans-serif;letter-spacing:-.02em} .box-head span{color:var(--mute);font-size:.92rem} .dark .box-head span{color:#B9B9B2}
.amounts{display:grid;grid-template-columns:1fr 1fr 1fr 1.45fr;gap:10px} @media (max-width:540px){.amounts{grid-template-columns:1fr 1fr}}
.amount{display:flex;align-items:center;justify-content:center;min-height:56px;padding:8px 12px;border-radius:999px;background:var(--bg);color:var(--ink);text-decoration:none;font-weight:650;font-size:1.15rem;text-align:center;transition:background .15s,color .15s,transform .15s}
.amount:hover{background:var(--lime);color:#1F1F1C;transform:translateY(-1px)}
.dark .amount{background:var(--lime);color:#1F1F1C} .dark .amount:hover{background:#E6FA9F}
.amount.own{font-size:.95rem;font-weight:600;white-space:nowrap;padding:8px 22px;background:transparent;box-shadow:inset 0 0 0 1.5px var(--line);color:var(--ink2)}
.dark .amount.own{color:#F6F6F2;box-shadow:inset 0 0 0 1.5px #4A4A48} .amount.own:hover,.dark .amount.own:hover{background:var(--lime);color:#1F1F1C;box-shadow:none}
.band{background:var(--lime);color:#1F1F1C;border-radius:24px;padding:24px 26px;margin:26px 0 18px}
.band h2{margin:0 0 .7em;font:650 1.25rem/1.15 "Segoe UI Variable Display","Segoe UI Variable",-apple-system,"Segoe UI",system-ui,sans-serif;letter-spacing:-.02em}
.costs{list-style:none;padding:0;margin:0;display:grid;gap:8px} .costs li{padding-left:1.6em;position:relative;color:#1F1F1C} .costs li::before{content:"";position:absolute;left:.15em;top:.5em;width:.6em;height:.6em;border-radius:50%;background:#362344}
.small{font-size:.9rem;color:var(--mute)} code{font-size:.85em}
form{margin:1.4em 0} .check{display:flex;gap:.7em;align-items:flex-start;margin-bottom:1.1em;cursor:pointer} .check input{width:1.2em;height:1.2em;margin-top:.2em;flex:none}
.order{display:grid;gap:16px} .order label{display:grid;gap:5px;font-weight:600} .order .check{display:flex;font-weight:400;margin:4px 0} .order small{font-weight:400;color:var(--mute);font-size:.86rem}
.order input:not([type=radio]):not([type=checkbox]),.order select{width:100%;min-height:48px;padding:10px 14px;font:inherit;font-weight:400;color:var(--ink);background:var(--card);border:1.5px solid var(--line);border-radius:14px}
.order input:focus-visible,.order select:focus-visible{outline:3px solid var(--lime);outline-offset:1px;border-color:var(--ink)}
.order select{appearance:none;padding-right:44px;background-image:linear-gradient(45deg,transparent 50%,currentColor 50%),linear-gradient(-45deg,transparent 50%,currentColor 50%);background-size:7px 7px;background-position:right 23px center,right 17px center;background-repeat:no-repeat}
.order fieldset{border:0;padding:0;margin:0;display:grid;gap:10px} .order legend{font-weight:600;padding:0;margin-bottom:8px}
.order .pack{display:flex;align-items:center;gap:14px;padding:14px 18px;background:var(--card);border:1.5px solid var(--line);border-radius:18px;cursor:pointer} .pack span{display:grid;flex:1} .pack input{width:1.2em;height:1.2em;accent-color:var(--ink)} .pack:has(:checked){border-color:var(--ink);box-shadow:inset 0 0 0 1px var(--ink)}
.two{display:grid;grid-template-columns:1fr 2fr;gap:12px} .order .button{justify-self:start}
.error{background:#FBE3DF;color:#7A1C10;border-radius:14px;padding:14px 18px;font-weight:600}
footer{margin-top:3em;padding-top:1em;border-top:1px solid var(--line);font-size:.85rem;color:var(--mute)} footer a{margin-right:1.2em;color:var(--mute)}
</style></head><body><main><a class="brand" href="https://noforgetti.com/${lang === "de" ? "de/" : ""}">${LOGO}Noforgetti</a><h1>${esc(title)}</h1>${body}
<footer>${lang === "de" ? "" : `<a href="https://noforgetti.com/#imprint">Legal notice</a><a href="https://noforgetti.com/#privacy">Privacy</a>`}<a href="https://noforgetti.com/de/#imprint">Impressum</a><a href="https://noforgetti.com/de/#privacy">Datenschutz</a></footer></main></body></html>`;
  return new Response(html, { status, headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" } });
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

export function b64url(bytes) {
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

export function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}
