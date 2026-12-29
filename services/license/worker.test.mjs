// node --test services/license: drives the Worker with signed fake Stripe events, no network.
import { test } from "node:test";
import assert from "node:assert/strict";
import worker, { forget, verifyStripeSignature } from "./worker.js";

const ENC = new TextEncoder();
const SECRET = "whsec_test_secret";

async function keypair() {
  const k = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]);
  const der = new Uint8Array(await crypto.subtle.exportKey("pkcs8", k.privateKey));
  // A throwaway key made for this test run; the label is built so no key-shaped text sits in the repo.
  const label = ["PRIVATE", "KEY"].join(" ");
  const pem = `-----BEGIN ${label}-----\n${Buffer.from(der).toString("base64")}\n-----END ${label}-----\n`;
  return { pem, publicKey: k.publicKey };
}

function kv() {
  const m = new Map();
  return {
    get: async (k) => m.get(k) ?? null,
    put: async (k, v) => void m.set(k, v),
    delete: async (k) => void m.delete(k),
    list: async ({ prefix }) => ({ keys: [...m.keys()].filter((k) => k.startsWith(prefix)).map((name) => ({ name })), list_complete: true }),
    map: m,
  };
}

async function sign(body, t = Math.floor(Date.now() / 1000), secret = SECRET) {
  const key = await crypto.subtle.importKey("raw", ENC.encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const mac = Buffer.from(await crypto.subtle.sign("HMAC", key, ENC.encode(`${t}.${body}`))).toString("hex");
  return `t=${t},v1=${mac}`;
}

async function send(env, type, object, opts = {}) {
  const body = JSON.stringify({ id: "evt_1", type, data: { object } });
  const req = new Request("https://license.noforgetti.com/stripe/webhook", {
    method: "POST",
    body,
    headers: { "stripe-signature": opts.header ?? (await sign(body)), "content-type": "application/json; charset=utf-8" },
  });
  return worker.fetch(req, env);
}

const get = (env, path, lang = "en") =>
  worker.fetch(new Request(`https://license.noforgetti.com${path}`, { headers: { "accept-language": lang } }), env);

async function verifyFile(text, publicKey) {
  const f = JSON.parse(text);
  const sig = Buffer.from(f.signature, "base64url");
  const ok = await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, publicKey, sig, ENC.encode(f.license));
  return { ok, payload: JSON.parse(Buffer.from(f.license, "base64url").toString("utf8")) };
}

const periodEnd = Math.floor(Date.UTC(2027, 11, 18) / 1000);
const invoice = {
  id: "in_1",
  customer_email: "Anna@Example.com",
  customer_name: "Anna Card",
  parent: { subscription_details: { subscription: "sub_123" } },
  lines: { data: [{ quantity: 3, period: { start: periodEnd - 31536000, end: periodEnd } }] },
};
const session = {
  id: "cs_live_abc",
  mode: "subscription",
  subscription: "sub_123",
  customer_details: { name: "Anna Card" },
  custom_fields: [{ key: "company", text: { value: "Kanzlei Müller" } }],
};

test("rejects a webhook with a wrong or old signature", async () => {
  const { pem } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
  const body = JSON.stringify({ type: "invoice.paid", data: { object: invoice } });
  assert.equal((await send(env, "invoice.paid", invoice, { header: await sign(body, undefined, "whsec_other") })).status, 400);
  assert.equal(await verifyStripeSignature(body, await sign(body, Math.floor(Date.now() / 1000) - 3600), SECRET), false);
  assert.equal(env.LICENSES.map.size, 0);
});

