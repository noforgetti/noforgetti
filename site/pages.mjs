// Every page beyond the plumbing, in English (at /) and German (at /de/):
//   - HTML sources with German texts as JSON: index.html and pages/*.html (readSource/localize in site.mjs);
//   - Markdown pages in pages/<id>.<lang>.md (help topics, task pages, legal pages, comparisons);
//   - the profession pages, written as data in professions.mjs;
//   plus the sitemap, the help search index and a check that no link on the site is dead.
import { readFileSync, writeFileSync, mkdirSync, existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import MarkdownIt from "./vendor/markdown-it.mjs";
import { SITE, REPO, RELEASED, UPDATED, T, esc, stripTags, expand, readSource, localize, dateLong } from "./site.mjs";
import { makeChrome } from "./chrome.mjs";
import { PROFESSIONS } from "./professions.mjs";

const LANGS = ["en", "de"];
const HTML_PAGES = [
  { id: "home", file: "index.html", path: { en: "/", de: "/de/" } },
  { id: "business", file: "pages/business.html", path: { en: "/business/", de: "/de/firmen/" }, nav: "business", section: null },
  { id: "help", file: "pages/help.html", path: { en: "/help/", de: "/de/hilfe/" }, nav: "help", section: null },
  { id: "solutions", file: "pages/solutions.html", path: { en: "/solutions/", de: "/de/loesungen/" }, section: null },
];

// GitHub's heading ids (letters of any script kept), so the headings of every page can be linked.
const anchorId = (text) => text.toLowerCase().trim().replace(/<[^>]+>/g, "").replace(/[^\p{L}\p{N}\s_-]/gu, "").replace(/\s/g, "-");

function markdown(rewriteLink) {
  const md = new MarkdownIt({ html: true, linkify: true, typographer: false });
  md.core.ruler.push("heading_ids", (state) => {
    const seen = new Map();
    state.tokens.forEach((token, i) => {
      if (token.type !== "heading_open") return;
      const base = anchorId(state.tokens[i + 1].content);
      const n = seen.get(base) ?? 0;
      seen.set(base, n + 1);
      token.attrSet("id", n ? `${base}-${n}` : base);
    });
  });
  const link = md.renderer.rules.link_open ?? ((tokens, i, options, env, self) => self.renderToken(tokens, i, options));
  md.renderer.rules.link_open = (tokens, i, options, env, self) => {
    const href = tokens[i].attrGet("href");
    if (href) tokens[i].attrSet("href", rewriteLink(href));
    if (/^https?:\/\//.test(tokens[i].attrGet("href") ?? "") && !tokens[i].attrGet("href").startsWith(SITE)) tokens[i].attrSet("rel", "noopener");
    return link(tokens, i, options, env, self);
  };
  // `--with-models` stays on one line; a browser would break it after the dashes.
  md.renderer.rules.code_inline = (tokens, i) => `<code>${md.utils.escapeHtml(tokens[i].content).replace(/--[\w-]+/g, '<span class="nb">$&</span>')}</code>`;
  const image = md.renderer.rules.image;
  md.renderer.rules.image = (tokens, i, options, env, self) => {
    tokens[i].attrSet("loading", "lazy");
    return image(tokens, i, options, env, self);
  };
  return md;
}

function frontmatter(text, file) {
  const m = text.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/);
  if (!m) throw new Error(`${file}: no frontmatter`);
  const data = Object.fromEntries(m[1].split(/\r?\n/).filter((l) => l.includes(":")).map((l) => {
    const at = l.indexOf(":");
    return [l.slice(0, at).trim(), l.slice(at + 1).trim().replace(/^["']|["']$/g, "")];
  }));
  for (const key of ["id", "slug", "title", "description", "kind"]) if (!data[key]) throw new Error(`${file}: frontmatter needs ${key}`);
  return { data, body: text.slice(m[0].length) };
}

const logoUrl = `${SITE}/icon-512.png`;
const org = { "@type": "Organization", "@id": `${SITE}/#org`, name: "Noforgetti", url: `${SITE}/`, logo: logoUrl, sameAs: [REPO] };
const crumbs = (lang, trail) => ({ "@type": "BreadcrumbList", itemListElement: trail.map(([name, path], i) => ({ "@type": "ListItem", position: i + 1, name, item: SITE + path })) });
const earlier = (updated) => (updated && updated < UPDATED ? updated : UPDATED);
const article = (lang, { title, description, path, updated }) => ({ "@type": "Article", headline: title, description, inLanguage: lang, url: SITE + path,
  mainEntityOfPage: SITE + path, datePublished: earlier(updated), dateModified: updated ?? UPDATED, author: { "@id": `${SITE}/#org` }, publisher: { "@id": `${SITE}/#org` } });
const graph = (...nodes) => ({ "@context": "https://schema.org", "@graph": nodes });

// The visible date and publisher every subpage carries (also in its structured data).
const stamp = (lang, updated) => `<p class="stamp">${T(lang, "Last updated", "Zuletzt aktualisiert")}: <time datetime="${updated}">${dateLong(lang, updated)}</time> · ${T(lang, "Published by", "Herausgeber")}: Noforgetti</p>`;

const crumbHtml = (lang, trail) => `<nav class="crumbs" aria-label="${T(lang, "Breadcrumb", "Brotkrumen")}">${trail.map(([name, path], i) => i === trail.length - 1 ? `<span aria-current="page">${esc(name)}</span>` : `<a href="${path}">${esc(name)}</a>`).join("")}</nav>`;

// The questions on a page, also as FAQPage data. Google stopped showing the rich result in May 2026,
// but assistants still read the markup. Built from the visible text, so the two never differ.
function faqData(html) {
  const items = [...html.matchAll(/<details class="qa"[^>]*><summary[^>]*>([\s\S]*?)<\/summary>\s*<p>([\s\S]*?)<\/p>/g)]
    .map(([, q, a]) => ({ "@type": "Question", name: stripTags(q), acceptedAnswer: { "@type": "Answer", text: stripTags(a) } }));
  return items.length ? { "@type": "FAQPage", mainEntity: items } : null;
}

function write(out, path, html) {
  const dir = join(out, ...path.split("/").filter(Boolean));
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "index.html"), html);
}

// ---- Loading ----------------------------------------------------------------------------------------------

function loadWritten(dir) {
  const byId = new Map();
  for (const file of readdirSync(dir).filter((f) => /\.(en|de)\.md$/.test(f))) {
    const lang = file.endsWith(".de.md") ? "de" : "en";
    const { data, body } = frontmatter(readFileSync(join(dir, file), "utf8"), file);
    if (data.description.length > 160) throw new Error(`${file}: description longer than 160 characters`);
    if (!byId.has(data.id)) byId.set(data.id, {});
    byId.get(data.id)[lang] = { ...data, body: expand(body, lang), title: expand(data.title, lang), description: expand(data.description, lang), file };
  }
  for (const [id, langs] of byId) if (!langs.en || !langs.de) throw new Error(`site/pages: ${id} needs both an .en.md and a .de.md file`);
  return byId;
}

function loadHtml(here) {
  return HTML_PAGES.map((p) => {
    const { en, de } = readSource(readFileSync(join(here, p.file), "utf8"), p.file);
    return { ...p, langs: Object.fromEntries(LANGS.map((lang) => {
      const html = expand(localize(en, de, lang, p.file).replace(/\{\{url\}\}/g, encodeURIComponent(SITE + p.path[lang])), lang);
      const title = stripTags(html.match(/<title[^>]*>([\s\S]*?)<\/title>/)?.[1] ?? "");
      const description = html.match(/<meta name="description"[^>]*content="([^"]*)"/)?.[1] ?? "";
      const main = html.match(/<main[\s\S]*<\/main>/)?.[0];
      if (!title || !description || !main) throw new Error(`${p.file}: needs <title>, <meta name="description"> and <main>`);
      return [lang, { title, description: stripTags(description), main }];
    })) };
  });
}

// ---- Page types -----------------------------------------------------------------------------------------

const homeSchema = (lang) => graph(
  org,
  { "@type": "WebSite", "@id": `${SITE}/#site`, name: "Noforgetti", url: `${SITE}/`, inLanguage: ["de", "en"], publisher: { "@id": `${SITE}/#org` } },
  { "@type": "SoftwareApplication", name: "Noforgetti", applicationCategory: "BusinessApplication", operatingSystem: expand("{{osLd}}", lang),
    description: T(lang, "Records calls, transcribes them on your own computer and writes notes as plain text files. No bot, no upload.",
      "Nimmt Gespräche auf, transkribiert sie auf dem eigenen Rechner und schreibt Notizen als einfache Textdateien. Ohne Bot, ohne Upload."),
    offers: [
      { "@type": "Offer", name: T(lang, "Free, open source", "Kostenlos, Open Source"), price: "0", priceCurrency: "EUR" },
      { "@type": "Offer", name: T(lang, "Support package for companies", "Support-Paket für Firmen"), price: "490", priceCurrency: "EUR", description: T(lang, "from, per year for the whole company", "ab, pro Jahr für die ganze Firma") }],
    isAccessibleForFree: true, license: `${REPO}/blob/main/LICENSE`, codeRepository: REPO, ...(RELEASED ? { downloadUrl: `${REPO}/releases/latest` } : {}),
    publisher: { "@id": `${SITE}/#org` } });

// href="@id" in a source is the address of that page in this language; data-copy="@id" its full address.
function resolveAt(html, lang, registry, file) {
  const to = (id) => {
    if (!registry.has(id)) throw new Error(`${file}: no page "${id}"`);
    return registry.get(id)[lang];
  };
  return html.replace(/href="@([\w-]+)(#[^"]*)?"/g, (all, id, frag) => `href="${to(id)}${frag ?? ""}"`)
    .replace(/data-copy="@([\w-]+)"/g, (all, id) => `data-copy="${SITE}${to(id)}"`);
}

