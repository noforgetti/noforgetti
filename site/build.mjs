// Builds the website into <out>: English at /, German at /de/, from the sources in site/.
//
//   node site/build.mjs <out>      (pages.yml uses _site; to preview, serve <out> with any static server)
//
// Page sources are English HTML with German texts as JSON, keyed by data-i18n (site.mjs); the help, the
// task pages and the legal pages are Markdown in site/pages (EN and DE file per page); the profession pages
// are data in site/professions.mjs. A missing translation or a dead link stops the build.
import { writeFileSync, mkdirSync, copyFileSync, cpSync, readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { buildPages, checkLinks } from "./pages.mjs";
import { expand } from "./site.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const out = process.argv[2];
if (!out) throw new Error("Usage: node site/build.mjs <out-folder>");
mkdirSync(out, { recursive: true });

const count = buildPages(out, here);
// Icons, the manifest, the 404 page, the stylesheet, the script, robots.txt and the pictures go along as they are;
// the PNG and ICO icons are made from favicon.svg.
for (const file of ["favicon.svg", "favicon.ico", "apple-touch-icon.png", "icon-192.png", "icon-512.png", "icon-maskable-512.png",
  "manifest.webmanifest", "404.html", "robots.txt", "site.css", "site-nojs.css", "site.js"]) copyFileSync(join(here, file), join(out, file));
// llms.txt is the project summary for AI assistants; it follows the same Windows/Mac switch as the pages.
writeFileSync(join(out, "llms.txt"), expand(readFileSync(join(here, "llms.txt"), "utf8"), "en"));
cpSync(join(here, "images"), join(out, "images"), { recursive: true });
// The short call Mia and Ben speak at the top of the front page, once per language.
cpSync(join(here, "audio"), join(out, "audio"), { recursive: true });
// The two web fonts (Besley, Hanken Grotesk, SIL OFL) are served from the site itself, with their licences.
cpSync(join(here, "fonts"), join(out, "fonts"), { recursive: true });
// Where to report security problems (RFC 9116), also for the Cyber Resilience Act's reporting duty.
mkdirSync(join(out, ".well-known"), { recursive: true });
copyFileSync(join(here, ".well-known", "security.txt"), join(out, ".well-known", "security.txt"));
checkLinks(out);
console.log(`Built ${out}: ${count} page pairs.`);
