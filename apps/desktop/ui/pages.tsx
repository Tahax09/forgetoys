// SPDX-License-Identifier: MIT
import brandMark from "./assets/master.svg?no-inline";
import { type ReactNode, type RefObject, lazy, Suspense, useState } from "react";
import {
  type Route,
  type SearchEntry,
  capabilityTone,
  plannedGroups,
  settingId,
  utilityIcons,
} from "./catalog";
import { Badge, ComboBox, Icon, InfoBar, MenuButton, ShortcutControl, ShortcutDialog, ToggleSwitch } from "./controls";
import { Panel, SettingsCard, SettingsGroup } from "./layout";
import {
  type Appearance,
  type Capability,
  type DesktopBridge,
  type Snapshot,
  type Utility,
  type UtilityId,
  capabilityNames,
  capabilityStatus,
  stateNames,
  storageNames,
} from "./model";
import { type Platform, chordLabel } from "./platform";
import { AwakeTool, BatchRenameTool, ColorPickerTool, CommandPaletteTool, ImageResizerTool, type SettingsToolProps, TextTransformationsTool } from "./tools";

export interface PageProps {
  snapshot: Snapshot;
  platform: Platform;
  busy: boolean;
  heading: RefObject<HTMLHeadingElement | null>;
  navigate: (route: Route, target?: string) => void;
  setUtility: (id: UtilityId, enabled: boolean) => void;
  setAppearance: (appearance: Appearance) => void;
  setMenuBar: (enabled: boolean) => void;
  refresh: () => void;
  bridge: DesktopBridge;
  announce: (message: string) => void;
  update: (work: () => Promise<Snapshot>, message?: string) => void;
}

const QuickPreviewTool = lazy(() => import("./preview-tool"));
const TextExtractorTool = lazy(() => import("./ocr-tool"));
const FileLocksmithTool = lazy(() => import("./locksmith-tool"));
const ScreenRulerTool = lazy(() => import("./ruler-tool"));
const QuickAccentTool = lazy(() => import("./accent-tool"));

const tools: Partial<Record<UtilityId, (props: SettingsToolProps) => ReactNode>> = {
  "text-transformations": TextTransformationsTool,
  "batch-rename": BatchRenameTool,
  "image-resizer": ImageResizerTool,
  "command-palette": CommandPaletteTool,
  awake: AwakeTool,
  "color-picker": ColorPickerTool,
  "quick-accent": (props) => <Suspense fallback={<p role="status">Loading Quick Accent…</p>}><QuickAccentTool {...props} /></Suspense>,
  "screen-ruler": (props) => <Suspense fallback={<p role="status">Loading Screen Ruler…</p>}><ScreenRulerTool {...props} /></Suspense>,
  "file-locksmith": (props) => <Suspense fallback={<p role="status">Loading File Locksmith…</p>}><FileLocksmithTool {...props} /></Suspense>,
  "text-extractor": (props) => <Suspense fallback={<p role="status">Loading Text Extractor…</p>}><TextExtractorTool {...props} /></Suspense>,
  "quick-preview": (props) => <Suspense fallback={<p role="status">Loading Quick Preview…</p>}><QuickPreviewTool {...props} /></Suspense>,
};

const sessionNames: Record<Snapshot["session"], string> = {
  "mac-os": "macOS",
  x11: "X11",
  wayland: "Wayland",
  unknown: "Unknown desktop session",
};

const materialNames: Record<Snapshot["presentation"]["material"], string> = {
  opaque: "Opaque",
  vibrancy: "Native vibrancy",
  "liquid-glass": "Native Liquid Glass",
};

function Title({ heading, children }: { heading: PageProps["heading"]; children: string }) {
  return <h1 ref={heading} tabIndex={-1} className="t-title page-header">{children}</h1>;
}

function CapabilityBadge({ snapshot, capability }: { snapshot: Snapshot; capability: Capability }) {
  const status = capabilityStatus(snapshot, capability);
  const look = capabilityTone[status.state];
  return <Badge tone={look.tone} icon={look.icon}>{stateNames[status.state]}</Badge>;
}

const gatedUtilities: Partial<Record<UtilityId, Capability>> = {
  "text-extractor": "offline-ocr",
  "screen-ruler": "screen-geometry",
  "quick-accent": "accent-chooser",
};

function unavailableCapability(snapshot: Snapshot, id: UtilityId): Capability | undefined {
  const capability = gatedUtilities[id];
  if (capability && capabilityStatus(snapshot, capability).state !== "available") return capability;
}

