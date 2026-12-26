// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useRef, useState } from "react";
import type { FileRow } from "../api";
import { fileName, folderOf, type T } from "./types";

const HEIGHT = 40;
const MARGIN = 8;

/** Centre pane. Only the rows in view exist in the document. */
export function FileList({
  t,
  rows,
  chosen,
  focused,
  focus,
  choose,
  chooseFolder,
  more,
  bytes,
  states,
  resetKey,
}: {
  t: T;
  rows: FileRow[];
  chosen: Map<number, number>;
  focused?: number;
  focus: (row: FileRow) => void;
  choose: (rows: FileRow[], on: boolean) => void;
  chooseFolder: (folder: string) => void;
  more: () => void;
  bytes: (n: number) => string;
  states: Record<string, string>;
  resetKey: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [top, scrolled] = useState(0);
  const [menu, open] = useState<{ x: number; y: number; row: FileRow }>();
  // Start of a Shift selection.
  const anchor = useRef(0);
  const height = box.current?.clientHeight || 480;
  const first = Math.max(0, Math.floor(top / HEIGHT) - MARGIN);
  const last = Math.min(
    rows.length,
    Math.ceil((top + height) / HEIGHT) + MARGIN,
  );
  const at = rows.findIndex((r) => r.id === focused);
  useEffect(() => {
    if (box.current) box.current.scrollTop = 0;
    scrolled(0);
    anchor.current = 0;
  }, [resetKey]);
  useEffect(() => {
    if (rows.length && last >= rows.length - MARGIN) more();
  }, [last, rows.length]);
  useEffect(() => {
    if (!menu) return;
    const close = () => open(undefined);
    window.addEventListener("click", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", close);
    };
  }, [menu]);
  const reveal = (index: number) => {
    const view = box.current;
    if (!view) return;
    const y = index * HEIGHT;
    if (y < view.scrollTop) view.scrollTop = y;
    else if (y + HEIGHT > view.scrollTop + view.clientHeight - HEIGHT)
      view.scrollTop = y + 2 * HEIGHT - view.clientHeight;
  };
  const toggle = (index: number, range: boolean) => {
    const on = !chosen.has(rows[index].id);
    if (range) {
      const [a, b] = [anchor.current, index].sort((x, y) => x - y);
      choose(rows.slice(a, b + 1), on);
    } else {
      anchor.current = index;
      choose([rows[index]], on);
    }
  };
  return (
    <div
      className="filelist"
      role="grid"
      aria-label={t("Fichiers trouvés", "Files found")}
      aria-rowcount={rows.length + 1}
      aria-multiselectable="true"
      tabIndex={0}
      ref={box}
      onScroll={(e) => scrolled(e.currentTarget.scrollTop)}
      onKeyDown={(e) => {
        if (!rows.length) return;
        const step =
          e.key === "ArrowDown"
            ? 1
            : e.key === "ArrowUp"
              ? -1
              : e.key === "PageDown"
                ? 10
                : e.key === "PageUp"
                  ? -10
                  : 0;
        if (step) {
          e.preventDefault();
          const next = Math.min(rows.length - 1, Math.max(0, at + step));
          focus(rows[next]);
          reveal(next);
          if (e.shiftKey) choose([rows[next]], true);
        } else if (e.key === " " && at >= 0) {
          e.preventDefault();
          toggle(at, e.shiftKey);
        } else if ((e.ctrlKey || e.metaKey) && e.key === "a") {
          e.preventDefault();
          choose(rows, true);
        }
      }}
    >
      <div className="line head" role="row">
        <span role="columnheader" />
        <span role="columnheader">{t("Nom", "Name")}</span>
        <span role="columnheader">{t("Dossier", "Folder")}</span>
        <span role="columnheader">{t("Taille", "Size")}</span>
        <span role="columnheader">{t("Modifié", "Modified")}</span>
        <span role="columnheader">{t("État", "Status")}</span>
      </div>
      <div style={{ height: rows.length * HEIGHT, position: "relative" }}>
        {rows.slice(first, last).map((r, i) => (
          <div
            key={r.id}
            role="row"
            aria-rowindex={first + i + 2}
            aria-selected={chosen.has(r.id)}
            className={"line" + (r.id === focused ? " focused" : "")}
            style={{ top: (first + i) * HEIGHT }}
            onClick={() => focus(r)}
            onContextMenu={(e) => {
              e.preventDefault();
              focus(r);
              open({ x: e.clientX, y: e.clientY, row: r });
            }}
          >
            <span role="gridcell">
              <input
                type="checkbox"
                aria-label={r.name}
                checked={chosen.has(r.id)}
                onChange={() => {}}
                onClick={(e) => toggle(first + i, e.shiftKey)}
              />
            </span>
            <span role="gridcell" className="name" title={r.name}>
              {fileName(r.name)}
              {r.deleted && <em>{t("supprimé", "deleted")}</em>}
            </span>
            <span role="gridcell" title={folderOf(r.name)}>
              {folderOf(r.name)}
            </span>
            <span role="gridcell">{bytes(r.size)}</span>
            <span role="gridcell">
              {r.modified?.slice(0, 16).replace("T", " ")}
            </span>
            <span role="gridcell">{states[r.status]}</span>
          </div>
        ))}
      </div>
      {menu && (
        <div className="menu" role="menu" style={{ left: menu.x, top: menu.y }}>
          <button role="menuitem" onClick={() => choose([menu.row], true)}>
            {t("Sélectionner", "Select")}
          </button>
          {folderOf(menu.row.name) && (
            <button
              role="menuitem"
              onClick={() => chooseFolder(folderOf(menu.row.name))}
            >
              {t("Afficher ce dossier", "Show this folder")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
