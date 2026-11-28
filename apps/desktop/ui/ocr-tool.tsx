// SPDX-License-Identifier: MIT
import { useEffect, useId, useRef, useState } from "react";
import { ComboBox, InfoBar } from "./controls";
import { SettingsCard, SettingsGroup } from "./layout";
import type { DesktopBridge, OcrCapabilities, OcrError, OcrLanguage, OcrSnapshot, OcrSource } from "./model";

const target = "text-extractor";
const labels: Record<OcrLanguage, string> = { english: "English", italian: "Italiano", arabic: "العربية" };
const tags: Record<OcrLanguage, string> = { english: "en", italian: "it", arabic: "ar" };
const messages: Record<OcrError, string> = {
  "choose-one": "Choose or drop one image.",
  "missing-image": "Choose an image before recognizing text.",
  "unsupported-format": "Use a JPEG or PNG image.",
  "unsafe-file": "Choose a local regular file and avoid symbolic links.",
  "invalid-image": "The image is damaged or does not match its file type.",
  "too-large": "The selection exceeds the supported size.",
  "read-failed": "The image could not be read.",
  "language-unavailable": "This recognition language is unavailable on this Mac.",
  "permission-denied": "Screen Recording permission is required in System Settings. Image recognition is still available.",
  "capture-unavailable": "The selected display could not be captured.",
  "engine-unavailable": "Recognition is unavailable. Wait for any cancelled job to finish and try again.",
  "engine-failed": "The device could not recognize text in this image.",
  cancelled: "Screen selection cancelled.",
  "timed-out": "The selection or recognition took too long.",
};

function errorText(error: unknown, fallback: string): string {
  if (typeof error === "object" && error !== null && "ocr" in error && typeof error.ocr === "string" && Object.hasOwn(messages, error.ocr)) {
    return messages[error.ocr as OcrError];
  }
  return fallback;
}

export default function TextExtractorTool({ bridge, filePanel, announce }: {
  bridge: DesktopBridge;
  filePanel: boolean;
  announce: (message: string) => void;
}) {
  const langId = useId();
  const textId = useId();
  const [caps, setCaps] = useState<OcrCapabilities>();
  const [snapshot, setSnapshot] = useState<OcrSnapshot>({ selected: null, status: null });
  const [language, setLanguage] = useState<OcrLanguage>("english");
  const [resultLanguage, setResultLanguage] = useState<OcrLanguage>("english");
  const [text, setText] = useState("");
  const [problem, setProblem] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const sync = useRef<() => void>(() => undefined);

  useEffect(() => {
    let active = true;
    let request = 0;
    let timer: ReturnType<typeof setTimeout>;
    const refresh = () => {
      if (!active) return;
      clearTimeout(timer);
      const id = ++request;
      void bridge.ocrStatus().then((value) => {
        if (!active || id !== request) return;
        setSnapshot(value);
        if (value.status?.kind === "running" || value.status?.kind === "region") {
          timer = setTimeout(refresh, 100);
        } else if (value.status?.kind === "result") {
          setText(value.status.text);
        }
      }).catch(() => {
        if (active && id === request) setProblem("Could not read recognition status.");
      });
    };
    sync.current = refresh;
    const changed = () => {
      if (!active) return;
      setText("");
      setProblem("");
      refresh();
    };
    Object.assign(window, { __lduFiles: { changed } });
    void bridge.setDropTarget(target).then(async () => {
      if (!active) return;
      const value = await bridge.ocrCapabilities();
      if (!active) return;
      setCaps(value);
      if (value.languages[0]) setLanguage(value.languages[0]);
      refresh();
    }).catch(() => {
      if (active) setProblem("Text recognition is unavailable for this session.");
    });
    return () => {
      active = false;
      clearTimeout(timer);
      Reflect.deleteProperty(window, "__lduFiles");
      void bridge.setDropTarget(null).catch(() => undefined);
    };
  }, [bridge]);

  const status = snapshot.status;
  const working = submitting || status?.kind === "running" || status?.kind === "region";
  const ready = !!caps?.languages.length;
  const start = (source: OcrSource) => {
    setSubmitting(true);
    setText("");
    setProblem("");
    setResultLanguage(language);
    void bridge.ocrStart(source, language).then(() => sync.current()).catch((error: unknown) => {
      setProblem(errorText(error, "Could not start text recognition."));
    }).finally(() => setSubmitting(false));
  };

  const reset = (cancel: boolean) => {
    const action = cancel ? bridge.ocrCancel() : bridge.clearSelection(target);
    void action.then(() => {
      setProblem("");
      setText("");
      sync.current();
    }).catch(() => setProblem("Could not clear recognition."));
  };

  return (
    <>
      {ready && <SettingsGroup header="Source">
        <SettingsCard icon="textChangeCase-regular" headerId={langId} header="Recognition language">
          <ComboBox labelledBy={langId} value={language} disabled={working}
            options={caps.languages.map((id) => ({ value: id, label: labels[id] }))}
            onChange={setLanguage} />
        </SettingsCard>
        <SettingsCard icon="folder-regular" header={snapshot.selected ?? "Image"}
          description="Drop a JPEG or PNG on this window to select it.">
          <div className="tool-actions">
            {filePanel && <button type="button" className="btn" disabled={working} onClick={() => {
              void bridge.chooseFiles(target).catch(() => setProblem("The file chooser could not open."));
            }}>Choose image…</button>}
            <button type="button" className="btn" disabled={working || !snapshot.selected} onClick={() => start("image")}>Recognize text</button>
          </div>
        </SettingsCard>
        {caps.region && <SettingsCard icon="search-regular" header="Screen region"
          description="Drag a rectangle on one display. Press Escape to cancel.">
          <button type="button" className="btn" disabled={working} onClick={() => start("region")}>Select screen region…</button>
        </SettingsCard>}
      </SettingsGroup>}
      {caps && !ready && <InfoBar tone="caution" title="Recognition unavailable">No verified languages are available on this system.</InfoBar>}
      {working && <div className="tool-actions">
        <p className="tool-note" role="status">{status?.kind === "region" ? "Select a screen region…" : "Recognizing text…"}</p>
        <button type="button" className="btn" onClick={() => reset(true)}>Cancel</button>
      </div>}
      {(problem || status?.kind === "failed") && <InfoBar tone="caution" title="Recognition unavailable" role="alert">
        {problem || (status?.kind === "failed" && messages[status.error])}
      </InfoBar>}
      {status?.kind === "result" && <SettingsGroup header="Result">
        <div className="panel ocr-result">
          <label htmlFor={textId}>Recognized text</label>
          <textarea id={textId} className="preview-text" rows={10} dir="auto" lang={tags[resultLanguage]}
            value={text} spellCheck={false} placeholder="No text recognized" onChange={(event) => setText(event.currentTarget.value)} />
          <div className="tool-actions">
            {caps?.clipboard && <button type="button" className="btn" disabled={!text} onClick={() => {
              void bridge.ocrCopy(text).then(() => announce("Text copied")).catch(() => setProblem("Could not copy the text."));
            }}>Copy text</button>}
            <button type="button" className="btn" onClick={() => reset(false)}>Clear</button>
          </div>
        </div>
      </SettingsGroup>}
      {snapshot.selected && !working && status?.kind !== "result" && <button type="button" className="btn" onClick={() => reset(false)}>Clear image</button>}
    </>
  );
}
