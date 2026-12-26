import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import { DiagnosisPanel } from "./Diagnosis";
import { Format } from "./Format";
import { Erase } from "./Erase";
import { Migration } from "./Migration";
import { About } from "./About";
import { Onboarding, ONBOARDING } from "./Onboarding";
import { formatBytes } from "./i18n";
import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  ChevronRight,
  CircleAlert,
  Database,
  FileSearch,
  FolderOpen,
  HardDrive,
  History,
  House,
  Info,
  Languages,
  LockKeyhole,
  Pause,
  Play,
  RotateCcw,
  Search,
  ShieldCheck,
  Square,
  Trash2,
  Usb,
} from "lucide-react";
import {
  rpc,
  ApiError,
  type Preview,
  type Progress,
  type Settings,
  type Source,
  type Job,
  type FileRow,
  type Disk,
  type Receipt,
} from "./api";
import "./style.css";

type Page = "home" | "recover" | "manage" | "erase" | "history" | "about";
function App() {
  const [en, language] = useState(localStorage.getItem("lang") === "en");
  const t = (fr: string, eng: string) => (en ? eng : fr);
  const [page, navigate] = useState<Page>("home");
  const [source, setSource] = useState<Source>();
  const [disks, setDisks] = useState<Disk[]>([]);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [current, focus] = useState<number>();
  const [resume, setResume] = useState<Job>();
  const [rows, list] = useState<FileRow[]>([]);
  const [chosen, select] = useState<number[]>([]);
  const [query, search] = useState("");
  const [status, filter] = useState("");
  const [cursors, turn] = useState([0]);
  const [busy, wait] = useState(false);
  const [error, fail] = useState<ApiError>();
  const [receipts, report] = useState<Receipt[]>([]);
  const [notice, notify] = useState("");
  const [preview, show] = useState<{ name: string; value: Preview }>();
  const [advance, move] = useState<Progress>();
  const [operator, sign] = useState("");
  const [settings, configure] = useState<Settings>();
  const heading = useRef<HTMLHeadingElement>(null);
  const job = jobs.find((j) => j.id === current);
  const running = job?.state === "running" || job?.state === "created";
  const names = {
    home: t("Accueil", "Home"),
    recover: t("Récupérer", "Recover"),
    manage: t("Gérer un support", "Manage storage"),
    erase: t("Effacer", "Erase"),
    history: t("Sessions", "Sessions"),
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
      "Accès refusé. Utilisez une image RAW accessible en lecture.",
      "Access denied. Use a readable RAW image.",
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
  const handle = (e: unknown) =>
    fail(e instanceof ApiError ? e : new ApiError(String(e)));
  async function task(fn: () => Promise<void>) {
    wait(true);
    move(undefined);
    fail(undefined);
    notify("");
    try {
      await fn();
    } catch (e) {
      handle(e);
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
  useEffect(() => {
    if (!current || !job) return;
    let live = true;
    const timer = setTimeout(() => {
      rpc<FileRow[]>("list_candidates", {
        job_id: current,
        status,
        search: query,
        after: cursors.at(-1),
        limit: 51,
      })
        .then((data) => {
          if (live) list(data);
        })
        .catch(handle);
    }, 140);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [current, status, query, cursors, job?.count, job?.state]);
  function reset() {
    select([]);
    report([]);
    search("");
    filter("");
    turn([0]);
    list([]);
    show(undefined);
  }
  function go(p: Page) {
    navigate(p);
    focus(undefined);
    setSource(undefined);
    setResume(undefined);
    setDisks([]);
    reset();
    fail(undefined);
    notify("");
  }
  function open(j: Job) {
    go("recover");
    setResume(j);
    if (j.state === "done") focus(j.id);
  }
  async function pick(d?: Disk, unlock = false) {
    const s = await (d
      ? rpc<Source>(unlock ? "unlock" : "probe", { disk: d.id })
      : rpc<Source | null>("pick_image"));
    if (s) {
      setSource(s);
      setDisks([]);
    }
  }
  async function start(mode: string, prior?: number) {
    if (!source) return;
    const id = await rpc<number>(prior ? "resume_job" : "start_scan", {
      source_id: source.id,
      ...(prior ? { job_id: prior } : { mode }),
    });
    reset();
    focus(id);
    setResume(undefined);
    await refresh();
  }
  async function image(resume: boolean) {
    const result = await rpc<{ complete: boolean; sha256: string } | null>(
      "image",
      { source_id: source?.id, resume },
    );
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
        "Retrouvez des fichiers supprimés sur une carte, un disque ou une image RAW.",
        "Find deleted files on a card, drive or RAW image.",
      ),
      link: t("Lancer la récupération", "Start recovery"),
    },
    {
      id: "manage" as const,
      icon: Usb,
      desc: t(
        "Identifiez un volume, parcourez ses fichiers ou créez une image disque.",
        "Identify a volume, browse files or create a disk image.",
      ),
      link: t("Examiner un support", "Inspect storage"),
    },
    {
      id: "erase" as const,
      icon: Trash2,
      desc: t(
        "Découvrez les contrôles nécessaires avant de céder un support.",
        "Review the safety checks before giving away a drive.",
      ),
      link: t("Voir la simulation", "View simulation"),
    },
  ];
  const pickers = (
    <div className="pick">
      <button className="primary" onClick={() => task(() => pick())}>
        <FolderOpen />
        {t("Ouvrir une image RAW", "Open RAW image")}
      </button>
      <button
        onClick={() =>
          task(async () => {
            const devices = await rpc<Disk[]>("list_devices");
            setDisks(devices);
            if (!devices.length)
              notify(t("Aucun disque détecté.", "No disks found."));
          })
        }
      >
        <HardDrive />
        {t("Afficher les disques", "Show drives")}
      </button>
      {disks.length > 0 && (
        <p>
          {t(
            "Le déverrouillage demande une autorisation système (UAC ou polkit). Seul l’assistant de lecture reçoit cette autorisation. Il ne peut pas écrire sur le disque.",
            "Unlocking prompts for system permission (UAC or polkit). Only the read assistant receives permission. It cannot write to the drive.",
          )}
        </p>
      )}
      {disks.map((d) => (
        <div className="row" key={d.id}>
          <button
            className="disk"
            key={d.id}
            onClick={() => task(() => pick(d))}
          >
            <HardDrive />
            {d.model} · {d.bus} · {bytes(d.bytes)} · #{d.id}
            <ChevronRight />
          </button>
          <button onClick={() => task(() => pick(d, true))}>
            <LockKeyhole />
            {t("Déverrouiller le disque physique", "Unlock physical drive")} #
            {d.id}
          </button>
        </div>
      ))}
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
              {modes[j.mode]} · {bytes(j.size)}
              <span>
                {new Date(j.created).toLocaleString(en ? "en" : "fr")}
              </span>
            </button>
            <span>{states[j.state]}</span>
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
          0.1.0 · {t("Développement", "Development")}
        </small>
      </nav>
      <main aria-busy={busy}>
        {busy && (
          <div className="note" role="status">
            <span>
              {t("Opération en cours…", "Working…")}{" "}
              {advance &&
                `${Math.floor((advance.bytes_done * 100) / (advance.bytes_total || 1))} %`}
            </span>
            <button onClick={() => rpc("cancel").catch(handle)}>
              <Square />
              {t("Annuler l’opération", "Cancel operation")}
            </button>
          </div>
        )}
        <fieldset disabled={busy}>
          {workspace && (
            <button
              className="plain back"
              onClick={() => {
                if (current && source) {
                  focus(undefined);
                  reset();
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
            {page === "home"
              ? t("Que voulez-vous faire ?", "What would you like to do?")
              : names[page]}
          </h1>
          {error && (
            <div className="alert" role="alert">
              <CircleAlert />
              <span>
                {error.help?.[en ? "message_en" : "message_fr"] ??
                  labels[error.code] ??
                  t("Opération impossible.", "Operation failed.")}{" "}
                {error.help?.[en ? "action_en" : "action_fr"]}{" "}
                <code>{error.code}</code>
              </span>
            </div>
          )}
          {notice && (
            <div className="note" role="status">
              {notice}
            </div>
          )}
          {page === "home" && (
            <>
              <p>
                {t(
                  "Vos fichiers, votre disque, vos décisions.",
                  "Your files, your drive, your decisions.",
                )}
              </p>
              <div className="cards">
                {actions.map(({ id, icon: Icon, desc, link }) => (
                  <button key={id} onClick={() => go(id)}>
                    <span className="symbol">
                      <Icon />
                    </span>
                    <strong>{names[id]}</strong>
                    <span>{desc}</span>
                    <b>
                      {link}
                      <ArrowRight />
                    </b>
                  </button>
                ))}
              </div>
              <div className="note">
                <ShieldCheck />
                {t(
                  "La récupération lit uniquement la source. Pour exporter vos fichiers, préparez un autre disque physique.",
                  "Recovery only reads the source. Have a separate physical disk ready for export.",
                )}
              </div>
              {sessions(false)}
            </>
          )}
          {page === "about" && <About t={t} en={en} />}
          {page === "history" && (
            <>
              {sessions(true)}
              <div className="row buttons">
                <button onClick={() => task(() => rpc("export_history"))}>
                  {t("Exporter l’historique", "Export history")}
                </button>
                <button
                  disabled={!jobs.length}
                  onClick={() =>
                    task(async () => {
                      if (
                        window.confirm(
                          t(
                            "Supprimer tout l’historique local ?",
                            "Delete all local history?",
                          ),
                        )
                      ) {
                        await rpc("delete_all");
                        await refresh();
                      }
                    })
                  }
                >
                  <Trash2 />
                  {t("Tout supprimer", "Delete all")}
                </button>
              </div>
              {settings && (
                <section className="sheet">
                  <h2>{t("Réglages", "Settings")}</h2>
                  <label>
                    {t(
                      "Ressources utilisées pour les analyses",
                      "Scan resource use",
                    )}
                    <select
                      value={settings.resource_mode ?? "eco"}
                      onChange={(e) =>
                        configure({
                          ...settings,
                          resource_mode: e.target
                            .value as Settings["resource_mode"],
                        })
                      }
                    >
                      <option value="eco">
                        {t("Éco · priorité réduite", "Eco · lower priority")}
                      </option>
                      <option value="normal">Normal</option>
                      <option value="fast">
                        {t(
                          "Rapide · aperçus plus grands",
                          "Fast · larger previews",
                        )}
                      </option>
                    </select>
                  </label>
                  <label>
                    <input
                      type="checkbox"
                      checked={settings.masquer_chemins}
                      onChange={(e) =>
                        configure({
                          ...settings,
                          masquer_chemins: e.target.checked,
                        })
                      }
                    />
                    {t(
                      "Masquer les chemins dans les journaux et rapports",
                      "Mask paths in logs and reports",
                    )}
                  </label>
                  <label>
                    {t("Conserver les journaux (jours)", "Keep logs (days)")}{" "}
                    <input
                      type="number"
                      min={0}
                      max={3650}
                      value={settings.conserver_journaux_jours}
                      onChange={(e) =>
                        configure({
                          ...settings,
                          conserver_journaux_jours: Number(e.target.value),
                        })
                      }
                    />
                  </label>
                  <button
                    onClick={() =>
                      task(async () => {
                        await rpc("save_settings", {
                          settings: { ...settings, langue: en ? "en" : "fr" },
                        });
                        notify(
                          t(
                            "Réglages enregistrés. Ils s’appliquent aux journaux au prochain démarrage.",
                            "Settings saved. Log settings apply at next start.",
                          ),
                        );
                      })
                    }
                  >
                    {t("Enregistrer", "Save")}
                  </button>
                </section>
              )}
            </>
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
                      <Format key={source.id} source={source} t={t} en={en} />
                      <Erase source={source} t={t} en={en} />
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
            <section className="sheet">
              <div className="row">
                <h2>
                  {modes[job.mode]} · {states[job.state]}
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
              {!running &&
                job.state !== "done" &&
                job.state !== "cancelled" && (
                  <>
                    <p>
                      {job.state === "failed"
                        ? t(
                            "Analyse interrompue par une erreur. Essayez le mode profond si le format est incompatible.",
                            "A scan error occurred. Try a deep scan if the format is unsupported.",
                          )
                        : t(
                            "La progression a été enregistrée.",
                            "Progress saved.",
                          )}
                    </p>
                    {source ? (
                      <button
                        onClick={() => task(() => start(job.mode, job.id))}
                      >
                        <RotateCcw />
                        {t("Reprendre", "Resume")}
                      </button>
                    ) : (
                      <button onClick={() => open(job)}>
                        {t("Reprendre", "Resume")}
                      </button>
                    )}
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
                  placeholder={t(
                    "Rechercher un nom ou une extension",
                    "Search names or extensions",
                  )}
                  aria-label={t("Rechercher", "Search")}
                  value={query}
                  onChange={(e) => {
                    search(e.target.value);
                    turn([0]);
                  }}
                />
                <select
                  aria-label={t("État", "Status")}
                  value={status}
                  onChange={(e) => {
                    filter(e.target.value);
                    turn([0]);
                  }}
                >
                  <option value="">
                    {t("Tous les états", "All statuses")}
                  </option>
                  {["valid", "partial", "suspect", "unverifiable"].map((k) => (
                    <option key={k} value={k}>
                      {states[k]}
                    </option>
                  ))}
                </select>
              </div>
              <div className="results">
                <table>
                  <thead>
                    <tr>
                      <th>{t("Fichier", "File")}</th>
                      <th>{t("Taille", "Size")}</th>
                      <th>{t("État", "Status")}</th>
                      <th>{t("Pourquoi", "Reason")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.slice(0, 50).map((r) => (
                      <tr key={r.id}>
                        <td>
                          <label>
                            <input
                              type="checkbox"
                              checked={chosen.includes(r.id)}
                              onChange={(e) =>
                                select(
                                  e.target.checked
                                    ? [...chosen, r.id]
                                    : chosen.filter((k) => k !== r.id),
                                )
                              }
                            />
                            {r.name}
                          </label>
                          <small>
                            {r.deleted ? t("Supprimé · ", "Deleted · ") : ""}
                            {r.modified || "—"} · {r.offset ?? "—"} ·{" "}
                            {r.deleted || job.mode === "deep"
                              ? job.mode === "deep"
                                ? t("signature", "signature")
                                : t("métadonnées", "metadata")
                              : t("métadonnées", "metadata")}
                            {r.copies > 1 &&
                              ` · ${r.copies} ${t("contenus identiques", "identical copies")}`}
                          </small>
                          <button
                            className="plain"
                            disabled={!source}
                            onClick={() =>
                              task(async () =>
                                show({
                                  name: r.name,
                                  value: await rpc<Preview>("preview", {
                                    source_id: source?.id,
                                    job_id: job.id,
                                    id: r.id,
                                  }),
                                }),
                              )
                            }
                          >
                            {t("Aperçu", "Preview")}
                          </button>
                        </td>
                        <td>{bytes(r.size)}</td>
                        <td>{states[r.status]}</td>
                        <td>
                          {r.reason === "structure"
                            ? t("Structure complète", "Complete structure")
                            : r.reason === "incomplete"
                              ? t(
                                  "Structure incomplète",
                                  "Incomplete structure",
                                )
                              : r.deleted
                                ? t("Réutilisation possible", "Potential reuse")
                                : t("Contenu non vérifié", "Content unchecked")}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!rows.length && !running && (
                  <p className="empty">
                    {t(
                      "Aucun fichier pour cette sélection.",
                      "No matching files.",
                    )}
                  </p>
                )}
              </div>
              {preview && (
                <section
                  className="preview"
                  aria-label={t("Aperçu", "Preview")}
                >
                  <div className="row">
                    <h3>{preview.name}</h3>
                    <button onClick={() => show(undefined)}>
                      {t("Fermer", "Close")}
                    </button>
                  </div>
                  {preview.value.kind === "image" ? (
                    <img
                      alt={preview.name}
                      src={`data:${preview.value.mime};base64,${preview.value.data}`}
                    />
                  ) : (
                    <pre tabIndex={0}>{preview.value.data}</pre>
                  )}
                  {preview.value.truncated && (
                    <small>{t("Aperçu tronqué.", "Preview truncated.")}</small>
                  )}
                </section>
              )}
              <div className="row buttons">
                <button
                  disabled={cursors.length < 2}
                  onClick={() => turn(cursors.slice(0, -1))}
                >
                  {t("Précédent", "Previous")}
                </button>
                <button
                  disabled={rows.length < 51}
                  onClick={() => turn([...cursors, rows[49].id])}
                >
                  {t("Suivant", "Next")}
                </button>
                <span>
                  {chosen.length} {t("sélectionné(s)", "selected")}
                </span>
              </div>
              {job.state === "done" && (
                <>
                  {!source && pickers}
                  <p>
                    {t(
                      "Exportez sur un autre disque. Une copie vérifiée peut rester partielle ou suspecte.",
                      "Export to a different drive. A verified copy may still be partial or suspect.",
                    )}
                  </p>
                  <button
                    className="primary"
                    disabled={!source || !chosen.length || chosen.length > 500}
                    onClick={() =>
                      task(async () => {
                        const data = await rpc<{
                          receipts: Receipt[];
                          requested: number;
                        } | null>("export_selection", {
                          source_id: source?.id,
                          job_id: job.id,
                          ids: chosen,
                        });
                        if (data) {
                          report(data.receipts);
                          const ok = data.receipts.filter((r) => !r.error);
                          notify(
                            `${ok.length} / ${data.requested} ` +
                              t(
                                "fichier(s) exporté(s) avec copie vérifiée.",
                                "file(s) exported with a verified copy.",
                              ),
                          );
                        }
                      })
                    }
                  >
                    <FolderOpen />
                    {t("Choisir la destination", "Choose destination")}
                  </button>
                </>
              )}
              {!running && (
                <div className="row buttons">
                  <label>
                    {t("Opérateur du rapport", "Report operator")}{" "}
                    <input
                      value={operator}
                      maxLength={120}
                      onChange={(e) => sign(e.target.value)}
                    />
                  </label>
                  {["json", "csv", "pdf"].map((format) => (
                    <button
                      key={format}
                      disabled={!operator.trim()}
                      onClick={() =>
                        task(async () => {
                          const saved = await rpc("report", {
                            job_id: job.id,
                            format,
                            operator,
                          });
                          if (saved)
                            notify(t("Rapport enregistré.", "Report saved."));
                        })
                      }
                    >
                      {t("Rapport", "Report")} {format.toUpperCase()}
                    </button>
                  ))}
                </div>
              )}
              {receipts.map((r, i) => (
                <div key={i} className={r.error ? "alert" : "note"}>
                  {r.error ? <CircleAlert /> : <CheckCircle2 />}
                  {r.name} · {r.error || r.sha256}
                </div>
              ))}
            </section>
          )}
        </fieldset>
      </main>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
