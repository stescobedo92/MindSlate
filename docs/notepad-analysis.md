# Notepad++ feature review

This review uses the [Notepad++ User Manual](https://github.com/notepad-plus-plus/npp-usermanual/tree/master/content/docs) to identify the main editing workflows. MindSlate 0.1 has its own Rust buffer, UI, commands and data files. It does not embed Scintilla or load Windows plugin binaries.

## Core workflows

| Manual area | MindSlate behavior | Remaining work |
| --- | --- | --- |
| [Interface](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/user-interface.md) | Menus, toolbar, native dialogs, labeled tabs, SVG icons, line numbers, status controls, resizable panes and two themes | Exact layout, floating windows, arbitrary docking, toolbar customization, localization and keyboard traversal of all panels |
| [Files](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/files.md) | Multiple files, drag and drop, save all, reload, stale-content checks and discard prompts | File monitoring, crash recovery, backup management, printing and recent files |
| [Editing](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/editing.md) | Word movement, selection, indentation on Enter, undo and redo, line duplication and deletion, deduplication, sorting, trimming, case and line comments | Multiple carets, column selection and insertion, advanced line operations and delimiter matching |
| [Encoding](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/encoding.md) | UTF-8 with or without BOM, UTF-16 LE and BE with BOM, LF and CRLF conversion | Legacy code pages, detection of more formats, classic Mac CR and preservation of mixed endings |
| [Search](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/searching.md) | Find, next, previous, replace one, replace all, case switch, regex, bookmarks, go to line, project excerpts and replacement review | Extended escapes, whole-word switch, searching all unsaved tabs, full bookmark operations and compatibility with the upstream regex dialect |
| [Views](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/views.md) | Tabs, keyboard and Ctrl+wheel zoom, side-by-side comparison, Markdown and data panels | Independently editable split panes, cloned views, document map, folding, soft wrap and visible whitespace |
| [Sessions and projects](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/session.md) | Lazy folder tree, independent path and symbol scans, saved paths, labels and cursors, fuzzy file search, symbols and project preferences | Multiple project trees, virtual folders and import of upstream workspaces and sessions |
| [Completion](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/auto-completion.md) and [function lists](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/function-list.md) | Automatic suggestions at the caret, local words, declaration scans, whole-word references and automatic language-server selection with per-project controls | API file import, configurable declaration definitions and simultaneous synchronization of multiple open documents |
| [Themes](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/themes.md) and [user-defined languages](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/user-defined-language-system.md) | Extension-based Syntect grammars, eight color presets and per-project zoom | User-defined lexers, style editor, language overrides and style import |
| [Macros](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/macros.md) and [Run](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/run-menu.md) | One in-memory recording of text and basic edit keys, replay, PTY and extension-based runners | Named recordings, replay to end of file, variable expansion, saved launch profiles and task configuration |
| [Preferences](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/preferences.md) and [plugins](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/plugins.md) | Project settings and native tools available through one command list | Shortcut remapping, plugin manager, extension API, preference import and updates |

## Nine requested additions

The [Windows screenshots](../examples/README.md) and [engineering guide](architecture.md) show how to reproduce these workflows and where their code lives.

| Workflow | Acceptance check | Current boundary |
| --- | --- | --- |
| Command and file search | Type `sort` in Ctrl+Shift+P. Use Ctrl+P and `prdjsn` to open `production.json`. | Ordered subsequence scoring, English labels, no command history |
| Indexed project | Add a folder to `.gitignore`, refresh with F5 and check Ctrl+P and Ctrl+T. Close and reopen a saved file in the same folder. | In-memory path and symbol index, text searched on disk, manual refresh for external changes |
| Automatic language services | Open `main.go` with `gopls` installed or `Catalog.cs` with `csharp-ls`. Check the status, try definition or references and open the language list. | One active document per server. Live tests cover definition for seven languages and multi-file rename for Go. |
| Diff and merge | Compare the JSON examples, move between changed ranges and copy a block. Compare the clipboard or choose semantic comparison. | Two-way merge between tabs. Clipboard and HEAD are sources only. Normalized views are read-only. |
| Structured data | Extract `$.workspace.languages[1]`, inspect the XML tree and edit a CSV cell. Try invalid JSON for parser feedback. | Error location depends on the parser. Trees are expanded outlines. JSON formatting preserves literals. Other conversions may lose comments and lexical details. |
| Markdown | Toggle a task in `Notebook.md`, follow a wiki link, open backlinks and inspect the heading index. | A line-oriented preview, one template and first matching note by stem |
| Replacement review | Preview `30|120`, exclude one JSON file, apply and undo. A later external edit prevents unsafe undo. | One in-memory inverse, simple regex hints, limits on file and preview size |
| Git status and Source Control | Click the branch, edit a tracked file, check the Unsaved badge, save, stage and commit the change, inspect branch history and merge a topic branch. Try a stash in a disposable repository. | The gutter compares the buffer to HEAD. Changes counts each Git or unsaved path once. Blame reads disk. No interactive rebase, graph or graphical three-way conflict resolver. |
| Terminal and scripts | Run `main.go`, open a shell, switch back to the completed run and click a recognized error pointing into the project. | Resizable terminal tabs last for one app session. Runners require installed runtimes. Error links cover selected syntaxes. |

## Priorities for closer parity

1. Test crash recovery, mixed endings, legacy encodings and external modifications with byte-for-byte fixtures.
2. Introduce a shared layout model for wrapped and folded lines, column selections and multiple carets. Test grapheme clusters, bidirectional text and input methods.
3. Keep multiple documents synchronized incrementally and extend live tests to diagnostics and completions.
4. Exercise clipboard, dialogs, input methods and accessibility on all six native desktops.
5. Define isolation and permissions for extensions before attempting plugin migration.
