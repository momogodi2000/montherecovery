# Independent validation · draft protocol

Status is unapproved. No physical formatting, overwrite, unplug or USB test
has been performed by this work. Real erasure must remain absent from
distributable builds. Formatting of removable media is shipped on the owner's
decision of 26 December 2026, ahead of this protocol; it was exercised on a
virtual disk and a loop device only. The current evidence covers synthetic files.

## Scope and stop conditions

| Device class | Read coverage to obtain | Destructive eligibility |
|---|---|---|
| System disk, boot disk, mounted volume, active source or backup | Identify safely, confirm refusal reason | Never eligible |
| Ambiguous serial, stacked storage, remote or read-only target | Prove fail-closed behavior | Never eligible |
| Disposable Windows VHD or Linux loop | Known offsets, MBR, filesystem images, bounds and identity | Isolated laboratory only |
| USB flash, SATA, NVMe, SD | Pending independent physical testing | No approval |
| SSD with TRIM, controller spare blocks | Explain incomplete coverage of logical writes | No secure-erasure claim |

## Test record

1. A second person verifies the test-host inventory, build hash, feature flags,
   privileges, source manifest and backups. Record OS, bus, sector geometry and
   redacted identity. Stop if any device is ambiguous.
2. Start with a newly generated virtual disk. Keep other data disconnected.
   Capture the refusal reasons for system, mounted, busy, read-only and
   indistinguishable targets. Each refusal must leave the manifest unchanged.
3. On disposable media only, check invalid labels, unsupported filesystems,
   wrong confirmation, expired token, replay and replacement between plan and
   execution. Require a fresh identity comparison under an exclusive lock.
4. Interrupt the helper before the operation, during the first block, halfway
   through and before verification. Simulate removal by detaching the virtual
   disk. A lost handle, timeout, cancellation or removal must never result in
   a success receipt. A replacement with the same OS index must require a new plan.
5. Verify format results with a separate read-only filesystem tool. Record
   the volume label and geometry. Formatting is not secure erasure. For overwrite,
   compare the entire accessible range using an independent reader and record
   any unreadable areas. Never infer controller-level sanitization.
6. Review logs for paths, serials, payloads and tokens. Record the disposition
   of all temporary data. A human decision is required for any future physical
   trial. Keep released builds disabled regardless of the outcome.

| Review field | Value |
|---|---|
| Independent reviewer, date, scope | Pending |
| Build SHA-256 and test evidence | Pending |
| Interruptions, unplug and residual risks | Pending |
| Decision and signature | No approval |
