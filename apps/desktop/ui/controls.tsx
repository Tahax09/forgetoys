// SPDX-License-Identifier: MIT
// Lightweight Fluent 2 controls. Behavior follows WinUI (ToggleSwitch, ComboBox, ToolTip,
// ContentDialog, InfoBar, InfoBadge, KeyVisual) with WAI-ARIA patterns for the web view.
import {
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactElement,
  type ReactNode,
  cloneElement,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import type { Tone } from "./catalog";
import { type IconName, iconPaths } from "./icon-paths";
import { type Chord, type Platform, chordFromEvent, chordKeys, chordLabel, validChord } from "./platform";

export function Icon({ name, className = "icon" }: { name: IconName; className?: string }) {
  return (
    <svg className={className} viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <path d={iconPaths[name]} />
    </svg>
  );
}

type TooltipChild = ReactElement<{
  "aria-describedby"?: string;
  onMouseEnter?: (event: React.MouseEvent) => void;
  onMouseLeave?: (event: React.MouseEvent) => void;
  onFocus?: (event: React.FocusEvent) => void;
  onBlur?: (event: React.FocusEvent) => void;
  onKeyDown?: (event: ReactKeyboardEvent) => void;
}>;

/** Hover or keyboard focus shows the tip; Escape dismisses it. Describes, never labels. */
export function Tooltip({ content, children }: { content: string; children: TooltipChild }) {
  const id = useId();
  const [anchor, setAnchor] = useState<DOMRect>();
  const timer = useRef<number>(undefined);
  const tip = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: 0, top: 0 });

  function show(target: Element, delay: number) {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setAnchor(target.getBoundingClientRect()), delay);
  }
  function hide() {
    window.clearTimeout(timer.current);
    setAnchor(undefined);
  }
  useEffect(() => () => window.clearTimeout(timer.current), []);
  useLayoutEffect(() => {
    if (!anchor || !tip.current) return;
    const { width, height } = tip.current.getBoundingClientRect();
    const left = Math.min(Math.max(8, anchor.left + anchor.width / 2 - width / 2), window.innerWidth - width - 8);
    const below = anchor.bottom + 8;
    const top = below + height > window.innerHeight - 8 ? anchor.top - height - 8 : below;
    setPosition({ left, top });
  }, [anchor]);

  const props = children.props;
  return (
    <>
      {cloneElement(children, {
        "aria-describedby": [props["aria-describedby"], anchor ? id : undefined].filter(Boolean).join(" ") || undefined,
        onMouseEnter: (event) => { props.onMouseEnter?.(event); show(event.currentTarget, 500); },
        onMouseLeave: (event) => { props.onMouseLeave?.(event); hide(); },
        onFocus: (event) => {
          props.onFocus?.(event);
          if (event.currentTarget.matches(":focus-visible")) show(event.currentTarget, 0);
        },
        onBlur: (event) => { props.onBlur?.(event); hide(); },
        onKeyDown: (event) => { props.onKeyDown?.(event); if (event.key === "Escape") hide(); },
      })}
      {anchor && <div ref={tip} id={id} role="tooltip" className="tooltip" style={{ left: position.left, top: position.top }}>{content}</div>}
    </>
  );
}

export function ToggleSwitch({
  checked, disabled = false, onChange, labelledBy, label, stateText = true,
}: {
  checked: boolean;
  disabled?: boolean;
  onChange?: (checked: boolean) => void;
  labelledBy?: string;
  label?: string;
  stateText?: boolean;
}) {
  return (
    <button type="button" role="switch" className="toggle" aria-checked={checked} disabled={disabled}
      aria-labelledby={labelledBy} aria-label={label} onClick={() => onChange?.(!checked)}>
      {stateText && <span className="state" aria-hidden="true">{checked ? "On" : "Off"}</span>}
      <span className="track" aria-hidden="true"><span className="knob" /></span>
    </button>
  );
}

export interface Option<T extends string> {
  value: T;
  label: string;
}

