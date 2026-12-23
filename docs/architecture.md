# Engineering guide

## Build environment

Install Git and [rustup](https://rustup.rs/) for the host architecture. The workspace pins Rust in [rust-toolchain.toml](../rust-toolchain.toml). The first build fetches crates and Git revisions and compiles the native GUI stack. Commit lockfile changes with dependency changes.

| Platform | Native requirements |
| --- | --- |
| Windows | MSVC C++ build tools and Windows SDK for x64 or ARM64. The SDK provides the resource compiler for the icon. Packaging uses Bash and 7-Zip. |
| Linux | C/C++ toolchain, pkg-config, development libraries for the window system, fonts, GTK, ALSA, D-Bus, Clang and OpenSSL. The [workflow](../.github/workflows/desktop.yml) gives the exact Ubuntu packages. Install a monospace font such as DejaVu Sans Mono for a graphical session. |
| macOS | Xcode with command-line and Metal tools. The [Cargo configuration](../.cargo/config.toml) sets the shader deployment target. The bundle uses `iconutil`, `codesign` and `ditto`. |

```sh
cargo build --locked -p mindslate
cargo run --locked -p mindslate -- examples/workspace
cargo doc --locked --workspace --no-deps
```

## Code map

| Package | Responsibility | Start here |
| --- | --- | --- |
| `slate-editor` | Document revisions, codecs, writes, indexing, search, alignment and batches | [Document](../crates/editor/src/document.rs), [project](../crates/editor/src/project.rs), [changes](../crates/editor/src/changes.rs), [alignment](../crates/editor/src/alignment.rs) |
| `slate-formats` | Pure conversions, validation, structured outlines and previews | [Formats](../crates/formats/src/lib.rs), [XML](../crates/formats/src/xml.rs), [Markdown](../crates/formats/src/markdown.rs) |
| `slate-services` | Git, language protocol, pseudo-terminal and process lifetime | [Git](../crates/services/src/git.rs), [LSP](../crates/services/src/lsp.rs), [terminal](../crates/services/src/terminal.rs) |
| `mindslate` | Window, state, commands, drawing, prompts and review | [Host](../crates/desktop/src/main.rs), [workbench](../crates/desktop/src/app.rs), [commands](../crates/desktop/src/commands.rs), [tools](../crates/desktop/src/tools.rs) |

The executable depends on all three libraries. Services share the editor's navigation and batch types. The editor and format libraries have no window system dependency.

### Input and rendering

[WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui) supplies the native window, event loop, font cache and drawing primitives. [Surface](../crates/desktop/src/canvas.rs) maps events to typed actions. [Workbench](../crates/desktop/src/app.rs) owns tabs and panels on the UI thread. A command enters the same handler from a menu, shortcut or palette.

To add a command, register its group, English title and binding in `commands.rs`, implement the exhaustive match in `tools.rs`, then add tests in the layer that owns the behavior. Keep hit targets beside their drawing code. [Panels](../crates/desktop/src/render/panels.rs) contain review, notes and inspection views. [Terminal rendering](../crates/desktop/src/render/terminal.rs) and the [folder tree](../crates/desktop/src/render/explorer.rs) have separate hit targets.

[Icons](../crates/desktop/src/icons.rs) are embedded SVG masks painted with theme colors by WarpUI. [Pane geometry](../crates/desktop/src/panes.rs) computes widths and heights as fractions of the available area. A drag belongs to one divider until release. Double-click resets that divider. The window stores these ratios in memory. The editor and inspectors keep minimum widths, and the explorer hides below 640 logical pixels.

The [theme families](../crates/desktop/src/themes.rs) pair four sets of light and dark palettes with Syntect scope selectors. The session stores the family separately from its light flag to keep older sessions readable. [Grammar selection](../crates/desktop/src/languages.rs) maps XML-based solution and project files independently of the language server. TypeScript and JSX use the bundled JavaScript grammar.

The [wheel handler](../crates/desktop/src/canvas/wheel.rs) uses the Ctrl state supplied by each WarpUI scroll event. It accumulates fractional wheel steps and treats 40 logical pixels of precise vertical motion as one step. Reversing direction or scrolling without Ctrl clears the remainder. Horizontal-only events leave the viewport unchanged. Wheel and keyboard zoom share the [session](../crates/editor/src/project.rs) range of 11 to 26. On Windows, the wheel handler also inspects `WM_MOUSEWHEEL` (`MK_CONTROL`) and both thread and async Control key states so inactive-window hover scrolling, pre-held Ctrl and high-resolution wheels zoom reliably while still excluding the synthetic left Control paired with AltGr. Resizing the text keeps the row under the pointer in view. Both the editor and comparison use the session font size. Ctrl+0 and the status bar reset it to 15 (100%).

The [viewport cache](../crates/desktop/src/render/syntax.rs) invalidates on tab, revision, extension, viewport or theme changes. Only the visible segment of each source row is drawn. For context the lexer reads up to 32 preceding rows and 2,048 preceding characters of a horizontally scrolled line. Longer multiline constructs can have incomplete context. Scalar positions, display widths and UTF-16 offsets are distinct. Tabs display as four spaces. Grapheme-aware navigation and full bidirectional layout need additional work.

### File and session lifecycle

- A directory argument selects the root. For file arguments alone the first file's parent becomes the root. Without arguments the current working directory is used. Indexing skips filesystem roots.
- A Ropey rope stores internal LF text. A snapshot shares the rope and retains the cursor, selection anchor, encoding, newline preference and revision. Undo retains up to 512 snapshots. The saved revision is tracked separately.
- The document retains its original bytes for conflict detection. A save writes a temporary sibling, syncs it, checks the expected contents and replaces the destination. New files use no-clobber persistence. Concurrent changes between the final check and rename remain possible. Replacement can affect hard links, extended attributes or ACLs.
- Per-project JSON lives under `%LOCALAPPDATA%/.mindslate` on Windows and `$HOME/.mindslate` elsewhere. The filename is derived from the canonical root. State includes absolute paths, tab labels, cursors, active tab, theme, font size, saved expressions, disabled language IDs and the project language-server pause flag. It can contain private paths and search terms. Closing the app or switching projects persists it.
- A saved document's label is independent of its path, encoding, language mode and edit history. An untitled tab can use a label extension as a hint for syntax highlighting. Closing the folder persists the session, disconnects its index and language client, and keeps open buffers and terminals. It clears project search results, replacement previews and batch undo.
- The [window host](../crates/desktop/src/main.rs) sends the title-bar close action through WarpUI's native close request. The approval callback checks for unsaved buffers before persisting the session. Canceling leaves the window and its workers active. The pinned WarpUI dispatcher requires `on_window_will_close` to remove a window. When the last window is gone, MindSlate asks the event loop to terminate.
- Restoring a session reads saved documents from disk. Unsaved text, undo history, recordings and terminal output are transient.

### Index and search

The [explorer worker](../crates/editor/src/explorer.rs) lists only one directory per request, sorts directories before files, caches results and retains nested expansion state. Empty directories and dotfiles are visible. The tree honors ignore files and skips Git metadata. Its first listing can appear before the full name scan finishes.

Save As uses the canonical path recorded by the document after its atomic write. A new destination may have no canonical path when the file dialog returns, especially on Windows where the workspace can have a verbatim path prefix. A refresh advances the listing generation. Replies from a previous generation cannot clear pending requests or overwrite current rows. Save All writes documents by index and leaves the active tab and inspector in place.

A separate worker publishes sorted file paths first, then scans text for symbols and backlinks. Dropping the scan cancels further traversal. The background walker honors ignore rules including `.gitignore` outside Git repositories. It skips hidden entries and does not follow symbolic links. File names remain searchable when contents are skipped. Text scans use regular UTF-8 files without NUL bytes up to 4 MiB. Declaration patterns and wiki links are navigation hints. Changing workspace replaces worker receivers so late results cannot populate the new project.

Project search rereads indexed files and shows up to 2,000 matching lines, one excerpt per line. Saving an indexed file updates its symbols and links. New files, changes to ignore rules and saves during a scan trigger a fresh walk. F5 refreshes both the expanded directories and the index. Patterns follow [Rust regex syntax](https://docs.rs/regex/latest/regex/#syntax). Look-around and pattern backreferences are unavailable. The dialog offers token hints and a live count. Capture expansion in replacements is available in regex mode.

[Document search](../crates/editor/src/search.rs) caches ordered character ranges by query, flags and revision. Navigation moves the selection with wraparound. Visible highlights use a binary search into those ranges. A single regex replacement expands captures in the original document context. Literal replacement never expands dollar signs. Replace all creates one buffer edit. The [search bar](../crates/desktop/src/render/find.rs) reserves space above the viewport and reports a one-based position.

### Review and write boundaries

1. A worker constructs before and after text for each proposed replacement. Each resulting file is limited to 16 MiB and combined preview text to 128 MiB. The review compares lines and aligns gaps across sides.
2. [Review controls](../crates/desktop/src/tools/review.rs) navigate blocks and files. Exclusions change the plan only. Tab merges edit a buffer. Semantic comparison never writes normalized data back to the originals.
3. On confirmation, `Batch::apply` checks selected paths against the canonical root, dirty tabs, duplicate targets and expected bytes. Each write repeats the content check.
4. A failed write triggers best-effort reverse-order rollback. If rollback also fails, inspect the paths in the error. The batch has no durable transaction log. After success the last inverse remains in memory and undergoes the same checks on undo.

### Structured files

The [document tree](../crates/desktop/src/app/tree.rs) shares an immutable rope snapshot with a worker that builds JSON or XML rows. Edits hide obsolete results immediately. After 150 ms without further edits, the next poll submits the latest snapshot. Each inspector runs at most one parse at a time. An edit during parsing invalidates the pending result. A parse failure replaces the rows with the error until the next edit. Saving under another extension triggers a fresh parse.

Formatting changes the buffer. Validation runs the parser without replacing it. [Format detection](../crates/formats/src/layout.rs) uses recognized extensions first, then content hints for pasted text. The context menu can explicitly request JSON. Formatting and minifying JSON validate first and rewrite whitespace outside strings, preserving key order, duplicate keys, escapes and number spellings. Value-based outlines, comparison and conversion can normalize those details. JSON-to-CSV accepts one object or an array of objects and takes the union of keys. Paths support dot fields, array indexes and JSON Pointer. Wildcards and predicates are unavailable.

YAML conversions support JSON-compatible data. Compact YAML is emitted as JSON. CSV uses commas and consistent record widths. SQL uses a generic dialect and parsed statements. YAML and SQL rewrites can discard comments. XML formatting preserves input when it detects mixed content. XML comparison uses expanded names, ordered children and sorted attributes, ignoring comments and whitespace-only text.

The Markdown pane derives preview rows from source lines and shares the editor's scroll origin. It never executes HTML or downloads images. Fenced code, headings and tasks are supported. Wiki navigation resolves the first link on the line to an indexed Markdown or text file by stem.

### Completion at the caret

The [completion list](../crates/desktop/src/completion.rs) opens after two identifier characters, a member access operator or the start of an XML or HTML tag. Ctrl+Space also requests it explicitly. The [local provider](../crates/desktop/src/completion/words.rs) matches language keywords and nearby words within a bounded window around the cursor. The [popup](../crates/desktop/src/render/completion.rs) stays inside the editor and moves above the caret near the bottom edge.

A separate request ID ties each server reply to the current revision and cursor. Tab changes and dismissal drop that ID. Automatic requests wait for document synchronization. Matching server entries take priority over local duplicates. The client accepts plain text and single-line replacement ranges containing the cursor. Ropey converts UTF-16 positions and rejects surrogate splits. An accepted edit and its cursor movement undo together. Snippets, completion commands and additional import edits are unsupported.

### Language servers

[Local navigation](../crates/desktop/src/tools/navigation.rs) uses the word at the cursor for declaration lookup and whole-word references. It checks the current buffer and uses the project index for other files. This can match comments or unrelated scopes. Completion also works from nearby words. Rename, diagnostics and signature help depend on a server.

The [server registry](../crates/services/src/lsp/registry.rs) maps file extensions, language IDs, project markers and executable names. [Language selection](../crates/desktop/src/languages.rs) gives a saved source file priority. With an empty tab in an explicitly opened folder, a marker near the root can initialize a server without opening a fictitious source file. Examples include `.csproj`, `.sln`, `Cargo.toml`, `tsconfig.json` and `go.mod`. A plain text document starts no server. Source icons use the same registry. Project and Git metadata use file names and suffixes.

Click the status bar LSP label or **Code → Language servers**. A language row toggles automatic startup. The pause button applies to the project. Refresh repeats tool discovery and restarts the active client. The editor never downloads missing servers. Use the system PATH or put a standalone tool in `%LOCALAPPDATA%/.mindslate/tools` on Windows or `$HOME/.mindslate/tools` elsewhere.

| Extensions | Program |
| --- | --- |
| `cs`, `csx` | `csharp-ls` with a compatible .NET SDK |
| `rs` | `rust-analyzer` |
| `go` | `gopls` |
| `py`, `pyi`, `pyw` | `pyright-langserver --stdio` |
| `js`, `jsx`, `mjs`, `cjs`, `ts`, `tsx`, `mts`, `cts` | `typescript-language-server --stdio` |
| `php`, `phtml` | `intelephense --stdio` |
| `c`, `h`, `cpp`, `cc`, `cxx`, `hpp`, `hh`, `hxx` | `clangd` |
| `json`, `jsonc` | `vscode-json-language-server --stdio` |
| `yaml`, `yml` | `yaml-language-server --stdio` |
| `html`, `htm` | `vscode-html-language-server --stdio` |
| `css`, `less`, `scss` | `vscode-css-language-server --stdio` |

Windows searches absolute PATH directories for a matching `.exe` or npm `.cmd` launcher. [Pyright](https://github.com/microsoft/pyright/blob/main/docs/installation.md), [TypeScript Language Server](https://github.com/typescript-language-server/typescript-language-server) and [Intelephense](https://intelephense.com/docs) require their own installations. Install TypeScript alongside the TypeScript server.

The [startup reader](../crates/services/src/lsp/startup.rs) drains stderr separately from JSON-RPC. It extracts a diagnostic of up to 320 characters from the first 8 KiB. Before the first protocol message, a rustup failure identifying a missing `rust-analyzer` can trigger one retry. MindSlate asks the adjacent rustup installation for `rustup which --toolchain stable rust-analyzer` with automatic toolchain installation disabled. The resolved binary must be outside the workspace. Launching it directly preserves the [project toolchain](https://rust-lang.github.io/rustup/overrides.html) for Cargo and rustc. **Code → Language servers** identifies the fallback or shows the startup error. The server itself can [request the standard library sources](https://github.com/rust-lang/rust-analyzer/blob/master/crates/project-model/src/sysroot.rs) from rustup.

For standalone files, the containing directory is the server root. A server executable inside the project is rejected. One request can wait for startup. It runs only if the cursor and document revision still match. It uses JSON-RPC over stdio, UTF-16 positions, full text synchronization, a 220 ms edit delay and a 32 MiB incoming message limit. Changing tabs within the same language and root reuses the client, closes the old document and opens the new one. Requests cover definition, references, completion, signature help and rename. Diagnostics use push notifications. Response IDs and revisions guard pending requests. Servers may require additional tooling, configuration or protocol extensions.

Rename accepts local text edits under the root and opens batch review. Resource operations and server-driven automatic apply requests are disabled. A server can run project code independently. Open only trusted projects with automatic startup. Set `MINDSLATE_DISABLE_LSP=1` in the process environment before launch to keep every server off, including for restored tabs.

### Git and processes

[Source Control](../crates/desktop/src/source_control.rs) reads the active folder or file parent on a worker. The [Git adapter](../crates/services/src/git/repository.rs) calls Git directly using argument arrays and literal pathspecs. It parses NUL-delimited porcelain v2 status, tracking counts and unmerged paths. The closed panel refreshes the branch and status every 25 seconds. The open panel requests branches, remotes, the latest 100 commits and 100 stashes every ten seconds. While Changes is visible, a status-only read runs about every two seconds. An unchanged status avoids a redraw. Opening or saving a file invalidates the snapshot. A pending read that predates a save is discarded. An explicit Git operation still delivers its result once.

The [change list](../crates/desktop/src/source_control/changes.rs) combines repository status with the dirty state of open documents, including inactive tabs. A worker runs `git ls-files --cached --others --exclude-standard -z` on batches of open paths within the repository. This includes tracked files even if a later ignore rule matches them. Untitled documents, Git metadata and unrelated files have no row. The UI joins paths on dirty state transitions and new snapshots. Typing never invokes Git per character or writes a file. Unsaved edits have a separate badge and a document save action. Git supplies all staging, deletion and conflict codes. A file present in both sources counts once in the branch indicator and Changes.

The [Git review plan](../crates/services/src/git/compare.rs) chooses versions from porcelain status before dispatch. A mixed row compares the index with the current working text. Its comparison icon chooses HEAD and the index. An unsaved buffer wins over the working file. Additions and deletions use an empty side. Conflicts use stage two when available. The adapter reads blobs with `git cat-file blob`, decodes the same UTF-8 and UTF-16 formats as the editor and normalizes line endings. A binary file, an unsupported encoding or a linked path produces an error. The review compares decoded text, so a change limited to encoding, permissions or line endings can have identical lines.

The [review worker](../crates/desktop/src/source_control/review.rs) loads both sides and aligns lines before delivering the comparison to the window. Tab switches, edits and subsequent clicks cancel delivery of obsolete results. A clean tab can reload from disk on an explicit row click. Dirty buffers retain their edits. The comparison is a read-only snapshot. Reselect the row for a fresh comparison after an external edit. The inspector has a separate scroll offset. It collapses below 840 logical pixels of available width. Only the visible comparison rows and a bounded syntax context are highlighted.

Each [Source Control tool](../crates/desktop/src/render/git/toolbar.rs) has an SVG mask, a hit target and a hover label. Menu commands use the same English titles and dispatch path as the icons. The branch, upstream, active view and affected files remain readable while the action rows collapse to fit a narrow inspector.

The [transport adapter](../crates/services/src/git/transport.rs) first runs the requested Git command with the existing configuration. On a GitHub SSH public-key denial, it checks for a direct repository URL on `github.com` and a single effective destination. Clone also requires the requested destination to remain absent. For fetch, pull and push, the checkout must have just one remote. Push checks the push URL separately. Git resolves the proposed override before the command is retried once with a process-local `url.<https-url>.insteadOf` setting. The remote URL, SSH agent, keys and global Git configuration stay unchanged. Git handles HTTPS sign-in. A host-key verification failure, another host, an ambiguous target or an ordinary Git failure does not trigger recovery.

Use a configured Git identity and credential helper. Terminal prompting is disabled. Clone accepts an absolute local repository directory, SSH or a credential-free HTTPS URL. Push can establish the first upstream on origin. Pull uses `--ff-only`. Merge uses Git's default strategy. Resolve conflicts in the affected files, save, stage and commit, or abort the merge. Use the terminal for advanced history editing and other Git operations outside the panel. Mutating operations can run the user's Git hooks.

Before staging, committing or changing working files, the editor checks for unsaved buffers in the repository. After a worktree change, clean tabs reload and removed files become untitled buffers. The original contents of dirty tabs stay in memory. Switching projects discards stale worker responses.

The editor reads the tracked file from HEAD, normalizes CRLF and computes margin blocks against the buffer after a short delay. Automatic gutter computation stops at two million characters. File history is limited to 40 commits. Attribution uses the working tree on disk.

Each [terminal tab](../crates/desktop/src/terminals.rs) owns a `portable-pty` process, a `vt100` screen and 1,500 scrollback rows. The initial 110 columns and 10 rows adjust to the visible panel. The window polls background tabs even when minimized. Finished sessions retain their last screen. Closing a tab drops its process and output. On Windows the launcher passes a conventional drive path to CMD when the canonical path has a safe equivalent. ConPTY cursor requests can span reads. Each response is written as a single report. The [style decoder](../crates/services/src/terminal/style.rs) preserves cell columns, indexed and RGB color, inverse video and underline. The renderer measures its own terminal font, prefers supported Nerd Font families and uses simplified separators if glyphs are missing. PowerShell, CMD and WSL require the corresponding executables. Windows prefers `pwsh.exe` and falls back to `powershell.exe`. Other hosts default to `/bin/sh`. Interactive PowerShell loads the user's profile. Running a `.ps1` file uses `-NoProfile`. A missing Oh My Posh configuration file must be repaired in the shell profile.

### Running the active file

The [runner](../crates/services/src/terminal/runner.rs) checks the actual path and resolves an executable on PATH. [Availability](../crates/desktop/src/run.rs) checks run off the UI thread on activation, save and F5. Switching tabs drops the old receiver. Pending, missing, unsupported and dirty files cannot start a process through the toolbar, command palette or Ctrl+F5. Undoing all edits restores eligibility. Launch rechecks the file and runtime and passes arguments directly.

| Files | Command |
| --- | --- |
| `.py` | Python on Windows or Python 3 on other hosts |
| `.js`, `.mjs`, `.cjs`, `.ts` | Node. TypeScript needs a compatible runtime. Declaration files are excluded. |
| `.go` | `go run` for a file in package main. The check looks for the package declaration in the first 64 KiB. Test files are excluded. |
| `.php`, `.sh`, `.ps1` | PHP, Bash or PowerShell with `-NoProfile -File` |
| `.rs` | `cargo run` in the enclosing Cargo project |

Preflight does not compile or evaluate the source. The runtime reports missing entry points, incompatible versions and build errors in the terminal. Error links recognize common `path:line` and Python traceback forms. Navigation is restricted to files within the workspace.

## Verification and distribution

Run the checks in the [README](../README.md#development-status). The default suite covers shortcut dispatch, Unicode navigation, diff alignment, persistence, ignored files, conflicting edits, conversion, Markdown, protocol framing and [lazy directory expansion and session labels](../crates/editor/tests/explorer.rs), and [parallel PTY processes](../crates/services/tests/terminal.rs). The [Git integration test](../crates/services/tests/git.rs) uses a temporary bare remote and two checkouts for clone, fetch, push, pull, branching, staging, commits, history, stash, merge conflicts, abort, revert and cherry-pick. The [optional server tests](../crates/services/tests/server.rs) resolve definitions for seven languages in temporary projects. The Go rename test applies and undoes changes across two files. Running all optional tests requires the servers above and their runtimes on PATH. Use the second command to run only the Go cases.

```sh
cargo test --locked -p slate-services --test server -- --ignored
cargo test --locked -p slate-services --test server -- --ignored go_
cargo test --locked -p mindslate go_member_completions -- --ignored
# Windows with an existing PowerShell 7 profile using Oh My Posh
cargo test --locked -p slate-services --test terminal -- --ignored
# Optional live GitHub checks require SSH public-key rejection and HTTPS access.
# The second check needs push permission. It uses --dry-run in a temporary clone.
cargo test --locked -p slate-services --test git github_https_recovery -- --ignored
cargo test --locked -p slate-services --lib github_push_dry_run -- --ignored
actionlint .github/workflows/desktop.yml
```

The [workflow](../.github/workflows/desktop.yml) checks each native host, runs release tests, builds a locked executable and calls `--version` before packaging. The [packager](../packaging/package.sh) creates Windows ZIP archives, Linux tarballs and macOS app ZIP archives. The [build script](../crates/desktop/build.rs) renders the [SVG](../crates/desktop/assets/mindslate.svg) into Windows and macOS icons. A separate job downloads all six outputs, verifies the expected executables and macOS icons, and checks SHA-256 sums. Extract the checksum artifact beside the six archives and run `sha256sum --check SHA256SUMS` to repeat the check.

Only pushes of tags matching `v*` enable the release job. It rechecks the downloaded artifacts and attaches them and the manifest to a GitHub Release. Regular builds do not exercise publication. The CLI smoke test exits before opening a window. Use the [manual tour](../examples/README.md) to test GUI behavior separately.