test("a paid checkout yields a signed licence with the company name, in either event order", async () => {
  for (const order of [["checkout", "invoice"], ["invoice", "checkout"]]) {
    const { pem, publicKey } = await keypair();
    const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
    for (const step of order) {
      const r = step === "checkout" ? await send(env, "checkout.session.completed", session) : await send(env, "invoice.paid", invoice);
      assert.equal(r.status, 200);
    }
    const file = await get(env, "/license/file?session_id=cs_live_abc");
    assert.equal(file.status, 200);
    assert.match(file.headers.get("content-disposition"), /noforgetti\.nflicense/);
    const { ok, payload } = await verifyFile(await file.text(), publicKey);
    assert.ok(ok, "signature verifies");
    assert.equal(payload.name, "Kanzlei Müller", `order ${order}`);
    assert.equal(payload.seats, 3);
    assert.equal(payload.validUntil, "2028-01-17"); // period end + 30 days
    assert.match(payload.id, /^NF-[A-Z2-9]{5}-[A-Z2-9]{5}$/);
    assert.deepEqual(JSON.parse(env.LICENSES.map.get("email:anna@example.com")), ["sub_123"]);
  }
});

test("renewal and seat changes reissue the licence; cancelling keeps it until it runs out", async () => {
  const { pem, publicKey } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
  await send(env, "checkout.session.completed", session);
  await send(env, "invoice.paid", invoice);
  const next = periodEnd + 31536000;
  await send(env, "invoice.paid", { ...invoice, lines: { data: [{ quantity: 3, period: { end: next } }] } });
  await send(env, "customer.subscription.updated", { id: "sub_123", items: { data: [{ quantity: 5, current_period_end: next }] } });
  let { payload } = await verifyFile(await (await get(env, "/license/file?session_id=cs_live_abc")).text(), publicKey);
  assert.equal(payload.seats, 5);
  assert.equal(payload.validUntil, "2029-01-16");
  // The app fetches the same, newest file by its licence ID; unknown or odd IDs get nothing.
  const latest = await get(env, `/license/latest?id=${payload.id}`);
  assert.equal(latest.status, 200);
  assert.equal((await verifyFile(await latest.text(), publicKey)).payload.seats, 5);
  assert.equal((await get(env, "/license/latest?id=NF-AAAAA-AAAAA")).status, 404);
  assert.equal((await get(env, "/license/latest?id=../sub_123")).status, 404);
  await send(env, "customer.subscription.deleted", { id: "sub_123" });
  assert.equal(JSON.parse(env.LICENSES.map.get("sub:sub_123")).ended, true);
  ({ payload } = await verifyFile(await (await get(env, "/license/file?session_id=cs_live_abc")).text(), publicKey));
  assert.equal(payload.seats, 5);
});

test("a one-time payment issues a supporter licence that never runs out", async () => {
  const { pem, publicKey } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
  const paid = { id: "cs_live_sup", mode: "payment", payment_status: "paid", customer_details: { name: "Mia Schulz", email: "mia@example.com" } };
  // Not paid yet (e.g. a delayed method): nothing.
  await send(env, "checkout.session.completed", { ...paid, payment_status: "unpaid" });
  assert.equal((await get(env, "/license/file?session_id=cs_live_sup")).status, 404);
  await send(env, "checkout.session.completed", paid);
  await send(env, "checkout.session.completed", paid); // Stripe may repeat it
  const { payload } = await verifyFile(await (await get(env, "/license/file?session_id=cs_live_sup")).text(), publicKey);
  assert.equal(payload.plan, "supporter");
  assert.equal(payload.name, "Mia Schulz");
  assert.equal(payload.validUntil, "2100-01-31");
  const html = await (await get(env, "/license?session_id=cs_live_sup", "de-DE")).text();
  assert.match(html, /Unterstützer-Lizenz herunterladen/);
});

