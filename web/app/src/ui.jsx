// The building blocks every page uses: page header, grouped inset lists, rows and their controls,
// sheets. Real buttons and inputs throughout, so keyboard and screen readers work as expected.
import { useEffect, useId, useRef, useState } from "preact/hooks";
import { Icon } from "./icons.jsx";
import { T, store } from "./store.js";

export function Page({ title, intro, actions, children, wide }) {
  return (
    <div class={`page ${wide ? "wide" : ""}`}>
      <header class="page-head">
        <div class="page-titles">
          <h1>{title}</h1>
          {intro && <p class="intro">{intro}</p>}
        </div>
        {actions && <div class="page-actions">{actions}</div>}
      </header>
      {children}
    </div>
  );
}

/** A grouped inset list: optional header, rounded rows with hairlines, a short footer. */
/** A titled section. Its rows share one card, unless `plain` (the children are cards themselves). */
export function Group({ title, footer, plain, children }) {
  const id = useId();
  return (
    <section class="group" aria-labelledby={title ? id : undefined}>
      {title && <h2 class="group-title" id={id}>{title}</h2>}
      {plain ? children : <div class="group-body">{children}</div>}
      {footer && <p class="group-footer">{footer}</p>}
    </section>
  );
}

/** Label (and description) left, control right; the control moves below when space runs out. */
export function Row({ title, description, control, disabled, id, titleTitle, wide }) {
  const own = useId();
  const labelId = id ?? own;
  return (
    <div class={`row ${disabled ? "disabled" : ""} ${wide ? "wide" : ""}`}>
      <div class="row-text">
        <div class="row-title" id={labelId} title={titleTitle}>{title}</div>
        {description && <div class="row-desc" id={labelId + "-d"}>{description}</div>}
      </div>
      {control && <div class="row-control">{typeof control === "function" ? control(labelId) : control}</div>}
    </div>
  );
}

export function Button({ kind = "secondary", icon, children, class: className = "", ...props }) {
  return (
    <button type="button" class={`btn ${kind} ${className}`} {...props}>
      {icon && <Icon name={icon} size={15} />}
      {children && <span>{children}</span>}
    </button>
  );
}

export const IconButton = ({ icon, label, size = 16, class: className = "", ...props }) => (
  <button type="button" class={`icon-btn ${className}`} aria-label={label} title={label} {...props}>
    <Icon name={icon} size={size} />
  </button>
);

/** An iOS-style switch. */
export function Toggle({ checked, onChange, labelledBy, label, disabled }) {
  return (
    <button type="button" role="switch" class="toggle" aria-checked={checked ? "true" : "false"}
      aria-labelledby={labelledBy} aria-label={label} disabled={disabled} onClick={() => onChange(!checked)}>
      <span class="knob" />
    </button>
  );
}

/** A pop-up menu (the native select, styled; its list follows the system look). */
export function Select({ value, options, onChange, labelledBy, label, disabled }) {
  const current = options.find((o) => o.value === value);
  return (
    <span class="select">
      <select value={value} disabled={disabled} aria-labelledby={labelledBy} aria-label={label}
        title={current?.label} onChange={(e) => onChange(e.currentTarget.value)}>
        {options.map((o) => <option value={o.value}>{o.label}</option>)}
      </select>
      <Icon name="down" size={12} />
    </span>
  );
}

/** A text field that keeps what you type and reports it after a pause, on Enter and when you leave. */
export function TextField({ value, onCommit, labelledBy, label, placeholder, type = "text", disabled, class: className = "", spellcheck = false, multiline }) {
  const Tag = multiline ? "textarea" : "input";
  const [draft, setDraft] = useState(value ?? "");
  const focused = useRef(false);
  const timer = useRef(0);
  useEffect(() => {
    if (!focused.current) setDraft(value ?? "");
  }, [value]);
  const commit = (text) => {
    clearTimeout(timer.current);
    if (text !== (value ?? "")) onCommit(text);
  };
  return (
    <Tag class={`field ${className}`} type={multiline ? undefined : type} value={draft} placeholder={placeholder} disabled={disabled}
      aria-labelledby={labelledBy} aria-label={label} spellcheck={spellcheck} autocomplete="off"
      onFocus={() => (focused.current = true)}
      onInput={(e) => {
        const text = e.currentTarget.value;
        setDraft(text);
        clearTimeout(timer.current);
        timer.current = setTimeout(() => commit(text), 700);
      }}
      onKeyDown={(e) => !multiline && e.key === "Enter" && commit(e.currentTarget.value)}
      onBlur={(e) => {
        focused.current = false;
        commit(e.currentTarget.value);
      }}
    />
  );
}

