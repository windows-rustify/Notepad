# Notepad parity — 0.1 development candidate

Target reference: Windows 11 Notepad (modern tabbed desktop workflow). Exact reference OS build and Store app version are not yet pinned/observed in a Windows VM; **no supported-version or parity claim**. Intended first validation: Windows 11 x64, stand-alone, standard user. Windows 10/ARM64 follow when tested.

| ID | Reference behaviour / scope | Candidate behaviour | Status | Functional tests / UI evidence |
|---|---|---|---|---|
| NP-001 | New, open and close tabs | Native keyed TabView; independent buffers | In Progress | model tests; Windows UI pending |
| NP-002 | Open/edit/read plain text | UTF-8/BOM/UTF-16, newline preservation, native TextBox | In Progress | codec tests; Windows UI pending |
| NP-003 | Save / Save As, prompts | Native dialogs, conflict check, atomic replace, explicit close choices | In Progress | I/O tests; Windows UI pending |
| NP-004 | Rich formatting | .rtf subset (bold/italic); source + native formatted preview; unsupported RTF rejected | In Progress | RTF test cases; UI pending |
| NP-005 | Undo, redo, cut, copy, paste, select all | Native editor defaults; verify focus/key bindings | In Progress | Windows UI pending |
| NP-006 | Search, replace, go to line | Planned | Planned | Pending |
| NP-007 | Word wrap, status, appearance | Wrap toggle; counts; System/Light/Dark | In Progress | Windows UI pending |
| NP-008 | Keyboard accelerators | Ctrl+N; other app shortcuts blocked by current accelerator enum | In Progress | Windows UI pending |
| NP-009 | Open via CLI | Initial path arguments | In Progress | Windows UI pending |
| NP-010 | Session restoration | Local draft copies; manual recovery; saved-tab restoration planned | In Progress | Windows UI pending |
| NP-011 | Print, page setup, zoom, font, spellcheck, Markdown formatting and other standard features | Pending reference inventory | Planned | Pending |
| NP-012 | Accessibility, high contrast, touch, locale, DPI | Native controls and theme resources; verification pending | In Progress | Pending |
| NP-013 | Broad encoding support, mixed line endings, very large files | Bounded files; UTF-8/UTF-16; mixed endings rejected | Planned | codec tests; further compatibility pending |
| NP-014 | Windows associations, default entry points, restoration | Standalone only; installer activation not implemented | Planned | Pending |
| NP-015 | AI features | Not included | Excluded (AI-only) | No dependencies or AI UI |

This list is an initial inventory, not the full verified parity contract. All rows must be audited against a pinned reference before release. No production replacement designation.
