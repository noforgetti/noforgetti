// node --test services/license: orders a support package against a pretended Stripe, VIES and mailbox, no network.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import worker from "./worker.js";
import { flat, licenceMail, remind } from "./order.js";

const GOOD = { package: "small", lang: "de", company: "Muster GmbH", street: "Teststr. 1", zip: "10115", city: "Berlin", country: "DE", people: "40", email: "Einkauf@Example.com", reference: "4711", terms: "1", "cf-turnstile-response": "human" };
const READY = { STRIPE_KEY: "rk_test", SELLER: "Name, Street, City", SUPPORT_PRICES: '{"small":"p_s","medium":"p_m","large":"p_l"}', TAX_RATE: "txr_19", ACCOUNT_TAX_IDS: "txi_1" };

let calls; // what Stripe was asked
let answers; // how the outside world answers in this test

beforeEach(() => {
  calls = [];
  answers = { vat: { isValid: true }, total: 58310 };
  globalThis.fetch = async (url, init = {}) => {
    const json = (body, status = 200) => new Response(JSON.stringify(body), { status });
    if (url.includes("siteverify")) return json({ success: init.body.get("response") === "human" });
    if (url.includes("/vies/")) return answers.vat ? json(answers.vat) : Promise.reject(new Error("away"));
    const path = url.replace("https://api.stripe.com/v1/", "");
    calls.push({ method: init.method, path, body: Object.fromEntries(init.body || []), key: init.headers["idempotency-key"] });
    if (answers.busy && answers.busy-- > 0) return json({ error: { message: "in use" } }, 409);
    if (answers.refuse === path) return json({ error: { message: "no" } }, 400);
    if (answers.silent && answers.silent-- > 0) throw new Error("timeout");
    if (path === "customers") return json({ id: "cus_1" });
    if (path === "subscriptions") return json({ id: "sub_1", latest_invoice: { id: "in_1", status: "draft", total: answers.total } });
    if (answers.lost && path === "invoices/in_1/finalize") throw new Error("timeout");
    if (path === "invoices/in_1") return json({ id: "in_1", status: answers.lost ? "open" : "draft", number: "NF-1", hosted_invoice_url: "https://invoice.stripe.com/i/1" });
    if (path === "invoices/in_1/finalize") return json({ id: "in_1", status: "open", number: "NF-1", hosted_invoice_url: "https://invoice.stripe.com/i/1" });
    return json({});
  };
});

function world(extra = {}) {
  const m = new Map();
  const mails = [];
  const LICENSES = { get: async (k) => m.get(k) ?? null, put: async (k, v) => void m.set(k, v), list: async ({ prefix }) => ({ keys: [...m.keys()].filter((k) => k.startsWith(prefix)).map((name) => ({ name })), list_complete: true }) };
  return { LICENSES, map: m, mails, EMAIL: { send: async (x) => void mails.push(x) }, TURNSTILE_SECRET: "s", TURNSTILE_SITEKEY: "k", ...extra };
}
const at = (env, path, body) => worker.fetch(new Request(`https://license.noforgetti.com${path}`, body ? { method: "POST", body: new URLSearchParams(body) } : {}), env);
const send = (env, change = {}) => at(env, "/order/send", { ...GOOD, ...change });
const tokenIn = (env) => env.mails.at(-1).text.match(/confirm\?t=([\w-]{43})\n/)[1];

test("a German company orders and gets its invoice, without anybody acting", async () => {
  const env = world(READY);
  const form = await at(env, "/order?package=medium&lang=de");
  assert.match(await form.text(), /value="medium" checked/);
  assert.match(form.headers.get("content-security-policy"), /script-src https:\/\/challenges\.cloudflare\.com/);

  assert.equal((await send(env)).status, 200);
  assert.equal(calls.length, 0, "nothing reaches Stripe before the address is confirmed");
  assert.equal(env.mails[0].to, "Einkauf@Example.com");
  assert.doesNotMatch(env.mails[0].text + env.mails[0].html, /Muster|4711/, "the email repeats nothing from the form");

  const t = tokenIn(env);
  const page = await (await at(env, `/order/confirm?t=${t}`)).text();
  assert.match(page, /Muster GmbH/);
  assert.match(page, /583,10/);
  assert.match(page, /sofort online mit Karte oder überweist in 14 Tagen/);
  assert.equal(calls.length, 0, "opening the link orders nothing");

  assert.match(await (await at(env, "/order/place", { t })).text(), /https:\/\/invoice\.stripe\.com\/i\/1/);
  assert.deepEqual(calls.map((c) => c.path), ["customers", "subscriptions", "invoices/in_1/finalize"]);
  const [cus, sub] = calls.map((c) => c.body);
  assert.equal(cus["invoice_settings[custom_fields][0][value]"], "4711");
  assert.match(cus["invoice_settings[footer]"], /^(Danke, dass ihr|Thank you for using) Noforgetti.+hello@noforgetti\.com\.\nName, Street, City\n/);
  assert.equal(sub["items[0][price]"], "p_s");
  assert.equal(sub["default_tax_rates[0]"], "txr_19");
  assert.equal(sub["metadata[people]"], "40");
  // The customer chooses on the invoice page: card at once, or bank transfer within 14 days.
  assert.equal(sub["payment_settings[payment_method_types][0]"], "card");
  assert.equal(sub["payment_settings[payment_method_types][1]"], "customer_balance");
  assert.equal(sub["collection_method"], "send_invoice");
  assert.equal(sub["days_until_due"], "14");
  assert.equal(env.mails.length, 2);
  assert.equal(env.mails[1].to, "hello@noforgetti.com");
  assert.match(env.mails[1].text, /Du musst nichts tun/);

  // Pressing the button or opening the link again shows the same invoice.
  assert.match(await (await at(env, "/order/place", { t })).text(), /invoice\.stripe\.com/);
  assert.match(await (await at(env, `/order/confirm?t=${t}`)).text(), /invoice\.stripe\.com/);
  assert.equal(calls.length, 3);
});