/** WinUI ComboBox equivalent: a button that opens a single-select listbox flyout. */
export function ComboBox<T extends string>({
  value, options, onChange, disabled = false, labelledBy, placeholder,
}: {
  value?: T;
  options: Option<T>[];
  onChange?: (value: T) => void;
  disabled?: boolean;
  labelledBy?: string;
  placeholder?: string;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const selected = options.findIndex((option) => option.value === value);

  useEffect(() => {
    if (!open) return;
    list.current?.focus();
    function outside(event: MouseEvent) {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    }
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);

  function openList(index = Math.max(0, selected)) {
    setActive(index);
    setOpen(true);
  }
  function choose(index: number) {
    setOpen(false);
    button.current?.focus();
    const option = options[index];
    if (option && option.value !== value) onChange?.(option.value);
  }
  function onButtonKey(event: ReactKeyboardEvent) {
    if (["ArrowDown", "ArrowUp", "Enter", " "].includes(event.key)) {
      event.preventDefault();
      openList();
    }
  }
  function onListKey(event: ReactKeyboardEvent) {
    const last = options.length - 1;
    const moves: Record<string, number> = { ArrowDown: Math.min(last, active + 1), ArrowUp: Math.max(0, active - 1), Home: 0, End: last };
    if (event.key in moves) {
      event.preventDefault();
      setActive(moves[event.key]);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      choose(active);
    } else if (event.key === "Escape" || event.key === "Tab") {
      if (event.key === "Escape") event.preventDefault();
      setOpen(false);
      button.current?.focus();
    } else if (event.key.length === 1) {
      const match = options.findIndex((option) => option.label.toLowerCase().startsWith(event.key.toLowerCase()));
      if (match >= 0) setActive(match);
    }
  }

  return (
    <div className="select" ref={root}>
      <button ref={button} type="button" className="btn select-button" disabled={disabled}
        aria-haspopup="listbox" aria-expanded={open} aria-controls={open ? `${id}-list` : undefined}
        aria-labelledby={labelledBy ? `${labelledBy} ${id}-value` : undefined}
        onClick={() => (open ? setOpen(false) : openList())} onKeyDown={onButtonKey}>
        <span className="value" id={`${id}-value`}>{options[selected]?.label ?? placeholder ?? ""}</span>
        <Icon name="chevronDown-regular" className="icon chevron" />
      </button>
      {open && (
        <div ref={list} id={`${id}-list`} role="listbox" className="listbox" tabIndex={-1} aria-labelledby={labelledBy}
          aria-activedescendant={`${id}-opt-${active}`} onKeyDown={onListKey}>
          {options.map((option, index) => (
            // biome-ignore lint/a11y/useKeyWithClickEvents: keyboard handled on the listbox (aria-activedescendant)
            <div key={option.value} id={`${id}-opt-${index}`} role="option" tabIndex={-1} className="option"
              aria-selected={index === selected} data-active={index === active}
              onMouseEnter={() => setActive(index)} onClick={() => choose(index)}>
              {option.label}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function Badge({ tone, icon, children }: { tone: Tone; icon: IconName; children: ReactNode }) {
  return <span className="badge" data-tone={tone}><Icon name={icon} />{children}</span>;
}

const infoIcons: Record<Tone, IconName> = {
  attention: "info-filled",
  neutral: "info-filled",
  success: "checkmarkCircle-filled",
  caution: "warning-filled",
  critical: "errorCircle-filled",
};

export function InfoBar({ tone = "attention", title, children, role }: { tone?: Tone; title: string; children?: ReactNode; role?: "status" | "alert" }) {
  return (
    <div className="infobar" data-tone={tone} role={role}>
      <Icon name={infoIcons[tone]} />
      <p><strong>{title}</strong>{children}</p>
    </div>
  );
}

export function KeyVisual({ children, accent = false, invalid = false }: { children: ReactNode; accent?: boolean; invalid?: boolean }) {
  return <kbd className="kbd" data-accent={accent} data-invalid={invalid}>{children}</kbd>;
}

/** Shows a configured shortcut as key caps, or a placeholder, with an edit button. */
export function ShortcutControl({
  chord, platform, onEdit, labelledBy,
}: {
  chord?: Chord;
  platform: Platform;
  onEdit: (opener: HTMLElement) => void;
  labelledBy: string;
}) {
  return (
    <div className="shortcut">
      {chord
        ? <span aria-label={chordLabel(chord, platform)} role="img">{chordKeys(chord, platform).map((key) => <KeyVisual key={key} accent>{key}</KeyVisual>)}</span>
        : <span className="shortcut-placeholder">Not configured</span>}
      <Tooltip content="Edit shortcut">
        <button type="button" className="btn btn-subtle btn-icon" aria-label="Edit shortcut" aria-describedby={labelledBy} onClick={(event) => onEdit(event.currentTarget)}>
          <Icon name="edit-regular" />
        </button>
      </Tooltip>
    </div>
  );
}

/**
 * Modal ContentDialog: traps focus, closes on Escape, restores focus to the opener.
 * WebKit does not focus buttons on click, so callers pass the opener explicitly.
 */
export function Dialog({
  title, onClose, children, footer, opener,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
  opener?: HTMLElement;
}) {
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const previous = opener ?? (document.activeElement as HTMLElement | null);
    const focusable = box.current?.querySelector<HTMLElement>("[data-autofocus], button:not(:disabled)");
    focusable?.focus();
    return () => previous?.focus();
  }, [opener]);

  function onKey(event: ReactKeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key !== "Tab" || !box.current) return;
    const items = [...box.current.querySelectorAll<HTMLElement>("button:not(:disabled), [tabindex='0']")];
    if (items.length === 0) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  return createPortal(
    <div className="dialog-smoke">
      <div ref={box} className="dialog" role="dialog" aria-modal="true" aria-labelledby={`${id}-title`} onKeyDown={onKey}>
        <div className="dialog-body">
          <h2 id={`${id}-title`} className="t-subtitle">{title}</h2>
          {children}
        </div>
        <div className="dialog-footer">{footer}</div>
      </div>
    </div>,
    document.body,
  );
}

/**
 * Shortcut editor. Captures a chord locally for preview. Saving requires the global-shortcut
 * capability; while it is unavailable the dialog says so and Save stays disabled.
 */
export function ShortcutDialog({
  platform, available, reason, onClose, opener, onSave, title = "Activation shortcut",
}: {
  platform: Platform;
  available: boolean;
  reason: string;
  onClose: () => void;
  opener?: HTMLElement;
  /** Saves the chord; resolves to an error message, or undefined on success. */
  onSave?: (chord: Chord) => Promise<string | undefined>;
  title?: string;
}) {
  const [chord, setChord] = useState<Chord>({ modifiers: [] });
  const [error, setError] = useState<string>();
  const keys = chordKeys(chord, platform);
  const valid = validChord(chord);
  const canSave = available && valid && !!onSave;
  async function save() {
    if (!onSave || !canSave) return;
    const problem = await onSave(chord);
    if (problem) setError(problem);
    else onClose();
  }

  function capture(event: ReactKeyboardEvent) {
    if (event.key === "Tab" || event.key === "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    setChord(chordFromEvent(event.nativeEvent));
    setError(undefined);
  }

  return (
    <Dialog title={title} onClose={onClose} opener={opener} footer={platform === "mac"
      // Apple HIG: secondary action leading, Cancel then the default button trailing.
      ? <>
        <button type="button" className="btn" data-leading="true" onClick={() => setChord({ modifiers: [] })}>Reset</button>
        <button type="button" className="btn" onClick={onClose}>Cancel</button>
        <button type="button" className="btn btn-accent" disabled={!canSave} onClick={() => void save()}>Save</button>
      </>
      // Fluent ContentDialog: primary first.
      : <>
        <button type="button" className="btn btn-accent" disabled={!canSave} onClick={() => void save()}>Save</button>
        <button type="button" className="btn" onClick={() => setChord({ modifiers: [] })}>Reset</button>
        <button type="button" className="btn" onClick={onClose}>Cancel</button>
      </>}>
      <p id="shortcut-instructions" className="t-secondary m-0">Press a key combination to change this shortcut.</p>
      <button type="button" className="key-preview focus-inset w-full" data-autofocus
        aria-describedby="shortcut-instructions shortcut-preview-state" onKeyDown={capture}>
        {keys.length > 0 ? keys.map((key) => <KeyVisual key={key} accent={valid} invalid={!valid}>{key}</KeyVisual>)
          : <span className="t-secondary">No keys pressed</span>}
      </button>
      <p id="shortcut-preview-state" className="sr-only" aria-live="polite">{keys.length > 0 ? chordLabel(chord, platform) : "No keys pressed"}</p>
      {keys.length > 0 && !valid && <InfoBar tone="caution" title="Invalid shortcut">Use at least one modifier other than Shift, plus another key.</InfoBar>}
      {error && <div className="mt-3"><InfoBar tone="critical" title="Shortcut not saved" role="alert">{error}</InfoBar></div>}
      {!available && <div className="mt-3"><InfoBar tone="neutral" title="Shortcuts are unavailable">{reason}</InfoBar></div>}
    </Dialog>
  );
}

/** Subtle icon button that opens a MenuFlyout of radio items (upstream sort menu pattern). */
export function MenuButton<T extends string>({
  label, icon, value, options, onChange,
}: {
  label: string;
  icon: IconName;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    menu.current?.querySelectorAll<HTMLElement>("[role='menuitemradio']")[active]?.focus();
  }, [open, active]);
  useEffect(() => {
    if (!open) return;
    function outside(event: MouseEvent) {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    }
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);

  function close() {
    setOpen(false);
    button.current?.focus();
  }
  function onKey(event: ReactKeyboardEvent) {
    const last = options.length - 1;
    const moves: Record<string, number> = { ArrowDown: active === last ? 0 : active + 1, ArrowUp: active === 0 ? last : active - 1, Home: 0, End: last };
    if (event.key in moves) {
      event.preventDefault();
      setActive(moves[event.key]);
    } else if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      close();
    }
  }

  return (
    <div className="select" ref={root}>
      <Tooltip content={label}>
        <button ref={button} type="button" className="btn btn-subtle btn-icon" aria-label={label}
          aria-haspopup="menu" aria-expanded={open} aria-controls={open ? id : undefined}
          onClick={() => { setActive(Math.max(0, options.findIndex((option) => option.value === value))); setOpen(!open); }}>
          <Icon name={icon} />
        </button>
      </Tooltip>
      {open && (
        <div ref={menu} id={id} role="menu" aria-label={label} className="listbox menu" onKeyDown={onKey}>
          {options.map((option, index) => (
            <button key={option.value} type="button" role="menuitemradio" aria-checked={option.value === value} tabIndex={index === active ? 0 : -1}
                className="option menu-item" onClick={() => { onChange(option.value); close(); }}>
                <span className="check">{option.value === value && <Icon name="checkmark-regular" />}</span>
                {option.label}
              </button>
          ))}
        </div>
      )}
    </div>
  );
}
