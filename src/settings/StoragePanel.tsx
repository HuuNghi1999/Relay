import { useEffect, useState } from "react";
import { strings } from "../i18n/strings";
import { fileSize } from "../mail/format";
import { CACHE_LIMITS, cacheClear, cacheSetLimit, cacheStatus } from "../ipc/cache";
import type { CacheStatus } from "../ipc/cache";
import { Banner } from "../ui/Banner";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";

export function StoragePanel() {
  const [status, setStatus] = useState<CacheStatus | null>(null);
  const [failed, setFailed] = useState(false);
  const [asking, setAsking] = useState(false);

  // Bumped after a change so the numbers are read again.
  const [reads, setReads] = useState(0);
  const reread = () => setReads((n) => n + 1);

  useEffect(() => {
    let cancelled = false;
    cacheStatus()
      .then((next) => {
        if (cancelled) return;
        setStatus(next);
        setFailed(false);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [reads]);

  async function choose(megabytes: number) {
    try {
      await cacheSetLimit(megabytes);
      reread();
    } catch {
      // The choices keep showing what is saved.
      setFailed(true);
    }
  }

  async function clear() {
    setAsking(false);
    try {
      await cacheClear();
      reread();
    } catch {
      setFailed(true);
    }
  }

  return (
    <div className="rl-settings__panel">
      <h1 className="rl-headline-lg">{strings.settings.storage}</h1>
      <p className="rl-body-md rl-muted">{strings.storage.intro}</p>
      {failed ? <Banner tone="error">{strings.storage.failed}</Banner> : null}
      {status && !status.available ? <Banner>{strings.storage.unavailable}</Banner> : null}
      {status?.available ? (
        <>
          <p className="rl-body-md" role="status">
            {strings.storage.used(status.threads, fileSize(status.bytes))}
          </p>
          <fieldset className="rl-themes">
            <legend className="rl-title-md">{strings.storage.limit}</legend>
            <p className="rl-body-sm rl-muted" style={{ gridColumn: "1 / -1" }}>
              {strings.storage.limitHelp}
            </p>
            {CACHE_LIMITS.map((megabytes) => (
              <label key={megabytes} className="rl-theme-option">
                <input
                  type="radio"
                  name="cache-limit"
                  checked={status.limitMb === megabytes}
                  onChange={() => void choose(megabytes)}
                />
                <span className="rl-label-lg">{strings.storage.limitLabel(megabytes)}</span>
              </label>
            ))}
          </fieldset>
          <div>
            <Button
              variant="secondary"
              disabled={status.threads === 0}
              onClick={() => setAsking(true)}
            >
              {strings.storage.clear}
            </Button>
          </div>
          <p className="rl-body-sm rl-muted">{strings.storage.protected}</p>
        </>
      ) : null}
      <ConfirmDialog
        open={asking}
        title={strings.storage.confirmTitle}
        description={strings.storage.confirmBody}
        confirmLabel={strings.storage.clear}
        destructive
        onConfirm={() => void clear()}
        onCancel={() => setAsking(false)}
      />
    </div>
  );
}
