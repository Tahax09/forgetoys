import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import {
  type Appearance,
  type Capability,
  type DesktopBridge,
  type Snapshot,
  type Utility,
  type UtilityId,
  capabilityNames,
  capabilityStatus,
  describeError,
  enabledCount,
  stateNames,
  storageNames,
} from "./model";

type Route = "overview" | "settings" | "diagnostics" | UtilityId;

const glyphs: Record<Route, string> = {
  overview: "▤",
  settings: "⚙",
  diagnostics: "≡",
  "command-palette": "⌘",
  "batch-rename": "Aa",
  "image-resizer": "▣",
  "text-transformations": "¶",
  awake: "☼",
  "color-picker": "◈",
};

const sessionNames: Record<Snapshot["session"], string> = {
  "mac-os": "macOS",
  x11: "X11",
  wayland: "Wayland",
  unknown: "Unknown desktop session",
};

const appearances: Appearance[] = ["system", "light", "dark"];

function Glyph({ page }: { page: Route }) {
  return <span className="glyph" aria-hidden="true">{glyphs[page]}</span>;
}

function Preference({
  checked, disabled, label, onChange,
}: {
  checked: boolean;
  disabled: boolean;
  label: string;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="preference">
      <input type="checkbox" role="switch" aria-checked={checked} checked={checked} disabled={disabled}
        onChange={(event) => onChange(event.currentTarget.checked)} />
      <span>{label}</span>
    </label>
  );
}

function CapabilityList({ snapshot, capabilities }: { snapshot: Snapshot; capabilities: Capability[] }) {
  return (
    <ul className="capabilities">
      {capabilities.map((capability) => {
        const status = capabilityStatus(snapshot, capability);
        return (
          <li key={capability}>
            <div>
              <strong>{capabilityNames[capability]}</strong>
              <p>{status.detail}</p>
            </div>
            <span className="tag" data-state={status.state}>{stateNames[status.state]}</span>
          </li>
        );
      })}
    </ul>
  );
}

