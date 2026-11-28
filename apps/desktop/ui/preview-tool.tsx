// SPDX-License-Identifier: MIT
import { useEffect, useId, useRef, useState } from "react";
import { InfoBar } from "./controls";
import { SettingsCard, SettingsGroup } from "./layout";
import type { DesktopBridge, PreviewError, QuickPreview } from "./model";

const target = "quick-preview";
const errors: Record<PreviewError, string> = {
  "choose-one": "Choose or drop one file at a time.",
  "unsupported-format": "This file type is outside the preview formats.",
  "unsafe-file": "Choose a local regular file and avoid symbolic links.",
  "read-failed": "The file could not be read.",
  "too-large": "The file exceeds the preview size or image dimension limit.",
  "invalid-text": "Use plain UTF-8 or UTF-16 text with a byte-order mark.",
  "invalid-image": "The file is damaged or does not match its image type.",
  cancelled: "The preview was cancelled.",
};

function PreviewImage({ bridge, preview }: { bridge: DesktopBridge; preview: Extract<QuickPreview, { kind: "image" }> }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [failed, setFailed] = useState(false);
  const { id, width, height } = preview;
  useEffect(() => {
    let active = true;
    void bridge.previewPixels(id).then((bytes) => {
      if (!active) return;
      const context = canvas.current?.getContext("2d");
      if (!context || width < 1 || height < 1 || width > 640 || height > 640 || bytes.byteLength !== width * height * 4) {
        setFailed(true);
        return;
      }
      context.putImageData(new ImageData(new Uint8ClampedArray(bytes), width, height), 0, 0);
    }).catch(() => { if (active) setFailed(true); });
    return () => { active = false; };
  }, [bridge, id, width, height]);

  return failed
    ? <InfoBar tone="critical" title="Image unavailable" role="alert">The image preview could not be displayed.</InfoBar>
    : <canvas className="preview-raster" ref={canvas} width={width} height={height} role="img" aria-label={`Preview of ${preview.name}`} />;
}

export default function QuickPreviewTool({ bridge, filePanel }: { bridge: DesktopBridge; filePanel: boolean }) {
  const header = useId();
  const [preview, setPreview] = useState<QuickPreview | null>(null);
  const [problem, setProblem] = useState("");
  const refresh = useRef<() => void>(() => undefined);

  useEffect(() => {
    let active = true;
    let request = 0;
    let timer: ReturnType<typeof setTimeout>;
    const update = () => {
      if (!active) return;
      clearTimeout(timer);
      const current = ++request;
      void bridge.previewStatus().then((value) => {
        if (!active || current !== request) return;
        setPreview(value);
        if (value?.kind === "loading") timer = setTimeout(update, 100);
      }).catch(() => { if (active && current === request) setProblem("Preview is unavailable for this session."); });
    };
    const changed = () => {
      if (!active) return;
      setProblem("");
      setPreview(null);
      update();
    };
    refresh.current = changed;
    Object.assign(window, { __lduFiles: { changed } });
    void bridge.setDropTarget(target).then(update).catch(() => {
      if (active) setProblem("Preview is unavailable for this session.");
    });
    return () => {
      active = false;
      clearTimeout(timer);
      Reflect.deleteProperty(window, "__lduFiles");
      void bridge.setDropTarget(null).catch(() => undefined);
    };
  }, [bridge]);

  return (
    <>
      <SettingsGroup header="File">
        <SettingsCard icon="folder-regular" headerId={header} header={preview?.name || "Choose a file"}
          description={`Drop a JPEG, PNG or plain-text file on this window${filePanel ? " or use Choose" : ""}.`}>
          <div className="tool-actions">
            {filePanel && <button type="button" className="btn" onClick={() => {
              void bridge.chooseFiles(target).catch(() => setProblem("The file chooser could not open."));
            }}>Choose…</button>}
            {preview && <button type="button" className="btn" onClick={() => {
              void bridge.clearSelection(target).then(() => refresh.current()).catch(() => setProblem("The file could not be cleared."));
            }}>{preview.kind === "loading" ? "Cancel" : "Clear"}</button>}
          </div>
        </SettingsCard>
      </SettingsGroup>
      {problem && <InfoBar tone="critical" title="Preview unavailable" role="alert">{problem}</InfoBar>}
      {preview?.kind === "loading" && <p role="status" className="t-secondary tool-note">Loading preview…</p>}
      {preview?.kind === "failed" && <InfoBar tone="caution" title="Preview unavailable" role="alert">{errors[preview.error]}</InfoBar>}
      {(preview?.kind === "text" || preview?.kind === "image") && (
        <SettingsGroup header="Preview">
          <div className="panel quick-preview">
            {preview.kind === "text"
              ? <textarea className="preview-text" rows={10} readOnly value={preview.text} placeholder="Empty file" aria-label={`Text preview of ${preview.name}`} />
              : <PreviewImage key={preview.id} bridge={bridge} preview={preview} />}
          </div>
        </SettingsGroup>
      )}
    </>
  );
}