function renderHtmlPage(chrome, out, p, registry) {
  for (const lang of LANGS) {
    const { title, description } = p.langs[lang];
    const main = resolveAt(p.langs[lang].main, lang, registry, p.file);
    const path = p.path[lang];
    const alternates = { en: p.path.en, de: p.path.de };
    const trail = [[T(lang, "Home", "Start"), lang === "de" ? "/de/" : "/"], ...(p.id === "home" ? [] : [[title.replace(/ · Noforgetti$/, ""), path]])];
    const body = p.id === "home" ? main : main.replace(/<\/main>\s*$/, `<div class="wrap">${stamp(lang, UPDATED)}</div></main>`);
    const faq = faqData(body);
    const schema = p.id === "home" ? homeSchema(lang)
      : graph(org, crumbs(lang, trail), article(lang, { title, description, path }), ...(faq ? [faq] : []));
    write(out, path, chrome.page({ lang, title, description, path, alternates, current: p.nav ?? "", main: body, schema, ogType: p.id === "home" ? "website" : "article" }));
  }
}

const SECTION_LABEL = { help: ["Help", "Hilfe", "help"], solution: ["Solutions", "Lösungen", "solutions"], business: ["For companies", "Für Firmen", "business"], privacy: ["For companies", "Für Firmen", "business"] };

