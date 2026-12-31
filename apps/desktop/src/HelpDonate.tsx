// SPDX-License-Identifier: GPL-3.0-or-later
import { useEffect, useState, type FormEvent } from "react";
import { ApiError, rpc } from "./api";
import { formatBytes } from "./i18n";

type Picked = { id: number; name: string; size: number };

const COUNTRIES: [string, string, string, string][] = [
  ["CM", "XAF", "Cameroun", "Cameroon"],
  ["GA", "XAF", "Gabon", "Gabon"],
  ["CG", "XAF", "Congo", "Congo"],
  ["TD", "XAF", "Tchad", "Chad"],
  ["CF", "XAF", "Centrafrique", "Central African Republic"],
  ["GQ", "XAF", "Guinée équatoriale", "Equatorial Guinea"],
  ["CI", "XOF", "Côte d’Ivoire", "Côte d’Ivoire"],
  ["SN", "XOF", "Sénégal", "Senegal"],
  ["BF", "XOF", "Burkina Faso", "Burkina Faso"],
  ["ML", "XOF", "Mali", "Mali"],
  ["BJ", "XOF", "Bénin", "Benin"],
  ["TG", "XOF", "Togo", "Togo"],
  ["FR", "EUR", "France", "France"],
  ["BE", "EUR", "Belgique", "Belgium"],
  ["DE", "EUR", "Allemagne", "Germany"],
  ["IT", "EUR", "Italie", "Italy"],
  ["ES", "EUR", "Espagne", "Spain"],
  ["LU", "EUR", "Luxembourg", "Luxembourg"],
];
const PRESETS: Record<string, number[]> = {
  XAF: [500, 1000, 2500, 5000],
  XOF: [500, 1000, 2500, 5000],
  EUR: [2, 5, 10, 20],
};
const FINAL = ["recu", "rembourse", "echoue", "annule", "expire"];
const KEY = "montherecovery-donation";

/** A random UUID, version 4. */
function uuid() {
  const b = crypto.getRandomValues(new Uint8Array(16));
  b[6] = (b[6] & 0x0f) | 0x40;
  b[8] = (b[8] & 0x3f) | 0x80;
  const h = Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}

type Attempt = { id: string; asked: string; state?: string };
function stored(): Attempt | undefined {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "") as Attempt;
  } catch {
    return undefined;
  }
}

// The same request keeps the same identifier when it is sent again, even after
// leaving the page, so that the portal records it once.
let pending: { asked: string; id: string } | undefined;

function Failure({ error, en }: { error?: ApiError; en: boolean }) {
  if (!error) return null;
  return (
    <p role="alert">
      {error.help?.[en ? "message_en" : "message_fr"]}{" "}
      {error.help?.[en ? "action_en" : "action_fr"]} ({error.code})
    </p>
  );
}
const failure = (e: unknown) =>
  e instanceof ApiError ? e : new ApiError(String(e));

export function HelpDonate({ en }: { en: boolean }) {
  return (
    <>
      <Donate en={en} />
      <Support en={en} />
    </>
  );
}