test("a monthly supporter subscription issues a supporter licence that renews", async () => {
  const { pem, publicKey } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
  const monthly = { id: "cs_live_mon", mode: "subscription", subscription: "sub_mon", customer_details: { name: "Jonas" } };
  const paid = { ...invoice, id: "in_m", parent: { subscription_details: { subscription: "sub_mon", metadata: { plan: "supporter" } } },
    lines: { data: [{ quantity: 1, period: { end: periodEnd } }] } };
  await send(env, "checkout.session.completed", monthly);
  await send(env, "invoice.paid", paid);
  let { payload } = await verifyFile(await (await get(env, "/license/file?session_id=cs_live_mon")).text(), publicKey);
  assert.equal(payload.plan, "supporter");
  // The next month keeps the plan, even if an invoice came without the metadata.
  const next = periodEnd + 2592000;
  await send(env, "invoice.paid", { ...paid, parent: { subscription_details: { subscription: "sub_mon" } }, lines: { data: [{ quantity: 1, period: { end: next } }] } });
  ({ payload } = await verifyFile(await (await get(env, "/license/file?session_id=cs_live_mon")).text(), publicKey));
  assert.equal(payload.plan, "supporter");
  assert.match(await (await get(env, "/license?session_id=cs_live_mon", "de-DE")).text(), /jeden Monat/);
});

test("a paid support package invoice issues a licence for the whole company", async () => {
  const { pem, publicKey } = await keypair();
  const mails = [];
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem, EMAIL: { send: async (m) => void mails.push(m) } };
  const metadata = { plan: "professional", people: "40", lang: "de" };
  const paid = (end) => send(env, "invoice.paid", { ...invoice, customer_name: "Muster GmbH", collection_method: "send_invoice", parent: { subscription_details: { subscription: "sub_123", metadata } },
    lines: { data: [{ quantity: 1, period: { end } }] } });
  await paid(periodEnd);
  // Stripe reports every change of the subscription with quantity 1; the size of the company stays.
  await send(env, "customer.subscription.updated", { id: "sub_123", metadata, items: { data: [{ quantity: 1, current_period_end: periodEnd }] } });
  // The number follows from the subscription alone, so it can be told to the company before it has paid.
  const { ok, payload } = await verifyFile(await (await get(env, "/license/latest?id=NF-FV9CB-EYJRG")).text(), publicKey);
  assert.ok(ok);
  assert.deepEqual([payload.name, payload.seats, payload.plan], ["Muster GmbH", 40, "professional"]);
  assert.equal(mails[0].subject, "Eure Noforgetti-Lizenzdatei");
  assert.ok((await verifyFile(new TextDecoder().decode(mails[0].attachments[0].content), publicKey)).ok);

  // The next year counts once it is paid, not when Stripe writes the invoice; the file is emailed only the first time.
  const end = () => JSON.parse(env.LICENSES.map.get("sub:sub_123")).periodEnd;
  const next = periodEnd + 365 * 86400;
  await send(env, "customer.subscription.updated", { id: "sub_123", metadata, cancel_at_period_end: true, items: { data: [{ quantity: 1, current_period_end: next }] } });
  assert.equal(end(), periodEnd);
  assert.equal(JSON.parse(env.LICENSES.map.get("sub:sub_123")).cancelled, true);
  await paid(next);
  assert.equal(end(), next);
  assert.equal(mails.length, 1);

  // An offer accepted in Stripe's dashboard has no metadata and still ends in a licence, in the customer's language.
  await send(env, "invoice.paid", { ...invoice, customer_name: "Alpen AG", collection_method: "send_invoice", customer_address: { country: "CH" },
    parent: { subscription_details: { subscription: "sub_offer", metadata: {} } }, lines: { data: [{ quantity: 1, period: { start: periodEnd, end: periodEnd } }, { quantity: 1, period: { end: next } }] } });
  assert.match(mails[1].text, /Lizenzdatei für Alpen AG/);
  assert.equal(JSON.parse(env.LICENSES.map.get("sub:sub_offer")).package, true);
  assert.equal(JSON.parse(env.LICENSES.map.get("sub:sub_offer")).periodEnd, next, "not the day of what is paid once beside it");
});

