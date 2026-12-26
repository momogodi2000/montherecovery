import { invoke } from "@tauri-apps/api/core";
export type Source = {
  id: number;
  name: string;
  size: number;
  sector: number;
  format: string;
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
};
export type Disk = {
  id: string;
  model: string;
  bus: string;
  bytes: number;
  sector: number;
  volumes: { id: string; bytes: number; mounts: string[] }[];
};
export type Receipt = { name: string; sha256?: string; error?: string };
let seq = 0;
export async function rpc<T>(cmd: string, params?: object): Promise<T> {
  const id = ++seq;
  const result = await invoke<{
    v: number;
    id: number;
    ok: boolean;
    data: T;
    error?: { code: string };
  }>("request", { message: { v: 1, id, cmd, params } });
  if (result.v !== 1 || result.id !== id) throw Error("VERSION");
  if (!result.ok) throw Error(result.error?.code ?? "UNKNOWN");
  return result.data;
}