test("VAT follows the country of the company", async () => {
  const env = world(READY);
  answers.total = 49000;
  await send(env, { country: "AT", vat: "atu 123.456-75" });
  await at(env, "/order/place", { t: tokenIn(env) });
  assert.equal(calls[0].body["tax_exempt"], "reverse");
  assert.equal(calls[0].body["tax_id_data[0][value]"], "ATU12345675");
  assert.match(calls[0].body["invoice_settings[footer]"], /reverse charge/);
  assert.equal(calls[1].body["default_tax_rates[0]"], undefined);

  calls = [];
  await send(env, { country: "CH", vat: "CHE-1", email: "a@example.ch" });
  await at(env, "/order/place", { t: tokenIn(env) });
  assert.equal(calls[0].body["tax_exempt"], "none");
  assert.equal(calls[0].body["tax_id_data[0][value]"], undefined);
  assert.match(calls[0].body["invoice_settings[footer]"], /Nicht in Deutschland steuerbar/);
});

test("a form that is not right comes back with its answers and a reason", async () => {
  const env = world(READY);
  for (const [change, reason] of [
    [{ people: "80" }, /Paket Mittel/],
    [{ country: "AT" }, /USt-IdNr/],
    [{ country: "AT", vat: "DE123456789" }, /mit AT beginnen/],
    [{ vat: "DE12" }, /mit DE beginnen/],
    [{ country: "US" }, /Land/],
    [{ email: "nobody" }, /E-Mail-Adresse/],
    [{ terms: "" }, /Bedingungen zu/],
    [{ company: " \n " }, /Anschrift/],
    [{ package: "constructor" }, /Paket/],
    [{ "cf-turnstile-response": "bot" }, /Bots/],
  ]) {
    const r = await send(env, change);
    assert.equal(r.status, 422, JSON.stringify(change));
    const html = await r.text();
    assert.match(html.match(/role="alert">(.*?)<\/p>/)[1], reason);
    if (!("company" in change)) assert.match(html, /value="Muster GmbH"/);
  }
  answers.vat = { isValid: false, userError: "INVALID" };
  assert.equal((await send(env, { country: "AT", vat: "ATU12345675" })).status, 422);
  assert.match(await (await send(env, { company: '"><script>x</script>', people: "0" })).text(), /&quot;&gt;&lt;script&gt;/);
  assert.equal(env.mails.length, 0);
});

test("whatever does not work automatically arrives as an email, and the order is kept", async () => {
  for (const [name, env, setup, change = {}] of [
    ["not switched on", world()],
    ["Stripe refuses", world(READY), () => (answers.refuse = "subscriptions")],
    ["another sum than on the page", world(READY), () => (answers.total = 49000)],
    ["the VAT register is away", world(READY), () => (answers.vat = null), { country: "AT", vat: "ATU12345675" }],
  ]) {
    calls = [];
    answers = { vat: { isValid: true }, total: 58310 };
    if (setup) setup();
    await send(env, change);
    const html = await (await at(env, "/order/place", { t: tokenIn(env) })).text();
    assert.match(html, /Die Rechnung schicken wir an/, name);
    assert.match(env.mails.at(-1).subject, /^Bitte Rechnung schicken: Klein, Muster GmbH/, name);
    assert.equal(env.mails.at(-1).replyTo, "Einkauf@Example.com");
    assert.ok(!calls.some((c) => c.path.endsWith("/finalize")), name);
    // A subscription with a wrong sum is taken back, or Stripe would send its draft an hour later.
    assert.equal(calls.some((c) => c.method === "DELETE" && c.path === "subscriptions/sub_1"), name.startsWith("another"), name);
  }
  // Not even the email goes out: then the page must not say that the order arrived.
  const env = world();
  await send(env);
  env.EMAIL.send = async () => { throw new Error("down"); };
  const t = tokenIn(env);
  assert.equal((await at(env, "/order/place", { t })).status, 500);
  assert.equal(JSON.parse(env.map.get(`order:${t}`)).done, undefined);
});

