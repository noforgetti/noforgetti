# Third-party notices for the Noforgetti main window (web/app)

The bundle `src/Noforgetti/App/app.js` contains the open-source packages below. Their licence
texts are kept at the end of `app.js` (esbuild `legalComments: eof`) where the packages ship them,
and in each package under `node_modules`.

| Package | Version | Licence | Copyright |
|---|---|---|---|
| preact | 10.29.8 | MIT | Jason Miller |
| markdown-it | 15.0.3 | MIT | Vitaly Puzrin, Alex Kocharin |
| linkify-it, mdurl, uc.micro | 6.1.1, 2.1.0, 3.0.0 | MIT | Vitaly Puzrin, Alex Kocharin |
| punycode.js | 2.3.1 | MIT | Mathias Bynens |
| entities | 8.1.0 | BSD-2-Clause | Felix Böhm |
| codemirror and @codemirror/* (autocomplete, commands, lang-css, lang-html, lang-javascript, lang-markdown, language, lint, search, state, streamparser, theme-one-dark, view) | 6.x | MIT | Marijn Haverbeke and others |
| @lezer/* (common, css, highlight, html, javascript, lr, markdown) | 1.x | MIT | Marijn Haverbeke and others |
| @marijn/find-cluster-break, crelt, style-mod, w3c-keyname | 1.0.4, 1.0.7, 4.1.5, 2.2.8 | MIT | Marijn Haverbeke |

markdown-it and CodeMirror come in through the shared note module `web/editor/src/note.js`.

## Handy

Parts of the design follow **Handy** by CJ Pais (https://github.com/cjpais/handy), MIT License,
Copyright (c) 2025 CJ Pais. No source file was copied. Adapted from it:

- the model rows on the Speech page: a mark that shows picked / not downloaded (dashed circle with
  an arrow) / downloading (a progress ring), name with a role tag, a description, rising bars for
  accuracy and speed, and the size;
- the progress ring (`ProgressRing` in `src/ui.jsx`, same geometry as Handy's
  `src/components/shared/ProgressRing.tsx`) and the rising bars (after `SpeedBars.tsx`);
- one recording playing at a time across the window (after Handy's `AudioPlayerGroup`);
- the update status line at the bottom of the sidebar.

The MIT licence of Handy:

```
MIT License

Copyright (c) 2025 CJ Pais

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Icons

On Windows the icons are glyphs of the system font Segoe Fluent Icons (Segoe MDL2 Assets on
Windows 10); the font is not shipped. The inline SVG icons used on macOS and Linux were drawn for
Noforgetti.