function renderWritten(chrome, out, id, langs, helpPages, registry) {
  const alternates = { en: pageUrl(langs.en.slug, "en"), de: pageUrl(langs.de.slug, "de") };
  for (const lang of LANGS) {
    const p = langs[lang];
    const path = alternates[lang];
    const rewrite = (href) => (href.startsWith("@") ? registry.get(href.slice(1).split("#")[0])?.[lang] + (href.includes("#") ? "#" + href.split("#")[1] : "") : href);
    const html = markdown(rewrite).render(p.body);
    const [enLabel, deLabel, sectionId] = SECTION_LABEL[p.kind] ?? ["Noforgetti", "Noforgetti", null];
    const label = T(lang, enLabel, deLabel);
    const home = [T(lang, "Home", "Start"), lang === "de" ? "/de/" : "/"];
    const trail = p.kind === "help" ? [home, [label, registry.get("help")[lang]], [p.title, path]]
      : p.kind === "solution" ? [home, [label, registry.get("solutions")[lang]], [p.title, path]]
      : [home, [p.title, path]];
    const updated = p.updated ?? UPDATED;
    const isHelp = p.kind === "help";
    const pageTitle = p.title.length + 13 <= 60 && !p.title.includes("Noforgetti") ? `${p.title} · Noforgetti` : p.title;
    let side = "", sideMobile = "", pager = "";
    if (isHelp) {
      const list = helpPages;
      const i = list.findIndex((h) => h.id === id);
      // The list is short names ("Gespräche und Notizen", not "… in Noforgetti"); on a phone it folds into one line.
      const short = (t) => esc(t.replace(/ (in|with|mit) Noforgetti$/, ""));
      const items = `<li><a href="${registry.get("help")[lang]}">${T(lang, "Overview", "Übersicht")}</a></li>` +
        list.map((h) => `<li><a href="${registry.get(h.id)[lang]}"${h.id === id ? ' aria-current="page"' : ""}>${short(h[lang].title)}</a></li>`).join("");
      side = `<nav class="side" aria-label="${T(lang, "Help", "Hilfe")}"><h2>${T(lang, "Help", "Hilfe")}</h2><ol>${items}</ol></nav>`;
      sideMobile = `<details class="side-m"><summary>${T(lang, "All help topics", "Alle Hilfethemen")}</summary><ol>${items}</ol></details>`;
      const prev = list[i - 1], next = list[i + 1];
      pager = `<div class="pager">${prev ? `<a href="${registry.get(prev.id)[lang]}"><small>${T(lang, "Previous", "Zurück")}</small>${esc(prev[lang].title)}</a>` : ""}` +
        `${next ? `<a class="next" href="${registry.get(next.id)[lang]}"><small>${T(lang, "Next", "Weiter")}</small>${esc(next[lang].title)}</a>` : ""}</div>`;
    }
    const cta = p.kind === "solution" ? `<div class="cta-band"><p>${RELEASED ? T(lang, "Free and open source. Download Noforgetti.", "Kostenlos und Open Source. Noforgetti laden.") : T(lang, "Free and open source. Version 1.0 is coming soon.", "Kostenlos und Open Source. Version 1.0 kommt bald.")}</p><div class="cta" data-dl></div></div>` : "";
    const main = `<main id="main"><div class="wrap doc${isHelp ? " has-side" : ""}">${side}<article>${crumbHtml(lang, trail)}${sideMobile}<h1>${esc(p.title)}</h1>` +
      `<div class="prose">${html}</div>${pager}${cta}${stamp(lang, updated)}</article></div></main>`;
    const faq = faqData(html);
    const schema = graph(org, crumbs(lang, trail), article(lang, { title: p.title, description: p.description, path, updated }), ...(faq ? [faq] : []));
    write(out, path, chrome.page({ lang, title: pageTitle, description: p.description, path, alternates, current: p.kind === "business" || p.kind === "privacy" ? "business" : p.kind === "help" ? "help" : "", main, schema, ogType: "article" }));
  }
  return alternates;
}
const pageUrl = (slug, lang) => (lang === "de" ? `/de/${slug}/` : `/${slug}/`);

