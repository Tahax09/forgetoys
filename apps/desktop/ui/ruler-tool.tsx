// SPDX-License-Identifier: MIT
import { useEffect, useId, useRef, useState } from "react";
import { ComboBox, InfoBar } from "./controls";
import { SettingsCard, SettingsGroup } from "./layout";
import { capabilityStatus, type DesktopBridge, type RulerError, type RulerMeasurement, type RulerMode, type RulerStatus, type Snapshot } from "./model";

const modes = [
  { value: "horizontal", label: "Horizontal" },
  { value: "vertical", label: "Vertical" },
  { value: "bounding-box", label: "Bounding box" },
  { value: "point-to-point", label: "Point to point" },
] satisfies { value: RulerMode; label: string }[];

const errors: Record<RulerError, string> = {
  unavailable: "The measurement overlay is unavailable.",
  busy: "A measurement overlay is already active.",
  "invalid-display": "The display could not be measured.",
  "display-too-large": "This display exceeds the overlay size limit.",
  "display-changed": "The display changed during measurement. Start a new measurement.",
  "outside-display": "Choose both points on the same display.",
  cancelled: "Measurement cancelled.",
  "timed-out": "The overlay closed after its time limit.",
};
const number = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

function Result({ measurement }: { measurement: RulerMeasurement }) {
  const { value } = measurement;
  const values = value.kind === "bounds" ? [value.width, value.height] : [value.length];
  const format = (unit: "points" | "backing_pixels") => values.map((v) => number.format(v[unit])).join(" × ");
  return <dl className="details" aria-label="Measurement result" aria-live="polite">
    <div><dt>Logical points</dt><dd>{format("points")}</dd></div>
    <div><dt>Display backing pixels</dt><dd>{format("backing_pixels")}</dd></div>
  </dl>;
}

export default function ScreenRulerTool({ bridge, announce, snapshot }: {
  bridge: DesktopBridge;
  announce: (message: string) => void;
  snapshot: Snapshot;
}) {
  const modeId = useId();
  const [ready, setReady] = useState(false);
  const [mode, setMode] = useState<RulerMode>("horizontal");
  const [status, setStatus] = useState<RulerStatus | null>(null);
  const [starting, setStarting] = useState(false);
  const [problem, setProblem] = useState("");
  const refresh = useRef<() => void>(() => undefined);

  useEffect(() => {
    let active = true;
    let request = 0;
    let timer: ReturnType<typeof setTimeout>;
    const sync = () => {
      if (!active) return;
      clearTimeout(timer);
      const current = ++request;
      void bridge.rulerStatus().then((value) => {
        if (!active || current !== request) return;
        setStatus(value);
        if (value?.kind === "opening" || value?.kind === "active") timer = setTimeout(sync, 100);
      }).catch(() => {
        if (active && current === request) setProblem("Could not read measurement status.");
      });
    };
    refresh.current = sync;
    void bridge.rulerScope(true).then(() => { if (active) setReady(true); }).catch(() => {
      if (active) setProblem("Screen Ruler is unavailable in this session.");
    });
    return () => {
      active = false;
      clearTimeout(timer);
      void bridge.rulerScope(false).catch(() => undefined);
    };
  }, [bridge]);

  const working = starting || status?.kind === "opening" || status?.kind === "active";
  const error = problem || (status?.kind === "failed" && status.error !== "cancelled" ? errors[status.error] : "");
  const clipboard = capabilityStatus(snapshot, "clipboard").state === "available";

  const start = () => {
    setStarting(true);
    setStatus(null);
    setProblem("");
    void bridge.rulerStart(mode).then(() => refresh.current()).catch((error: unknown) => {
      const code = error && typeof error === "object" && "ruler" in error && typeof error.ruler === "string" ? error.ruler : "";
      setProblem(Object.hasOwn(errors, code) ? errors[code as RulerError] : "Could not start a measurement.");
    }).finally(() => setStarting(false));
  };

  return (
    <>
      <SettingsGroup header="Measure">
        <SettingsCard icon="resizeImage-regular" headerId={modeId} header="Measurement mode">
          <ComboBox labelledBy={modeId} value={mode} disabled={working} options={modes} onChange={setMode} />
        </SettingsCard>
        <p className="tool-note t-secondary">Measure one display at a time. Move this window to another display to measure there.</p>
        <p className="tool-note">Drag between two points, or use the arrow keys and press Space or Return to set each point. Escape cancels.</p>
        <div className="tool-actions">
          <button className="btn" type="button" disabled={!ready || working} onClick={start}>Start measurement</button>
          {working && <button className="btn" type="button" onClick={() => {
            void bridge.rulerCancel().then(() => { announce("Measurement cancelled"); refresh.current(); })
              .catch(() => setProblem("Could not cancel measurement."));
          }}>Cancel measurement</button>}
        </div>
      </SettingsGroup>
      {working && <p role="status" className="tool-note">{status?.kind === "active" ? "Measurement overlay active…" : "Opening measurement overlay…"}</p>}
      {status?.kind === "failed" && status.error === "cancelled" && !problem && <p role="status" className="tool-note">Measurement cancelled.</p>}
      {error && <InfoBar role="alert" title="Measurement unavailable" tone="caution">{error}</InfoBar>}
      {status?.kind === "measured" && (
        <SettingsGroup header={modes.find((entry) => entry.value === status.measurement.mode)?.label ?? "Result"}>
          <Result measurement={status.measurement} />
          <p className="tool-note t-secondary">Backing pixels are the display’s rendered pixel units. Physical distance requires calibration.</p>
          {clipboard && <div className="tool-actions"><button type="button" className="btn" onClick={() => {
            void bridge.rulerCopy().then(() => announce("Measurement copied")).catch(() => setProblem("Could not copy the measurement."));
          }}>Copy measurement</button></div>}
        </SettingsGroup>
      )}
    </>
  );
}
