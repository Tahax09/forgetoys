// SPDX-License-Identifier: MIT
// Settings shell: title bar with search, NavigationView pane, page frame.
// Pane modes follow the upstream ShellPage thresholds: expanded at 1008px and wider,
// compact from 641px, hidden below that with an overlay toggle.
import brandMark from "./assets/small.svg?no-inline";
import { type KeyboardEvent as ReactKeyboardEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { type Route, type SearchEntry, categories, search, searchIndex, utilityIcons } from "./catalog";
import { Icon, InfoBar, Tooltip } from "./controls";
import type { IconName } from "./icon-paths";
import { type Appearance, type DesktopBridge, type Snapshot, type UtilityId, describeError, storageNames } from "./model";
import { DashboardPage, DiagnosticsPage, GeneralPage, type PageProps, SearchResultsPage, UtilityPage } from "./pages";
import { type Platform, detectPlatform, isFindShortcut, presentationFor } from "./platform";

type PaneMode = "open" | "compact" | "hidden";

// Fluent follows the upstream NavigationView thresholds; macOS has no compact icon rail, so the
// sidebar either shows or collapses into an overlay.
const readWidthMode = (platform: Platform): PaneMode => platform === "mac"
  ? (window.innerWidth >= 760 ? "open" : "hidden")
  : (window.innerWidth >= 1008 ? "open" : window.innerWidth >= 641 ? "compact" : "hidden");

function useWidthMode(platform: Platform): PaneMode {
  const [mode, setMode] = useState<PaneMode>(() => readWidthMode(platform));
  useEffect(() => {
    const update = () => setMode(readWidthMode(platform));
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, [platform]);
  return mode;
}

const routeTitles: Record<"dashboard" | "general" | "diagnostics", { name: string; icon: IconName }> = {
  dashboard: { name: "Dashboard", icon: "home-regular" },
  general: { name: "General", icon: "settings-regular" },
  diagnostics: { name: "Diagnostics", icon: "pulse-regular" },
};

function SearchBox({ entries, platform, onChoose, onSubmit }: {
  entries: SearchEntry[];
  platform: Platform;
  onChoose: (entry: SearchEntry) => void;
  onSubmit: (query: string, results: SearchEntry[]) => void;
}) {
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const input = useRef<HTMLInputElement>(null);
  const results = useMemo(() => search(entries, query), [entries, query]);
  const shown = results.slice(0, 8);
  const showAll = results.length > 0;
  const count = shown.length + (showAll ? 1 : 0);

  useEffect(() => {
    function find(event: KeyboardEvent) {
      if (isFindShortcut(event, platform)) {
        event.preventDefault();
        input.current?.focus();
        input.current?.select();
      }
    }
    window.addEventListener("keydown", find);
    return () => window.removeEventListener("keydown", find);
  }, [platform]);

  function finish(entry?: SearchEntry) {
    setOpen(false);
    setActive(-1);
    if (entry) onChoose(entry);
    else if (query.trim()) onSubmit(query.trim(), results);
  }
  function onKey(event: ReactKeyboardEvent) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) setOpen(true);
      if (count === 0) return;
      setActive((current) => event.key === "ArrowDown" ? (current + 1) % count : (current <= 0 ? count - 1 : current - 1));
    } else if (event.key === "Enter") {
      event.preventDefault();
      finish(active >= 0 && active < shown.length ? shown[active] : undefined);
    } else if (event.key === "Escape") {
      if (open) setOpen(false);
      else setQuery("");
      setActive(-1);
    }
  }

  const expanded = open && query.trim().length > 0;
  return (
    <search className="searchbox">
      <input ref={input} type="text" role="combobox" aria-label="Search utilities and settings" placeholder="Search utilities and settings"
        aria-expanded={expanded} aria-controls="search-results" aria-autocomplete="list"
        aria-activedescendant={expanded && active >= 0 ? `search-opt-${active}` : undefined}
        value={query} onChange={(event) => { setQuery(event.currentTarget.value); setOpen(true); setActive(-1); }}
        onKeyDown={onKey} onBlur={() => setOpen(false)} onFocus={() => setOpen(true)} spellCheck={false} autoComplete="off" />
      <Icon name="search-regular" className="icon search-icon" />
      {expanded && (
        <div id="search-results" role="listbox" aria-label="Search suggestions" className="listbox">
          {shown.map((entry, index) => (
            // biome-ignore lint/a11y/useKeyWithClickEvents: keyboard handled by the combobox input
            <div key={`${entry.route}-${entry.target ?? ""}`} id={`search-opt-${index}`} role="option" tabIndex={-1} aria-selected={index === active}
              className="option" data-active={index === active} onMouseDown={(event) => event.preventDefault()} onClick={() => finish(entry)}>
              <Icon name={entry.icon} />
              <span><span className="block">{entry.header}</span><span className="sub">{entry.subtitle}</span></span>
            </div>
          ))}
          {showAll
            // biome-ignore lint/a11y/useKeyWithClickEvents: keyboard handled by the combobox input
            ? <div id={`search-opt-${shown.length}`} role="option" tabIndex={-1} aria-selected={active === shown.length} className="option show-all justify-center"
              data-active={active === shown.length} onMouseDown={(event) => event.preventDefault()} onClick={() => finish()}>Show all results</div>
            : <div role="option" tabIndex={-1} aria-selected="false" aria-disabled="true" className="option justify-center">No results found</div>}
        </div>
      )}
    </search>
  );
}

