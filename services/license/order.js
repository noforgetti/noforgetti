// Ordering a support package without anybody acting: form -> confirmation link by email -> invoice by Stripe,
// paid online by card at once or by bank transfer within 14 days.
//
// An invoice goes out only to an address whose owner opened the link and pressed the button, so nobody can have
// invoices sent to strangers. Whatever cannot be done automatically (Stripe refuses, a VAT number cannot be checked,
// the keys are missing) reaches hello@noforgetti.com as an email instead: an order is never lost.
//
// KV keys: order:<token> -> the order, for two days; limit:<day>[:<address>] -> how many confirmation emails went out.

import { mail, US } from "./mail.js";
import { b64url, esc, page, readCapped } from "./worker.js";

// `net` is what the page shows; an invoice with another sum is not sent.
export const PACKAGES = {
  small: { en: "Small", de: "Klein", net: 490, people: 50 },
  medium: { en: "Medium", de: "Mittel", net: 990, people: 250 },
  large: { en: "Large", de: "Groß", net: 2900, people: Infinity },
};
const EU = "AT BE BG CY CZ DE DK EE ES FI FR GR HR HU IE IT LT LU LV MT NL PL PT RO SE SI SK".split(" ");
const COUNTRIES = [...EU, "CH", "GB", "IS", "LI", "NO"]; // where a transfer in euros is an ordinary one (SEPA)
const TERMS = "https://github.com/noforgetti/noforgetti/blob/main/SUPPORT-PACKAGE.md";
const DAYS = 2;
const PER_ADDRESS = 3; // confirmation emails to one address a day
const PER_DAY = 100; // and to everybody: far above real orders, far below what would hurt the domain

const langOf = (url, request) => {
  const l = url.searchParams.get("lang") || request.headers.get("accept-language") || "";
  return l.toLowerCase().startsWith("de") ? "de" : "en";
};
const say = (lang) => (en, de) => (lang === "de" ? de : en);
const euro = (n, lang) => new Intl.NumberFormat(lang === "de" ? "de-DE" : "en-IE", { style: "currency", currency: "EUR" }).format(n);

// ---------- form ----------

export function orderForm(url, env, request) {
  const lang = langOf(url, request);
  const pack = url.searchParams.get("package");
  return form(env, lang, { package: Object.hasOwn(PACKAGES, pack || "") ? pack : "small", country: lang === "de" ? "DE" : "" });
}

