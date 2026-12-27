// SPDX-License-Identifier: GPL-3.0-or-later
export interface ImageResult {
  complete: boolean;
  sha256: string;
  bytes: number;
  map: {
    offset: number;
    bytes: number;
    state: "good" | "slow" | "unreadable";
  }[];
}

/** Where the drive answered badly, drawn to scale. Small zones stay visible. */
export default function ImageMap({
  value,
  t,
}: {
  value: ImageResult;
  t: (fr: string, en: string) => string;
}) {
  const names = {
    good: t("Lu normalement", "Read normally"),
    slow: t("Lu lentement", "Read slowly"),
    unreadable: t(
      "Illisible, remplacé par des zéros",
      "Unreadable, filled with zeros",
    ),
  };
  const total = (state: string) =>
    value.map.filter((z) => z.state === state).reduce((n, z) => n + z.bytes, 0);
  return (
    <section className="sheet" aria-labelledby="map-title">
      <h2 id="map-title">{t("Carte de lecture", "Read map")}</h2>
      <div className="readmap" aria-hidden="true">
        {value.map.map((z) => (
          <span
            key={z.offset}
            className={z.state}
            style={{
              left: `${(100 * z.offset) / value.bytes}%`,
              width: `max(2px, ${(100 * z.bytes) / value.bytes}%)`,
            }}
          />
        ))}
      </div>
      <ul className="readlegend">
        {(["good", "slow", "unreadable"] as const).map((state) => (
          <li key={state} className={state}>
            {names[state]}: {total(state).toLocaleString()}{" "}
            {t("octets", "bytes")}
          </li>
        ))}
      </ul>
    </section>
  );
}