export function Dashboard({ bridge, initialRoute = "dashboard" }: { bridge: DesktopBridge; initialRoute?: Route }) {
  const [route, setRoute] = useState<Route>(initialRoute);
  const [target, setTarget] = useState<string>();
  // false when navigation came from native chrome that keeps keyboard focus (search field).
  const [moveFocus, setMoveFocus] = useState(true);
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [overlay, setOverlay] = useState(false);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [results, setResults] = useState<{ query: string; entries: SearchEntry[] }>({ query: "", entries: [] });
  const inFlight = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const main = useRef<HTMLElement>(null);
  const first = useRef(true);
  const platform = detectPlatform(snapshot?.session);
  const width = useWidthMode(platform);
  const pane = overlay && width !== "open" ? "overlay" : width;

  const request = useCallback(async (work: () => Promise<Snapshot>, message = "") => {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      setSnapshot(await work());
      setNotice(message);
    } catch (caught) {
      setError(describeError(caught));
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  }, []);

  useEffect(() => { void request(() => bridge.snapshot()); }, [bridge, request]);

  // Pages requested by the palette or a global shortcut: taken from the host once.
  const takeRoute = useRef<() => void>(() => undefined);
  takeRoute.current = () => {
    void bridge.takeRoute().then((next) => {
      if (!next) return;
      navigate(next.route as Route);
      if (!next.pick) return;
      let attempts = 0;
      const timer = setInterval(() => {
        const color = (window as unknown as { __lduColor?: { pick: () => void } }).__lduColor;
        if (color || ++attempts > 20) {
          clearInterval(timer);
          color?.pick();
        }
      }, 100);
    }).catch(() => undefined);
  };
  useEffect(() => {
    takeRoute.current();
    Object.assign(window, { __lduRoute: () => takeRoute.current() });
    return () => { Reflect.deleteProperty(window, "__lduRoute"); };
  }, []);
  useEffect(() => {
    document.documentElement.dataset.appearance = snapshot?.settings.appearance ?? "system";
  }, [snapshot?.settings.appearance]);
  useEffect(() => { if (width === "open") setOverlay(false); }, [width]);
  useEffect(() => { document.documentElement.dataset.platform = presentationFor(platform); }, [platform]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs on every navigation, including repeat searches
  useEffect(() => {
    if (first.current) { first.current = false; return; }
    const element = target ? document.getElementById(target) : null;
    if (!moveFocus) {
      window.scrollTo?.({ top: 0 });
      main.current?.scrollTo?.({ top: 0 });
    } else if (element) {
      element.scrollIntoView({ block: "center" });
      element.dataset.target = "true";
      element.focus();
      const clear = () => { delete element.dataset.target; };
      element.addEventListener("blur", clear, { once: true });
    } else {
      main.current?.scrollTo?.({ top: 0 });
      heading.current?.focus();
    }
  }, [route, target, results, moveFocus]);

  const names = useMemo(() => Object.fromEntries((snapshot?.utilities ?? []).map((u) => [u.id, u.name])) as Record<UtilityId, string>, [snapshot?.utilities]);
  const entries = useMemo(() => snapshot ? searchIndex(names) : [], [snapshot, names]);

  const nativeChrome = snapshot?.presentation.native_chrome ?? false;
  function navigate(next: Route, nextTarget?: string, focus = true) {
    setOverlay(false);
    setRoute(next);
    setTarget(nextTarget);
    setMoveFocus(focus);
  }

  // Native macOS chrome: the sidebar and search field live in AppKit and talk to the page through
  // closed host-validated messages; the page reports its route back to keep the sidebar in sync.
  const shell = useRef({ entries, navigate });
  shell.current = { entries, navigate };
  useEffect(() => {
    const api = {
      attach: () => void request(() => bridge.snapshot()),
      navigate: (next: Route) => shell.current.navigate(next),
      search: (query: string) => {
        const trimmed = query.trim();
        if (!trimmed) { shell.current.navigate("dashboard", undefined, false); return; }
        setResults({ query: trimmed, entries: search(shell.current.entries, trimmed) });
        shell.current.navigate("search", undefined, false);
      },
    };
    Object.assign(window, { __lduShell: api });
    return () => { Reflect.deleteProperty(window, "__lduShell"); };
  }, [bridge, request]);
  useEffect(() => {
    document.documentElement.dataset.shell = nativeChrome ? "native" : "web";
    if (nativeChrome) void bridge.shellRoute(route).catch(() => undefined);
  }, [bridge, nativeChrome, route]);

  function item(page: Route, name: string, icon: IconName, depth = 0) {
    const compact = pane === "compact";
    const button = (
      <button type="button" className="nav-item focus-inset" data-depth={compact ? 0 : depth}
        aria-current={route === page ? "page" : undefined} aria-label={compact ? name : undefined} onClick={() => navigate(page)}>
        <Icon name={icon} />{!compact && <span className="label">{name}</span>}
      </button>
    );
    return <li key={page}>{compact ? <Tooltip content={name}>{button}</Tooltip> : button}</li>;
  }

  const props: PageProps | undefined = snapshot && {
    snapshot, platform, busy, heading, navigate, bridge, announce: setNotice,
    update: (work, message) => void request(work, message),
    setUtility: (id, enabled) => void request(() => bridge.setUtility(id, enabled), `${names[id]} preference saved.`),
    setAppearance: (appearance: Appearance) => void request(() => bridge.setAppearance(appearance), "Theme saved."),
    setMenuBar: (enabled) => void request(() => bridge.setMenuBar(enabled), "Menu bar preference saved."),
    refresh: () => void request(() => bridge.snapshot(), "Diagnostics refreshed."),
  };
  const utility = snapshot?.utilities.find((candidate) => candidate.id === route);

  let page = null;
  if (!props) {
    page = (
      <div className="page">
        <h1 ref={heading} tabIndex={-1} className="t-title page-header">{busy ? "Loading settings…" : "Settings unavailable"}</h1>
        {!busy && <button type="button" className="btn" onClick={() => void request(() => bridge.snapshot())}>Retry</button>}
      </div>
    );
  } else if (utility) page = <UtilityPage key={utility.id} {...props} utility={utility} />;
  else if (route === "general") page = <GeneralPage {...props} />;
  else if (route === "diagnostics") page = <DiagnosticsPage {...props} />;
  else if (route === "search") page = <SearchResultsPage {...props} query={results.query} results={results.entries} />;
  else page = <DashboardPage {...props} />;

  return (
    <div className="shell" data-pane={pane}>
      <button type="button" className="btn skip" onClick={() => main.current?.focus()}>Skip to main content</button>
      {/* On macOS the toolbar sits under a transparent title bar and moves the window. */}
      <header className="titlebar" data-tauri-drag-region={platform === "mac" ? "" : undefined}>
        <div className="brand" data-tauri-drag-region={platform === "mac" ? "" : undefined}>
          {width !== "open" && (
            <Tooltip content={overlay ? "Close navigation" : "Open navigation"}>
              <button type="button" className="btn btn-subtle btn-icon" aria-label="Navigation" aria-expanded={pane === "overlay"}
                aria-controls="navigation" onClick={() => setOverlay(!overlay)}>
                <Icon name="navigation-regular" />
              </button>
            </Tooltip>
          )}
          <img className="brand-mark" src={brandMark} alt="" />
          <span className="brand-name">ForgeToys</span>
        </div>
        {snapshot && <SearchBox entries={entries} platform={platform}
          onChoose={(entry) => navigate(entry.route, entry.target)}
          onSubmit={(query, found) => { setResults({ query, entries: found }); navigate("search"); }} />}
      </header>
      <div className="body">
        <nav id="navigation" className="nav" data-mode={pane} aria-label="Main"
          onKeyDown={(event) => { if (event.key === "Escape" && pane === "overlay") setOverlay(false); }}>
          <ul>
            {item("dashboard", routeTitles.dashboard.name, routeTitles.dashboard.icon)}
            {item("general", routeTitles.general.name, routeTitles.general.icon)}
          </ul>
          <hr className="nav-sep" />
          <ul>
            {snapshot && categories.map((category) => {
              const members = category.utilities.map((id) => snapshot.utilities.find((u) => u.id === id)).filter((u) => u !== undefined);
              if (pane === "compact") return members.map((u) => item(u.id, u.name, utilityIcons[u.id]));
              const expanded = !collapsed[category.id];
              return (
                <li key={category.id}>
                  <button type="button" className="nav-item focus-inset" aria-expanded={expanded} aria-controls={`nav-${category.id}`}
                    onClick={() => setCollapsed({ ...collapsed, [category.id]: expanded })}>
                    <Icon name={category.icon} /><span className="label">{category.name}</span>
                    <Icon name="chevronDown-regular" className="icon chevron" />
                  </button>
                  {expanded && <ul id={`nav-${category.id}`}>{members.map((u) => item(u.id, u.name, utilityIcons[u.id], 1))}</ul>}
                </li>
              );
            })}
          </ul>
          <ul className="nav-footer">
            {item("diagnostics", routeTitles.diagnostics.name, routeTitles.diagnostics.icon)}
          </ul>
        </nav>
        <main ref={main} id="main" className="content" tabIndex={-1}>
          {(error || (snapshot && !snapshot.settings_writable)) && (
            <div className="page pb-0 mb-4 flex flex-col gap-2">
              {error && <InfoBar tone="critical" title="Error" role="alert">{error}</InfoBar>}
              {snapshot && !snapshot.settings_writable && <InfoBar tone="caution" title="Settings are read-only">{storageNames[snapshot.storage]}. Changes cannot be saved.</InfoBar>}
            </div>
          )}
          <div className="sr-only" role="status" aria-live="polite">{notice}</div>
          {page}
        </main>
      </div>
    </div>
  );
}