test("a package cancelled before its first invoice is paid is not announced as renewing", async () => {
  const { pem } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem, EMAIL: { send: async () => {} } };
  const sub = (cancel_at_period_end) => send(env, "customer.subscription.updated", { id: "sub_123", collection_method: "send_invoice", cancel_at_period_end, items: { data: [{ quantity: 1, current_period_end: periodEnd }] } });
  const cancelled = () => JSON.parse(env.LICENSES.map.get("sub:sub_123")).cancelled;
  await sub(true);
  await send(env, "invoice.paid", { ...invoice, collection_method: "send_invoice" });
  assert.equal(cancelled(), true);
  await sub(false); // they changed their mind
  assert.equal(cancelled(), false);
});

test("the success page waits for the webhook, then shows the download in the buyer's language", async () => {
  const { pem } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
  let html = await (await get(env, "/license?session_id=cs_live_abc", "de-DE")).text();
  assert.match(html, /http-equiv="refresh"/);
  assert.match(html, /wird gerade erstellt/);
  await send(env, "checkout.session.completed", session);
  await send(env, "invoice.paid", invoice);
  html = await (await get(env, "/license?session_id=cs_live_abc", "de-DE")).text();
  assert.match(html, /Lizenzdatei herunterladen/);
  assert.match(html, /Kanzlei Müller/);
  // The page says "double-click": only this ending belongs to Noforgetti.
  assert.match((await get(env, "/license/file?session_id=cs_live_abc")).headers.get("content-disposition"), /\.nflicense"$/);
  html = await (await get(env, "/license?session_id=cs_live_abc", "en-US")).text();
  assert.match(html, /Download licence file/);
});

test("odd session ids and unknown paths get nothing", async () => {
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: "" };
  assert.equal((await get(env, "/license/file?session_id=../../x")).status, 404);
  assert.equal((await get(env, "/nope")).status, 404);
  // Support packages are ordered on the website, in the visitor's language.
  const to = async (lang) => (await get(env, "/buy", lang)).headers.get("location");
  assert.equal(await to("de-DE"), "https://noforgetti.com/de/firmen/#packages");
  assert.equal(await to("en-US"), "https://noforgetti.com/business/#packages");
  // Every page carries the imprint and privacy links (the anchors exist on the site: #imprint, #privacy).
  const html = await (await get(env, "/support")).text();
  assert.match(html, /href="https:\/\/noforgetti\.com\/#imprint"/);
  assert.match(html, /href="https:\/\/noforgetti\.com\/#privacy"/);
});

// ---- Abuse protection ----

const bare = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: "" };
const call = (path, init = {}, env = bare) => worker.fetch(new Request(`https://license.noforgetti.com${path}`, init), env);

test("only the listed methods work, with Allow on the others", async () => {
  const r = await call("/license/latest?id=NF-AAAAA-AAAAA", { method: "POST", body: "x" });
  assert.equal(r.status, 405);
  assert.equal(r.headers.get("allow"), "GET, HEAD");
  assert.equal((await call("/stripe/webhook", { method: "GET" })).headers.get("allow"), "POST");
  assert.equal((await call("/buy", { method: "DELETE" })).status, 405);
  const head = await call("/support", { method: "HEAD" });
  assert.equal(head.status, 200);
  assert.equal(await head.text(), "");
  assert.equal((await call("/constructor")).status, 404); // inherited object keys are no routes
  assert.equal((await call("/__proto__")).status, 404);
});

test("webhook: wrong content type, oversized or malformed bodies are refused before any work", async () => {
  const body = JSON.stringify({ type: "invoice.paid", data: { object: invoice } });
  const hdr = async (b) => ({ "stripe-signature": await sign(b), "content-type": "application/json" });
  assert.equal((await call("/stripe/webhook", { method: "POST", body, headers: { "stripe-signature": await sign(body), "content-type": "text/plain" } })).status, 415);
  assert.equal((await call("/stripe/webhook", { method: "POST", body, headers: { "stripe-signature": await sign(body) } })).status, 415);
  const big = "x".repeat(300 * 1024);
  assert.equal((await call("/stripe/webhook", { method: "POST", body: big, headers: await hdr(big) })).status, 413);
  // The same without a Content-Length: a stream is cut off while it is read.
  const stream = new ReadableStream({ start(c) { c.enqueue(ENC.encode(big)); c.close(); } });
  assert.equal((await call("/stripe/webhook", { method: "POST", body: stream, duplex: "half", headers: await hdr(big) })).status, 413);
  // A correctly signed body that is not an event is a plain 400, not a crash.
  for (const b of ["not json", "{}", "null", '{"type":5,"data":{"object":{}}}']) {
    assert.equal((await call("/stripe/webhook", { method: "POST", body: b, headers: await hdr(b) })).status, 400, b);
  }
  assert.equal((await call("/stripe/webhook", { method: "POST", body, headers: { "stripe-signature": "t=1,v1=" + "0".repeat(2000), "content-type": "application/json" } })).status, 400);
});

