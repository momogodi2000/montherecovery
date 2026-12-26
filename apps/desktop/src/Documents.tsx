import guideEn from "../../../docs/USER_GUIDE.en.md?raw";
import guideFr from "../../../docs/USER_GUIDE.fr.md?raw";
import security from "../../../SECURITY.md?raw";
import licence from "../../../LICENSE?raw";

type T = (fr: string, en: string) => string;

/** Documents shipped inside the application, readable offline. Shown as plain text. */
export function Documents({ t, en }: { t: T; en: boolean }) {
  const documents = [
    [t("Guide d’utilisation", "User guide"), en ? guideEn : guideFr],
    [t("Sécurité (anglais)", "Security policy"), security],
    [t("Licence GPL (anglais)", "GPL licence"), licence],
  ];
  return (
    <>
      {documents.map(([title, text]) => (
        <details key={title}>
          <summary>{title}</summary>
          <pre className="document" tabIndex={0} aria-label={title}>
            {text}
          </pre>
        </details>
      ))}
    </>
  );
}