function form(env, lang, v, error = "") {
  const T = say(lang);
  const field = (name, label, attrs = "", hint = "") =>
    `<label>${label}<input name="${name}" value="${esc(v[name] || "")}" maxlength="120" ${attrs}>${hint ? `<small>${hint}</small>` : ""}</label>`;
  const names = new Intl.DisplayNames([lang], { type: "region" });
  const first = ["DE", "AT", "CH"];
  const rest = COUNTRIES.filter((c) => !first.includes(c)).sort((a, b) => names.of(a).localeCompare(names.of(b), lang));
  const countries = [...first, ...rest].map((c) => `<option value="${c}"${c === v.country ? " selected" : ""}>${esc(names.of(c))}</option>`).join("");
  const packs = Object.entries(PACKAGES)
    .map(([key, p]) => {
      const size = p.people === Infinity ? T("more than 250 people", "mehr als 250 Personen") : T(`up to ${p.people} people`, `bis ${p.people} Personen`);
      return `<label class="pack"><input type="radio" name="package" value="${key}"${key === v.package ? " checked" : ""}><span><b>${p[lang]}</b><small>${size}</small></span><b>${euro(p.net, lang).replace(/[.,]00/, "")}</b></label>`;
    })
    .join("");
  const res = page(
    T("Order a support package", "Support-Paket bestellen"),
    `<p class="lead">${T("Support by email for your company. The package also pays for the further development of Noforgetti. You pay online by card, or by bank transfer within 14 days.", "Support per E-Mail für eure Firma. Das Paket bezahlt auch die Weiterentwicklung von Noforgetti. Ihr bezahlt sofort online mit Karte oder überweist in 14 Tagen.")}</p>
     ${error ? `<p class="error" role="alert">${error}</p>` : ""}
     <form class="order" method="post" action="/order/send">
     <input type="hidden" name="lang" value="${lang}">
     <fieldset><legend>${T("Package, a year", "Paket, im Jahr")}</legend>${packs}</fieldset>
     ${field("company", T("Company or organisation", "Firma oder Organisation"), 'required autocomplete="organization"')}
     ${field("street", T("Street and number", "Straße und Hausnummer"), 'required autocomplete="address-line1"')}
     ${field("extra", T("Addition (optional)", "Zusatz (freiwillig)"), 'autocomplete="address-line2"', T("For example a department or a contact person", "Zum Beispiel Abteilung oder Ansprechperson"))}
     <div class="two">${field("zip", T("Postcode", "Postleitzahl"), 'required autocomplete="postal-code"')}${field("city", T("City", "Ort"), 'required autocomplete="address-level2"')}</div>
     <label>${T("Country", "Land")}<select name="country" required autocomplete="country"><option value="">${T("Please choose", "Bitte wählen")}</option>${countries}</select><small>${T("Another country? Write to", "Anderes Land? Schreibt an")} <a href="mailto:${US}">${US}</a>.</small></label>
     ${field("vat", T("VAT number", "USt-IdNr."), "", T("Needed in the EU outside Germany, otherwise optional", "Nötig in der EU außerhalb Deutschlands, sonst freiwillig"))}
     ${field("people", T("People in the company", "Personen in der Firma"), 'required type="number" min="1" max="1000000" inputmode="numeric"')}
     ${field("email", T("Email for the invoice", "E-Mail für die Rechnung"), 'required type="email" autocomplete="email"')}
     ${field("reference", T("Your order number (optional)", "Eure Bestellnummer (freiwillig)"), "", T("Is printed on the invoice", "Steht dann auf der Rechnung"))}
     <label class="check"><input type="checkbox" name="terms" value="1" required><span>${T(`We order as a company or organisation, not privately, and accept the <a href="${TERMS}#english">terms</a>.`, `Wir bestellen als Firma oder Organisation, nicht privat, und sind mit den <a href="${TERMS}">Bedingungen</a> einverstanden.`)}</span></label>
     <div class="cf-turnstile" data-sitekey="${esc(env.TURNSTILE_SITEKEY || "")}" data-language="${lang}"></div>
     <noscript><p>${T("The check against bots needs JavaScript. You can also order by email:", "Die Prüfung gegen Bots braucht JavaScript. Bestellen geht auch per E-Mail:")} <a href="mailto:${US}">${US}</a></p></noscript>
     <button class="button">${T("Continue", "Weiter")}</button>
     <p class="small">${T("Nothing is ordered yet: you get an email with a link and see the full price first. VAT is added where it applies.", "Damit ist noch nichts bestellt: Ihr bekommt eine E-Mail mit einem Link und seht zuerst den vollen Preis. Umsatzsteuer kommt hinzu, wo sie anfällt.")}</p>
     </form>`,
    `<script src="https://challenges.cloudflare.com/turnstile/v0/api.js" async defer></script>`,
    lang,
    error ? 422 : 200,
  );
  res.headers.set("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; script-src https://challenges.cloudflare.com; frame-src https://challenges.cloudflare.com; form-action 'self'; base-uri 'none'; frame-ancestors 'none'");
  return res;
}

// One line of text: no control characters (they could end up in an email header), no more than `max` characters.
const line = (s, max = 120) => String(s || "").replace(/[\u0000-\u001f\u007f\u2028\u2029]+/g, " ").trim().slice(0, max);

