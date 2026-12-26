# Preview isolation

`monthe-preview` is a short-lived process, one per preview, shipped beside the application.

## What crosses the boundary
The application reads a bounded sample of the candidate (at most 4 MiB, 64 KiB in eco mode) and writes its total size and bytes to the worker's standard input. The worker answers with one JSON object: text, hexadecimal, or a PNG thumbnail of at most 320 by 320 pixels that it encoded itself. The application rejects any other type and any answer over 1 MiB. No path, handle or raw image reaches the interface.

## Restrictions applied before the first byte is read
| | Windows | Linux |
|---|---|---|
| Memory | job object, 128 MiB | address space, 192 MiB |
| CPU | job object, 3 s | 3 s |
| Child processes | one active process | none |
| Files | low integrity level: no write to user files | Landlock: no file access |
| Wall clock | killed after 5 s by the application | same |

The worker refuses to run if a restriction cannot be applied, including on a Linux kernel without Landlock: the preview is then unavailable.

## What this does not prevent
- On Windows a compromised decoder can still **read** files the user can read. Low integrity only limits writing. An AppContainer would be needed.
- Neither system blocks network access from the worker.
- The WebView still renders the returned PNG and text.
- No independent review or fuzzing of the decoders has been done.
