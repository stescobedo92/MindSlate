<img src="crates/desktop/assets/mindslate.svg" alt="MindSlate document and command prompt icon" width="68" align="left">

# MindSlate

A desktop editor for code, configuration files and local notes. MindSlate uses Rust and [WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui). Open a file on its own or work across a directory. The project index, editor, data tools and notes work offline.

[![Desktop builds](https://github.com/stescobedo92/MindSlate/actions/workflows/desktop.yml/badge.svg?branch=master)](https://github.com/stescobedo92/MindSlate/actions/workflows/desktop.yml) · [Screenshot tour](examples/README.md) · [Feature analysis](docs/notepad-analysis.md) · [Architecture](docs/architecture.md)

![C# editing with the project tree, Git branch and language server status](examples/screenshots/language-servers.png)

## Try the editor

Download the artifact for your platform from a successful [Desktop run](https://github.com/stescobedo92/MindSlate/actions/workflows/desktop.yml). Extract the outer Actions archive, then unpack the platform archive. Launch `MindSlate.exe` on Windows, `mindslate` on Linux or `MindSlate.app` on macOS. The Windows builds are unsigned. The macOS bundles have an ad hoc signature and have not been notarized.

For a source build, install [rustup](https://rustup.rs/), Git and the native build tools described in the [build guide](docs/architecture.md#build-environment). Cargo reads the pinned toolchain and lockfile automatically.

```sh
git clone https://github.com/stescobedo92/MindSlate.git
cd MindSlate
cargo run --locked -p mindslate -- examples/workspace examples/workspace/Notebook.md
```

Press **Ctrl+Shift+V** to preview the notebook. Click a task in the preview to update its checkbox. With the cursor on a line containing `[[Roadmap]]`, press **Ctrl+Enter** to open that note. **Ctrl+Shift+L** switches between light and dark variants. Use **View → Editor color theme** (**Ctrl+Alt+T**) to choose a MindSlate, Darcula, VS Code or Visual Studio style for this workspace.

![The editable notebook beside its synchronized light theme preview](examples/screenshots/markdown-light.png)

## Working with tabs and panels

- Double-click a document tab or use **File → Rename tab**. Enter sets the label. Clear it and press Enter to restore the file name. The label belongs to your project session. Saving still uses the original path.
- Expand **services → api** in the explorer and open [routes.json](examples/workspace/services/api/routes.json). Right-click in the editor and choose **Format JSON**. Undo restores the compact text. Save explicitly to change the file.
- Drag the divider beside the explorer, preview, comparison or terminal. The panes keep their proportions as the window changes. Double-click a divider to reset it, or use **View → Reset panel sizes** for all four.
- **File → Close folder** stops indexing, clears the project tools and keeps open tabs, unsaved edits and terminal sessions available. Opening another project restores its own session.
- **Save as** refreshes the project tree and index after creating a file in the open folder. Existing ignore rules still apply.
- **Data → JSON / XML tree** follows the current buffer while you edit. Incomplete input shows a parser error until the next valid edit. Saving keeps the tree open.

## Keyboard guide

Press **Ctrl+Shift+P** and type part of a command name. Try `sort lines`, `remove duplicate lines`, `format JSON` or `open settings`. Arrow keys move through the results, Enter confirms and Esc cancels. Command also works for Ctrl bindings on macOS.

| Action | Shortcut |
| --- | --- |
| Open files or a folder | Ctrl+O or Ctrl+Shift+O |
| Save, save as or save all | Ctrl+S, Ctrl+Shift+S or Ctrl+Alt+S |
| Find a file or a workspace symbol | Ctrl+P or Ctrl+T |
| Find, next match or previous match | Ctrl+F, F3 or Shift+F3 |
| Open Replace, replace the current match or replace all | Ctrl+H, Enter in the replacement field or Ctrl+Alt+Enter |
| Open Source Control | Ctrl+Shift+G |
| Zoom the editor and comparison | Ctrl+mouse wheel up or down, Ctrl+= or Ctrl+- |
| Reset zoom to 100% | Ctrl+0 or click the zoom percentage |
| Search a folder or review replacements | Ctrl+Shift+F or Ctrl+Shift+H |
| Jump to a line or toggle a bookmark | Ctrl+G or Ctrl+F2 |
| Record or replay an editing macro | Ctrl+Shift+R or Ctrl+Shift+M |
| Compare with the tab to the left | Alt+D |
| Format the current data file | Ctrl+Shift+I |
| Toggle the sidebar or refresh the index | Ctrl+B or F5 |
| Choose an editor color theme | Ctrl+Alt+T |
| Complete a word or request parameter hints | Ctrl+Space or Ctrl+Shift+Space |
| Go to definition, find references or rename | F12, Shift+F12 or Ctrl+Shift+F2 |
| Show or hide terminals, create a terminal, run a saved file | Ctrl+backtick, Ctrl+Shift+backtick, Ctrl+F5 |

Hold **Ctrl** and scroll up to enlarge the editor text or down to shrink it. The status bar shows the current percentage. Press **Ctrl+0** to reset it. The [zoom examples](examples/README.md#mouse-wheel-zoom) show how the same project looks at two sizes. MindSlate remembers the size for each project.

The [command registry](crates/desktop/src/commands.rs) lists every menu action and key binding.

Click **Find** or **Replace** to switch modes in one click. Both modes keep the query, replacement, current match and search options. **Enter** in the first field advances to the next match. **Shift+Enter** goes back. **Tab** switches fields. The counter wraps at both ends. **Ctrl+Z** undoes a replacement, including a complete Replace all operation. These commands only edit the buffer.

## Review changes before writing

1. Open `staging.json` followed by `production.json` from the sample folder. Press **Alt+D**. Use the arrows to visit changes. Copying a block changes a buffer. Save the destination tab to write the change.
2. Press **Esc** and then **Ctrl+Shift+H**. Enable **Regex**, enter `30|120`, press **Tab** and enter `5`. Choose **Review edits**.
3. Browse the proposed files and use **Exclude** to skip individual files. **Apply selected** requests confirmation before changing files on disk. Close the review to leave them alone.
4. **Search → Undo last batch** can restore the last applied batch in the same workspace session. A conflicting disk change or unsaved target stops the operation. Keep backups for important edits. A process or disk failure can interrupt a multi-file write.

![Review of an interval change with two files in the replacement plan](examples/screenshots/batch-review.png)

## Optional tools

- **Data** includes JSON and XML trees, an editable CSV table, syntax checks and formatting for JSON, XML, YAML, CSV and SQL. Extract `$.editor.theme` or `/editor/theme` from the sample JSON. Conversions to YAML and CSV open a new buffer. Check the [format limitations](docs/architecture.md#structured-files) before saving.
- **Git** opens from the branch indicator in the status bar, **Git → Source Control** or **Ctrl+Shift+G**. Clone or initialize a repository, add an origin, fetch, pull, push, stage, unstage and commit. Use **Branches** to switch, create, rename, merge or delete a merged local branch. **History** shows patches, cherry-pick and revert. **Stashes** supports preview, apply and drop. Pull only fast-forwards. Inspect divergent histories before choosing a merge. Git must be available on PATH. Hover over an icon for its action. The top row contains Clone and, for repositories with a remote, Fetch, Pull and Push. The four icons below open Changes, Branches, History and Stashes.
- **Code → Language servers** and the LSP status button open the [server list](docs/architecture.md#language-servers). Installed servers start automatically for recognized files and projects. Disable an individual language, pause startup for the project or refresh the list after installing a tool. Source files, solutions and project files have distinct icons even when a server is missing. Type two letters or a member access such as `catalog.` to see suggestions by the caret. Use ↑/↓ to select, Tab or Enter to accept and Esc to dismiss. **Code → Disable automatic suggestions** keeps **Ctrl+Space** available. Local words and keywords work without a server. [Try the C# example](examples/README.md#completion-at-the-caret).
- **Run** is enabled for saved, supported files with an available runtime. Hover over a disabled button to see why. Solutions such as `.slnx` use XML highlighting and stay inactive. [See supported runners](docs/architecture.md#running-the-active-file). Each shell or script gets its own terminal tab. Minimize keeps sessions running. Closing a tab ends the session. Windows prefers PowerShell 7 and loads the interactive profile. For Oh My Posh, configure that profile with an existing theme and install a supported Nerd Font such as FiraCode Nerd Font Mono. [Try the sample prompt](examples/ReadingList/Preview.ps1).

**Changes** lists unsaved edits alongside staged, unstaged and untracked files. The branch counter and panel count each path once, including edits in other tabs. Click a file name to open its tab and compare both versions side by side. The disk icon saves just that document. Saving leaves staging up to you. Changes made by other tools appear automatically while the list is open. See the [live Git examples](examples/README.md#live-git-changes).

**Review a Git change** by selecting its row. The comparison shows the index on the left and the working file or unsaved buffer on the right. For a staged file, the comparison button shows **HEAD → Index**. Use Up and Down to navigate changes, Left and Right to scroll both columns, and **Open file** to edit at the selected change. **Esc** returns to Changes. See the [C++ walkthrough](examples/README.md#compare-from-changes).

C++ source files and headers have distinct colors in the explorer, tabs, language list and Source Control. Their icons work even when the optional `clangd` server is unavailable.

If GitHub refuses an SSH public key, MindSlate can retry the same operation once over HTTPS through Git's configured credential helper. The original SSH URL stays in place. Private repositories require an account with access. See [Git recovery and icons](examples/README.md#source-control-icons) for the panel and [transport rules](docs/architecture.md#git-and-processes) for the limits.

Only run scripts and language servers in trusted projects. For untrusted input, set the environment variable `MINDSLATE_DISABLE_LSP=1` before launching the editor. This disables automatic server startup for that process.

## Development status

MindSlate is an early implementation of a Notepad++-style workflow. The [coverage review](docs/notepad-analysis.md) identifies missing features including rectangular editing, code folding, legacy encodings and plugin compatibility. Save work before closing. Sessions restore saved files and cursors, and unsaved text has no crash recovery yet.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --locked --release -p mindslate
```

The [desktop workflow](.github/workflows/desktop.yml) builds and tests x64 and ARM64 Windows and Linux packages, plus Intel and Apple silicon macOS bundles. Each run checks the combined archives and produces `SHA256SUMS`. Pushing a `v*` tag enables GitHub Release publication.
