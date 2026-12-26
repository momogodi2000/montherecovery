// SPDX-License-Identifier: GPL-3.0-or-later
export type T = (fr: string, en: string) => string;
export type Filters = {
  search: string;
  status: string;
  ext: string;
  folder: string;
  sort: string;
  deleted: boolean;
};
export const NO_FILTER: Filters = {
  search: "",
  status: "",
  ext: "",
  folder: "",
  sort: "",
  deleted: false,
};
/** Largest page the backend serves and largest export it accepts. */
export const LIMIT = 500;

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);
export const folderOf = (path: string) =>
  path.slice(0, path.lastIndexOf("/") + 1);

export function reasonText(
  r: { reason: string; deleted: boolean },
  t: T,
): string {
  if (r.reason === "structure")
    return t("Structure complète", "Complete structure");
  if (r.reason === "incomplete")
    return t("Structure incomplète", "Incomplete structure");
  return r.deleted
    ? t("Réutilisation possible", "Potential reuse")
    : t("Contenu non vérifié", "Content unchecked");
}