export function readOrder(f) {
  const lang = f.get("lang") === "de" ? "de" : "en";
  const T = say(lang);
  // "1.000", "1,000" and "1 000" all mean a thousand people: a browser sends "1.000" as it was typed, and Number() reads one.
  const people = line(f.get("people")).replace(/^\d{1,3}(?:[.,\s'’]\d{3})+$/, (n) => n.replace(/\D/g, ""));
  const o = { lang, package: line(f.get("package")), country: line(f.get("country")), people: Number(people) };
  for (const k of ["company", "street", "extra", "zip", "city", "email", "reference"]) o[k] = line(f.get(k));
  o.vat = line(f.get("vat"), 40).replace(/[\s.\-/]/g, "").toUpperCase();
  let error = "";
  if (!Object.hasOwn(PACKAGES, o.package)) error = T("Please choose a package.", "Bitte wähle ein Paket.");
  else if (!o.company || !o.street || !o.zip || !o.city) error = T("Please fill in the company and its full address.", "Bitte gib die Firma und ihre ganze Anschrift an.");
  else if (!COUNTRIES.includes(o.country)) error = T("Please choose the country.", "Bitte wähle das Land.");
  else if (!Number.isInteger(o.people) || o.people < 1 || o.people > 1e6) error = T("Please say how many people your company has.", "Bitte gib an, wie viele Personen die Firma hat.");
  else if (o.people > PACKAGES[o.package].people) {
    const fits = Object.values(PACKAGES).find((p) => o.people <= p.people)[lang];
    error = T(`For ${o.people} people, please choose the package ${fits}.`, `Für ${o.people} Personen wähle bitte das Paket ${fits}.`);
  } else if (!/^[^\s@<>"',;:()]+@[^\s@<>"',;:()]+\.[^\s@<>"',;:().]{2,}$/.test(o.email)) error = T("Please check the email address.", "Bitte prüf die E-Mail-Adresse.");
  else if (EU.includes(o.country)) {
    const prefix = o.country === "GR" ? "EL" : o.country;
    if (o.vat && !(o.country === "DE" ? /^DE\d{9}$/ : new RegExp(`^${prefix}[A-Z0-9+*]{2,12}$`)).test(o.vat)) error = T(`The VAT number should start with ${prefix}. Please check it.`, `Die USt-IdNr. sollte mit ${prefix} beginnen. Bitte prüf sie.`);
    else if (!o.vat && o.country !== "DE") error = T(`We need your VAT number for the invoice. You have none? Write to ${US}.`, `Für die Rechnung brauchen wir eure USt-IdNr. Ihr habt keine? Schreibt an ${US}.`);
  } else o.vat = ""; // numbers of other countries change nothing on a German invoice
  if (!error && f.get("terms") !== "1") error = T("Please accept the terms.", "Bitte stimm den Bedingungen zu.");
  return { order: o, error };
}

// true / false from the EU's own register, null when it does not answer (single countries are often away for hours).
async function vatIsValid(vat) {
  try {
    const r = await fetch(`https://ec.europa.eu/taxation_customs/vies/rest-api/ms/${vat.slice(0, 2)}/vat/${encodeURIComponent(vat.slice(2))}`, { signal: AbortSignal.timeout(8000) });
    const j = await r.json();
    return j.isValid === true ? true : j.userError === "INVALID" ? false : null;
  } catch {
    return null;
  }
}

async function isHuman(env, token, request) {
  if (!token || !env.TURNSTILE_SECRET) return false;
  try {
    const body = new URLSearchParams({ secret: env.TURNSTILE_SECRET, response: token, remoteip: request.headers.get("cf-connecting-ip") || "" });
    const r = await fetch("https://challenges.cloudflare.com/turnstile/v0/siteverify", { method: "POST", body, signal: AbortSignal.timeout(8000) });
    return (await r.json()).success === true;
  } catch (e) {
    console.error("bot check failed", e && e.message);
    return false;
  }
}

// KV is no exact counter, a burst can get a few more through; a Durable Object if that ever matters.
async function underLimit(env, key, max) {
  const n = Number(await env.LICENSES.get(key)) || 0;
  if (n >= max) return false;
  await env.LICENSES.put(key, String(n + 1), { expirationTtl: 86400 });
  return true;
}

export async function orderSend(request, env) {
  const body = await readCapped(request, 16 * 1024);
  if (body === null) return new Response("Payload too large", { status: 413 });
  const f = new URLSearchParams(body);
  const { order, error } = readOrder(f);
  const T = say(order.lang);
  if (error) return form(env, order.lang, order, error);
  if (!(await isHuman(env, f.get("cf-turnstile-response"), request))) return form(env, order.lang, order, T("The check against bots did not work. Please send it again.", "Die Prüfung gegen Bots hat nicht geklappt. Bitte schick es noch einmal ab."));
  if (EU.includes(order.country) && order.country !== "DE") {
    const valid = await vatIsValid(order.vat);
    if (valid === false) return form(env, order.lang, order, T("The EU does not know this VAT number. Please check it.", "Die EU kennt diese USt-IdNr. nicht. Bitte prüf sie."));
    if (valid === null) order.review = "USt-IdNr. ließ sich nicht prüfen (VIES antwortet nicht)";
  }
  const day = new Date().toISOString().slice(0, 10);
  if (!(await underLimit(env, `limit:${day}:${order.email.toLowerCase()}`, PER_ADDRESS)) || !(await underLimit(env, `limit:${day}`, PER_DAY)))
    return form(env, order.lang, order, T(`Too many orders for today. Please write to ${US}.`, `Zu viele Bestellungen für heute. Bitte schreib an ${US}.`));
  const token = b64url(crypto.getRandomValues(new Uint8Array(32)));
  await env.LICENSES.put(`order:${token}`, JSON.stringify(order), { expirationTtl: DAYS * 86400 });
  // Nothing the form was filled with stands in this email: the address may belong to somebody else.
  const p = PACKAGES[order.package];
  await mail(env, {
    to: order.email,
    lang: order.lang,
    subject: T("Please confirm your order", "Bitte bestätigt eure Bestellung"),
    title: T("Please confirm your order", "Bitte bestätigt eure Bestellung"),
    lead: T("Have a quick look at it first. After that you pay online by card, or by bank transfer within 14 days.", "Seht sie euch kurz an. Danach bezahlt ihr sofort online mit Karte oder überweist in 14 Tagen."),
    facts: [
      [T("Package", "Paket"), p[order.lang]],
      [T("Price", "Preis"), `${euro(totalCents(order) / 100, order.lang)} ${T("a year", "im Jahr")}${taxOf(order).rate ? T(", 19% VAT included", ", mit 19\u00a0% Umsatzsteuer") : ""}`],
    ],
    button: [T("Check the order", "Bestellung prüfen"), `https://license.noforgetti.com/order/confirm?t=${token}`],
    small: [T("The link works for two days. You did not order anything? Then ignore this email, nothing happens.", "Der Link gilt zwei Tage. Ihr habt nichts bestellt? Dann ignoriert diese E-Mail, es passiert nichts.")],
  });
  return page(
    T("Look into your inbox", "Schaut in euer Postfach"),
    `<p>${T(`We sent a link to <b>${esc(order.email)}</b>. Open it, check the order and confirm it. Then you can pay.`, `Wir haben einen Link an <b>${esc(order.email)}</b> geschickt. Öffnet ihn, prüft die Bestellung und bestätigt sie. Dann könnt ihr bezahlen.`)}</p>
     <p class="small">${T("Nothing after a few minutes? Look into the spam folder or write to", "Nach ein paar Minuten nichts da? Schaut im Spam-Ordner nach oder schreibt an")} <a href="mailto:${US}">${US}</a>.</p>`,
    "",
    order.lang,
  );
}

// ---------- confirming ----------

// Help for a company is taxed where the company sits: 19 % in Germany, by the customer in the rest of the EU, not here otherwise.
export function taxOf(o) {
  if (o.country === "DE") return { rate: 19, exempt: "none", note: "" };
  if (EU.includes(o.country)) return { rate: 0, exempt: "reverse", note: "Steuerschuldnerschaft des Leistungsempfängers (reverse charge)." };
  return { rate: 0, exempt: "none", note: "Nicht in Deutschland steuerbare Leistung (not subject to German VAT)." };
}

const totalCents = (o) => PACKAGES[o.package].net * (100 + taxOf(o).rate);

async function load(env, token) {
  const v = /^[A-Za-z0-9_-]{43}$/.test(token || "") ? await env.LICENSES.get(`order:${token}`) : null;
  return v ? JSON.parse(v) : null;
}

function expired(lang) {
  const T = say(lang);
  return page(
    T("This link has expired", "Der Link ist abgelaufen"),
    `<p>${T("It works for two days. Nothing was ordered.", "Er gilt zwei Tage. Bestellt wurde nichts.")}</p><p><a class="button" href="/order?lang=${lang}">${T("Order again", "Neu bestellen")}</a></p>`,
    "",
    lang,
    404,
  );
}

export async function orderConfirm(url, env, request) {
  const token = url.searchParams.get("t");
  const o = await load(env, token);
  if (!o) return expired(langOf(url, request));
  if (o.done) return ordered(o);
  const T = say(o.lang);
  const p = PACKAGES[o.package];
  const tax = taxOf(o);
  const row = (k, v) => (v ? `<dt>${k}</dt><dd>${v}</dd>` : "");
  const country = new Intl.DisplayNames([o.lang], { type: "region" }).of(o.country);
  // Opening the link orders nothing: mail filters open links too. Only the button does.
  return page(
    T("Check your order", "Prüft eure Bestellung"),
    `<dl>${row(T("Package", "Paket"), `${p[o.lang]}, ${T("one year", "ein Jahr")}`)}
     ${row(T("Company", "Firma"), esc(o.company))}
     ${row(T("Address", "Anschrift"), [o.extra, o.street, `${o.zip} ${o.city}`, country].filter(Boolean).map(esc).join("<br>"))}
     ${row(T("VAT number", "USt-IdNr."), esc(o.vat))}
     ${row(T("Order number", "Bestellnummer"), esc(o.reference))}
     ${row(T("Invoice to", "Rechnung an"), esc(o.email))}
     ${row(T("Price", "Preis"), euro(p.net, o.lang))}
     ${row(T("VAT", "Umsatzsteuer"), tax.rate ? `${euro((p.net * tax.rate) / 100, o.lang)} (${tax.rate} %)` : T("none on this invoice", "keine auf dieser Rechnung"))}
     ${row(`<b>${T("Total", "Gesamt")}</b>`, `<b>${euro(totalCents(o) / 100, o.lang)}</b>`)}</dl>
     <form method="post" action="/order/place"><input type="hidden" name="t" value="${esc(token)}"><button class="button">${T("Order and pay", "Zahlungspflichtig bestellen")}</button></form>
     <p class="small">${T(`Next you pay online by card, or by bank transfer within 14 days. The package renews every year at the same price; we remind you at least six weeks before, and you can cancel until the last day. <a href="${TERMS}#english">Terms</a>`, `Danach bezahlt ihr sofort online mit Karte oder überweist in 14 Tagen. Das Paket verlängert sich jedes Jahr zum gleichen Preis; wir erinnern euch mindestens sechs Wochen vorher, und kündigen könnt ihr bis zum letzten Tag. <a href="${TERMS}">Bedingungen</a>`)}</p>
     <p class="small">${T("Something wrong?", "Stimmt etwas nicht?")} <a href="/order?lang=${o.lang}&package=${o.package}">${T("Start again", "Neu anfangen")}</a></p>`,
    "",
    o.lang,
  );
}

function ordered(o) {
  const T = say(o.lang);
  return page(
    T("Thank you for your order", "Danke für eure Bestellung"),
    o.url
      ? `<p>${T("Pay online by card now, or by bank transfer within 14 days. The next page has both, and the invoice as a PDF.", "Bezahlt jetzt online mit Karte oder überweist in 14 Tagen. Auf der nächsten Seite findet ihr beides, dazu die Rechnung als PDF.")}</p><p><a class="button" href="${esc(o.url)}">${T("Continue to payment", "Weiter zur Zahlung")}</a></p>
         <p>${T(`The invoice is also on its way to <b>${esc(o.email)}</b>.`, `Die Rechnung ist auch unterwegs an <b>${esc(o.email)}</b>.`)}</p>
         <p>${T("Your support starts now: just write to", "Euer Support beginnt jetzt: Schreibt einfach an")} <a href="mailto:${US}">${US}</a>. ${T("Once the money has arrived, the licence file with your company's name comes by email.", "Sobald das Geld da ist, kommt die Lizenzdatei mit eurem Firmennamen per E-Mail.")}</p>`
      : `<p>${T(`Your order has arrived. We send the invoice to <b>${esc(o.email)}</b>.`, `Eure Bestellung ist da. Die Rechnung schicken wir an <b>${esc(o.email)}</b>.`)}</p>`,
    "",
    o.lang,
  );
}

export async function orderPlace(request, env) {
  const body = await readCapped(request, 1024);
  const token = new URLSearchParams(body || "").get("t");
  const o = await load(env, token);
  if (!o) return expired(langOf(new URL(request.url), request));
  if (o.done) return ordered(o);
  let made = null;
  let problem = o.review || (ready(env) ? "" : "Automatische Rechnungen sind noch nicht eingeschaltet");
  if (!problem) {
    try {
      made = await invoice(o, env, token);
    } catch (e) {
      problem = String((e && e.message) || e);
      console.error("order: no invoice", problem);
    }
  }
  const p = PACKAGES[o.package];
  const notice = {
    to: US,
    replyTo: o.email,
    lang: "de",
    subject: made ? `Bestellt: ${p.de}, ${o.company}` : `Bitte Rechnung schicken: ${p.de}, ${o.company}`,
    title: made ? "Neue Bestellung" : "Bitte Rechnung schicken",
    lead: made ? "Die Rechnung ist raus. Du musst nichts tun." : "Eine Bestellung ist da, aber die Rechnung ging nicht von allein raus.",
    facts: [
      ["Grund", problem],
      ["Paket", `${p.de}, ${euro(totalCents(o) / 100, "de")} mit Steuer`],
      ["Firma", [o.company, o.extra, o.street, `${o.zip} ${o.city}`, new Intl.DisplayNames(["de"], { type: "region" }).of(o.country)].filter(Boolean).join("\n")],
      ["E-Mail", o.email],
      ["USt-IdNr.", o.vat],
      ["Bestellnummer", o.reference],
      ["Personen", String(o.people)],
      ["Sprache", o.lang === "de" ? "Deutsch" : "Englisch"],
    ],
    button: made ? [`Rechnung ${made.number}`, made.url] : ["Stripe öffnen", "https://dashboard.stripe.com/invoices"],
    foot: "Deine Antwort auf diese E-Mail geht direkt an den Kunden.",
  };
  // Without an invoice this email is the only trace of the order, so then its failure must show.
  if (made) await mail(env, notice).catch((e) => console.error("order: no notice", e && e.message));
  else await mail(env, notice);
  const done = { ...o, done: true, url: made ? made.url : "" };
  await env.LICENSES.put(`order:${token}`, JSON.stringify(done), { expirationTtl: DAYS * 86400 });
  return ordered(done);
}

// ---------- Stripe ----------

// SELLER is the full name and address of the seller, which a German invoice must carry.
export const ready = (env) => !!(env.STRIPE_KEY && env.SELLER && env.SUPPORT_PRICES && env.TAX_RATE && env.ACCOUNT_TAX_IDS);

export function flat(d, prefix = "") {
  return Object.entries(d).flatMap(([k, v]) => {
    const key = prefix ? `${prefix}[${k}]` : k;
    return v && typeof v === "object" ? flat(v, key) : v === undefined || v === "" ? [] : [[key, String(v)]];
  });
}

async function stripe(env, method, path, data, step) {
  for (let tries = 0; ; tries++) {
    let r, j;
    try {
      r = await fetch(`https://api.stripe.com/v1/${path}`, {
        method,
        headers: { authorization: `Bearer ${env.STRIPE_KEY}`, "stripe-version": "2026-04-22.dahlia", "idempotency-key": step },
        body: data ? new URLSearchParams(flat(data)) : undefined,
        signal: AbortSignal.timeout(20000),
      });
      j = await r.json();
    } catch (e) {
      // No answer does not mean that nothing happened. Asked once more with the same key, Stripe tells what it did.
      if (tries) throw e;
      continue;
    }
    if (r.ok) return j;
    // 409: the button was pressed twice and the first request still runs. The same key then gets the same answer.
    if (r.status !== 409 || tries === 5) throw new Error(`Stripe ${method} ${path}: ${r.status} ${(j.error && j.error.message) || ""}`);
    await new Promise((ok) => setTimeout(ok, 1000));
  }
}

export async function invoice(o, env, token) {
  const step = (s) => `order-${token}-${s}`; // pressing the button again never makes a second invoice
  const tax = taxOf(o);
  const customer = await stripe(env, "POST", "customers", {
    name: o.company,
    email: o.email,
    address: { line1: o.street, line2: o.extra, postal_code: o.zip, city: o.city, country: o.country },
    preferred_locales: [o.lang],
    tax_exempt: tax.exempt,
    tax_id_data: o.vat ? [{ type: "eu_vat", value: o.vat }] : [],
    invoice_settings: {
      footer: [
        say(o.lang)(`Thank you for using Noforgetti! Questions? Just write to ${US}.`, `Danke, dass ihr Noforgetti nutzt! Fragen? Schreibt einfach an ${US}.`),
        env.SELLER,
        tax.note,
        `${o.lang === "de" ? "Bedingungen" : "Terms"}: ${TERMS}`,
      ].filter(Boolean).join("\n"),
      custom_fields: o.reference ? [{ name: o.lang === "de" ? "Bestellnummer" : "Order number", value: o.reference }] : [],
    },
  }, step("customer"));
  const sub = await stripe(env, "POST", "subscriptions", {
    customer: customer.id,
    items: [{ price: JSON.parse(env.SUPPORT_PRICES)[o.package] }],
    default_tax_rates: tax.rate ? [env.TAX_RATE] : [],
    collection_method: "send_invoice",
    days_until_due: 14,
    payment_settings: {
      // Stripe's invoice page offers both: a card for whoever wants to pay at once, and a bank transfer.
      payment_method_types: ["card", "customer_balance"],
      payment_method_options: { customer_balance: { funding_type: "bank_transfer", bank_transfer: { type: "eu_bank_transfer", eu_bank_transfer: { country: "DE" } } } },
    },
    invoice_settings: { account_tax_ids: env.ACCOUNT_TAX_IDS.split(",") },
    metadata: { plan: "professional", people: o.people, lang: o.lang },
    expand: ["latest_invoice"],
  }, step("subscription"));
  let inv = sub.latest_invoice;
  try {
    if (inv.total !== totalCents(o)) throw new Error(`the invoice says ${inv.total} cents, the page said ${totalCents(o)}`);
    if (inv.status === "draft") {
      inv = await stripe(env, "POST", `invoices/${inv.id}/finalize`, null, step("finalize")).catch(async (e) => {
        // No answer does not mean no invoice: an open one is on its way to the customer, and a second must not follow.
        const now = await stripe(env, "GET", `invoices/${inv.id}`, null, step("look")).catch(() => ({}));
        if (now.status !== "open") throw e;
        return now;
      });
    }
  } catch (e) {
    // Otherwise Stripe would send the draft by itself an hour later.
    await stripe(env, "DELETE", `subscriptions/${sub.id}`, null, step("cancel")).catch((x) => console.error("order: not cancelled", x.message));
    throw e;
  }
  // Stripe emails every finalized invoice by itself; sending it here too would send it twice.
  return { url: inv.hosted_invoice_url, number: inv.number, subscription: sub.id };
}

// ---------- emails ----------

// Sent once, when the first invoice of a package is paid.
export function licenceMail(env, rec) {
  const T = say(rec.lang);
  return mail(env, {
    to: rec.email,
    lang: rec.lang,
    subject: T("Your Noforgetti licence file", "Eure Noforgetti-Lizenzdatei"),
    title: T("Thank you, your payment is here", "Danke, eure Zahlung ist da"),
    lead: T(`The licence file for ${rec.name} is attached. A double-click loads it into Noforgetti.`, `Im Anhang ist die Lizenzdatei für ${rec.name}. Ein Doppelklick lädt sie in Noforgetti.`),
    button: [T("Set it up for the whole company", "Für die ganze Firma einrichten"), T("https://noforgetti.com/deploy/", "https://noforgetti.com/de/verteilen/")],
    small: [T("Renewals reach the app by themselves.", "Verlängerungen kommen von selbst in der App an.")],
    attachments: [{ filename: "noforgetti.nflicense", type: "application/json", disposition: "attachment", content: new TextEncoder().encode(rec.file) }],
  });
}

// Runs every day. The terms promise a reminder at least six weeks before a package renews; Stripe sends none.
export async function remind(env, now = Date.now() / 1000) {
  let cursor;
  do {
    const list = await env.LICENSES.list({ prefix: "sub:", cursor });
    for (const { name } of list.keys) {
      try {
        const rec = JSON.parse((await env.LICENSES.get(name)) || "null");
        const days = rec && (rec.periodEnd - now) / 86400;
        if (!rec || !rec.package || rec.ended || rec.cancelled || days > 49 || days <= 0 || rec.reminded === rec.periodEnd) continue;
        const T = say(rec.lang);
        const date = new Intl.DateTimeFormat(rec.lang === "de" ? "de-DE" : "en-GB", { dateStyle: "long", timeZone: "Europe/Berlin" }).format(rec.periodEnd * 1000);
        await mail(env, {
          to: rec.email,
          lang: rec.lang,
          subject: T(`Your support package renews on ${date}`, `Euer Support-Paket verlängert sich am ${date}`),
          title: T("Your support package renews", "Euer Support-Paket verlängert sich"),
          lead: T(`The next year starts on ${date}, at the same price. You do not have to do anything, the invoice comes by email.`, `Am ${date} beginnt das nächste Jahr, zum gleichen Preis. Ihr müsst nichts tun, die Rechnung kommt per E-Mail.`),
          button: [T("View or cancel", "Ansehen oder kündigen"), env.PORTAL_URL],
          small: [T(`You can cancel until ${date}.`, `Kündigen könnt ihr bis zum ${date}.`)],
        });
        await env.LICENSES.put(name, JSON.stringify({ ...rec, reminded: rec.periodEnd }));
      } catch (e) {
        console.error("reminder failed", e && e.message); // tomorrow it is tried again
      }
    }
    cursor = list.list_complete ? undefined : list.cursor;
  } while (cursor);
}
