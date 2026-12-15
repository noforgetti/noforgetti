// Preview of the main window in a browser with the fake host (dev only, not shipped).
// Serves the built bundle (src/Noforgetti/App/) plus web/app/dev/, and relaxes the CSP for localhost.
// Run `npm run build` (or `npm run watch`) first. Query options: ?lang=en&dark=1&firstRun=1&platform=macos&empty=1&rename=1&sound=1 (audio is muted otherwise)
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const app = fileURLToPath(new URL("../../../src/Noforgetti/App/", import.meta.url));
const dev = fileURLToPath(new URL("./", import.meta.url));
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml" };
const port = Number(process.env.PORT) || 4790;

createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const [root, rel] = path.startsWith("/dev/") ? [dev, path.slice(5)] : [app, path === "/" ? "index.html" : path.slice(1)];
  const file = normalize(join(root, rel));
  if (!file.startsWith(normalize(root))) return res.writeHead(403).end();
  try {
    let body = await readFile(file);
    if (root === app && rel === "index.html") {
      body = body.toString()
        .replaceAll("https://app.noforgetti", "'self'")
        .replace("https://*.noforgetti", "'self' blob:")
        .replace('<script src="app.js">', '<script src="/dev/mock-host.js"></script>\n<script src="app.js">');
    }
    res.writeHead(200, { "Content-Type": types[extname(file)] ?? "application/octet-stream", "Cache-Control": "no-store" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(port, "127.0.0.1", () => console.log(`Noforgetti preview: http://127.0.0.1:${port}/`));
