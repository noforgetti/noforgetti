// Builds the main window into src/Noforgetti/App/ (index.html, app.js, app.css). --watch rebuilds on change.
import { build, context } from "esbuild";
import { copyFile, mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const out = here("../../src/Noforgetti/App/");

const options = {
  entryPoints: { app: here("src/main.jsx") },
  outdir: out,
  bundle: true,
  minify: true,
  format: "iife",
  target: "es2022",
  jsx: "automatic",
  jsxImportSource: "preact",
  legalComments: "eof",
  // The shared note module (web/editor/src/note.js) imports markdown-it and CodeMirror; they resolve
  // from web/editor/node_modules when that is installed, otherwise from here.
  nodePaths: [here("node_modules")],
  logLevel: "info",
};

await mkdir(out, { recursive: true });
await copyFile(here("src/index.html"), out + "index.html");
if (process.argv.includes("--watch")) await (await context(options)).watch();
else await build(options);