function Donate({ en }: { en: boolean }) {
  const t = (fr: string, english: string) => (en ? english : fr);
  const [country, setCountry] = useState("CM");
  const [amount, setAmount] = useState("1000");
  const [email, setEmail] = useState("");
  const [attempt, setAttempt] = useState(stored);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<ApiError>();
  const currency = COUNTRIES.find((c) => c[0] === country)![1];
  const remember = (next: Attempt) => {
    localStorage.setItem(KEY, JSON.stringify(next));
    setAttempt(next);
  };
  const states: Record<string, string> = {
    a_verifier: t("À vérifier", "To be checked"),
    en_cours: t("Paiement en attente", "Payment pending"),
    recu: t("Don reçu, merci", "Donation received, thank you"),
    rembourse: t("Remboursé", "Refunded"),
    echoue: t("Paiement échoué", "Payment failed"),
    annule: t("Annulé", "Cancelled"),
    expire: t("Expiré", "Expired"),
  };
  async function act(fn: () => Promise<void>) {
    setSending(true);
    setError(undefined);
    try {
      await fn();
    } catch (e) {
      setError(failure(e));
    } finally {
      setSending(false);
    }
  }
  function give(event: FormEvent) {
    event.preventDefault();
    const asked = JSON.stringify([Number(amount), country, email.trim()]);
    const again =
      attempt?.asked === asked && !FINAL.includes(attempt.state ?? "");
    const id = again ? attempt!.id : uuid();
    remember({ id, asked });
    void act(async () => {
      try {
        const answer = await rpc<{ state: string }>("donate_create", {
          id,
          amount: Number(amount),
          country,
          email: email.trim() || null,
          locale: en ? "en" : "fr",
        });
        remember({ id, asked, state: answer.state });
      } catch (e) {
        // The portal will not take this attempt again: keep its identifier for the
        // status check, and give the next click a new one.
        if (failure(e).code === "DONATION_EXPIRED") remember({ id, asked: "" });
        throw e;
      }
    });
  }
  return (
    <form className="sheet" onSubmit={give}>
      <h3>{t("Faire un don", "Donate")}</h3>
      <p>
        {t(
          "Le paiement se fait sur une page sécurisée qui s’ouvre dans votre navigateur. Aucune donnée bancaire n’est saisie dans l’application.",
          "You pay on a secure page that opens in your browser. No bank details are entered in the application.",
        )}
      </p>
      <label>
        {t("Pays", "Country")}
        <select
          value={country}
          onChange={(e) => {
            const next = COUNTRIES.find((c) => c[0] === e.target.value)!;
            if (next[1] !== currency) setAmount(String(PRESETS[next[1]][1]));
            setCountry(next[0]);
          }}
        >
          {COUNTRIES.map(([code, money, fr, english]) => (
            <option key={code} value={code}>
              {t(fr, english)} ({money})
            </option>
          ))}
        </select>
      </label>
      <div
        className="row buttons"
        role="group"
        aria-label={t("Montants proposés", "Suggested amounts")}
      >
        {PRESETS[currency].map((value) => (
          <button
            type="button"
            key={value}
            aria-pressed={amount === String(value)}
            onClick={() => setAmount(String(value))}
          >
            {value} {currency}
          </button>
        ))}
      </div>
      <label>
        {t("Montant", "Amount")} ({currency})
        <input
          type="number"
          required
          step="1"
          min={currency === "EUR" ? 1 : 200}
          max={currency === "EUR" ? 750 : 500000}
          value={amount}
          onChange={(e) => setAmount(e.target.value)}
        />
      </label>
      <label>
        {t("Adresse électronique (facultative)", "Email address (optional)")}
        <input
          type="email"
          maxLength={254}
          value={email}
          onChange={(e) => setEmail(e.target.value)}
        />
      </label>
      <div className="row buttons">
        <button className="primary" disabled={sending}>
          {t("Continuer vers le paiement", "Continue to payment")}
        </button>
        {attempt && (
          <button
            type="button"
            disabled={sending}
            onClick={() =>
              void act(async () => {
                const answer = await rpc<{ state: string }>("donate_status", {
                  id: attempt.id,
                });
                remember({ ...attempt, state: answer.state });
              })
            }
          >
            {t("Vérifier l’état du don", "Check the donation status")}
          </button>
        )}
      </div>
      <p role="status">
        {attempt?.state &&
          `${t("État confirmé par le portail", "Status confirmed by the portal")} : ${states[attempt.state] ?? attempt.state}`}
      </p>
      <Failure error={error} en={en} />
    </form>
  );
}