// A profession page: the same five blocks on every one.
function renderProfession(chrome, out, p, registry) {
  for (const lang of LANGS) {
    const c = p[lang];
    const path = registry.get(p.id)[lang];
    const trail = [[T(lang, "Home", "Start"), lang === "de" ? "/de/" : "/"], [T(lang, "Solutions", "Lösungen"), registry.get("solutions")[lang]], [c.crumb, path]];
    const tile = (t, cls) => `<article class="tile ${cls}"><h3>${esc(t[0])}</h3><p>${esc(t[1])}</p></article>`;
    const quote = c.quote ? `<section class="sec wrap"><div class="quote rv"><p>${esc(c.quote.text)}</p><cite>${esc(c.quote.cite)}${c.quote.url ? ` · <a href="${c.quote.url}" rel="noopener">${T(lang, "Source", "Quelle")}</a>` : ""}</cite></div></section>` : "";
    const faq = c.faq.map(([q, a]) => `<details class="qa"><summary>${esc(q)}</summary><p>${esc(a)}</p></details>`).join("\n    ");
    const main = `<main id="main">
<section class="page-hero wrap">
  ${crumbHtml(lang, trail)}
  <div class="eyebrow">${esc(c.eyebrow)}</div>
  <h1>${esc(c.h1)}</h1>
  <p class="sub">${esc(c.sub)}</p>
  <div class="cta" data-dl></div>
  <p class="cta-note">${esc(c.note)}</p>
</section>
<section class="sec wrap">
  <div class="bento b4">
    <article class="tile ink w4 hero-tile">
      <div class="eyebrow">${T(lang, "Private", "Privat")}</div>
      <h3>${esc(c.big[0])}</h3>
      <p>${esc(c.big[1])}</p>
      <div class="flow"><div class="zero">0</div><div class="zero-l"><span>${T(lang, "uploads", "Uploads")}</span><small>${esc(c.big[2])}</small></div></div>
    </article>
    ${tile(c.tiles[0], "soft w3")}
    ${tile(c.tiles[1], "soft w3")}
    ${tile(c.tiles[2], "soft w3")}
    ${tile(c.tiles[3], "soft w3")}
  </div>
</section>
${quote}
<section class="sec wrap">
  <div class="sec-head rv"><h2>${esc(c.remains[0])}</h2><p>${esc(c.remains[1])}</p></div>
  <div class="faq">
    ${faq}
  </div>
</section>
<section class="closing wrap">
  <h2 class="rv">${T(lang, "Free, for as long as you like.", "Kostenlos, so lange du willst.")}</h2>
  <div class="cta" data-dl></div>
  <p class="cta-note"><a href="${registry.get("solutions")[lang]}">${T(lang, "All solutions", "Alle Lösungen")}</a></p>
  <div class="wrap">${stamp(lang, UPDATED)}</div>
</section>
</main>`;
    const faqLd = faqData(main);
    const schema = graph(org, crumbs(lang, trail), article(lang, { title: c.title, description: c.description, path }), ...(faqLd ? [faqLd] : []));
    write(out, path, chrome.page({ lang, title: c.title, description: c.description, path, alternates: registry.get(p.id), current: "", main, schema, ogType: "article" }));
  }
}