test("signature: future timestamps, missing parts and a second valid v1 are handled", async () => {
  const b = "{}";
  const now = Math.floor(Date.now() / 1000);
  assert.equal(await verifyStripeSignature(b, await sign(b, now + 3600), SECRET), false); // far in the future
  assert.equal(await verifyStripeSignature(b, await sign(b, now - 299), SECRET), true);
  assert.equal(await verifyStripeSignature(b, await sign(b, now - 301), SECRET), false);
  assert.equal(await verifyStripeSignature(b, "v1=abc", SECRET), false);
  assert.equal(await verifyStripeSignature(b, `t=${now}`, SECRET), false);
  assert.equal(await verifyStripeSignature(b, await sign(b), ""), false); // no secret configured: never accept
  const good = await sign(b);
  assert.equal(await verifyStripeSignature(b, `${good},v1=${"0".repeat(64)}`, SECRET), true); // Stripe sends several during a secret roll
});

test("rate limits: a limited client gets 429 with Retry-After, the webhook is never limited, a broken limiter fails open", async () => {
  const seen = [];
  const limiter = (ok) => ({ limit: async ({ key }) => (seen.push(key), { success: ok }) });
  const env = { ...bare, RL_LOOKUP: limiter(false), RL_PAGE: limiter(false) };
  const hit = { headers: { "cf-connecting-ip": "203.0.113.7" } };
  for (const path of ["/license/latest?id=NF-AAAAA-AAAAA", "/license/file?session_id=cs_x", "/license?session_id=cs_x", "/buy", "/portal", "/"]) {
    const r = await call(path, hit, env);
    assert.equal(r.status, 429, path);
    assert.equal(r.headers.get("retry-after"), "60");
  }
  assert.ok(seen.includes("RL_LOOKUP:203.0.113.7") && seen.includes("RL_PAGE:203.0.113.7"));
  const body = JSON.stringify({ type: "x", data: { object: {} } });
  const wh = await call("/stripe/webhook", { method: "POST", body, headers: { "stripe-signature": await sign(body), "content-type": "application/json" } }, env);
  assert.equal(wh.status, 200);
  const broken = { ...bare, RL_PAGE: { limit: async () => { throw new Error("boom"); } } };
  assert.equal((await call("/support", {}, broken)).status, 200);
  assert.equal((await call("/support", {}, { ...bare, RL_PAGE: limiter(true) })).status, 200);
});

