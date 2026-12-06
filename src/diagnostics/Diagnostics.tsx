import { useState } from "react";
import { Button } from "../ui/Button";
import { runSpike, setCloseToTray } from "./spikes";
import type { SpikeCommand, SpikeReport } from "./spikes";

const SPIKES: ReadonlyArray<{ command: SpikeCommand; label: string }> = [
  { command: "spike_credential_manager", label: "Credential Manager" },
  { command: "spike_sqlite", label: "SQLite + FTS5" },
  { command: "spike_toast", label: "Windows toast" },
];

type Outcome = { kind: "report"; report: SpikeReport } | { kind: "error"; message: string };

/** Development-only harness from M0. Never bundled into release builds. */
export default function Diagnostics() {
  const [outcomes, setOutcomes] = useState<Partial<Record<SpikeCommand, Outcome>>>({});
  const [closeToTray, setCloseToTrayState] = useState(true);

  async function run(command: SpikeCommand) {
    try {
      const report = await runSpike(command);
      setOutcomes((o) => ({ ...o, [command]: { kind: "report", report } }));
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setOutcomes((o) => ({ ...o, [command]: { kind: "error", message } }));
    }
  }

  async function toggleCloseToTray(enabled: boolean) {
    await setCloseToTray(enabled);
    setCloseToTrayState(enabled);
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">Diagnostics</h1>
      <p className="rl-body-md rl-muted">
        Development-only technical spikes with synthetic data. Not available in release builds.
      </p>
      {SPIKES.map(({ command, label }) => {
        const outcome = outcomes[command];
        return (
          <div key={command} style={{ display: "flex", gap: 12, alignItems: "center" }}>
            <Button onClick={() => void run(command)}>Run: {label}</Button>
            {outcome?.kind === "report" ? (
              <span className="rl-body-md">
                {outcome.report.ok ? "PASS" : "FAIL"} — {outcome.report.detail}
              </span>
            ) : null}
            {outcome?.kind === "error" ? (
              <span className="rl-body-md">ERROR — {outcome.message}</span>
            ) : null}
          </div>
        );
      })}
      <label className="rl-body-md">
        <input
          type="checkbox"
          checked={closeToTray}
          onChange={(e) => void toggleCloseToTray(e.target.checked)}
        />{" "}
        Close button hides to tray (off = close button exits)
      </label>
    </div>
  );
}
