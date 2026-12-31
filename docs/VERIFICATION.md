# Verification record — initial development source candidate

Status: **not verified; do not merge, distribute as production or activate as a Windows replacement.**

Authoring environment: Linux workspace; no cargo, rustc, rustfmt, Windows
runtime or Windows VM. Reference calculator source was inspected and used
to match dependency version, component form and Mica theme. Public Rust
Reactor 0.101 API and RFD 0.15.4 docs checked. No build, lint, unit test,
UI render, advisory scan, benchmark or target install run is claimed.

## Checks to execute
- Build and unit tests: Cargo on Linux (domain) and Windows x64 (full app).
- File tests: codec round-trips, malformed/binary/mixed-newline input,
  oversized file, no-clobber, conflict, RTF round-trip, malformed nesting,
  deterministic malformed byte corpus, independent tabs and failed saves.
- WinUI smoke: new + tab, open TXT/RTF (sample files), switch tabs,
  edit without caret jumps, undo/redo, clipboard, select-all, word-wrap,
  Ctrl+N, status updates, rich source/preview, save/re-open, corrupted and
  unsupported RTF errors, close save/discard/cancel, draft recovery,
  duplicate open, save conflict, failed write, path args, exit.
- Resize 670–1920 DIPs, DPI 100/125/150/200, light/dark/system/high contrast,
  contrast & focus, Narrator labels, long paths, keyboard, mouse and touch.
  Make approved baseline screenshots before enabling regression checks.
- Security: inspect lockfile, audit dependencies and secrets, test malicious
  RTF/paths, external concurrent writers, Windows ACL/ADS, reparse points,
  read-only files, disk full, draft folder privacy, and recovery behaviour.
- Measure release startup, memory, idle CPU, binary/package size,
  editing latency and draft I/O relative to pinned Windows reference on
  the same machine. Set budgets and regressions only from actual samples.
- Installer/activation/recovery are not implemented; standalone use only.
- Pin reference Windows build/app version and expand the parity inventory.
- Obtain maintainer review and verify exact candidate commit before merge.

All gates remain pending; CI deliberately contains a release readiness
block until real Windows evidence and a reviewed lockfile exist.
