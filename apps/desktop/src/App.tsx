import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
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
  type Source,
  type Job,
  type FileRow,
  type Disk,
  type Receipt,
} from "./api";
import "./style.css";

type Page = "home" | "recover" | "manage" | "erase" | "history";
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
  const [error, fail] = useState("");
  const [receipts, report] = useState<Receipt[]>([]);
  const [notice, notify] = useState("");
  const [phrase, type] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);
  const job = jobs.find((j) => j.id === current);
  const running = job?.state === "running" || job?.state === "created";
  const names = {
    home: t("Accueil", "Home"),
    recover: t("Récupérer", "Recover"),
    manage: t("Gérer un support", "Manage storage"),
    erase: t("Effacer", "Erase"),
    history: t("Sessions", "Sessions"),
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
  const bytes = (n: number) => {
    const units = en
      ? ["B", "KiB", "MiB", "GiB", "TiB"]
      : ["o", "Kio", "Mio", "Gio", "Tio"];
    const i = Math.max(0, Math.min(4, Math.floor(Math.log2(n || 1) / 10)));
    return (
      (n / 1024 ** i).toLocaleString(en ? "en" : "fr", {
        maximumFractionDigits: 1,
      }) +
      " " +
      units[i]
    );
  };
  const refresh = () => rpc<Job[]>("history").then(setJobs);
  const handle = (e: unknown) =>
    fail(e instanceof Error ? e.message : String(e));
  async function task(fn: () => Promise<void>) {
    wait(true);
    fail("");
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
    refresh().catch(handle);
    const timer = setInterval(() => {
      refresh().catch(handle);
    }, 1500);
    return () => clearInterval(timer);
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
  }
  function go(p: Page) {
    navigate(p);
    focus(undefined);
    setSource(undefined);
    setResume(undefined);
    setDisks([]);
    reset();
    fail("");
    notify("");
    type("");
  }
  function open(j: Job) {
    go("recover");
    setResume(j);
    if (j.state === "done") focus(j.id);
  }
  async function pick(d?: Disk) {
    const s = await (d
      ? rpc<Source>("probe", { disk: d.id })
      : rpc<Source | null>("pick_image"));
    if (s) {
      setSource(s);
      setDisks([]);
      type("");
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
      {disks.map((d) => (
        <button className="disk" key={d.id} onClick={() => task(() => pick(d))}>
          <HardDrive />
          {d.model} · {d.bus} · {bytes(d.bytes)} · #{d.id}
          <ChevronRight />
        </button>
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
  const confirmText = "EFFACER " + source?.name;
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
          {busy && (
            <div className="note" role="status">
              {t("Opération en cours…", "Working…")}
            </div>
          )}
          {error && (
            <div className="alert" role="alert">
              <CircleAlert />
              {labels[error] ??
                t(
                  "Opération impossible. Vérifiez la source et les droits.",
                  "Operation failed. Check the source and permissions.",
                )}{" "}
              <code>{error}</code>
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
          {page === "history" && sessions(true)}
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
                  {page !== "erase" && (
                    <div className="note">
                      <ShieldCheck />
                      {source.format === "Ext4"
                        ? t(
                            "Ne formatez pas ce support. Un volume Linux EXT4 a été détecté.",
                            "Do not format this drive. A Linux EXT4 volume was detected.",
                          )
                        : t(
                            "Ne formatez pas le support si vous souhaitez conserver les données.",
                            "Do not format the drive if you want to keep the data.",
                          )}
                    </div>
                  )}
                  <p>
                    {source.format} · {bytes(source.size)} ·{" "}
                    {t("Secteurs de ", "Sector size ")}
                    {bytes(source.sector)}
                  </p>
                  {page === "erase" ? (
                    <>
                      <div className="alert">
                        <CircleAlert />
                        {t(
                          "Une opération réelle serait définitive. Les zones cachées des mémoires flash restent invérifiables.",
                          "A real operation would be irreversible. Hidden flash areas cannot be verified.",
                        )}
                      </div>
                      <label>
                        {t("Phrase de simulation", "Simulation phrase")}{" "}
                        <b>{confirmText}</b>
                        <input
                          value={phrase}
                          onChange={(e) => type(e.target.value)}
                        />
                      </label>
                      <button
                        disabled={phrase !== confirmText}
                        onClick={() => {
                          notify(
                            t(
                              "Phrase reconnue. Simulation terminée, aucun octet effacé.",
                              "Phrase matched. Simulation ended, no bytes erased.",
                            ),
                          );
                          type("");
                        }}
                      >
                        {t("Simuler la confirmation", "Simulate confirmation")}
                      </button>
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
                            {r.modified || "—"} · {r.offset ?? "—"}
                          </small>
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
                        const data = await rpc<Receipt[] | null>(
                          "export_selection",
                          {
                            source_id: source?.id,
                            job_id: job.id,
                            ids: chosen,
                          },
                        );
                        if (data) report(data);
                      })
                    }
                  >
                    <FolderOpen />
                    {t("Choisir la destination", "Choose destination")}
                  </button>
                </>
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