/** A compact number field with its unit. */
export function NumberField({ value, min, max, unit, onCommit, labelledBy, disabled }) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    const n = Math.min(max, Math.max(min, Math.round(Number(draft))));
    if (!Number.isFinite(n)) return setDraft(String(value));
    setDraft(String(n));
    if (n !== value) onCommit(n);
  };
  return (
    <span class="number">
      <input class="field" type="number" inputMode="numeric" min={min} max={max} value={draft} disabled={disabled}
        aria-labelledby={labelledBy} onInput={(e) => setDraft(e.currentTarget.value)} onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()} />
      <span class="unit" aria-hidden="true">{unit}</span>
    </span>
  );
}

/** Moves focus among `selector` items in `container` with the arrow keys, Home and End. */
export function arrowKeys(e, container, selector, horizontal = false) {
  const keys = horizontal ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
  if (![...keys, "Home", "End"].includes(e.key)) return null;
  const items = [...container.querySelectorAll(selector)].filter((el) => !el.disabled);
  const i = items.indexOf(document.activeElement);
  const next = e.key === "Home" ? 0 : e.key === "End" ? items.length - 1
    : Math.min(items.length - 1, Math.max(0, i + (e.key === keys[1] ? 1 : -1)));
  e.preventDefault();
  items[next]?.focus();
  return items[next];
}

/**
 * Radio rows with a description each (start modes, providers, speech models). Arrow keys move
 * between them; with selectOnFocus they also pick, otherwise Space or Enter picks.
 */
export function ChoiceList({ label, value, options, onChange, selectOnFocus = true, render, cards }) {
  const ref = useRef();
  return (
    <div class={`choices ${cards ? "cards" : ""}`} role="radiogroup" aria-label={label} ref={ref}
      onKeyDown={(e) => {
        const next = arrowKeys(e, ref.current, "[role=radio]");
        if (next && selectOnFocus) onChange(next.dataset.value);
      }}>
      {options.map((o) => {
        const checked = o.value === value;
        return (
          <div role="radio" class={`choice ${checked ? "checked" : ""}`} aria-checked={checked ? "true" : "false"}
            tabIndex={checked || (!value && o === options[0]) ? 0 : -1} data-value={o.value}
            onClick={() => !checked && onChange(o.value)}
            onKeyDown={(e) => {
              if (e.key === " " || e.key === "Enter") {
                e.preventDefault();
                if (!checked) onChange(o.value);
              }
            }}>
            <span class="choice-mark" aria-hidden="true">{o.mark ?? <Radio />}</span>
            {render ? render(o, checked) : (
              <span class="choice-text">
                <span class="choice-title">
                  <span class="ellipsis" title={o.title}>{o.title}</span>
                  {o.badge && <Badge>{o.badge}</Badge>}
                </span>
                {o.description && <span class="choice-desc">{o.description}</span>}
              </span>
            )}
          </div>
        );
      })}
    </div>
  );
}

