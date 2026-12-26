// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState } from "react";
import { rpc } from "./api";
import { Documents } from "./Documents";

type T = (fr: string, en: string) => string;

export function About({ t, en }: { t: T; en: boolean }) {
  const [report, set] = useState<{ version: string }>();
  useEffect(() => {
    rpc<{ version: string }>("diagnostics")
      .then(set)
      .catch(() => {});
  }, []);
  return (
    <>
      <section className="sheet">
        <h2>Monthe Recovery {report?.version}</h2>
        <p>
          © ING. MOMO GODI YVAN · ETS MONTHE NETWORK, Yaoundé,{" "}
          {t("Cameroun", "Cameroon")}
        </p>
        <p>
          {t(
            "Logiciel libre sous licence GPL-3.0-or-later, fourni sans garantie.",
            "Free software under GPL-3.0-or-later, provided without warranty.",
          )}
        </p>
        <p>yvangodimomo@gmail.com · monthenetwork.com</p>
      </section>
      <section className="sheet">
        <h2>{t("Documents", "Documents")}</h2>
        <Documents t={t} en={en} />
      </section>
      <section className="sheet">
        <h2>{t("Diagnostic", "Diagnostics")}</h2>
        <p>
          {t(
            "Versions, réglages, nombre de sessions et codes d’événements. Aucun nom de fichier ni chemin. Rien n’est envoyé : joignez ce texte si vous demandez de l’aide.",
            "Versions, settings, session counts and event codes. No file name or path. Nothing is sent: attach this text if you ask for help.",
          )}
        </p>
        <pre
          className="document"
          tabIndex={0}
          aria-label={t("Diagnostic", "Diagnostics")}
        >
          {report ? JSON.stringify(report, null, 2) : "…"}
        </pre>
        <button onClick={() => rpc("support_bundle").catch(() => {})}>
          {t("Enregistrer ce diagnostic", "Save these diagnostics")}
        </button>
      </section>
    </>
  );
}
