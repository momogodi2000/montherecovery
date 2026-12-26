// SPDX-License-Identifier: GPL-3.0-or-later
import guideEn from "../../../docs/USER_GUIDE.en.md?raw";
import guideFr from "../../../docs/USER_GUIDE.fr.md?raw";
import security from "../../../SECURITY.md?raw";
import privacyEn from "../../../docs/legal/privacy.en.md?raw";
import privacyFr from "../../../docs/legal/privacy.fr.md?raw";
import disclaimerEn from "../../../docs/legal/disclaimer.en.md?raw";
import disclaimerFr from "../../../docs/legal/disclaimer.fr.md?raw";
import termsEn from "../../../docs/legal/terms-of-use.en.md?raw";
import termsFr from "../../../docs/legal/terms-of-use.fr.md?raw";
import licence from "../../../LICENSE?raw";

type T = (fr: string, en: string) => string;

/** Documents shipped inside the application, readable offline. Shown as plain text. */
export function Documents({ t, en }: { t: T; en: boolean }) {
  const documents = [
    [t("Guide d’utilisation", "User guide"), en ? guideEn : guideFr],
    [t("Confidentialité", "Privacy"), en ? privacyEn : privacyFr],
    [t("Conditions d’utilisation", "Terms of use"), en ? termsEn : termsFr],
    [t("Avertissement", "Disclaimer"), en ? disclaimerEn : disclaimerFr],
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
