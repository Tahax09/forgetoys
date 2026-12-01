// SPDX-License-Identifier: MIT
import { useEffect, useId, useState } from "react";
import { ComboBox, InfoBar, type Option } from "./controls";
import { SettingsCard, SettingsGroup } from "./layout";
import { type AccentGroup, capabilityStatus } from "./model";
import { type SettingsToolProps, ShortcutCard } from "./tools";

const groups: Option<AccentGroup>[] = [
  { value: "all", label: "All supported languages" },
  { value: "czech", label: "Czech" },
  { value: "french", label: "French" },
  { value: "german", label: "German" },
  { value: "italian", label: "Italian" },
  { value: "nordic", label: "Nordic languages" },
  { value: "polish", label: "Polish" },
  { value: "portuguese", label: "Portuguese" },
  { value: "romanian", label: "Romanian" },
  { value: "spanish", label: "Spanish" },
  { value: "turkish", label: "Turkish" },
];

const failures: Record<string, string> = {
  "secure-input": "Close the password or secure input field and try again.",
  busy: "A character chooser is already open.",
  unavailable: "The desktop could not open the character chooser.",
};

export default function QuickAccentTool(props: SettingsToolProps) {
  const { snapshot, bridge, update } = props;
  const languageId = useId();
  const [problem, setProblem] = useState("");
  const [pending, setPending] = useState(false);
  const clipboard = capabilityStatus(snapshot, "clipboard");

  useEffect(() => () => {
    void bridge.accentClose().catch(() => undefined);
  }, [bridge]);

  async function openChooser() {
    setProblem("");
    setPending(true);
    try {
      await bridge.accentOpen();
    } catch (reason) {
      const code = reason && typeof reason === "object" && "accent" in reason ? reason.accent : reason;
      setProblem(typeof code === "string" && Object.hasOwn(failures, code)
        ? failures[code] : failures.unavailable);
    } finally {
      setPending(false);
    }
  }

  return (
    <>
      <SettingsGroup header="Character chooser">
        <SettingsCard icon="keyboard-regular" headerId={languageId} header="Language group">
          <ComboBox labelledBy={languageId} value={snapshot.settings.quick_accent} options={groups}
            disabled={!snapshot.settings_writable}
            onChange={(group) => update(() => bridge.accentGroup(group), "Language group saved.")} />
        </SettingsCard>
        <SettingsCard header="Open character chooser"
          description="Pick a base letter, select a character and copy it. Paste it in the app where you need it.">
          <button type="button" className="btn btn-accent" disabled={pending || clipboard.state !== "available"}
            onKeyDown={(event) => {
              if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
            }}
            onClick={() => void openChooser()}>Choose character</button>
        </SettingsCard>
        {snapshot.session === "mac-os" && <ShortcutCard {...props} action="quick-accent" header="Activation shortcut" />}
      </SettingsGroup>
      {problem && <InfoBar role="alert" tone="caution" title="Could not open Quick Accent">{problem}</InfoBar>}
    </>
  );
}
