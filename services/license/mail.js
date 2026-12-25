// Every email the server sends, in one design: the colours and shapes of the app, built from tables and inline styles
// because Outlook knows nothing else. The plain text comes from the same parts, so the two never differ.

import { esc } from "./worker.js";

export const US = "hello@noforgetti.com";
const FONT = "font-family:'Segoe UI Variable Text','Segoe UI',-apple-system,BlinkMacSystemFont,Roboto,Helvetica,Arial,sans-serif";
const DARK = `@media (prefers-color-scheme:dark){.bg{background:#1C1C1B!important}.card{background:#292929!important;border-color:#3A3A38!important}.ink{color:#F6F6F2!important}.ink2{color:#D9D9D3!important}.mute{color:#A3A39D!important}.line{border-color:#3A3A38!important}.btn{background:#EAEBE5!important}.btn a{color:#1F1F1C!important}}
@media (max-width:480px){.card{padding:26px 22px!important}}`;

/**
 * facts: [label, value] pairs. button: [label, address]. small: lines under the button; a link in one is [text, address].
 * Everything is escaped here, callers pass plain text.
 */
export function letter({ lang, title, lead, facts = [], button, small = [], foot }) {
  const de = lang === "de";
  foot ||= de ? "Fragen? Einfach auf diese E-Mail antworten." : "Questions? Just reply to this email.";
  const site = `https://noforgetti.com/${de ? "de/" : ""}`;
  const piece = (s) => (Array.isArray(s) ? `<a class="ink" href="${esc(s[1])}" style="color:#1F1F1C">${esc(s[0])}</a>` : esc(s));
  const rows = facts
    .filter(([, v]) => v)
    .map(([k, v]) => `<tr><td class="mute line" valign="top" style="${FONT};font-size:15px;line-height:22px;color:#6B6B65;padding:9px 16px 9px 0;border-top:1px solid #E1DFD6">${esc(k)}</td><td class="ink line" valign="top" style="${FONT};font-size:15px;line-height:22px;color:#1F1F1C;padding:9px 0;border-top:1px solid #E1DFD6">${esc(v).replace(/\n/g, "<br>")}</td></tr>`)
    .join("");
  const html = `<!doctype html><html lang="${de ? "de" : "en"}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta name="color-scheme" content="light dark"><meta name="supported-color-schemes" content="light dark"><title>${esc(title)}</title><style>${DARK}</style></head>
<body class="bg" style="margin:0;padding:0;background:#F6F5EF"><div style="display:none;max-height:0;overflow:hidden">${esc(lead)}</div>
<table role="presentation" class="bg" width="100%" cellpadding="0" cellspacing="0" style="background:#F6F5EF"><tr><td align="center" style="padding:36px 16px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:520px">
<tr><td style="padding:0 4px 20px"><table role="presentation" cellpadding="0" cellspacing="0"><tr><td><img src="https://noforgetti.com/icon-192.png" width="32" height="32" alt="" style="display:block;border:0;border-radius:9px"></td><td class="ink" style="${FONT};font-size:17px;font-weight:600;color:#1F1F1C;padding-left:10px">Noforgetti</td></tr></table></td></tr>
<tr><td class="card" style="background:#FFFFFF;border:1px solid #E1DFD6;border-radius:22px;padding:34px 34px 30px">
<h1 class="ink" style="${FONT};font-size:25px;line-height:31px;font-weight:600;letter-spacing:-.4px;color:#1F1F1C;margin:0 0 10px">${esc(title)}</h1>
<p class="ink2" style="${FONT};font-size:16px;line-height:25px;color:#3D3D38;margin:0">${esc(lead)}</p>
${rows ? `<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="margin:22px 0 0">${rows}</table>` : ""}
${button ? `<table role="presentation" cellpadding="0" cellspacing="0" style="margin:26px 0 0"><tr><td class="btn" style="background:#1F1F1C;border-radius:999px"><a href="${esc(button[1])}" style="${FONT};display:inline-block;padding:13px 24px;font-size:16px;line-height:22px;font-weight:600;color:#FCFCF8;text-decoration:none">${esc(button[0])}</a></td></tr></table>` : ""}
${small.length ? `<p class="mute" style="${FONT};font-size:14px;line-height:21px;color:#6B6B65;margin:24px 0 0">${small.map(piece).join(" ")}</p>` : ""}
</td></tr>
<tr><td class="mute" style="${FONT};font-size:13px;line-height:20px;color:#6B6B65;padding:18px 4px 0">${esc(foot)}<br><a class="mute" href="${site}" style="color:#6B6B65">noforgetti.com</a> &nbsp;·&nbsp; <a class="mute" href="${site}#imprint" style="color:#6B6B65">${de ? "Impressum" : "Legal notice"}</a></td></tr>
</table></td></tr></table></body></html>`;
  const text = [
    title,
    lead,
    facts.filter(([, v]) => v).map(([k, v]) => `${k}: ${v.replace(/\n/g, ", ")}`).join("\n"),
    button && `${button[0]}:\n${button[1]}`,
    small.map((s) => (Array.isArray(s) ? `${s[0]} (${s[1]})` : s)).join(" "),
    foot,
    `Noforgetti\n${site}`,
  ].filter(Boolean).join("\n\n");
  return { html, text };
}

/** Sends one letter. `subject` may hold what a stranger typed, so control characters go: they could add a header. */
export async function mail(env, { to, replyTo = US, subject, attachments, ...parts }) {
  await env.EMAIL.send({
    from: { email: US, name: "Noforgetti" },
    to,
    replyTo,
    subject: subject.replace(/[\u0000-\u001f\u007f]+/g, " ").slice(0, 150),
    ...letter(parts),
    ...(attachments ? { attachments } : {}),
  });
}
