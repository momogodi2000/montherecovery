// SPDX-License-Identifier: GPL-3.0-or-later
import { ArrowRight, ShieldCheck, type LucideIcon } from "lucide-react";

type T = (fr: string, en: string) => string;

/** The three starting points and the read-only reminder. */
export function Home<Id extends string>({
  t,
  names,
  actions,
  go,
}: {
  t: T;
  names: Record<Id, string>;
  actions: readonly {
    id: Id;
    icon: LucideIcon;
    desc: string;
    link: string;
  }[];
  go: (id: Id) => void;
}) {
  return (
    <>
      <p>
        {t(
          "Vos fichiers, votre disque, vos décisions.",
          "Your files, your drive, your decisions.",
        )}
      </p>
      <div className="cards">
        {actions.map(({ id, icon: Icon, desc, link }) => (
          <button key={id} onClick={() => go(id)}>
            <span className="symbol">
              <Icon />
            </span>
            <strong>{names[id]}</strong>
            <span>{desc}</span>
            <b>
              {link}
              <ArrowRight />
            </b>
          </button>
        ))}
      </div>
      <div className="note">
        <ShieldCheck />
        {t(
          "La récupération lit uniquement la source. Pour exporter vos fichiers, préparez un autre disque physique.",
          "Recovery only reads the source. Have a separate physical disk ready for export.",
        )}
      </div>
    </>
  );
}