test("a thousand people are a thousand, however the thousand is written", async () => {
  for (const people of ["1000", "1.000", "1,000", "1 000", "1'000"]) {
    const env = world(READY);
    assert.match(await (await send(env, { people })).text(), /Paket Groß/, people);
    answers.total = 345100;
    await send(env, { people, package: "large" });
    await at(env, "/order/place", { t: tokenIn(env) });
    assert.equal(calls.find((c) => c.path === "subscriptions").body["metadata[people]"], "1000", people);
    calls = [];
  }
  assert.equal((await send(world(READY), { people: "3.5" })).status, 422);
});

test("an invoice that went out although Stripe's answer got lost is not sent a second time", async () => {
  const env = world(READY);
  await send(env);
  answers.lost = true;
  assert.match(await (await at(env, "/order/place", { t: tokenIn(env) })).text(), /invoice\.stripe\.com\/i\/1/);
  assert.ok(!calls.some((c) => c.method === "DELETE"));
  assert.match(env.mails.at(-1).subject, /^Bestellt: Klein/);
});

test("Stripe is asked once more with the same key when it did not answer", async () => {
  const env = world(READY);
  await send(env);
  answers.silent = 1;
  assert.match(await (await at(env, "/order/place", { t: tokenIn(env) })).text(), /invoice\.stripe\.com\/i\/1/);
  assert.deepEqual(calls.map((c) => c.path).slice(0, 3), ["customers", "customers", "subscriptions"]);
  assert.equal(calls[0].key, calls[1].key);
  assert.match(env.mails.at(-1).subject, /^Bestellt: Klein/);
});

test("a second press while the first still runs waits for the same invoice", async () => {
  const env = world(READY);
  await send(env);
  answers.busy = 1;
  await at(env, "/order/place", { t: tokenIn(env) });
  assert.equal(calls[0].key, calls[1].key);
  assert.deepEqual(calls.map((c) => c.path).slice(0, 3), ["customers", "customers", "subscriptions"]);
});

test("nobody can flood an address, and odd links show nothing", async () => {
  const env = world(READY);
  for (let i = 0; i < 3; i++) assert.equal((await send(env)).status, 200);
  assert.equal((await send(env, { email: "einkauf@example.com" })).status, 422);
  assert.equal(env.mails.length, 3);
  assert.equal((await at(env, "/order/confirm?t=../sub:1")).status, 404);
  assert.equal((await at(env, "/order/place", { t: "x".repeat(43) })).status, 404);
  assert.equal((await at(env, "/order/send", { ...GOOD, company: "x".repeat(20000) })).status, 413);
  assert.equal((await at(env, "/order/send")).status, 405);
});

test("the licence file is attached, and a package is announced once, six weeks before it renews", async () => {
  const env = world({ PORTAL_URL: "https://portal.example" });
  const now = Date.UTC(2027, 9, 1) / 1000;
  const rec = (days, more = {}) => JSON.stringify({ package: true, lang: "de", name: "Muster GmbH", email: "a@example.com", periodEnd: now + days * 86400, file: '{"name":"Müller & Łódź"}', ...more });
  await licenceMail(env, JSON.parse(rec(365)));
  assert.equal(new TextDecoder().decode(env.mails[0].attachments[0].content), '{"name":"Müller & Łódź"}');
  env.mails.length = 0;
  for (const [k, v] of Object.entries({ due: rec(48), later: rec(90), over: rec(-1), cancelled: rec(48, { cancelled: true }), ended: rec(48, { ended: true }), supporter: rec(48, { package: undefined }) })) env.map.set(`sub:${k}`, v);
  await remind(env, now);
  await remind(env, now + 86400);
  assert.equal(env.mails.length, 1);
  assert.match(env.mails[0].subject, /18\. November 2027/);
  assert.match(env.mails[0].html, /href="https:\/\/portal\.example"/);
});

test("nested values become Stripe's form fields, empty ones are left out", () => {
  assert.deepEqual(flat({ a: 1, b: { c: ["x", { d: "" }], e: undefined }, f: [] }), [["a", "1"], ["b[c][0]", "x"]]);
});
