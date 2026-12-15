// Builds the published website from site/index.html: the English page at / and the German one at
// de/, so search engines find both and German searches land on German text. No dependencies.
//
//   node site/build.mjs <out>      (pages.yml uses _site; to preview, serve <out> with any static server)
//
// German texts live in index.html as JSON (<script type="application/json" id="de">), keyed by the
// element's data-i18n="key" (its text) or data-i18n-<attribute>="key" (that attribute). A key
// without German text stops the build, so nothing ships half translated.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const out = process.argv[2];
if (!out) throw new Error("Usage: node site/build.mjs <out-folder>");

const source = readFileSync(join(here, "index.html"), "utf8");
const block = /\s*<!-- German texts for de\/[^>]*-->\s*<script type="application\/json" id="de">([\s\S]*?)<\/script>/;
const match = source.match(block);
if (!match) throw new Error("index.html has no German text block (id=\"de\").");
const DE = JSON.parse(match[1]);
const en = source.replace(block, "");
// Text that differs as a whole by language (imprint, privacy) sits between <!-- en --> and <!-- de -->
// markers; each page keeps only its own.
const only = (html, lang) => html
  .replace(new RegExp(`\\s*<!-- ${lang === "en" ? "de" : "en"} -->[\\s\\S]*?<!-- /${lang === "en" ? "de" : "en"} -->`, "g"), "")
  .replace(/\s*<!-- \/?(en|de) -->/g, "");

const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const german = (key) => {
  if (!(key in DE)) throw new Error(`No German text for "${key}" in index.html.`);
  return DE[key];
};
const swap = (text, from, to) => {
  if (!text.includes(from)) throw new Error(`Expected to find: ${from}`);
  return text.replace(from, to);
};

let de = en.replace('<html lang="en">', '<html lang="de">');
// Element text: data-i18n marks leaf elements whose whole text is replaced.
de = de.replace(/(<[^>]*\sdata-i18n="([\w-]+)"[^>]*>)[^<]*(?=<)/g, (_, open, key) => open + escape(german(key)));
// Attributes: data-i18n-content="key" replaces content="…", and so on.
de = de.replace(/<[^>]*\sdata-i18n-[\w-]+="[^"]*"[^>]*>/g, (tag) => {
  for (const [, attribute, key] of tag.matchAll(/\sdata-i18n-([\w-]+)="([\w-]+)"/g)) {
    tag = tag.replace(new RegExp(`\\s${attribute}="[^"]*"`), ` ${attribute}="${escape(german(key))}"`);
  }
  return tag;
});
// The redirect to de/ is for the English page only.
de = de.replace(/\s*<script data-en-only>[\s\S]*?<\/script>/, "");
// Its own address, one folder down.
de = de.replace(/(<link rel="canonical" href="[^"]*)"/, '$1de/"').replace(/(<meta property="og:url" content="[^"]*)"/, '$1de/"');
de = de.replace(/(src|href|poster)="(images\/|favicon\.|apple-touch-icon\.png|manifest\.webmanifest)/g, '$1="../$2');
// The switch now offers English.
de = swap(de,
  '<a class="lang js-lang" href="de/" hreflang="de" lang="de" data-lang="de" title="Deutsch">DE</a>',
  '<a class="lang js-lang" href="../" hreflang="en" lang="en" data-lang="en" title="English">EN</a>');

// The questions on the page, also as FAQPage data, in the page's own language: search engines and
// AI assistants read it directly. Built from the visible text, so the two never differ.
const unescape = (s) => s.replace(/&quot;/g, '"').replace(/&lt;/g, "<").replace(/&amp;/g, "&");
const withFaq = (html) => {
  const items = [...html.matchAll(/<h3 class="faq-q"[^>]*>([^<]*)<\/h3><p class="faq-a"[^>]*>([^<]*)<\/p>/g)]
    .map(([, q, a]) => ({ "@type": "Question", name: unescape(q), acceptedAnswer: { "@type": "Answer", text: unescape(a) } }));
  if (items.length === 0) throw new Error("No questions found for the FAQ data.");
  const data = JSON.stringify({ "@context": "https://schema.org", "@type": "FAQPage", mainEntity: items }, null, 2);
  return swap(html, "</head>", `<script type="application/ld+json">\n${data}\n</script>\n</head>`);
};

mkdirSync(join(out, "de"), { recursive: true });
writeFileSync(join(out, "index.html"), withFaq(only(en, "en")));
writeFileSync(join(out, "de", "index.html"), withFaq(only(de, "de")));
// Icons, the manifest, the 404 page, the sitemap, robots.txt and llms.txt (the project summary for AI
// assistants) go along as they are; the PNG and ICO icons are made from favicon.svg.
for (const file of ["favicon.svg", "favicon.ico", "apple-touch-icon.png", "icon-192.png", "icon-512.png", "icon-maskable-512.png",
  "manifest.webmanifest", "404.html", "sitemap.xml", "robots.txt", "llms.txt"]) copyFileSync(join(here, file), join(out, file));
// /donate is the one support address the app, the READMEs and GitHub's Sponsor button use (like Handy's):
// a redirect to the Stripe link in SUPPORT, so the payment link can change without an app update.
const donate = source.match(/stripe:\s*"([^"]*)"/)?.[1];
if (!donate && process.env.GITHUB_ACTIONS) throw new Error("SUPPORT.stripe in site/index.html is empty, so /donate would be missing.");
if (donate) {
  mkdirSync(join(out, "donate"), { recursive: true });
  writeFileSync(join(out, "donate", "index.html"), `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Support Noforgetti</title>
<meta name="robots" content="noindex">
<meta http-equiv="refresh" content="0; url=${donate}">
<link rel="canonical" href="https://noforgetti.com/donate">
<p><a href="${donate}">Support Noforgetti</a></p>
`);
}
console.log(`Built ${out}/index.html and ${out}/de/index.html (${Object.keys(DE).length} German texts)${donate ? " and /donate" : ""}.`);