function Support({ en }: { en: boolean }) {
  const t = (fr: string, english: string) => (en ? english : fr);
  const [category, setCategory] = useState("general");
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [subject, setSubject] = useState("");
  const [message, setMessage] = useState("");
  const [diagnostics, setDiagnostics] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [reference, setReference] = useState("");
  const [error, setError] = useState<ApiError>();
  const [files, setFiles] = useState<Picked[]>([]);
  // The engine keeps the picked files: show them again after leaving the page.
  async function listed(command: string, params?: object) {
    setError(undefined);
    try {
      setFiles((await rpc<Picked[] | null>(command, params)) ?? []);
    } catch (e) {
      setError(failure(e));
    }
  }
  useEffect(() => {
    void listed("support_files");
  }, []);
  const categories = [
    ["general", t("Question générale", "General question")],
    ["install", t("Installation", "Installation")],
    ["update", t("Mise à jour", "Update")],
    ["bug", t("Dysfonctionnement", "Bug")],
    ["payment", t("Don ou paiement", "Donation or payment")],
    ["feature", t("Idée d’amélioration", "Feature request")],
    ["security", t("Sécurité", "Security")],
    ["info", t("Demande d’information", "Information request")],
  ];
  async function attach(yes: boolean) {
    setError(undefined);
    if (!yes) return setDiagnostics(null);
    try {
      setDiagnostics(
        await rpc<string>("support_diagnostics", {
          locale: en ? "en" : "fr",
        }),
      );
    } catch (e) {
      setError(failure(e));
    }
  }
  async function send(event: FormEvent) {
    event.preventDefault();
    const request = {
      category,
      email: email.trim(),
      name: name.trim() || null,
      subject: subject.trim(),
      message: message.trim(),
      diagnostics,
      locale: en ? "en" : "fr",
      attachments: files.map((file) => file.id),
    };
    const asked = JSON.stringify(request);
    if (pending?.asked !== asked) pending = { asked, id: uuid() };
    setSending(true);
    setError(undefined);
    setReference("");
    try {
      const answer = await rpc<{ reference: string }>("support_send", {
        id: pending.id,
        ...request,
      });
      pending = undefined;
      setReference(answer.reference);
      setSubject("");
      setMessage("");
      setDiagnostics(null);
      setFiles([]);
    } catch (e) {
      setError(failure(e));
    } finally {
      setSending(false);
    }
  }
  return (
    <form className="sheet" onSubmit={(e) => void send(e)}>
      <h3>{t("Contacter l’assistance", "Contact support")}</h3>
      <p>
        {t(
          "Seuls les champs ci-dessous, les fichiers que vous ajoutez, la version et le système (Windows ou Linux) sont envoyés, quand vous cliquez sur Envoyer.",
          "Only the fields below, the files you add, the version and the system (Windows or Linux) are sent, when you click Send.",
        )}
      </p>
      <label>
        {t("Catégorie", "Category")}
        <select value={category} onChange={(e) => setCategory(e.target.value)}>
          {categories.map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t("Votre adresse électronique", "Your email address")}
        <input
          type="email"
          required
          maxLength={254}
          value={email}
          onChange={(e) => setEmail(e.target.value)}
        />
      </label>
      <label>
        {t("Nom (facultatif)", "Name (optional)")}
        <input
          maxLength={80}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
      </label>
      <label>
        {t("Objet", "Subject")}
        <input
          required
          minLength={3}
          maxLength={150}
          value={subject}
          onChange={(e) => setSubject(e.target.value)}
        />
      </label>
      <label>
        {t("Message", "Message")}
        <textarea
          required
          minLength={10}
          maxLength={5000}
          rows={6}
          value={message}
          onChange={(e) => setMessage(e.target.value)}
        />
      </label>
      <label>
        <input
          type="checkbox"
          checked={diagnostics !== null}
          onChange={(e) => void attach(e.target.checked)}
        />{" "}
        {t(
          "Joindre les informations techniques (affichées ci-dessous avant l’envoi)",
          "Attach technical information (shown below before sending)",
        )}
      </label>
      {diagnostics !== null && <pre>{diagnostics}</pre>}
      <p>
        <strong>
          {t(
            "Ne joignez pas de fichiers récupérés ni de documents personnels.",
            "Do not attach recovered files or personal documents.",
          )}
        </strong>{" "}
        {t(
          "Deux fichiers au maximum, 2 Mo au total : PNG, JPEG, PDF ou texte.",
          "Two files at most, 2 MB in total: PNG, JPEG, PDF or text.",
        )}
      </p>
      {files.length > 0 && (
        <ul aria-label={t("Fichiers à envoyer", "Files to send")}>
          {files.map((file) => (
            <li key={file.id} className="row">
              <span>
                {file.name}, {formatBytes(file.size, en)}
              </span>
              <button
                type="button"
                disabled={sending}
                aria-label={`${t("Retirer", "Remove")} ${file.name}`}
                onClick={() =>
                  void listed("support_files", { remove: file.id })
                }
              >
                {t("Retirer", "Remove")}
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="row buttons">
        <button
          type="button"
          disabled={sending || files.length >= 2}
          onClick={() => void listed("support_attach")}
        >
          {t("Ajouter un fichier…", "Add a file…")}
        </button>
      </div>
      <div className="row buttons">
        <button className="primary" disabled={sending}>
          {t("Envoyer", "Send")}
        </button>
      </div>
      <p role="status">
        {reference &&
          `${t("Demande enregistrée. Référence", "Request recorded. Reference")} : ${reference}`}
      </p>
      <Failure error={error} en={en} />
    </form>
  );
}
