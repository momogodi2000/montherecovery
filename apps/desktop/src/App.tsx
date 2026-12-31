// SPDX-License-Identifier: GPL-3.0-or-later
import ImageMap, { type ImageResult } from "./ImageMap";
import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import { DiagnosisPanel } from "./Diagnosis";
import { FormatDrive } from "./FormatDrive";
import { ErrorPanel } from "./ErrorPanel";
import { Erase } from "./Erase";
import { Migration } from "./Migration";
import { About } from "./About";
import { HelpDonate } from "./HelpDonate";
import { OfficialPortal } from "./OfficialPortal";
import { HistoryActions } from "./History";
import { Home } from "./Home";
import { Drives } from "./Drives";
import { SettingsPage, type Theme } from "./Settings";
import { Explorer } from "./explorer/Explorer";
import { Types } from "./Types";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Onboarding, ONBOARDING } from "./Onboarding";
import { formatBytes } from "./i18n";
import {
  ArrowLeft,
  ArrowRight,
  ChevronRight,
  CircleAlert,
  Database,
  Eraser,
  FileSearch,
  FolderOpen,
  HardDrive,
  Download,
  History,
  House,
  Info,
  Languages,
  LifeBuoy,
  LockKeyhole,
  Play,
  Search,
  Settings2,
  Square,
  Trash2,
  Usb,
} from "lucide-react";
import {
  rpc,
  ApiError,
  watchCommands,
  CANCELLABLE,
  type Progress,
  type Settings,
  type Source,
  type Job,
  type Disk,
} from "./api";
import "./style.css";

type Page =
  | "home"
  | "recover"
  | "manage"
  | "erase"
  | "history"
  | "settings"
  | "help"
  | "about";
