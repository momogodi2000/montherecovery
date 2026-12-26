// SPDX-License-Identifier: GPL-3.0-or-later
import { useState } from "react";
import { ApiError, rpc, type Smart } from "./api";

type T = (fr: string, en: string) => string;

/** Counters asked from the drive itself, on demand: it needs your permission. */
export function Health({ disk, t }: { disk: string; t: T }) {
  const [report, show] = useState<Smart>();
  const [failure, fail] = useState<ApiError>();
  const [busy, wait] = useState(false);
  async function read() {
    wait(true);
    fail(undefined);
    try {
      show(await rpc<Smart>("smart", { disk }));
    } catch (e) {
      fail(e instanceof ApiError ? e : new ApiError(String(e)));
    } finally {
      wait(false);
    }
  }
  const verdict = {
    no_anomaly: t("Aucune anomalie rapportée", "No anomaly reported"),
    warning: t("À surveiller", "Needs attention"),
    critical: t("Critique", "Critical"),
    unavailable: t(
      "Indéterminée : le support ou son adaptateur ne fournit pas ces données. Cela ne veut pas dire qu’il va bien.",
      "Undetermined: the drive or its adapter does not provide this data. That does not mean it is fine.",
    ),
  };
  const rows: [string, number | null | undefined, string][] = [
    [t("Température", "Temperature"), report?.temperature_c, " °C"],
    [t("Usure déclarée", "Rated life used"), report?.used_percent, " %"],
    [t("Heures sous tension", "Power-on hours"), report?.power_on_hours, " h"],
    [t("Erreurs de média", "Media errors"), report?.media_errors, ""],
    [
      t("Secteurs réalloués", "Reallocated sectors"),
      report?.reallocated_sectors,
      "",
    ],
    [t("Secteurs en attente", "Pending sectors"), report?.pending_sectors, ""],
  ];
  return (
    <div className="smart">
      <button onClick={read} disabled={busy}>
        {t("Lire la santé détaillée", "Read detailed health")}
      </button>
      {failure && (
        <p role="alert">
          {failure.help?.[t("message_fr", "message_en")] ?? failure.code}
        </p>
      )}
      {report && (
        <>
          <p role="status">
            <b>{verdict[report.status]}</b>
          </p>
          <dl>
            {rows
              .filter(([, value]) => value != null)
              .map(([name, value, unit]) => (
                <div key={name}>
                  <dt>{name}</dt>
                  <dd>
                    {value}
                    {unit}
                  </dd>
                </div>
              ))}
          </dl>
        </>
      )}
    </div>
  );
}
