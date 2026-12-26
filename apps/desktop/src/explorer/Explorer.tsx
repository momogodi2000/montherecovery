// SPDX-License-Identifier: GPL-3.0-or-later
import {
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { CircleAlert, Pause, RotateCcw, Square } from "lucide-react";
import { rpc, type FileRow, type Job, type Source } from "../api";
import { FileList } from "./FileList";
import { Inspector } from "./Inspector";
import { Splitter } from "./Splitter";
import { StatusBar } from "./StatusBar";
import { Tree } from "./Tree";
import { LIMIT, NO_FILTER, type Filters, type T } from "./types";

const stored = (key: string, fallback: number) =>
  Number(localStorage.getItem(key)) || fallback;

/** One scan: progress, three panes and the export bar. */
export function Explorer({
  t,
  job,
  source,
  task,
  refresh,
  handle,
  notify,
  resume,
  bytes,
  states,
  modes,
  labels,
  pickers,
}: {
  t: T;
  job: Job;
  source?: Source;
  task: (fn: () => Promise<void>) => void;
  refresh: () => Promise<void>;
  handle: (e: unknown) => void;
  notify: (message: string) => void;
  resume: () => void;
  bytes: (n: number) => string;
  states: Record<string, string>;
  modes: Record<string, string>;
  labels: Record<string, string>;
  pickers: ReactNode;
}) {
  const [rows, list] = useState<FileRow[]>([]);
  // Selected ids and their sizes, so the space needed is known across pages.
  const [chosen, select] = useState(new Map<number, number>());
  const [filters, filter] = useState<Filters>(NO_FILTER);
  const [current, focus] = useState<FileRow>();
  const [folders, known] = useState<string[]>([]);
  const [kinds, count] = useState<[string, number, number][]>([]);
  const [left, setLeft] = useState(() => stored("pane-left", 192));
  const [right, setRight] = useState(() => stored("pane-right", 256));
  // Which filters the loaded rows belong to, and whether a page is on its way.
  const generation = useRef(0);
  const loading = useRef(false);
  const complete = useRef(false);
  // Speed since this screen started watching the scan.
  const since = useRef<{ at: number; offset: number }>(undefined);
  const running = job.state === "running" || job.state === "created";
  if (!running) since.current = undefined;
  else if (!since.current && job.offset)
    since.current = { at: Date.now(), offset: job.offset };
  const elapsed = since.current ? (Date.now() - since.current.at) / 1000 : 0;
  const speed =
    elapsed > 2 ? (job.offset - since.current!.offset) / elapsed : 0;
  const remaining = speed > 0 ? (job.size - job.offset) / speed : 0;
  const listing = (after: number) =>
    rpc<FileRow[]>("list_candidates", {
      job_id: job.id,
      ...filters,
      after,
      limit: LIMIT,
    });
  const key = JSON.stringify(filters);
  useEffect(() => {
    const mine = ++generation.current;
    loading.current = true;
    const timer = setTimeout(() => {
      listing(0)
        .then((data) => {
          if (mine !== generation.current) return;
          complete.current = data.length < LIMIT;
          list(data);
        })
        .catch(handle)
        .finally(() => {
          if (mine === generation.current) loading.current = false;
        });
    }, 140);
    return () => clearTimeout(timer);
  }, [job.id, key, job.count, job.state]);
  const more = () => {
    if (loading.current || complete.current) return;
    const mine = generation.current;
    loading.current = true;
    listing(rows.length)
      .then((data) => {
        if (mine !== generation.current) return;
        complete.current = data.length < LIMIT;
        list((old) => [...old, ...data]);
      })
      .catch(handle)
      .finally(() => {
        if (mine === generation.current) loading.current = false;
      });
  };
  useEffect(() => {
    rpc<[string, number, number][]>("summary", { job_id: job.id })
      .then(count)
      .catch(handle);
    if (job.mode === "quick" && !running)
      rpc<string[]>("list_folders", { job_id: job.id })
        .then(known)
        .catch(handle);
  }, [job.id, job.count, job.state]);
  useEffect(() => {
    localStorage.setItem("pane-left", String(left));
    localStorage.setItem("pane-right", String(right));
  }, [left, right]);
  const change = (part: Partial<Filters>) =>
    filter((old) => ({ ...old, ...part }));
  const choose = (some: FileRow[], on: boolean) =>
    select((old) => {
      const next = new Map(old);
      for (const r of some) {
        if (on) next.set(r.id, r.size);
        else next.delete(r.id);
      }
      return next;
    });
  return (
    <section className="sheet">
      <div className="row">
        <h2>
          {modes[job.mode]}, {states[job.state].toLowerCase()}
        </h2>
        <span>
          {job.count} {t("résultat(s)", "result(s)")}
        </span>
      </div>
      {running && (
        <>
          <progress
            max={job.size}
            value={job.mode === "deep" ? job.offset : undefined}
          />
          <div className="row buttons">
            {job.mode === "deep" && (
              <span>
                {bytes(job.offset)} / {bytes(job.size)}
                {speed > 0 &&
                  `, ${bytes(Math.round(speed))}/s, ${
                    remaining < 90
                      ? t(
                          "moins de 2 minutes restantes",
                          "under 2 minutes left",
                        )
                      : `${Math.round(remaining / 60)} ${t("minutes restantes", "minutes left")}`
                  }`}
              </span>
            )}
            {["pause_job", "cancel_job"].map((cmd, i) => (
              <button
                key={cmd}
                onClick={() =>
                  task(async () => {
                    await rpc(cmd, { job_id: job.id });
                    await refresh();
                  })
                }
              >
                {i ? <Square /> : <Pause />}
                {i ? t("Annuler", "Cancel") : t("Pause", "Pause")}
              </button>
            ))}
          </div>
        </>
      )}
      {!running && job.state !== "done" && job.state !== "cancelled" && (
        <>
          <p>
            {job.state === "failed"
              ? t(
                  "Analyse interrompue par une erreur. Essayez le mode profond si le format est incompatible.",
                  "A scan error occurred. Try a deep scan if the format is unsupported.",
                )
              : t("La progression a été enregistrée.", "Progress saved.")}
          </p>
          <button onClick={resume}>
            <RotateCcw />
            {t("Reprendre", "Resume")}
          </button>
        </>
      )}
      {job.state === "failed" && job.last_event && (
        <div className="alert" role="alert">
          <CircleAlert />
          {labels[job.last_event] ?? job.last_event}
        </div>
      )}
      <div className="filters">
        <input
          type="search"
          placeholder={t("Rechercher un nom", "Search names")}
          aria-label={t("Rechercher", "Search")}
          value={filters.search}
          onChange={(e) => change({ search: e.target.value })}
        />
        <select
          aria-label={t("État", "Status")}
          value={filters.status}
          onChange={(e) => change({ status: e.target.value })}
        >
          <option value="">{t("Tous les états", "All statuses")}</option>
          {["valid", "partial", "suspect", "unverifiable"].map((k) => (
            <option key={k} value={k}>
              {states[k]}
            </option>
          ))}
        </select>
        <select
          aria-label={t("Trier par", "Sort by")}
          value={filters.sort}
          onChange={(e) => change({ sort: e.target.value })}
        >
          <option value="">
            {t("Ordre de découverte", "Discovery order")}
          </option>
          <option value="name">{t("Nom", "Name")}</option>
          <option value="size">{t("Taille", "Size")}</option>
          <option value="date">{t("Date", "Date")}</option>
        </select>
      </div>
      <div
        className="panes"
        style={
          {
            "--left": `${left}px`,
            "--right": `${right}px`,
          } as CSSProperties
        }
      >
        <Tree
          t={t}
          filters={filters}
          change={change}
          folders={folders}
          kinds={kinds}
          total={job.count}
          bytes={bytes}
        />
        <Splitter
          label={t("Largeur des filtres", "Filter width")}
          width={left}
          resize={setLeft}
          direction={1}
        />
        <FileList
          t={t}
          rows={rows}
          chosen={chosen}
          focused={current?.id}
          focus={focus}
          choose={choose}
          chooseFolder={(folder) => change({ folder })}
          more={more}
          bytes={bytes}
          states={states}
          resetKey={key}
        />
        <Splitter
          label={t("Largeur des détails", "Details width")}
          width={right}
          resize={setRight}
          direction={-1}
        />
        <Inspector
          t={t}
          row={current}
          jobId={job.id}
          mode={job.mode}
          source={source}
          bytes={bytes}
          states={states}
          handle={handle}
        />
      </div>
      {!rows.length && !running && (
        <p className="empty">
          {t("Aucun fichier pour cette sélection.", "No matching files.")}
        </p>
      )}
      <StatusBar
        t={t}
        job={job}
        source={source}
        chosen={chosen}
        all={() =>
          task(async () => {
            const all = await listing(0);
            select(new Map(all.map((r) => [r.id, r.size])));
            if (all.length === LIMIT)
              notify(
                t(
                  "Sélection limitée aux 500 premiers résultats.",
                  "Selection limited to the first 500 results.",
                ),
              );
          })
        }
        none={() => select(new Map())}
        task={task}
        notify={notify}
        bytes={bytes}
        pickers={pickers}
      />
    </section>
  );
}