test("every answer carries the security headers and nothing is cached", async () => {
  const selling = { ...bare, PORTAL_URL: "https://billing.stripe.com/p/login/y" };
  for (const path of ["/buy", "/portal", "/support", "/", "/nope", "/license?session_id=cs_x", "/license/latest?id=bad", "/license/file?session_id=bad"]) {
    const r = await call(path, {}, selling);
    assert.equal(r.headers.get("cache-control"), "no-store", path);
    assert.equal(r.headers.get("x-content-type-options"), "nosniff", path);
    assert.equal(r.headers.get("referrer-policy"), "no-referrer", path);
    assert.equal(r.headers.get("x-frame-options"), "DENY", path);
    assert.match(r.headers.get("content-security-policy"), /default-src 'none'.*form-action 'self' https:\/\/buy\.stripe\.com/, path);
    assert.match(r.headers.get("strict-transport-security"), /max-age=/, path);
    assert.equal(r.headers.get("x-robots-tag"), "noindex", path);
  }
  assert.equal((await call("/portal", {}, selling)).headers.get("location"), "https://billing.stripe.com/p/login/y");
  // Support: a page with every way that has a payment link; each button goes straight to its checkout, or back to the page.
  const supporting = { ...selling, SUPPORT_LINKS: JSON.stringify({ m3: "https://buy.stripe.com/a", m10: "https://buy.stripe.com/b", m15: "https://buy.stripe.com/c", o10: "https://buy.stripe.com/d", o20: "https://buy.stripe.com/g", o30: "https://buy.stripe.com/h", mx: "https://buy.stripe.com/e", ox: "https://buy.stripe.com/f" }) };
  assert.match(await (await call("/support", {}, selling)).text(), /in a few days|in wenigen Tagen/);
  const page = await (await call("/support", {}, supporting)).text();
  for (const key of ["m3", "m10", "m15", "o10", "o20", "o30", "mx", "ox"]) assert.match(page, new RegExp(`href="/support/${key}"`));
  assert.equal((await call("/support/m10", {}, supporting)).headers.get("location"), "https://buy.stripe.com/b");
  assert.equal((await call("/support/o20", {}, supporting)).headers.get("location"), "https://buy.stripe.com/g");
  assert.equal((await call("/support/ox", {}, supporting)).headers.get("location"), "https://buy.stripe.com/f");
  assert.match((await call("/support/m3", {}, selling)).headers.get("location"), /\/support$/);
  assert.match((await call("/support/m3", {}, { ...selling, SUPPORT_LINKS: "not json" })).headers.get("location"), /\/support$/);
});

test("errors reveal nothing: no stack, key names or internals", async () => {
  const env = { LICENSES: { get: async () => { throw new Error("KV secret internals LICENSE_PRIVATE_KEY"); }, put: async () => {} }, STRIPE_WEBHOOK_SECRET: SECRET };
  const r = await call("/license/latest?id=NF-AAAAA-AAAAA", {}, env);
  assert.equal(r.status, 500);
  const t = await r.text();
  assert.doesNotMatch(t, /KV|secret|internals|KEY|at /);
  assert.equal((await call("/license/latest?id=" + "A".repeat(3000))).status, 414);
});

test("four months after its end nothing is left of a licence, and others stay", async () => {
  const { pem } = await keypair();
  const env = { LICENSES: kv(), STRIPE_WEBHOOK_SECRET: SECRET, LICENSE_PRIVATE_KEY: pem };
  await send(env, "checkout.session.completed", session);
  await send(env, "invoice.paid", invoice);
  await send(env, "checkout.session.completed", { ...session, id: "cs_live_other", subscription: "sub_456" });
  await send(env, "invoice.paid", { ...invoice, id: "in_2", parent: { subscription_details: { subscription: "sub_456" } } });
  const about = (sub) => [...env.LICENSES.map].filter(([k, v]) => k.includes(sub) || v.includes(sub)).map(([k]) => k);
  const day = 86400;

  await forget(env, periodEnd + 500 * day);
  assert.ok(about("sub_123").length >= 5, "a licence that has not ended is kept, however old: " + about("sub_123"));
  await send(env, "customer.subscription.deleted", { id: "sub_123" });
  await forget(env, periodEnd + 119 * day);
  assert.ok(env.LICENSES.map.has("sub:sub_123"), "the app may still ask for it");
  await forget(env, periodEnd + 121 * day);
  assert.deepEqual(about("sub_123"), []);
  assert.deepEqual(JSON.parse(env.LICENSES.map.get("email:anna@example.com")), ["sub_456"]);
  assert.ok(env.LICENSES.map.has("sub:sub_456") && env.LICENSES.map.has("session:cs_live_other"));

  await send(env, "customer.subscription.deleted", { id: "sub_456" });
  await forget(env, periodEnd + 121 * day);
  assert.deepEqual([...env.LICENSES.map.keys()], []);
});