export function Dashboard({ bridge }: { bridge: DesktopBridge }) {
  const [route, setRoute] = useState<Route>("overview");
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const inFlight = useRef(false);
  const previousRoute = useRef<Route>(route);
  const main = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);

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
  useEffect(() => {
    document.documentElement.dataset.appearance = snapshot?.settings.appearance ?? "system";
  }, [snapshot?.settings.appearance]);
  useEffect(() => {
    if (previousRoute.current !== route) {
      heading.current?.focus();
      previousRoute.current = route;
    }
  }, [route]);

  function navigate(page: Route) {
    if (page === route) return;
    setRoute(page);
  }

  function nav(page: Route, title: string) {
    return (
      <button type="button" key={page} className="nav-item"
        aria-current={route === page ? "page" : undefined} onClick={() => navigate(page)}>
        <Glyph page={page} /><span>{title}</span>
      </button>
    );
  }

  function toggle(utility: Utility, checked: boolean) {
    void request(() => bridge.setUtility(utility.id, checked), "Utility preference saved.");
  }

  const selected = snapshot?.utilities.find((utility) => utility.id === route);
  const title = selected?.name ?? ({ overview: "Overview", settings: "General settings", diagnostics: "Diagnostics" }[route as "overview" | "settings" | "diagnostics"] ?? "Utility");
  let panel: ReactNode;

  if (!snapshot) {
    panel = <div className="surface empty">
      <p>{busy ? "Loading desktop settings…" : "Desktop settings are unavailable."}</p>
      {!busy && <button type="button" className="action" onClick={() => void request(() => bridge.snapshot())}>Retry</button>}
    </div>;
  } else if (selected) {
    panel = <>
      <section className="surface utility-settings" aria-labelledby="utility-preference">
        <div>
          <h2 id="utility-preference">Utility preference</h2>
          <p>Implementation is planned for Stage {selected.implementation_stage}. Saving this preference starts no utility.</p>
          {selected.id === "color-picker" && <p>Manual entry is the fallback when native sampling is unavailable.</p>}
        </div>
        <Preference label="Enable preference" checked={snapshot.settings.utilities[selected.id]}
          disabled={!snapshot.settings_writable} onChange={(checked) => toggle(selected, checked)} />
      </section>
      <h2 className="section-heading">Capabilities</h2>
      <CapabilityList snapshot={snapshot} capabilities={[...selected.required, ...selected.optional]} />
    </>;
  } else if (route === "settings") {
    const menu = capabilityStatus(snapshot, "menu-bar");
    panel = <div className="stack">
      <section className="surface settings-section">
        <fieldset disabled={!snapshot.settings_writable}>
          <legend>Appearance</legend>
          <p>Choose the dashboard color scheme.</p>
          <div className="radio-group">
            {appearances.map((appearance) => (
              <label key={appearance}>
                <input type="radio" name="appearance" value={appearance}
                  checked={snapshot.settings.appearance === appearance}
                  onChange={() => void request(() => bridge.setAppearance(appearance), "Appearance saved.")} />
                <span>{appearance === "system" ? "System" : appearance === "light" ? "Light" : "Dark"}</span>
              </label>
            ))}
          </div>
        </fieldset>
      </section>
      <section className="surface utility-settings" aria-labelledby="menu-heading">
        <div><h2 id="menu-heading">Menu bar</h2><p>{menu.detail}</p></div>
        <Preference label="Show menu bar item" checked={snapshot.settings.menu_bar}
          disabled={!snapshot.settings_writable || menu.state === "unsupported"}
          onChange={(enabled) => void request(() => bridge.setMenuBar(enabled), "Menu bar preference saved.")} />
      </section>
    </div>;
  } else if (route === "diagnostics") {
    panel = <>
      <section className="surface settings-section" aria-labelledby="host-status">
        <div className="section-line">
          <h2 id="host-status">Desktop host</h2>
          <button type="button" className="action" aria-disabled={busy}
            onClick={() => void request(() => bridge.snapshot(), "Diagnostics refreshed.")}>Refresh</button>
        </div>
        <dl className="details">
          <div><dt>Version</dt><dd>{snapshot.version}</dd></div>
          <div><dt>Architecture</dt><dd>{snapshot.arch}</dd></div>
          <div><dt>Session</dt><dd>{sessionNames[snapshot.session]}</dd></div>
          <div><dt>Settings format</dt><dd>{snapshot.settings.version}</dd></div>
          <div><dt>Storage</dt><dd>{storageNames[snapshot.storage]}</dd></div>
          <div><dt>Local event log</dt><dd>{snapshot.logging_active ? "Active" : "Unavailable"}</dd></div>
          <div><dt>Menu bar</dt><dd>{snapshot.menu_bar_active ? "Active" : "Inactive"}</dd></div>
        </dl>
      </section>
      <h2 className="section-heading">Capabilities</h2>
      <CapabilityList snapshot={snapshot} capabilities={Object.keys(capabilityNames) as Capability[]} />
    </>;
  } else {
    panel = <>
      <div className="summary">
        <div className="surface metric"><span>Registered utilities</span><strong>{snapshot.utilities.length}</strong></div>
        <div className="surface metric"><span>Enabled preferences</span><strong>{enabledCount(snapshot)}</strong></div>
        <div className="surface metric"><span>Desktop session</span><strong className="session-value">{sessionNames[snapshot.session]}</strong></div>
      </div>
      <div className="section-line utility-heading"><h2>Utilities</h2><span>Planned</span></div>
      <ul className="utility-list">
        {snapshot.utilities.map((utility) => (
          <li key={utility.id}>
            <button className="utility-link" type="button" onClick={() => navigate(utility.id)}>
              <Glyph page={utility.id} />
              <span><strong>{utility.name}</strong><small>{utility.description}</small></span>
            </button>
            <Preference label={`Enable ${utility.name} preference`} checked={snapshot.settings.utilities[utility.id]}
              disabled={!snapshot.settings_writable} onChange={(checked) => toggle(utility, checked)} />
          </li>
        ))}
      </ul>
    </>;
  }

  return (
    <div className="shell min-h-screen">
      {/* Keep the document URL stable for the narrowly scoped IPC origin guard. */}
      <button type="button" className="skip" onClick={() => main.current?.focus()}>Skip to main content</button>
      <aside className="sidebar">
        <div className="identity"><span className="mark" aria-hidden="true"><i /><i /><i /><i /></span><strong>Local Desktop <br />Utilities</strong></div>
        <nav aria-label="Dashboard navigation">
          <div className="nav-group">{nav("overview", "Overview")}</div>
          <div className="nav-group">
            <p className="nav-label">Utilities</p>
            {snapshot?.utilities.map((utility) => nav(utility.id, utility.name))}
          </div>
          <div className="nav-group">
            <p className="nav-label">Application</p>
            {nav("settings", "General settings")}
            {nav("diagnostics", "Diagnostics")}
          </div>
        </nav>
        {snapshot && <div className="sidebar-footer"><span>Local workspace</span><span>v{snapshot.version}</span></div>}
      </aside>
      <main className="main" id="main" tabIndex={-1} ref={main}>
        <div className="content">
          <header className="page-heading">
            <h1 ref={heading} tabIndex={-1}>{title}</h1>
            <p>{selected?.description ?? (route === "overview"
              ? "Manage utility preferences and check desktop capabilities."
              : route === "settings" ? "Manage the dashboard and its native entry points."
              : "Inspect the host, settings storage and capability status.")}</p>
          </header>
          {error && <p className="feedback error" role="alert">{error}</p>}
          {snapshot && !snapshot.settings_writable && <p className="feedback warning" role="status">{storageNames[snapshot.storage]}</p>}
          <div className="sr-only" role="status" aria-live="polite">{notice}</div>
          {panel}
        </div>
      </main>
    </div>
  );
}
