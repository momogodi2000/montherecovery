// SPDX-License-Identifier: GPL-3.0-or-later
import { FolderOpen, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

type T = (fr: string, en: string) => string;

/** The drives first, then what can be done without one, and recent work. */
export function Home<Id extends string>({
  t,
  drives,
  image,
  actions,
  names,
  go,
  sessions,
}: {
  t: T;
  drives: ReactNode;
  image: () => void;
  actions: readonly { id: Id; icon: LucideIcon; desc: string }[];
  names: Record<Id, string>;
  go: (id: Id) => void;
  sessions: ReactNode;
}) {
  return (
    <>
      <p className="lead">
        {t(
          "Choisissez le support à lire. Rien n’y est jamais écrit.",
          "Choose the drive to read. Nothing is ever written to it.",
        )}
      </p>
      {drives}
      <button className="open-image" onClick={image}>
        <FolderOpen />
        {t("Ou ouvrir une image disque (RAW)", "Or open a disk image (RAW)")}
      </button>
      <div className="split">
        <section aria-labelledby="tasks-title">
          <h2 id="tasks-title">{t("Tâches", "Tasks")}</h2>
          <ul className="tasks">
            {actions.map(({ id, icon: Icon, desc }) => (
              <li key={id}>
                <Icon />
                <button className="plain" onClick={() => go(id)}>
                  {names[id]}
                </button>
                <p>{desc}</p>
              </li>
            ))}
          </ul>
        </section>
        {sessions}
      </div>
    </>
  );
}