// ---- Help search: one small index per language, read by site.js ---------------------------------------

function searchIndex(out, helpPages, registry) {
  for (const lang of LANGS) {
    const rows = helpPages.map((h) => {
      const body = markdown((x) => x).render(h[lang].body);
      return { t: h[lang].title, u: registry.get(h.id)[lang], x: stripTags(body).slice(0, 8000) };
    });
    writeFileSync(join(out, `help-search-${lang}.json`), JSON.stringify(rows));
  }
}

// ---- Sitemap and link check ----------------------------------------------------------------------------

function sitemap(out, pages) {
  const entry = (loc, pair, updated) => `  <url>\n    <loc>${SITE}${loc}</loc>\n    <lastmod>${updated}</lastmod>\n` +
    Object.entries(pair).map(([l, p]) => `    <xhtml:link rel="alternate" hreflang="${l}" href="${SITE}${p}"/>`).join("\n") +
    `\n    <xhtml:link rel="alternate" hreflang="x-default" href="${SITE}${pair.en}"/>\n  </url>`;
  const urls = pages.flatMap(({ pair, updated }) => Object.entries(pair).map(([lang, loc]) => entry(loc, pair, updated[lang])));
  writeFileSync(join(out, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${urls.join("\n")}\n</urlset>\n`);
}

// Every link inside the site must reach a page, file or heading that was built, so no dead link goes live.
export function checkLinks(out) {
  const files = [];
  const walk = (dir) => readdirSync(dir, { withFileTypes: true }).forEach((e) => (e.isDirectory() ? walk(join(dir, e.name)) : files.push(join(dir, e.name))));
  walk(out);
  const fileOf = (url) => {
    const path = join(out, ...decodeURIComponent(url).split("/").filter(Boolean));
    return url.endsWith("/") ? join(path, "index.html") : existsSync(path) ? path : join(path, "index.html");
  };
  const ids = new Map();
  const idsOf = (file) => {
    if (!ids.has(file)) ids.set(file, new Set([...readFileSync(file, "utf8").matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])));
    return ids.get(file);
  };
  const broken = new Set();
  for (const file of files.filter((f) => f.endsWith(".html"))) {
    const html = readFileSync(file, "utf8");
    // Two elements with one id: a link to the second reaches the first.
    const all = [...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);
    const twice = all.find((id, i) => all.indexOf(id) !== i);
    if (twice) broken.add(`id "${twice}" stands twice (in ${file.slice(out.length + 1)})`);
    for (const [, url, frag] of html.matchAll(/\s(?:href|src)="(\/(?!\/)[^"#?]*)(?:#([^"]*))?/g)) {
      if (url.startsWith("/images/") && !url.startsWith("/images/app/")) continue;
      const target = fileOf(url);
      if (!existsSync(target)) { broken.add(`${url} (in ${file.slice(out.length + 1)})`); continue; }
      if (frag && frag !== "_" && target.endsWith(".html") && !idsOf(target).has(decodeURIComponent(frag))) broken.add(`${url}#${frag} (in ${file.slice(out.length + 1)})`);
    }
    for (const [, frag] of html.matchAll(/\shref="#([^"]+)"/g)) {
      if (frag !== "_" && !idsOf(file).has(decodeURIComponent(frag))) broken.add(`#${frag} (in ${file.slice(out.length + 1)})`);
    }
  }
  if (broken.size) throw new Error(`Links to pages or headings that do not exist:\n  ${[...broken].join("\n  ")}`);
}

