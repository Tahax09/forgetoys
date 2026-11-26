// SPDX-License-Identifier: MIT
// Command Palette window: one search field (ARIA combobox) over a listbox of results.
// Keyboard-first: type to search, ↑/↓ to move, Return to run, Escape to close.
import { type KeyboardEvent as ReactKeyboardEvent, useCallback, useEffect, useId, useRef, useState } from "react";
import { Icon } from "./controls";
import type { IconName } from "./icon-paths";
import type { PaletteBridge, PaletteHit } from "./model";

const kindIcons: Record<PaletteHit["entry"]["kind"], IconName> = {
  action: "toolbox-regular",
  application: "window-regular",
  calculator: "textT-regular",
};

export function Palette({ bridge }: { bridge: PaletteBridge }) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<PaletteHit[]>([]);
  const [active, setActive] = useState(0);
  const [status, setStatus] = useState("");
  const seq = useRef(0);
  const input = useRef<HTMLInputElement>(null);
  const id = useId();

  const search = useCallback((text: string) => {
    const mine = ++seq.current;
    bridge.query(text, mine).then((result) => {
      // Results for an older query never replace newer ones.
      if (result.seq !== seq.current) return;
      setHits(result.hits);
      setActive(0);
    }).catch(() => undefined);
  }, [bridge]);

  useEffect(() => {
    search("");
    input.current?.focus();
    const api = {
      // Called before the window hides: no focused field means no caret repaint while hidden.
      sleep: () => {
        input.current?.blur();
      },
      reset: () => {
        setQuery("");
        setStatus("");
        search("");
        input.current?.focus();
      },
    };
    Object.assign(window, { __lduPalette: api });
    return () => { Reflect.deleteProperty(window, "__lduPalette"); };
  }, [search]);

  async function run(hit: PaletteHit | undefined) {
    if (!hit) return;
    try {
      await bridge.run(hit.entry.id, query);
      setStatus(hit.entry.kind === "calculator" ? `Copied ${hit.entry.title}` : "");
    } catch {
      setStatus(`Could not run ${hit.entry.title}.`);
    }
  }

  function onKey(event: ReactKeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((i) => Math.min(hits.length - 1, i + 1));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((i) => Math.max(0, i - 1));
    } else if (event.key === "Enter") {
      event.preventDefault();
      void run(hits[active]);
    } else if (event.key === "Escape") {
      event.preventDefault();
      void bridge.hide();
    }
  }

  const listId = `${id}-results`;
  const optionId = (index: number) => `${id}-option-${index}`;
  return (
    <div className="palette">
      <div className="palette-search">
        <Icon name="search-regular" />
        <input ref={input} className="palette-input" value={query} spellCheck={false} autoComplete="off"
          placeholder="Search apps, utilities and actions, or type a calculation"
          role="combobox" aria-label="Search" aria-expanded={hits.length > 0} aria-controls={listId}
          aria-autocomplete="list" aria-activedescendant={hits.length ? optionId(active) : undefined}
          onKeyDown={onKey} onChange={(event) => { setQuery(event.target.value); search(event.target.value); }} />
      </div>
      {/* Focus stays in the search field (aria-activedescendant); options are pointer targets. */}
      <div id={listId} className="palette-results" role="listbox" aria-label="Results">
        {hits.map((hit, index) => (
          <div key={hit.entry.id} id={optionId(index)} role="option" tabIndex={-1} aria-selected={index === active}
            className="palette-option" onMouseMove={() => setActive(index)} onClick={() => void run(hit)}
            onKeyDown={(event) => { if (event.key === "Enter") void run(hit); }}>
            <Icon name={kindIcons[hit.entry.kind]} className="icon icon-20" />
            <span className="palette-text">
              <span className="palette-title">{hit.entry.title}</span>
              <span className="palette-subtitle">{hit.entry.subtitle}</span>
            </span>
          </div>
        ))}
      </div>
      {hits.length === 0 && <p className="palette-empty">No results</p>}
      <p className="palette-status" role="status" aria-live="polite">{status}</p>
    </div>
  );
}
