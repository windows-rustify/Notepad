# Threat model (initial)
Trust boundaries: local file bytes, user-selected/CLI paths, RTF syntax,
document input, OS file dialogs, process-local buffers, local draft files.
No network code, telemetry, privilege escalation, execution of document
contents, hyperlinks, embedded media or shell integration. Rust source
forbids unsafe code; upstream native dependencies require independent review.

Controls:
- Bounded reads, decoded size, total tabs, RTF run count/nesting and Unicode
  validation. Unsupported RTF controls/destinations rejected.
- UTF-8/UTF-16 strict decoding (no replacement characters silently saved).
- Output prepared in destination directory then flushed and persisted;
  no-clobber for new paths; explicit confirmation for existing Save As.
- Original bytes compared immediately before replacing existing file.
- Leaf symlinks/reparse points and read-only destinations refused.
- Independent detached recovery copies, no access to originals during recovery.

Remaining risks: external writer between final check and rename; parent
reparse and hard-link semantics; device/remote paths; Windows ACL/ADS
replacement semantics; crash/disk-full/recovery cleanup; WinUI/RFD dialog
ownership and lifetime; repeated large input; draft privacy. Need Windows
VM negative testing. Per-edit persistence is bounded but may be slow.
Native editor clipboard and Undo are OS capabilities, not app-level
guarantees until verified. No production release or replacement activation.

Dependency review pending lockfile generation: Reactor 0.101 pinned to match
Calculator (MIT/Apache-2.0 per upstream), windows 0.101 native projection,
rfd 0.15.4 native file/confirmation dialogs, tempfile 3.23.0 temp-file
permissions/lifecycle. Verify all license/advisory/size impacts with
resolved dependency graph and security scans.