// ---- Everything --------------------------------------------------------------------------------------------

export function buildPages(out, here) {
  const written = loadWritten(join(here, "pages"));
  const htmlPages = loadHtml(here);
  const registry = new Map();
  for (const p of htmlPages) registry.set(p.id, p.path);
  for (const [id, langs] of written) registry.set(id, { en: pageUrl(langs.en.slug, "en"), de: pageUrl(langs.de.slug, "de") });
  for (const p of PROFESSIONS) registry.set(p.id, { en: pageUrl(p.slug.en, "en"), de: pageUrl(p.slug.de, "de") });
  for (const lang of LANGS) for (const p of PROFESSIONS) for (const k of ["title", "description", "crumb", "eyebrow", "h1", "sub", "note", "big", "tiles", "remains", "faq"]) {
    if (!p[lang]?.[k]) throw new Error(`professions: ${p.id} (${lang}) has no ${k}`);
  }
  const chrome = makeChrome(registry);

  const helpPages = [...written].filter(([, l]) => l.en.kind === "help").map(([id, l]) => ({ id, ...l, order: Number(l.en.order ?? 99) })).sort((a, b) => a.order - b.order);
  for (const p of htmlPages) renderHtmlPage(chrome, out, p, registry);
  for (const [id, langs] of written) renderWritten(chrome, out, id, langs, helpPages, registry);
  for (const p of PROFESSIONS) renderProfession(chrome, out, p, registry);
  searchIndex(out, helpPages, registry);

  const pages = [...registry].map(([id, pair]) => ({ pair, updated: Object.fromEntries(LANGS.map((lang) => [lang, written.get(id)?.[lang].updated ?? UPDATED])) }));
  sitemap(out, pages);
  return pages.length;
}