function PlannedBadge({ stage }: { stage: number }) {
  return <Badge tone="attention" icon="clock-regular">Planned · Stage {stage}</Badge>;
}

export function DashboardPage({ snapshot, heading, navigate, setUtility, busy, platform }: PageProps) {
  const [sort, setSort] = useState<"name" | "status">("name");
  const utilities = [...snapshot.utilities].sort((a, b) => sort === "status"
    ? Number(snapshot.settings.utilities[b.id]) - Number(snapshot.settings.utilities[a.id]) || a.name.localeCompare(b.name)
    : a.name.localeCompare(b.name));
  const quick = utilities.filter((u) => u.id in tools && snapshot.settings.utilities[u.id]);
  return (
    <div className="page">
      <Title heading={heading}>Dashboard</Title>
      <div className="mb-4">
        <InfoBar title="Development build">
          {snapshot.utilities.some((utility) => utility.id === "quick-preview") ? "Utilities run on this computer. Availability depends on your desktop and its permissions." : "All six utilities are implemented. Availability depends on your desktop and its permissions."}
        </InfoBar>
      </div>
      <div className="dash-grid">
        <div className="flex flex-col gap-4">
          <Panel title="Quick access">
            {quick.length === 0
              ? <p className="panel-empty">No actions to show. Turn on a ready utility to see it here.</p>
              : (
                <ul className="module-list">
                  {quick.map((utility) => (
                    <li key={utility.id} className="module-row">
                      <button type="button" className="module-link focus-inset" onClick={() => navigate(utility.id)}>
                        <Icon name={utilityIcons[utility.id]} className="icon icon-20 module-tile" />
                        <span className="name">Open {utility.name}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
          </Panel>
          <Panel title="Shortcuts overview">
            {snapshot.shortcuts.every((s) => s.state !== "active")
              ? <p className="panel-empty">No active shortcuts. Turn on Command Palette or set a Color Picker shortcut.</p>
              : (
                <ul className="module-list">
                  {snapshot.shortcuts.filter((s) => s.state === "active" && s.chord).map((s) => (
                    <li key={s.action} className="module-row">
                      <span className="name">{s.action === "command-palette" ? "Command Palette" : "Pick a color"}</span>
                      <span className="t-caption t-secondary">{s.chord && chordLabel({ modifiers: s.chord.modifiers, key: s.chord.key }, platform)}</span>
                    </li>
                  ))}
                </ul>
              )}
          </Panel>
        </div>
        <Panel title="Utilities" action={
          <MenuButton label="Sort utilities" icon="arrowSort-regular" value={sort} onChange={setSort}
            options={[{ value: "name", label: "Alphabetical" }, { value: "status", label: "By status" }]} />
        }>
          <ul className="module-list">
            {utilities.map((utility) => (
              <li key={utility.id} className="module-row">
                <button type="button" className="module-link focus-inset" onClick={() => navigate(utility.id)}>
                  <Icon name={utilityIcons[utility.id]} className="icon icon-20 module-tile" />
                  <span className="name">{utility.name}</span>
                  <span className="t-caption t-secondary">{utility.id in tools ? "Ready" : "Planned"}</span>
                </button>
                <ToggleSwitch checked={snapshot.settings.utilities[utility.id]} stateText={false} label={`Enable ${utility.name}`}
                  disabled={busy || !snapshot.settings_writable || !!unavailableCapability(snapshot, utility.id)} onChange={(on) => setUtility(utility.id, on)} />
              </li>
            ))}
          </ul>
        </Panel>
      </div>
    </div>
  );
}

const themeOptions: { value: Appearance; label: string }[] = [
  { value: "system", label: "Use system setting" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

export function GeneralPage({ snapshot, heading, busy, setAppearance, setMenuBar }: PageProps) {
  const menu = capabilityStatus(snapshot, "menu-bar");
  const readOnly = !snapshot.settings_writable;
  const storageTone = readOnly ? "critical" : snapshot.storage === "recovered" ? "caution" : "success";
  return (
    <div className="page">
      <Title heading={heading}>General</Title>
      <SettingsGroup header="About">
        <SettingsCard header={<><img className="about-mark" src={brandMark} alt="" /> ForgeToys</>}
          description={`Version ${snapshot.version} · ${snapshot.arch}. Independent local desktop tools inspired by Microsoft PowerToys.`}>
          <Badge tone="neutral" icon="shieldCheckmark-regular">Offline</Badge>
        </SettingsCard>
      </SettingsGroup>
      <SettingsGroup header="Appearance & behavior">
        <SettingsCard id={settingId("general", "theme")} icon="paintBrush-regular" headerId="theme-header" header="App theme"
          description="Select which app theme to display">
          <ComboBox labelledBy="theme-header" value={snapshot.settings.appearance} options={themeOptions}
            disabled={busy || readOnly} onChange={setAppearance} />
        </SettingsCard>
        <SettingsCard id={settingId("general", "menu-bar")} icon="window-regular" headerId="menu-header"
          header={snapshot.session === "mac-os" ? "Show menu bar item" : "Menu bar item"} description={menu.detail}>
          {snapshot.session === "mac-os" && menu.state !== "unsupported"
            ? <ToggleSwitch labelledBy="menu-header" checked={snapshot.settings.menu_bar} disabled={busy || readOnly} onChange={setMenuBar} />
            : <CapabilityBadge snapshot={snapshot} capability="menu-bar" />}
        </SettingsCard>
      </SettingsGroup>
      <SettingsGroup header="Settings storage">
        <SettingsCard id={settingId("general", "storage")} icon="save-regular" header="Settings file"
          description={`${storageNames[snapshot.storage]}. Settings are stored only on this device.`}>
          <Badge tone={storageTone} icon={readOnly ? "lockClosed-filled" : storageTone === "caution" ? "warning-filled" : "checkmarkCircle-filled"}>
            {readOnly ? "Read-only" : snapshot.storage === "recovered" ? "Recovered" : "Writable"}
          </Badge>
        </SettingsCard>
      </SettingsGroup>
      <SettingsGroup header="Privacy">
        <SettingsCard icon="shieldCheckmark-regular" header="Diagnostic data"
          description="Nothing is collected or sent. A small local event log records event types only, never content.">
          <Badge tone="success" icon="checkmarkCircle-filled">None collected</Badge>
        </SettingsCard>
      </SettingsGroup>
    </div>
  );
}

export function DiagnosticsPage({ snapshot, heading, busy, refresh }: PageProps) {
  const capabilities = (Object.keys(capabilityNames) as Capability[]).filter((capability) => (
    !["offline-ocr", "file-inspection", "screen-geometry", "accent-chooser"].includes(capability) || snapshot.capabilities.some((status) => status.capability === capability)
  ));
  return (
    <div className="page">
      <Title heading={heading}>Diagnostics</Title>
      <SettingsGroup header="Desktop host" action={<button type="button" className="btn" aria-disabled={busy} onClick={() => { if (!busy) refresh(); }}>Refresh</button>}>
        <dl className="details">
          <div><dt>Version</dt><dd>{snapshot.version}</dd></div>
          <div><dt>Architecture</dt><dd>{snapshot.arch}</dd></div>
          <div><dt>Session</dt><dd>{sessionNames[snapshot.session]}</dd></div>
          <div><dt>Settings format</dt><dd>{snapshot.settings.version}</dd></div>
          <div><dt>Storage</dt><dd>{storageNames[snapshot.storage]}</dd></div>
          <div><dt>Local event log</dt><dd>{snapshot.logging_active ? "Active" : "Unavailable"}</dd></div>
          <div><dt>Menu bar item</dt><dd>{snapshot.menu_bar_active ? "Active" : "Inactive"}</dd></div>
          {snapshot.presentation.os_major !== null && <div><dt>macOS version</dt><dd>{snapshot.presentation.os_major}</dd></div>}
          <div><dt>Window material</dt><dd>{materialNames[snapshot.presentation.material]}. {snapshot.presentation.detail}</dd></div>
        </dl>
      </SettingsGroup>
      <SettingsGroup header="Capabilities">
        {capabilities.map((capability) => (
          <SettingsCard key={capability} header={capabilityNames[capability]} description={capabilityStatus(snapshot, capability).detail}>
            <CapabilityBadge snapshot={snapshot} capability={capability} />
          </SettingsCard>
        ))}
      </SettingsGroup>
    </div>
  );
}

export function UtilityPage({ snapshot, heading, busy, platform, setUtility, utility, bridge, announce, update }: PageProps & { utility: Utility }) {
  const Tool = tools[utility.id];
  const [editing, setEditing] = useState<{ capability: Capability; opener: HTMLElement }>();
  const enabled = snapshot.settings.utilities[utility.id];
  const unsupported = unavailableCapability(snapshot, utility.id);
  const capabilities = [...utility.required.map((c) => [c, true] as const), ...utility.optional.map((c) => [c, false] as const)];
  const editingStatus = editing && capabilityStatus(snapshot, editing.capability);
  return (
    <div className="page">
      <Title heading={heading}>{utility.name}</Title>
      <div className="page-head">
        <span className="hero" aria-hidden="true"><Icon name={utilityIcons[utility.id]} /></span>
        <div>
          <p className="t-secondary m-0">{utility.description}</p>
          <div className="page-badges">
            {unsupported ? <CapabilityBadge snapshot={snapshot} capability={unsupported} /> : Tool ? <Badge tone="success" icon="checkmarkCircle-filled">Available</Badge> : <PlannedBadge stage={utility.implementation_stage} />}
            {utility.id === "color-picker" && <Badge tone="neutral" icon="color-regular">Color math ready</Badge>}
          </div>
        </div>
      </div>
      <SettingsGroup>
        <SettingsCard icon={utilityIcons[utility.id]} headerId={`${utility.id}-enable`} header={`Enable ${utility.name}`}>
          <ToggleSwitch labelledBy={`${utility.id}-enable`} checked={enabled} disabled={busy || !snapshot.settings_writable || !!unsupported}
            onChange={(on) => setUtility(utility.id, on)} />
        </SettingsCard>
      </SettingsGroup>
      {Tool && enabled && !unsupported && <Tool bridge={bridge} mac={platform === "mac"} filePanel={snapshot.file_panel} announce={announce} snapshot={snapshot} platform={platform} update={update} />}
      {Tool && !enabled && !unsupported && (
        <div className="mt-2">
          <InfoBar title={`Turn on ${utility.name} to use it`}>It runs only when you use it. Nothing runs in the background.</InfoBar>
        </div>
      )}
      {!Tool && (
        <div className="mt-2">
          <InfoBar title="Not implemented yet">
            {utility.name} is planned for Stage {utility.implementation_stage}. Turning it on saves your preference. Nothing runs in the background.
          </InfoBar>
        </div>
      )}
      <SettingsGroup header="Requirements">
        {capabilities.map(([capability, required]) => (
          <SettingsCard key={capability} header={`${capabilityNames[capability]}${required ? "" : " (optional)"}`}
            description={capabilityStatus(snapshot, capability).detail}>
            <CapabilityBadge snapshot={snapshot} capability={capability} />
          </SettingsCard>
        ))}
      </SettingsGroup>
      {!Tool && plannedGroups[utility.id].map((group) => (
        <SettingsGroup key={group.header} header={group.header}>
          {group.settings.map((setting) => {
            const headerId = `${utility.id}-${setting.key}`;
            const control = setting.control;
            return (
              <SettingsCard key={setting.key} id={settingId(utility.id, setting.key)} icon={setting.icon} headerId={headerId}
                header={setting.header} description={setting.description}>
                <PlannedBadge stage={utility.implementation_stage} />
                {control.kind === "toggle" && <ToggleSwitch labelledBy={headerId} checked={control.on} disabled />}
                {control.kind === "select" && <ComboBox labelledBy={headerId} disabled value="planned" options={[{ value: "planned", label: control.value }]} />}
                {control.kind === "text" && <span className="card-value">{control.value}</span>}
                {control.kind === "shortcut" && <ShortcutControl platform={platform} labelledBy={headerId} onEdit={(opener) => setEditing({ capability: control.capability, opener })} />}
              </SettingsCard>
            );
          })}
        </SettingsGroup>
      ))}
      {editing && editingStatus && (
        <ShortcutDialog platform={platform} available={editingStatus.state === "available"} opener={editing.opener}
          reason={`${capabilityNames[editing.capability]}: ${stateNames[editingStatus.state]}. ${editingStatus.detail} Shortcuts can be saved once ${utility.name} is implemented and this capability is available.`}
          onClose={() => setEditing(undefined)} />
      )}
    </div>
  );
}

export function SearchResultsPage({ heading, navigate, query, results }: PageProps & { query: string; results: SearchEntry[] }) {
  return (
    <div className="page">
      <h1 ref={heading} tabIndex={-1} className="t-title page-header">Results for “{query}”</h1>
      {results.length === 0
        ? <p className="t-secondary">No results found.</p>
        : <div className="group-cards">
          {results.map((entry) => (
            <button key={`${entry.route}-${entry.target ?? ""}`} type="button" className="card is-clickable focus-inset text-left"
              onClick={() => navigate(entry.route, entry.target)}>
              <Icon name={entry.icon} className="icon card-icon" />
              <span className="card-text"><span className="card-header block">{entry.header}</span><span className="card-description block">{entry.subtitle}</span></span>
              <Icon name="chevronRight-regular" className="icon" />
            </button>
          ))}
        </div>}
    </div>
  );
}