/** A segmented control (Read | Edit). */
export function Segmented({ label, value, options, onChange }) {
  const ref = useRef();
  return (
    <div class="segmented" role="radiogroup" aria-label={label} ref={ref}
      onKeyDown={(e) => {
        const next = arrowKeys(e, ref.current, "button", true);
        if (next) onChange(next.dataset.value);
      }}>
      {options.map((o) => (
        <button type="button" role="radio" aria-checked={o.value === value ? "true" : "false"} data-value={o.value}
          tabIndex={o.value === value ? 0 : -1} class={o.value === value ? "on" : ""} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export const Badge = ({ children, tone = "" }) => <span class={`badge ${tone}`}>{children}</span>;

/** Accuracy or speed from 1 to 5 as five rising bars (after Handy's model list). */
export const Bars = ({ value }) => (
  <span class="bars" aria-hidden="true">
    {[1, 2, 3, 4, 5].map((n) => <i class={n <= value ? "on" : ""} />)}
  </span>
);

export const ProgressBar = ({ value, label }) => (
  <span class="progress" role="progressbar" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(value)}>
    <i style={{ width: `${Math.min(100, Math.max(0, value))}%` }} />
  </span>
);

/** A radio mark drawn as SVG, so the dot sits exactly in the middle at every display scale. */
export const Radio = () => (
  <svg class="radio" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true">
    <circle class="ring" cx="10" cy="10" r="9.25" />
    <circle class="dot" cx="10" cy="10" r="3.5" />
  </svg>
);

/** "Not downloaded yet": a thin circle with an arrow, same size and stroke as the radio. */
export const DownloadMark = () => (
  <svg class="download-mark" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true">
    <circle cx="10" cy="10" r="9.25" />
    <path d="M10 5.75v7.5M6.75 10.25 10 13.5l3.25-3.25" />
  </svg>
);

/** A small ring that fills clockwise from the top (after Handy's ProgressRing). */
export function ProgressRing({ value, size = 20 }) {
  const r = size / 2 - 2;
  const c = 2 * Math.PI * r;
  return (
    <svg class="ring" width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
      <circle cx={size / 2} cy={size / 2} r={r} />
      <circle class="done" cx={size / 2} cy={size / 2} r={r} stroke-dasharray={c}
        stroke-dashoffset={c * (1 - Math.min(1, Math.max(0, value / 100)))} transform={`rotate(-90 ${size / 2} ${size / 2})`} />
    </svg>
  );
}

export const Callout = ({ tone = "info", children }) => (
  <div class={`callout ${tone}`} role={tone === "warning" ? "note" : undefined}>
    <Icon name={tone === "warning" ? "warning" : "info"} size={16} />
    <div>{children}</div>
  </div>
);

/**
 * A sheet: modal, centered, dimmed backdrop (the native dialog, so focus stays inside and Escape
 * closes). Shown while mounted; focus returns to where it was.
 */
export function Sheet({ title, children, actions, onClose, role = "dialog", wide = false }) {
  const ref = useRef();
  const id = useId();
  useEffect(() => {
    const before = document.activeElement;
    const dialog = ref.current;
    dialog.showModal();
    return () => {
      // Close first: while the dialog is modal, the page behind it cannot take focus.
      dialog.close();
      if (before?.isConnected) before.focus();
    };
  }, []);
  return (
    <dialog ref={ref} class={wide ? "sheet wide" : "sheet"} role={role} aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => e.target === ref.current && onClose()}>
      <div class="sheet-inner">
        <h2 id={id}>{title}</h2>
        <div class="sheet-body">{children}</div>
        <div class="sheet-actions">{actions}</div>
      </div>
    </dialog>
  );
}

/** A confirmation sheet: Cancel has the focus, the action may be destructive. */
export const Confirm = ({ title, children, action, destructive, onConfirm, onClose }) => (
  <Sheet title={title} onClose={onClose} role="alertdialog" actions={<>
    <Button onClick={onClose} autoFocus>{T("Cancel", "Abbrechen")}</Button>
    <Button kind={destructive ? "danger" : "primary"} onClick={() => (onClose(), onConfirm())}>{action}</Button>
  </>}>{children}</Sheet>
);

/** Highlights the search words in a text. */
export function Highlight({ text, query }) {
  const q = query?.trim();
  if (!q) return text;
  const lower = text.toLocaleLowerCase();
  const needle = q.toLocaleLowerCase();
  const parts = [];
  let from = 0;
  for (let at = lower.indexOf(needle); at >= 0; at = lower.indexOf(needle, at + needle.length)) {
    parts.push(text.slice(from, at), <mark>{text.slice(at, at + needle.length)}</mark>);
    from = at + needle.length;
  }
  parts.push(text.slice(from));
  return parts;
}

/** The search field; typing shows the history with the matches. */
export function SearchField({ query, class: className = "" }) {
  return (
    <div class={`search ${className}`} role="search">
      <Icon name="search" size={14} />
      <input type="search" value={query} placeholder={T("Search meetings", "Meetings durchsuchen")}
        aria-label={T("Search meetings", "Meetings durchsuchen")}
        onInput={(e) => store.set({ query: e.currentTarget.value, page: "history", noteId: null })}
        onKeyDown={(e) => e.key === "Escape" && query && (e.preventDefault(), store.set({ query: "" }))} />
    </div>
  );
}
