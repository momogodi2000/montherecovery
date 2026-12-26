// SPDX-License-Identifier: GPL-3.0-or-later
import { invoke } from "@tauri-apps/api/core";
export type Source = {
  id: number;
  name: string;
  size: number;
  sector: number;
  format: string;
  diagnosis?: Diagnosis;
};
export type Diagnosis = {
  state: string;
  table: string;
  volumes: {
    start: number;
    bytes: number;
    format: string;
    state: string;
    files: number;
    truncated: boolean;
    detail: string | null;
  }[];
  advice_fr: string;
  advice_en: string;
};
export type Preview = {
  kind: "text" | "image" | "hex";
  mime: string;
  data: string;
  truncated: boolean;
};
export type Settings = {
  resource_mode: "eco" | "normal" | "fast";
  version: number;
  langue: string;
  memoire_max_mio: number;
  masquer_chemins: boolean;
  conserver_journaux_jours: number;
  simulation_effacement: boolean;
  onboarding_version: number;
  eviter_veille?: boolean;
};
export type Smart = {
  status: "no_anomaly" | "warning" | "critical" | "unavailable";
  temperature_c: number | null;
  used_percent: number | null;
  power_on_hours: number | null;
  media_errors: number | null;
  reallocated_sectors: number | null;
  pending_sectors: number | null;
};
export type FormatOption = {
  disk: string;
  model: string;
  serial: string | null;
  bytes: number;
  refusal: string | null;
  help: Record<string, string> | null;
  filesystems: string[];
};
export type ErasePlan = {
  method: string;
  limits: string[];
  phrase: string;
  identity: { model: string; serial: string | null; size: number };
  refusals: string[];
};
export type MigrationPlan = {
  files: number;
  total_bytes: number;
  free_bytes: number;
  problems: { kind: string; path: string }[];
  problem_count: number;
  can_start: boolean;
  resumable: string | null;
};
export type MigrationState = {
  stage: string;
  files: number;
  phrase: string;
  transformations: string[];
};
export type Progress = {
  job_id?: number;
  bytes_done: number;
  bytes_total: number;
};
export type Job = {
  id: number;
  state: string;
  mode: string;
  created: string;
  size: number;
  offset: number;
  count: number;
  last_event?: string;
};
export type FileRow = {
  id: number;
  name: string;
  size: number;
  modified: string | null;
  status: string;
  deleted: boolean;
  reason: string;
  offset: number | null;
  ext: string;
  sha256: string | null;
  copies: number;
};
export type Disk = {
  id: string;
  model: string;
  bus: string;
  bytes: number;
  sector: number;
  system: boolean;
  serial: string | null;
  read_only: boolean;
  media?: string | null;
  table?: string | null;
  unallocated?: number | null;
  volumes: Volume[];
};
export type Volume = {
  partition: string;
  label: string;
  fs: string;
  size: number;
  free: number | null;
  mounts: string[];
};
export type Receipt = { name: string; sha256?: string; error?: string };
export class ApiError extends Error {
  constructor(
    readonly code: string,
    readonly help?: Record<string, string>,
    /** The request that failed. */
    readonly cmd?: string,
  ) {
    super(code);
  }
}
let seq = 0;
export async function rpc<T>(cmd: string, params?: object): Promise<T> {
  const id = ++seq;
  const result = await invoke<{
    v: number;
    id: number;
    ok: boolean;
    data: T;
    error?: Record<string, string>;
  }>("request", { message: { v: 1, id, cmd, params } });
  if (result.v !== 1 || result.id !== id) throw Error("VERSION");
  if (!result.ok)
    throw new ApiError(result.error?.code ?? "UNKNOWN", result.error, cmd);
  return result.data;
}
