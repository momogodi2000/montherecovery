// SPDX-License-Identifier: GPL-3.0-or-later
type T = (fr: string, en: string) => string;

export const FAMILIES: [string, string][] = [
  ["png", "PNG"],
  ["jpg", "JPEG"],
  ["pdf", "PDF"],
  ["zip", "ZIP · DOCX · XLSX · PPTX"],
  ["gif", "GIF"],
  ["mp4", "MP4"],
  ["riff", "WAV · AVI · WebP"],
  ["sqlite", "SQLite"],
  ["7z", "7z"],
  ["rar", "RAR 4 · 5"],
  ["gzip", "GZIP"],
  ["tiff", "TIFF"],
  ["mp3", "MP3"],
  ["mkv", "MKV · WebM"],
  ["elf", "ELF"],
  ["exe", "EXE · DLL"],
  ["custom", "signatures.toml"],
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
        {chosen.filter((k) => k !== "free").length || t("tous", "all")}
      </summary>
      <label>
        <input
          type="checkbox"
          checked={chosen.includes("free")}
          onChange={(e) =>
            change(
              e.target.checked
                ? [...chosen, "free"]
                : chosen.filter((k) => k !== "free"),
            )
          }
        />
        {t(
          "Espace libre seulement (FAT32, exFAT, NTFS, EXT4 ; plus rapide)",
          "Free space only (FAT32, exFAT, NTFS, EXT4; faster)",
        )}
      </label>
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
