// Icons: Segoe Fluent Icons on Windows (the system's own, crisp at every scale), the same shapes
// as inline SVG on macOS and Linux. [Fluent code point or null, SVG content on a 24 px grid].
import { platform } from "./store.js";

const ICONS = {
  history: [0xe81c, <><path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1L3.5 8.5" /><path d="M3.5 3.5v5h5" /><path d="M12 7.5V12l3 2" /></>],
  mic: [0xe720, <><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" /></>],
  speech: [null, <path d="M3 10v4M7 6.5v11M11 3.5v17M15 7.5v9M19 10v4" />],
  sparkle: [null, <path d="M12 3.5c.6 4.6 3.4 7.4 8 8-4.6.6-7.4 3.4-8 8-.6-4.6-3.4-7.4-8-8 4.6-.6 7.4-3.4 8-8Z" />],
  settings: [0xe713, <><path d="M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1" /><circle cx="15" cy="7" r="2" /><circle cx="9" cy="12" r="2" /><circle cx="17" cy="17" r="2" /></>],
  shield: [0xea18, <path d="M12 3.5 19 6v5.5c0 4.3-2.9 7.6-7 9-4.1-1.4-7-4.7-7-9V6Z" />],
  info: [0xe946, <><circle cx="12" cy="12" r="8.5" /><path d="M12 11v5.5M12 7.8v.2" /></>],
  search: [0xe721, <><circle cx="10.5" cy="10.5" r="6.5" /><path d="m20 20-4.8-4.8" /></>],
  folder: [0xe8b7, <path d="M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2h7.2a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z" />],
  play: [0xf5b0, <path d="M8 5.8v12.4a1 1 0 0 0 1.5.9l9.8-6.2a1 1 0 0 0 0-1.7L9.5 4.9A1 1 0 0 0 8 5.8Z" fill="currentColor" stroke="none" />],
  pause: [0xf8ae, <><rect x="6.5" y="5" width="4" height="14" rx="1" fill="currentColor" stroke="none" /><rect x="13.5" y="5" width="4" height="14" rx="1" fill="currentColor" stroke="none" /></>],
  copy: [0xe8c8, <><rect x="8.5" y="8.5" width="11" height="11" rx="2" /><path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2" /></>],
  trash: [0xe74d, <path d="M4.5 7h15M10 11v5.5M14 11v5.5M6.5 7l.8 11.2a2 2 0 0 0 2 1.8h5.4a2 2 0 0 0 2-1.8L17.5 7M9.5 7V4.5h5V7" />],
  back: [0xe76b, <path d="m14.5 18-6-6 6-6" />],
  down: [0xe70d, <path d="m6 9.5 6 6 6-6" />],
  check: [0xe73e, <path d="m5 12.5 4.5 4.5L19 7.5" />],
  download: [0xe896, <path d="M12 4v11.5M7 11l5 5 5-5M5.5 20h13" />],
  warning: [0xe7ba, <><path d="M10.3 4.5a2 2 0 0 1 3.4 0l7 12.2a2 2 0 0 1-1.7 3H5a2 2 0 0 1-1.7-3Z" /><path d="M12 10v3.5M12 16.5v.2" /></>],
  external: [0xe8a7, <path d="M13.5 4.5h6v6M19.5 4.5 11 13M17.5 14v4.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1H10" />],
  edit: [0xe70f, <path d="M4.5 19.5h3.8L19 8.8 15.2 5 4.5 15.7ZM13.2 7l3.8 3.8" />],
  close: [0xe711, <path d="m6.5 6.5 11 11M17.5 6.5l-11 11" />],
  fileAdd: [0xe8e5, <><path d="M13.5 3.5h-6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V8.5Z" /><path d="M13.5 3.5v5h5M12 11.5v6M9 14.5h6" /></>],
  document: [0xe8a5, <><path d="M13.5 3.5h-6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V8.5Z" /><path d="M13.5 3.5v5h5M9 13h6M9 16.5h6" /></>],
  feedback: [0xed15, <path d="M5.5 4.5h13a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H11l-4.5 3.5v-3.5h-1a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2Z" />],
  idea: [0xea80, <><path d="M9 18.5h6M10 21h4M12 3.5a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2v.6h5v-.6c0-.8.4-1.5 1-2A6 6 0 0 0 12 3.5Z" /></>],
  heart: [0xeb51, <path d="M12 19.5s-7.5-4.4-7.5-10a4.2 4.2 0 0 1 7.5-2.6 4.2 4.2 0 0 1 7.5 2.6c0 5.6-7.5 10-7.5 10Z" />],
  heartFill: [0xeb52, <path d="M12 19.5s-7.5-4.4-7.5-10a4.2 4.2 0 0 1 7.5-2.6 4.2 4.2 0 0 1 7.5 2.6c0 5.6-7.5 10-7.5 10Z" fill="currentColor" />],
  globe: [0xe774, <><circle cx="12" cy="12" r="8.5" /><path d="M3.5 12h17M12 3.5c2.5 2.4 3.6 5.2 3.6 8.5s-1.1 6.1-3.6 8.5c-2.5-2.4-3.6-5.2-3.6-8.5s1.1-6.1 3.6-8.5Z" /></>],
};

/** An icon, hidden from screen readers (the button around it carries the label). */
export function Icon({ name, size = 16, class: className = "" }) {
  const [glyph, svg] = ICONS[name];
  if (glyph && platform() === "windows") {
    return <span class={`icon glyph ${className}`} style={{ fontSize: size + "px" }} aria-hidden="true">{String.fromCodePoint(glyph)}</span>;
  }
  return (
    <svg class={`icon ${className}`} width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
      stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{svg}</svg>
  );
}

/** The app mark: four lime bars on an aubergine squircle (docs/brand/noforgetti-mark.svg); colours from the brand tokens. */
export const Mark = ({ size = 32 }) => (
  <svg class="mark" width={size} height={size} viewBox="0 0 512 512" aria-hidden="true">
    <path class="tile" d="M256 16C440 16 496 72 496 256C496 440 440 496 256 496C72 496 16 440 16 256C16 72 72 16 256 16Z" />
    <rect class="bar" x="149" y="194" width="38" height="124" rx="19" />
    <rect class="bar" x="207" y="148" width="38" height="216" rx="19" />
    <rect class="bar" x="267" y="118" width="38" height="276" rx="19" />
    <rect class="bar" x="325" y="194" width="38" height="124" rx="19" />
  </svg>
);
