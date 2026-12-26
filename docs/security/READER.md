# Read assistant boundary

The desktop runs as the user. Only an explicit unlock request may start
monthe-reader. Read-only accounts can use image files without it. Production
code has no TCP listener, remote client or download path.

## Protocol

Each control record starts with its nonzero JSON length as a four-byte
little-endian integer. Requests are limited to 4,096 bytes. Replies have a
1 MiB data budget plus 4,096 bytes for metadata. A successful data reply
has a JSON header followed by a length-prefixed binary body. Its declared
length must equal the requested length. The sequence starts at one and
increases within the connection. Both sides check version and sequence.
Invalid frames end the session. Commands have strict parameter structures.

| Command | Inputs | Result |
|---|---|---|
| inventory | empty object | OS disk metadata |
| open | enumerated disk ID and expected model, serial, capacity, sectors and bus | matching identity or refusal |
| read | unsigned byte offset and length from 1 to 1,048,576 | checked byte range |
| close | empty object | release the device handle |

A failed open discards any prior handle. A failed device read clears the
current handle. Replacing the reader connection requires a fresh unlock.
A sampled fingerprint still cannot prove that unsampled sectors are unchanged.

## Transport and packaging constraints

Windows uses a local, single-instance, randomly named byte pipe with an
owner-rights DACL and remote connections rejected. Both endpoints query
the other process ID and executable path. The client limits impersonation.
The expected binaries are installed together in Program Files under
Monthe Recovery. Developer builds outside that location fail closed.
The installer must protect that directory and all ancestors. Alternate
administrator accounts can be refused by the pipe ACL. A process path
alone cannot prove a publisher signature or protect against same-user
code injection.

Linux uses a private directory below the user's runtime directory and a
0600 socket. Both endpoints check SO_PEERCRED. The helper checks PKEXEC_UID,
the desktop executable and ownership and permissions of its ancestors.
The desktop checks its child PID and root UID. The expected paths are
/usr/bin/monthe-recovery and /usr/lib/monthe-recovery/monthe-reader.
A distribution without polkit or an appropriate policy cannot unlock.

Idle read timeout is 60 seconds. The write timeout is 10 seconds. These
timeouts do not interrupt an OS disk call that is already blocked.
A user who waits longer than the idle timeout may need to unlock again.

## Test boundaries

Local Windows tests cover pipe name rejection, duplicate creation,
bidirectional peer checks, wrong PID and wrong path. A synthetic protocol
test uses an in-memory stream with single-byte reads. Linux peer tests
use an unnamed socket pair. The CI loop fixture supplies a special read-only
backend because production enumeration excludes loop devices. The Windows
fixture uses production disk enumeration against a read-only VHD.
Neither fixture exercises interactive UAC, polkit, physical media or an
independent security review. No write capability is exposed by this protocol.
