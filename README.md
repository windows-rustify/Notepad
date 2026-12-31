# Winova Notepad
**0.1.0 — development source candidate, not a verified release**

An independent, native Rust text editor for the Winova suite. Uses the same
Windows Reactor 0.101.0 / WinUI 3 stack as Winova Calculator. No browser
runtime, AI, telemetry, elevation or Windows association changes.

## What is included
- Native tab strip with a plus button, close controls and dirty indicators.
- Independent documents, New, Open (including multi-select), Save and Save As.
- Plain text: UTF-8, UTF-8 BOM, UTF-16 LE/BE; preserves consistent CRLF/LF/CR.
  Open text files such as TXT, LOG, MD, INI, CSV, JSON and XML.
- Rich text: interoperable **restricted RTF** files with plain, bold and italic
  runs, Unicode, paragraphs and tabs. Use New rich text.
- Native text selection, clipboard and editing behaviours (Windows validation pending).
- Word wrap, character/word/line count, document format, encoding and line endings.
- Native Mica window with System, Light and Dark appearance.
- Ctrl+N for a new plain tab; use the toolbar for other file commands.
- Unsaved-tab confirmation, separate draft copies, conflict checks and
  temporary-file save instead of truncating the destination.
- File path arguments: `winova-notepad.exe "C:\\Notes\\note.txt"`.

## Rich text editing
The current Rust Reactor RichEditBox exposes plain-text changes but no RTF
document/selection interface. This candidate deliberately uses a source
editor with a live native formatted preview instead of an unreliable
WYSIWYG facade.

Type `[b]bold[/b]` or `[i]italic[/i]`; combine them as
`[b][i]both[/i][/b]`. Escape a literal opening bracket with `\[` and a
literal backslash with `\\`. Close nested tags in reverse order. Save as
`.rtf` to open the supported formatted result in compatible readers.
Try `examples/basic-rich.rtf` and `examples/plain.txt`.

RTF supports the limited styles above; font size/colour changes, underline,
tables, pictures, embedded objects, fields, arbitrary code pages and complex
RTF are **not** supported. Unsupported controls are rejected rather than
silently discarded, but a single default font is mapped to Segoe UI and
advanced formatting cannot round-trip. DOC/DOCX/PDF are out of scope.
Rich preview displays vertically on a narrower window.

## Build on Windows
Requirements: Windows 11 x64 development target (validation pending),
Visual Studio Build Tools with the Desktop development with C++ workload,
Rust 1.95+ MSVC toolchain, and **Windows App Runtime 2.6.4** as required by
Windows Reactor 0.101.0 (same as Calculator).

```powershell
rustup toolchain install stable --profile minimal --component rustfmt --component clippy
rustup default stable
cargo generate-lockfile
cargo fmt --all
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked
cargo build --locked --release
```

Output if successful: `target\release\winova-notepad.exe`.
Run debug builds from a terminal for startup diagnostics.
Dependency lockfile must be reviewed and committed before merge.
No executable or lockfile is provided because this workspace cannot resolve
or compile Rust dependencies. See `docs/VERIFICATION.md`.

## Protecting documents
- 24 tabs, 2 MiB encoded file limit, 512 KiB plain text / 64 KiB rich source limit.
- Cancel a save or closing prompt to keep the tab open.
- If a file changed outside Notepad, Save rejects the conflict; use Save As.
- A dirty buffer is copied locally on a successful edit to
  `%LOCALAPPDATA%\Winova\Notepad\Drafts`. Recover draft opens a
  separate unsaved copy, not the original path. Saving/discarding a tab
  removes its own draft where possible. Recovered source drafts are not
  automatically deleted; remove old copies when no longer needed.
- Actual window-close cancellation is not exposed through the current
  component API. Draft recovery is best effort, not a substitute for saving.
  Sensitive notes may remain in the local draft folder after exit/crash,
  and the directory is not encrypted by the app. Recovery write failures
  are shown in the status area.
- Mixed line endings and unsupported encodings are rejected, never silently
  converted. Existing file ACL/alternate-stream preservation, reparse-point
  race protection and device/network path handling need dedicated Windows
  validation. Use noncritical test files only.
- Current synchronous modal dialogs, bounded reads and draft writes need
  performance validation before this becomes a daily-use replacement.

## Architecture
`src/reactor_ui.rs` — native declarative WinUI, dialogs and recovery
`src/model.rs` — independent tab and per-document state
`src/files.rs` — bounded text codec and guarded file writes
`src/rich.rs` — bounded RTF/source parser and serializer

See docs for parity, threat model, activation boundary, test plan and
remaining verification. This is intentionally a standalone development
candidate; the existing Windows applications remain untouched.