function App() {
  const [en, language] = useState(localStorage.getItem("lang") === "en");
  const t = (fr: string, eng: string) => (en ? eng : fr);
  const [page, navigate] = useState<Page>("home");
  const [source, setSource] = useState<Source>();
  const [disks, setDisks] = useState<Disk[]>();
  const [listing, list] = useState(false);
  const [theme, paint] = useState<Theme>(
    (localStorage.getItem("theme") as Theme) || "system",
  );
  const [jobs, setJobs] = useState<Job[]>([]);
  const [current, focus] = useState<number>();
  const [resume, setResume] = useState<Job>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<ApiError>();
  // What the failed action was, so that it can be run again.
  const again = useRef<() => Promise<void>>(undefined);
  const [notice, notify] = useState("");
  const [imaged, setImaged] = useState<ImageResult>();
  const [advance, move] = useState<Progress>();
  // What is running and for how long, so that a wait never looks like a freeze.
  const [running, setRunning] = useState("");
  const [seconds, setSeconds] = useState(0);
  useEffect(() => watchCommands(setRunning), []);
  useEffect(() => {
    setSeconds(0);
    if (!busy) return;
    const timer = window.setInterval(() => setSeconds((s) => s + 1), 1000);
    return () => clearInterval(timer);
  }, [busy]);
  const [types, restrict] = useState<string[]>([]);
  const [health, setHealth] = useState<Record<string, string>>({});
  const [settings, configure] = useState<Settings>();
  const heading = useRef<HTMLHeadingElement>(null);
  const job = jobs.find((j) => j.id === current);
  const names = {
    home: t("Accueil", "Home"),
    recover: t("Récupérer", "Recover"),
    manage: t("Gérer un support", "Manage storage"),
    erase: t("Effacer", "Erase"),
    history: t("Sessions", "Sessions"),
    settings: t("Réglages", "Settings"),
    help: t("Aide et don", "Help and donate"),
    about: t("À propos", "About"),
  };
  const modes: Record<string, string> = {
    deep: t("Analyse profonde", "Deep scan"),
    quick: t("Analyse rapide", "Quick scan"),
  };
  const states: Record<string, string> = {
    done: t("Terminée", "Complete"),
    running: t("En cours", "Running"),
    paused: t("En pause", "Paused"),
    created: t("En préparation", "Preparing"),
    cancelled: t("Annulée", "Cancelled"),
    failed: t("Échec", "Failed"),
    interrupted: t("Interrompue", "Interrupted"),
    valid: t("Validé", "Validated"),
    suspect: t("Suspect", "Suspect"),
    partial: t("Partiel", "Partial"),
    unverifiable: t("Non vérifiable", "Unverifiable"),
  };
  const labels: Record<string, string> = {
    DEST_SAME_DISK: t(
      "La destination se trouve sur le disque source. Choisissez un autre disque physique.",
      "Destination is on the source disk. Choose a different physical disk.",
    ),
    UNKNOWN_DISK: t(
      "Disque non identifiable. Utilisez une destination locale distincte.",
      "Cannot identify disk. Choose a separate local drive.",
    ),
    IDENTITY_CHANGED: t(
      "Le support a changé. Sélectionnez la source d’origine.",
      "Source changed. Select the original source.",
    ),
    EXISTS: t(
      "Le fichier existe déjà. Choisissez un autre dossier.",
      "File already exists. Choose another folder.",
    ),
    NO_SPACE: t(
      "Espace insuffisant. Sélectionnez un autre disque.",
      "Insufficient space. Choose another drive.",
    ),
    DEVICE_GONE: t(
      "Source indisponible. Vérifiez la connexion.",
      "Source unavailable. Check the connection.",
    ),
    ACCESS_DENIED: t(
      "Le système a refusé la lecture. Réessayez et acceptez la demande d’autorisation.",
      "The system refused to read it. Try again and accept the permission request.",
    ),
    READER_UNAVAILABLE: t(
      "Autorisation refusée, ou assistant de lecture absent. Installez l’application avec son installateur, puis acceptez la demande.",
      "Permission refused, or the read assistant is missing. Install the app with its installer, then accept the request.",
    ),
    BUSY: t(
      "Une opération est déjà en cours. Consultez les sessions.",
      "An operation is already running. Check Sessions.",
    ),
    HASH_MISMATCH: t(
      "Empreinte différente. Vérifiez la copie et la source.",
      "Digest mismatch. Check the copy and source.",
    ),
    STOP_DEVICE_ERRORS: t(
      "Erreurs répétées. Arrêtez et consultez un spécialiste.",
      "Repeated failures. Stop and contact a specialist.",
    ),
    UNSUPPORTED_FEATURE: t(
      "Format non pris en charge. Essayez l’analyse profonde.",
      "Unsupported format. Try a deep scan.",
    ),
  };
  const bytes = (n: number) => formatBytes(n, en);
  const historyRequest = useRef(0);
  const refresh = async () => {
    const request = ++historyRequest.current;
    const data = await rpc<Job[]>("history");
    if (request === historyRequest.current && !document.hidden) setJobs(data);
  };
  const handle = (e: unknown) => {
    again.current = undefined;
    fail(e instanceof ApiError ? e : new ApiError(String(e)));
  };
  async function task(fn: () => Promise<void>) {
    wait(true);
    setRunning("");
    move(undefined);
    fail(undefined);
    notify("");
    try {
      await fn();
    } catch (e) {
      handle(e);
      again.current = fn;
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    document.documentElement.lang = en ? "en" : "fr";
    localStorage.setItem("lang", en ? "en" : "fr");
  }, [en]);
  useEffect(() => {
    let gone = false;
    const reload = () => {
      if (!gone && !document.hidden) refresh().catch(handle);
    };
    document.addEventListener("visibilitychange", reload);
    const listeners = [
      listen("sessions-changed", reload).then((off) => {
        reload();
        return off;
      }),
      listen<Progress>("progress", ({ payload }) => {
        if (gone || document.hidden) return;
        if (payload.job_id !== undefined) {
          setJobs((rows) =>
            rows.map((j) =>
              j.id === payload.job_id &&
              (j.state === "running" || j.state === "created")
                ? { ...j, state: "running", offset: payload.bytes_done }
                : j,
            ),
          );
        } else move(payload);
      }),
    ];
    listeners.forEach((registration) => registration.catch(handle));
    return () => {
      gone = true;
      document.removeEventListener("visibilitychange", reload);
      listeners.forEach((registration) =>
        registration.then((off) => off()).catch(() => {}),
      );
    };
  }, []);
  useEffect(() => {
    if (theme === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
    localStorage.setItem("theme", theme);
  }, [theme]);
  // The list is read at start, on demand and when the window regains focus.
  const read = useRef(0);
  async function scanDrives() {
    read.current = Date.now();
    list(true);
    try {
      const devices = await rpc<Disk[]>("list_devices");
      setDisks(devices);
      for (const d of devices)
        rpc<string>("disk_health", { disk: d.id })
          .then((value) => setHealth((h) => ({ ...h, [d.id]: value })))
          .catch(() => {});
    } catch (e) {
      setDisks([]);
      handle(e);
    } finally {
      list(false);
    }
  }
  useEffect(() => {
    scanDrives();
    const back = () => {
      if (Date.now() - read.current > 5000) scanDrives();
    };
    window.addEventListener("focus", back);
    // One plug or unplug arrives as a burst: read once it has settled.
    let timer = 0;
    const plugged = listen("drives-changed", () => {
      clearTimeout(timer);
      timer = window.setTimeout(scanDrives, 800);
    });
    plugged.catch(handle);
    return () => {
      window.removeEventListener("focus", back);
      clearTimeout(timer);
      plugged.then((off) => off()).catch(() => {});
    };
  }, []);
  useEffect(() => {
    rpc<Settings>("get_settings")
      .then((value) => {
        configure(value);
        if (!localStorage.getItem("lang")) language(value.langue === "en");
      })
      .catch(handle);
  }, []);
  useEffect(() => {
    heading.current?.focus();
  }, [page, current, source?.id]);
  // Tell the user when a long scan ends while they are elsewhere.
  const seen = useRef<string>(undefined);
  useEffect(() => {
    const before = seen.current;
    seen.current = job && `${job.id}:${job.state}`;
    if (job?.state === "done" && before === `${job.id}:running`) {
      notify(t("Analyse terminée.", "Scan complete."));
      if (!document.hasFocus())
        getCurrentWindow()
          .requestUserAttention(2)
          .catch(() => {});
    }
  }, [job?.id, job?.state]);
  // Alt+1 to Alt+7 open the seven screens.
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      const pages: Page[] = [
        "home",
        "recover",
        "manage",
        "erase",
        "history",
        "settings",
        "about",
      ];
      const next =
        e.altKey && !e.ctrlKey ? pages[Number(e.key) - 1] : undefined;
      if (next && !busy) {
        e.preventDefault();
        go(next);
      }
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  }, [busy]);
  function go(p: Page) {
    navigate(p);
    focus(undefined);
    setSource(undefined);
    setResume(undefined);
    fail(undefined);
    notify("");
  }
  function open(j: Job) {
    go("recover");
    setResume(j);
    if (j.state === "done") focus(j.id);
  }
  /** A physical drive needs permission: ask for it as soon as it is refused. */
  async function pick(d?: Disk) {
    let chosen: Source | null;
    if (!d) chosen = await rpc<Source | null>("pick_image");
    else
      try {
        chosen = await rpc<Source>("probe", { disk: d.id });
      } catch (e) {
        if (!(e instanceof ApiError) || e.code !== "ACCESS_DENIED") throw e;
        notify(
          t(
            "Acceptez la demande d’autorisation pour lire ce disque.",
            "Accept the permission request to read this drive.",
          ),
        );
        chosen = await rpc<Source>("unlock", { disk: d.id });
        notify("");
      }
    if (chosen) setSource(chosen);
  }
  /** From the home screen: open the task and select the drive at once. */
  function open_on(target: Page, d?: Disk) {
    go(target);
    task(() => pick(d));
  }
  /** A drive that needs permission again is unlocked, then the action runs once. */
  async function withAccess<R>(run: (sourceId: number) => Promise<R>) {
    if (!source) throw new ApiError("UNKNOWN_SOURCE");
    try {
      return await run(source.id);
    } catch (e) {
      if (
        !(e instanceof ApiError) ||
        e.code !== "ACCESS_DENIED" ||
        !source.disk
      )
        throw e;
      const again = await rpc<Source>("unlock", { disk: source.disk });
      setSource(again);
      return run(again.id);
    }
  }
  async function start(mode: string, prior?: number) {
    if (!source) return;
    const id = await withAccess((source_id) =>
      rpc<number>(prior ? "resume_job" : "start_scan", {
        source_id,
        ...(prior
          ? { job_id: prior }
          : { mode, types: mode === "deep" ? types : [] }),
      }),
    );
    focus(id);
    setResume(undefined);
    await refresh();
  }
  async function image(resume: boolean) {
    const result = await withAccess((source_id) =>
      rpc<ImageResult | null>("image", { source_id, resume }),
    );
    setImaged(result ?? undefined);
    if (result)
      notify(
        (result.complete
          ? t("Image complète", "Complete image")
          : t(
              "Image incomplète, consultez report.json",
              "Incomplete image, see report.json",
            )) +
          " · SHA-256 " +
          result.sha256,
      );
  }
  const workspace = page === "recover" || page === "manage" || page === "erase";
  const actions = [
    {
      id: "recover" as const,
      icon: FileSearch,
      desc: t(
        "Retrouver des fichiers supprimés ou perdus.",
        "Find deleted or lost files.",
      ),
    },
    {
      id: "manage" as const,
      icon: Usb,
      desc: t(
        "Diagnostiquer, parcourir, copier en image ou migrer.",
        "Diagnose, browse, image or migrate.",
      ),
    },
    {
      id: "erase" as const,
      icon: Eraser,
      desc: t(
        "Préparer une cession. Simulation uniquement.",
        "Prepare a handover. Simulation only.",
      ),
    },
  ];
  const drives = (
    choose: (d: Disk) => { label: string; run: () => void; main?: boolean }[],
  ) => (
    <Drives
      disks={disks}
      health={health}
      loading={listing}
      reload={scanDrives}
      t={t}
      bytes={bytes}
      actions={choose}
    />
  );
  const pickers = (
    <div className="pick">
      {drives((d) => [
        {
          label: t("Choisir", "Choose"),
          run: () => task(() => pick(d)),
          main: true,
        },
      ])}
      <button onClick={() => task(() => pick())}>
        <FolderOpen />
        {t("Ouvrir une image RAW", "Open RAW image")}
      </button>
    </div>
  );
  const sessions = (all: boolean) => (
    <section className="sheet">
      <div className="row">
        <h2>
          {all
            ? t("Historique local", "Local history")
            : t("Sessions récentes", "Recent sessions")}
        </h2>
        {!all && jobs.length > 0 && (
          <button className="plain" onClick={() => go("history")}>
            {t("Tout voir", "View all")}
            <ArrowRight />
          </button>
        )}
      </div>
      {jobs.length === 0 ? (
        <p className="empty">
          <History />
          {t("Vos analyses apparaîtront ici.", "Your scans will appear here.")}
        </p>
      ) : (
        jobs.slice(0, all ? undefined : 4).map((j) => (
          <div className="session" key={j.id}>
            <button
              className="plain"
              onClick={() => {
                if (j.state === "running") {
                  go("recover");
                  focus(j.id);
                } else open(j);
              }}
              disabled={j.state === "cancelled"}
            >
              <Database />
              {modes[j.mode]} {bytes(j.size)}, {j.count}{" "}
              {t("fichiers", "files")}
              <span>
                {new Date(j.created).toLocaleString(en ? "en" : "fr")}
              </span>
            </button>
            <span>{states[j.state]}</span>
            {all && (
              <button
                disabled={j.state === "running" || j.state === "created"}
                aria-label={
                  t("Enregistrer la session", "Save session") + " " + j.id
                }
                onClick={() =>
                  task(() => rpc("export_session", { job_id: j.id }))
                }
              >
                <Download />
              </button>
            )}
            {all && (
              <button
                disabled={j.state === "running"}
                aria-label={
                  t("Supprimer la session", "Delete session") + " " + j.id
                }
                onClick={() =>
                  task(async () => {
                    if (
                      window.confirm(
                        t(
                          "Supprimer cette session et ses résultats locaux ?",
                          "Delete this session and its local results?",
                        ),
                      )
                    ) {
                      await rpc("delete", { job_id: j.id });
                      await refresh();
                    }
                  })
                }
              >
                <Trash2 />
              </button>
            )}
          </div>
        ))
      )}
    </section>
  );
  if (settings?.onboarding_version === 0)
    return (
      <>
        {error && (
          <div className="alert" role="alert">
            <CircleAlert />
            <code>{error.code}</code>
          </div>
        )}
        <Onboarding
          t={t}
          en={en}
          language={language}
          settings={settings}
          change={configure}
          finish={() =>
            task(async () => {
              const done = {
                ...settings,
                langue: en ? "en" : "fr",
                onboarding_version: ONBOARDING,
              };
              await rpc("save_settings", { settings: done });
              configure(done);
            })
          }
        />
      </>
    );
  return (
    <div className="layout">
      <header>
        <button className="brand plain" onClick={() => go("home")}>
          <img alt="" src="/Symbole-Couleur.svg" />
          Monthe Recovery
        </button>
        <div className="tools">
          <span>
            <LockKeyhole />
            {t("Hors ligne", "Offline")}
          </span>
          <button className="plain" onClick={() => language(!en)}>
            <Languages />
            {en ? "Français" : "English"}
          </button>
        </div>
      </header>
      <nav aria-label={t("Navigation principale", "Main navigation")}>
        {(
          [
            { id: "home", icon: House },
            ...actions,
            { id: "history", icon: History },
            { id: "settings", icon: Settings2 },
            { id: "help", icon: LifeBuoy },
            { id: "about", icon: Info },
          ] as const
        ).map(({ id, icon: Icon }) => (
          <button
            key={id}
            aria-current={page === id ? "page" : undefined}
            disabled={busy}
            onClick={() => go(id)}
          >
            <Icon />
            {names[id]}
          </button>
        ))}
        <small>
          Monthe Recovery
          <br />
          {t("Version 0.5.0, préversion", "Version 0.5.0, pre-release")}
        </small>
      </nav>
      <main aria-busy={busy}>
        <OfficialPortal en={en} />
        {busy && (
          <div className="note" role="status">
            <span>
              {running === "format_drive"
                ? t(
                    "Formatage en cours. Ne débranchez pas le support.",
                    "Formatting. Do not unplug the drive.",
                  )
                : running === "probe" || running === "unlock"
                  ? t("Examen du support…", "Examining the drive…")
                  : t("Opération en cours…", "Working…")}{" "}
              {advance &&
                `${Math.floor((advance.bytes_done * 100) / (advance.bytes_total || 1))} %`}{" "}
              <span aria-hidden="true">{seconds > 2 && `${seconds} s`}</span>
            </span>
            {CANCELLABLE.includes(running) && (
              <button onClick={() => rpc("cancel").catch(handle)}>
                <Square />
                {t("Annuler l’opération", "Cancel operation")}
              </button>
            )}
          </div>
        )}
        <fieldset disabled={busy}>
          {workspace && (
            <button
              className="plain back"
              onClick={() => {
                if (current && source) {
                  focus(undefined);
                  setResume(undefined);
                } else if (source) {
                  setSource(undefined);
                } else go("home");
              }}
            >
              <ArrowLeft />
              {t("Retour", "Back")}
            </button>
          )}
          <h1 ref={heading} tabIndex={-1}>
            {page === "home" ? t("Vos supports", "Your drives") : names[page]}
          </h1>
          {error && (
            <ErrorPanel
              error={error}
              fallback={labels[error.code]}
              retry={
                again.current && !busy ? () => task(again.current!) : undefined
              }
              t={t}
              en={en}
            />
          )}
          {imaged && <ImageMap value={imaged} t={t} />}
          {notice && (
            <div className="note" role="status">
              {notice}
            </div>
          )}
          {page === "home" && (
            <Home
              t={t}
              names={names}
              actions={actions}
              go={go}
              image={() => open_on("recover")}
              drives={drives((d) => [
                {
                  label: t("Retrouver des fichiers", "Find files"),
                  run: () => open_on("recover", d),
                  main: true,
                },
                {
                  label: t("Examiner", "Inspect"),
                  run: () => open_on("manage", d),
                },
              ])}
              sessions={sessions(false)}
            />
          )}
          {page === "help" && <HelpDonate en={en} />}
          {page === "about" && <About t={t} en={en} />}
          {page === "settings" && (
            <SettingsPage
              t={t}
              en={en}
              language={language}
              theme={theme}
              paint={paint}
              settings={settings}
              configure={configure}
              task={task}
              notify={notify}
            />
          )}
          {page === "history" && (
            <>
              {sessions(true)}
              <HistoryActions
                t={t}
                empty={!jobs.length}
                task={task}
                refresh={refresh}
                notify={notify}
              />
            </>
          )}
          {page === "manage" && !source && (
            <FormatDrive
              disks={disks}
              t={t}
              en={en}
              bytes={bytes}
              busy={busy}
              task={task}
              notify={notify}
              reload={scanDrives}
            />
          )}
          {workspace && !current && (
            <>
              <p>
                {resume
                  ? t(
                      "Sélectionnez de nouveau la source pour vérifier son identité.",
                      "Select the original source again to check its identity.",
                    )
                  : page === "erase"
                    ? t(
                        "Simulation uniquement. Aucune donnée ne sera modifiée.",
                        "Simulation only. No data will be modified.",
                      )
                    : t(
                        "Choisissez un support ou une image. La source reste en lecture seule.",
                        "Choose a drive or image. The source stays read-only.",
                      )}
              </p>
              {!source ? (
                pickers
              ) : (
                <section className="sheet">
                  <div className="row">
                    <h2>
                      <HardDrive />
                      {source.name}
                    </h2>
                    <button onClick={() => setSource(undefined)}>
                      {t("Changer", "Change")}
                    </button>
                  </div>
                  {page !== "erase" && source.diagnosis && (
                    <DiagnosisPanel value={source.diagnosis} t={t} en={en} />
                  )}
                  <p>
                    {source.format} · {bytes(source.size)} ·{" "}
                    {t("Secteurs de ", "Sector size ")}
                    {bytes(source.sector)}
                  </p>
                  {page === "erase" ? (
                    <>
                      <Erase
                        source={source}
                        t={t}
                        en={en}
                        format={() => go("manage")}
                      />
                    </>
                  ) : (
                    <div className="row buttons">
                      {resume ? (
                        <button
                          className="primary"
                          onClick={() =>
                            task(() => start(resume.mode, resume.id))
                          }
                        >
                          <Play />
                          {t("Reprendre", "Resume")}
                        </button>
                      ) : (
                        <>
                          <button
                            className="primary"
                            onClick={() => task(() => start("quick"))}
                          >
                            <FolderOpen />
                            {page === "manage"
                              ? t("Parcourir les fichiers", "Browse files")
                              : modes.quick}
                          </button>
                          <button onClick={() => task(() => start("deep"))}>
                            <Search />
                            {modes.deep}
                          </button>
                          <Types t={t} chosen={types} change={restrict} />
                        </>
                      )}
                    </div>
                  )}
                  {page === "manage" && (
                    <>
                      <h3>{t("Image disque", "Disk image")}</h3>
                      <p>
                        {t(
                          "Prévoyez un dossier vide sur un autre disque et deux fois la capacité source. Arrêtez en cas de bruit anormal.",
                          "Use an empty folder on another drive with twice the source capacity. Stop if you hear unusual noises.",
                        )}
                      </p>
                      <div className="row buttons">
                        <button onClick={() => task(() => image(false))}>
                          {t("Créer une image", "Create image")}
                        </button>
                        <button onClick={() => task(() => image(true))}>
                          {t("Reprendre une image", "Resume imaging")}
                        </button>
                      </div>
                      <p className="note">
                        {t(
                          "Démarche probatoire : utilisez un bloqueur d’écriture matériel. Un rapport local n’est pas un certificat et ne garantit pas sa recevabilité.",
                          "Evidential work: use a hardware write blocker. A local report is not a certificate and does not guarantee admissibility.",
                        )}
                      </p>
                      <Migration
                        key={source.id}
                        source={source}
                        t={t}
                        en={en}
                        task={task}
                      />
                    </>
                  )}
                </section>
              )}
            </>
          )}
          {job && (
            <Explorer
              key={job.id}
              t={t}
              job={job}
              source={source}
              task={task}
              refresh={refresh}
              handle={handle}
              notify={notify}
              resume={() =>
                source ? task(() => start(job.mode, job.id)) : open(job)
              }
              bytes={bytes}
              states={states}
              modes={modes}
              labels={labels}
              pickers={pickers}
            />
          )}
        </fieldset>
      </main>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
