// SPDX-License-Identifier: GPL-3.0-or-later
import {
  CircleAlert,
  HardDrive,
  MemoryStick,
  RefreshCw,
  Usb,
} from "lucide-react";
import type { Disk, Volume } from "./api";
import { Health } from "./Health";

type T = (fr: string, en: string) => string;

const external = (bus: string) =>
  ["usb", "sd", "mmc"].includes(bus.toLowerCase());

function Icon({ bus }: { bus: string }) {
  const b = bus.toLowerCase();
  if (b === "usb") return <Usb />;
  if (b === "sd" || b === "mmc") return <MemoryStick />;
  return <HardDrive />;
}

const mountName = (v: Volume) =>
  v.mounts.map((m) => m.replace(/\\$/, "")).join(", ");

/** A name a person recognises: model, then letters or mount points. */
export function driveName(d: Disk, t: T) {
  const letters = d.volumes.map(mountName).filter(Boolean).join(", ");
  const model = d.model.trim() || t("Disque", "Drive") + " " + d.id;
  return letters ? `${model} (${letters})` : model;
}

/** Every connected drive, drawn to the scale of its own partitions. */
export function Drives({
  disks,
  health,
  loading,
  reload,
  t,
  bytes,
  actions,
}: {
  disks?: Disk[];
  health: Record<string, string>;
  loading: boolean;
  reload: () => void;
  t: T;
  bytes: (n: number) => string;
  actions: (d: Disk) => { label: string; run: () => void; main?: boolean }[];
}) {
  return (
    <section className="drives" aria-labelledby="drives-title">
      <div className="heading">
        <h2 id="drives-title">{t("Supports connectés", "Connected drives")}</h2>
        <button onClick={reload} disabled={loading}>
          <RefreshCw className={loading ? "spin" : undefined} />
          {t("Actualiser", "Refresh")}
        </button>
      </div>
      {!disks ? (
        <p className="empty" role="status">
          {t("Lecture de la liste des supports…", "Reading the drive list…")}
        </p>
      ) : !disks.length ? (
        <p className="empty">
          {t(
            "Aucun support détecté. Branchez une clé ou un disque, puis actualisez.",
            "No drive found. Plug in a key or a disk, then refresh.",
          )}
        </p>
      ) : (
        <ul>
          {[...disks]
            .sort((a, b) => Number(external(b.bus)) - Number(external(a.bus)))
            .map((d) => {
              const mounted = d.volumes.filter((v) => v.free != null);
              const free = mounted.reduce((n, v) => n + (v.free ?? 0), 0);
              const known = mounted.reduce((n, v) => n + v.size, 0);
              const bad =
                health[d.id] === "warning" || health[d.id] === "failing";
              return (
                <li key={d.id} className={external(d.bus) ? "external" : ""}>
                  <span className="kind" aria-hidden="true">
                    <Icon bus={d.bus} />
                  </span>
                  <div className="what">
                    <h3>{driveName(d, t)}</h3>
                    <p className="facts">
                      <b>{bytes(d.bytes)}</b>
                      <span>{d.bus.toUpperCase()}</span>
                      {known > 0 && (
                        <span>
                          {bytes(free)} {t("libres sur", "free of")}{" "}
                          {bytes(known)}
                        </span>
                      )}
                      {d.system && (
                        <span className="tag">
                          {t("Disque système", "System disk")}
                        </span>
                      )}
                      {health[d.id] === "healthy" && (
                        <span className="tag good">
                          {t("Santé correcte", "Healthy")}
                        </span>
                      )}
                    </p>
                  </div>
                  <div className="acts">
                    {actions(d).map((a) => (
                      <button
                        key={a.label}
                        className={a.main ? "primary" : undefined}
                        aria-label={`${a.label} : ${driveName(d, t)}`}
                        onClick={a.run}
                      >
                        {a.label}
                      </button>
                    ))}
                  </div>
                  <div className="map" aria-hidden="true">
                    {d.volumes.map((v) => (
                      <span
                        key={v.partition}
                        style={{ flexGrow: Math.max(v.size / d.bytes, 0.012) }}
                        className={v.free == null ? "unknown" : ""}
                      >
                        {v.free != null && (
                          <i
                            style={{
                              width: `${100 - (v.free / v.size) * 100}%`,
                            }}
                          />
                        )}
                      </span>
                    ))}
                  </div>
                  {d.volumes.some((v) => v.mounts.length || v.label) && (
                    <dl className="volumes">
                      {d.volumes
                        .filter((v) => v.mounts.length || v.label)
                        .map((v) => (
                          <div key={v.partition}>
                            <dt>
                              {mountName(v) || t("Non monté", "Not mounted")}{" "}
                              {v.label}
                            </dt>
                            <dd>
                              {v.fs ||
                                t(
                                  "format non reconnu par le système",
                                  "format not recognised by the system",
                                )}
                              {v.free != null
                                ? `, ${bytes(v.size - v.free)} ${t("utilisés sur", "used of")} ${bytes(v.size)}`
                                : `, ${bytes(v.size)}`}
                            </dd>
                          </div>
                        ))}
                    </dl>
                  )}
                  <details className="more">
                    <summary>
                      {t("Détails du support", "Drive details")}
                    </summary>
                    <dl>
                      {(
                        [
                          [t("Numéro de série", "Serial number"), d.serial],
                          [t("Type de média", "Media type"), d.media],
                          [
                            t("Table de partitions", "Partition table"),
                            d.table,
                          ],
                          [
                            t("Espace non alloué", "Unallocated space"),
                            d.unallocated == null ? null : bytes(d.unallocated),
                          ],
                          [
                            t("Taille de secteur", "Sector size"),
                            `${d.sector}`,
                          ],
                          [
                            t("Protégé en écriture", "Write protected"),
                            d.read_only ? t("oui", "yes") : t("non", "no"),
                          ],
                        ] as [string, string | null | undefined][]
                      ).map(([name, value]) => (
                        <div key={name}>
                          <dt>{name}</dt>
                          <dd>
                            {value?.trim() ||
                              t(
                                "non communiqué par le système",
                                "not reported by the system",
                              )}
                          </dd>
                        </div>
                      ))}
                    </dl>
                    <Health disk={d.id} t={t} />
                  </details>
                  {bad && (
                    <p className="alert" role="alert">
                      <CircleAlert />
                      {t(
                        "Le système signale un disque en mauvais état. Créez d’abord une image, puis travaillez sur la copie.",
                        "The system reports this drive as unhealthy. Create an image first, then work on the copy.",
                      )}
                    </p>
                  )}
                </li>
              );
            })}
        </ul>
      )}
      <p className="hint">
        {t(
          "Lire un disque physique demande votre autorisation (fenêtre UAC ou polkit). Elle ne permet que la lecture.",
          "Reading a physical drive asks for your permission (UAC or polkit window). It only allows reading.",
        )}
      </p>
    </section>
  );
}
