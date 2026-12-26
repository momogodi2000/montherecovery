// SPDX-License-Identifier: GPL-3.0-or-later
type T = (fr: string, en: string) => string;

export const FAMILIES: [string, string][] = [
  ["png", "PNG"],
  ["jpg", "JPEG"],
  ["pdf", "PDF"],
  ["zip", "ZIP · DOCX · XLSX"],
  ["gif", "GIF"],
  ["mp4", "MP4"],
  ["riff", "WAV · AVI"],
  ["sqlite", "SQLite"],
  ["7z", "7z"],
  ["rar", "RAR 5"],
];

/** Limit a deep scan to some families: faster, and fewer false positives. */
export function Types({
  t,
  chosen,
  change,
}: {
  t: T;
  chosen: string[];
  change: (types: string[]) => void;
}) {
  return (
    <details>
      <summary>
        {t("Types recherchés par l’analyse profonde", "Deep scan file types")} ·{" "}
        {chosen.length || t("tous", "all")}
      </summary>
      <div className="row buttons">
        {FAMILIES.map(([id, name]) => (
          <label key={id}>
            <input
              type="checkbox"
              checked={chosen.includes(id)}
              onChange={(e) =>
                change(
                  e.target.checked
                    ? [...chosen, id]
                    : chosen.filter((k) => k !== id),
                )
              }
            />
            {name}
          </label>
        ))}
      </div>
    </details>
  );
}
