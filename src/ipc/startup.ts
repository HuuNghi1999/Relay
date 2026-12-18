import { call } from "./client";
import type { StartupStatus } from "./generated/StartupStatus";

export type { StartupStatus };

export function startupGet(): Promise<StartupStatus> {
  return call<StartupStatus>("startup_get");
}

export function startupSet(enabled: boolean): Promise<StartupStatus> {
  return call<StartupStatus>("startup_set", { enabled });
}
