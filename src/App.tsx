import { useState } from "react";
import { runSpike, setCloseToTray, type SpikeCommand, type SpikeReport } from "./ipc/spikes";
import "./styles.css";

const SPIKES: ReadonlyArray<{ command: SpikeCommand; label: string }> = [
  { command: "spike_credential_manager", label: "Credential Manager" },
  { command: "spike_sqlite", label: "SQLite + FTS5" },
  { command: "spike_toast", label: "Windows toast" },
];

type Outcome = { kind: "report"; report: SpikeReport } | { kind: "error"; message: string };

/** M0 technical-validation harness. Not the product UI (that starts in M1). */
export default function App() {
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
    <main className="spike">
      <h1>Relay — M0 validation</h1>
      <p className="note">Technical spikes with synthetic data only. Not the product UI.</p>

      <section>
        <h2>Spikes</h2>
        {SPIKES.map(({ command, label }) => {
          const outcome = outcomes[command];
          return (
            <div className="row" key={command}>
              <button type="button" onClick={() => void run(command)}>
                Run: {label}
              </button>
              {outcome?.kind === "report" && (
                <span className={outcome.report.ok ? "ok" : "fail"}>
                  {outcome.report.ok ? "PASS" : "FAIL"} — {outcome.report.detail}
                </span>
              )}
              {outcome?.kind === "error" && <span className="fail">ERROR — {outcome.message}</span>}
            </div>
          );
        })}
      </section>

      <section>
        <h2>Window lifecycle</h2>
        <label>
          <input
            type="checkbox"
            checked={closeToTray}
            onChange={(e) => void toggleCloseToTray(e.target.checked)}
          />{" "}
          Close button hides to tray (off = close button exits)
        </label>
        <p className="note">Use the tray menu &quot;Quit&quot; for a real shutdown.</p>
      </section>
    </main>
  );
}
