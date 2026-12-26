// SPDX-License-Identifier: GPL-3.0-or-later
export type T = (fr: string, en: string) => string;
export const formatBytes = (n: number, en: boolean) => {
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
