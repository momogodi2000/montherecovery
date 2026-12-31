// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ApiError, rpc, type UpdateOffer } from "./api";
import { formatBytes } from "./i18n";

const KEY = "montherecovery-official-updates";
const EVERY = 6 * 3600000;

/** Optional update check, verified download and donation link. Never blocks offline use. */
export function OfficialPortal({ en }: { en: boolean }) {
  const [automatic, setAutomatic] = useState(
    () => localStorage.getItem(KEY) === "yes",
  );
  const [preview, setPreview] = useState(
    () => localStorage.getItem(`${KEY}-preview`) === "yes",
  );
  const [offer, setOffer] = useState<UpdateOffer>();
  const [status, setStatus] = useState<
    "idle" | "checking" | "downloading" | "ready"
  >("idle");
  const [failure, setFailure] = useState<ApiError>();
  const [percent, setPercent] = useState(0);
  const working = useRef(false);
  const t = (fr: string, english: string) => (en ? english : fr);
  const failed = (e: unknown) =>
    setFailure(e instanceof ApiError ? e : new ApiError(String(e)));
  async function run(
    step: "checking" | "downloading",
    fn: () => Promise<void>,
  ) {
    if (working.current) return;
    working.current = true;
    setStatus(step);
    setFailure(undefined);
    try {
      await fn();
    } catch (e) {
      failed(e);
      setStatus("idle");
    } finally {
      working.current = false;
    }
  }
  const check = () =>
    run("checking", async () => {
      setOffer(await rpc<UpdateOffer>("update_check", { preview }));
      setStatus("idle");
    });
  const download = () =>
    run("downloading", async () => {
      setPercent(0);
      await rpc("update_download");
      setStatus("ready");
    });
  async function install() {
    const question = t(
      "Ouvrir l’installateur de la mise à jour ? Terminez d’abord vos analyses et exports, puis suivez l’assistant.",
      "Open the update installer? Finish your scans and exports first, then follow the wizard.",
    );
    if (!window.confirm(question)) return;
    try {
      await rpc("update_install");
    } catch (e) {
      failed(e);
    }
  }
  useEffect(() => {
    const listening = listen<{ bytes_done: number; bytes_total: number }>(
      "update-progress",
      ({ payload }) =>
        setPercent(
          Math.floor((payload.bytes_done * 100) / (payload.bytes_total || 1)),
        ),
    );
    listening.catch(() => {});
    return () => {
      listening.then((off) => off()).catch(() => {});
    };
  }, []);
  useEffect(() => {
    if (!automatic) return;
    let last = 0;
    const poll = () => {
      if (
        navigator.onLine &&
        document.visibilityState !== "hidden" &&
        status !== "ready" &&
        Date.now() - last >= EVERY
      ) {
        last = Date.now();
        void check();
      }
    };
    poll();
    const timer = window.setInterval(poll, EVERY);
    window.addEventListener("online", poll);
    return () => {
      clearInterval(timer);
      window.removeEventListener("online", poll);
    };
    // Only the opt-in and the channel start a new cycle.
  }, [automatic, preview]);
  async function open(page: "downloads" | "donate") {
    try {
      await rpc("open_portal", { page });
    } catch (e) {
      failed(e);
    }
  }
  const newer = offer?.update_available;
  return (
    <aside
      className="sheet"
      aria-label={t("Portail officiel", "Official portal")}
    >
      {newer && (
        <div role="status">
          <p>
            <strong>
              {t("Mise à jour disponible", "Update available")}: {offer.version}
            </strong>{" "}
            {offer.notes}
          </p>
          {offer.verified ? (
            <p>
              {t("Signature vérifiée.", "Signature verified.")} {offer.name}
              {offer.size ? `, ${formatBytes(offer.size, en)}` : ""}
            </p>
          ) : (
            <p>
              {t(
                "Cette annonce n’est pas signée pour cette installation : passez par les téléchargements officiels.",
                "This announcement is not signed for this installation: use the official downloads.",
              )}
            </p>
          )}
          <div className="row buttons">
            {offer.verified && status === "idle" && (
              <button onClick={() => void download()}>
                {t("Télécharger", "Download")}
              </button>
            )}
            {status === "downloading" && (
              <>
                <span>
                  {t("Téléchargement", "Downloading")} {percent} %
                </span>
                <button onClick={() => void rpc("update_cancel")}>
                  {t("Arrêter", "Stop")}
                </button>
              </>
            )}
            {status === "ready" && (
              <button className="primary" onClick={() => void install()}>
                {t("Installer…", "Install…")}
              </button>
            )}
          </div>
        </div>
      )}
      <details>
        <summary>
          {t(
            "Mises à jour et soutien, ETS MONTHE NETWORK",
            "Updates and support, ETS MONTHE NETWORK",
          )}
        </summary>
        <p>
          {t(
            "La recherche de mise à jour n’envoie au portail que le nom de l’application, sa version, le canal et la plateforme. Aucun fichier ni résultat d’analyse. La récupération reste utilisable hors ligne.",
            "An update check sends the portal only the app name, version, channel and platform. No files or scan results. Recovery remains available offline.",
          )}
        </p>
        <label>
          <input
            type="checkbox"
            checked={automatic}
            onChange={(e) => {
              setAutomatic(e.target.checked);
              localStorage.setItem(KEY, e.target.checked ? "yes" : "no");
            }}
          />{" "}
          {t(
            "Vérifier automatiquement (au démarrage puis toutes les 6 heures)",
            "Check automatically (at start, then every 6 hours)",
          )}
        </label>
        <label>
          <input
            type="checkbox"
            checked={preview}
            disabled={status === "downloading"}
            onChange={(e) => {
              setPreview(e.target.checked);
              setOffer(undefined);
              setStatus("idle");
              localStorage.setItem(
                `${KEY}-preview`,
                e.target.checked ? "yes" : "no",
              );
            }}
          />{" "}
          {t("Canal préversion", "Preview channel")}
        </label>
        <div className="row buttons">
          <button
            disabled={status === "checking" || status === "downloading"}
            onClick={() => void check()}
          >
            {t("Vérifier les mises à jour", "Check for updates")}
          </button>
          <button onClick={() => void open("downloads")}>
            {t("Téléchargements officiels", "Official downloads")}
          </button>
          <button onClick={() => void open("donate")}>
            {t("Faire un don", "Donate")}
          </button>
        </div>
        <p role="status">
          {status === "checking"
            ? t("Vérification…", "Checking…")
            : offer && !offer.available
              ? t(
                  "Aucune version publiée pour ce canal et cette plateforme.",
                  "No release published for this channel and platform.",
                )
              : offer && !newer
                ? t(
                    "Aucune version plus récente disponible.",
                    "No newer release available.",
                  )
                : ""}
        </p>
      </details>
      {failure && (
        <p role="alert">
          {failure.help?.[en ? "message_en" : "message_fr"]}{" "}
          {failure.help?.[en ? "action_en" : "action_fr"]} ({failure.code})
        </p>
      )}
    </aside>
  );
}
