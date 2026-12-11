import { call } from "./client";
import type { CacheStatus } from "./generated/CacheStatus";
import type { Settings } from "./generated/Settings";

export type { CacheStatus };

/** Size limits offered, in megabytes. 0 keeps nothing. Matches the Rust side. */
export const CACHE_LIMITS = [0, 100, 250, 500, 1000] as const;

export const cacheStatus = () => call<CacheStatus>("cache_status");

/** Removes every local copy. Mail in Gmail is not touched. */
export const cacheClear = () => call<null>("cache_clear");

export const cacheSetLimit = (megabytes: number) =>
  call<Settings>("cache_set_limit", { megabytes });
