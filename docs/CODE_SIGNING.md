# Windows code signing

The released installers are **not signed**: the publisher has no certificate yet. Windows
SmartScreen therefore warns the user. The build signs automatically once a certificate is
configured, and stays unsigned otherwise. Never use a self-signed certificate for a release.

## Obtain a certificate

1. Choose who is named on it: an organisation certificate shows **ETS MONTHE NETWORK** and
   needs the business registration documents; an individual certificate shows the person's name.
2. Buy an OV (or EV) code signing certificate from a public certificate authority (for
   example DigiCert, Sectigo, SSL.com, Certum), or check the alternatives: a cloud signing
   service, or the SignPath Foundation programme for open-source projects. Check that the
   offer accepts an applicant in your country before paying.
3. Since June 2023 the private key of a new publicly trusted certificate must stay in
   certified hardware: a USB token, an HSM or a cloud signing service. A downloadable `.pfx`
   is therefore usually **not** offered.

## Configure it

| Where the key is | Variables |
|---|---|
| USB token or cloud key provider that shows the certificate in the Windows store | `MONTHE_SIGN_THUMBPRINT` |
| A `.pfx` file (older certificate or private authority) | `MONTHE_SIGN_PFX_BASE64`, `MONTHE_SIGN_PFX_PASSWORD` |

Optional: `MONTHE_SIGN_TIMESTAMP` (default `http://timestamp.digicert.com`; use your
authority's server) and `MONTHE_SIGNTOOL`. `signtool.exe` comes with the Windows SDK.

On your computer (PowerShell), with the token plugged in:

```powershell
Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Format-List Subject, Thumbprint
$env:MONTHE_SIGN_THUMBPRINT = "<thumbprint>"
python scripts/build_installer.py
signtool verify /pa /v dist-release\Monthe-Recovery-<version>-windows-x64-setup.exe
```

The script signs the application, its three assistants, the command-line tool, the installer
and the uninstaller, then verifies each signature; an untrusted signature stops the build.
Recompute `SHA256SUMS` afterwards (`python scripts/checksums.py`), and register the signed
file (new size and SHA-256) in the portal catalogue.

In GitHub Actions (`release.yml`): store the `.pfx` variables as repository **secrets**, or
the thumbprint as a repository variable. A hardware token cannot be plugged into a hosted
runner: sign on your own computer, use a self-hosted runner, or use your cloud service's
integration, which has to be added to the workflow.

Signing says who published a file; it is not a security review. SmartScreen may still warn
until the certificate gains reputation.

## En bref (français)

Aucun certificat pour le moment : les installateurs ne sont pas signés. Achetez un
certificat de signature de code (OV ou EV) au nom de ETS MONTHE NETWORK auprès d'une
autorité reconnue, en vérifiant que votre pays est accepté ; la clé reste sur une clé USB
matérielle ou dans un service en ligne. Définissez ensuite `MONTHE_SIGN_THUMBPRINT` (ou les
deux variables PFX) et lancez `python scripts/build_installer.py`. Sans ces variables, rien
n'est signé. N'employez jamais de certificat auto-signé pour une version publiée.
