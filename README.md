<img src="crates/desktop/assets/mindslate.svg" alt="MindSlate document and command prompt icon" width="68" align="left">

# MindSlate

A desktop editor for code, configuration files and local notes. MindSlate uses Rust and [WarpUI](https://github.com/warpdotdev/warp/tree/6d363ca25408de4fd165809ec2acb0e23fea8960/crates/warpui). Open a file on its own or work across a directory. The project index, editor, data tools and notes work offline.

[![Desktop builds](https://github.com/stescobedo92/MindSlate/actions/workflows/desktop.yml/badge.svg?branch=master)](https://github.com/stescobedo92/MindSlate/actions/workflows/desktop.yml) · [Screenshot tour](examples/README.md) · [Feature analysis](docs/notepad-analysis.md) · [Architecture](docs/architecture.md)

![MindSlate showing a Go file with project navigation and four open tabs](examples/screenshots/editor-dark.png)

## Try the editor

Download the artifact for your platform from a successful [Desktop run](https://github.com/stescobedo92/MindSlate/actions/workflows/desktop.yml). Extract the outer Actions archive, then unpack the platform archive. Launch `MindSlate.exe` on Windows, `mindslate` on Linux or `MindSlate.app` on macOS. The Windows builds are unsigned. The macOS bundles have an ad hoc signature and have not been notarized.

For a source build, install [rustup](https://rustup.rs/), Git and the native build tools described in the [build guide](docs/architecture.md#build-environment). Cargo reads the pinned toolchain and lockfile automatically.

```sh
git clone https://github.com/stescobedo92/MindSlate.git
cd MindSlate
cargo run --locked -p mindslate -- examples/workspace examples/workspace/Notebook.md
```

Press **Ctrl+Shift+V** to preview the notebook. Click a task in the preview to update its checkbox. With the cursor on a line containing `[[Roadmap]]`, press **Ctrl+Enter** to open that note. **Ctrl+Shift+L** switches between light and dark themes.

![The editable notebook beside its synchronized light theme preview](examples/screenshots/markdown-light.png)

## Keyboard guide

Press **Ctrl+Shift+P** and type part of a command name. Try `sort lines`, `remove duplicate lines`, `format JSON` or `open settings`. Arrow keys move through the results, Enter confirms and Esc cancels. Command also works for Ctrl bindings on macOS.

| Action | Shortcut |
| --- | --- |
| Open files or a folder | Ctrl+O or Ctrl+Shift+O |
| Save, save as or save all | Ctrl+S, Ctrl+Shift+S or Ctrl+Alt+S |
| Find a file or a workspace symbol | Ctrl+P or Ctrl+T |
| Find, next match or previous match | Ctrl+F, F3 or Shift+F3 |
| Replace all matches in the current buffer | Ctrl+H |
| Search a folder or review replacements | Ctrl+Shift+F or Ctrl+Shift+H |
| Jump to a line or toggle a bookmark | Ctrl+G or Ctrl+F2 |
| Record or replay an editing macro | Ctrl+Shift+R or Ctrl+Shift+M |
| Compare with the tab to the left | Alt+D |
| Format the current data file | Ctrl+Shift+I |
| Toggle the sidebar or refresh the index | Ctrl+B or F5 |
| Complete a word or request parameter hints | Ctrl+Space or Ctrl+Shift+Space |
| Go to definition, find references or rename | F12, Shift+F12 or Ctrl+Shift+F2 |
| Open the terminal or run a saved file | Ctrl+backtick or Ctrl+F5 |

The [command registry](crates/desktop/src/commands.rs) lists every menu action and key binding.

## Review changes before writing

1. Open `staging.json` followed by `production.json` from the sample folder. Press **Alt+D**. Use the arrows to visit changes. Copying a block changes a buffer. Save the destination tab to write the change.
2. Press **Esc** and then **Ctrl+Shift+H**. Enable **Regex**, enter `30|120`, press **Tab** and enter `5`. Choose **Review edits**.
3. Browse the proposed files and use **Exclude** to skip individual files. **Apply selected** requests confirmation before changing files on disk. Close the review to leave them alone.
4. **Search → Undo last batch** can restore the last applied batch in the same workspace session. A conflicting disk change or unsaved target stops the operation. Keep backups for important edits. A process or disk failure can interrupt a multi-file write.

![Review of an interval change with two files in the replacement plan](examples/screenshots/batch-review.png)

## Optional tools

- **Data** includes JSON and XML trees, an editable CSV table, syntax checks and formatting for JSON, XML, YAML, CSV and SQL. Extract `$.editor.theme` or `/editor/theme` from the sample JSON. Conversions to YAML and CSV open a new buffer. Check the [format limitations](docs/architecture.md#structured-files) before saving.
- **Git** uses Git on the system path to show changes relative to HEAD, line attribution and recent file history. Reverting a block edits the buffer.
- **Code** offers nearby words without a server. To use semantic tools, install the appropriate [language server](docs/architecture.md#language-servers), open a saved file inside the folder and choose **Toggle LSP for this language**. The choice is stored locally for this project and extension.
- **Run** starts a terminal or launches a saved script with its installed runtime. Only run programs or enable language servers in projects you trust. These processes run with your account's access.

## Development status

MindSlate is an early implementation of a Notepad++-style workflow. The [coverage review](docs/notepad-analysis.md) identifies missing features including rectangular editing, code folding, legacy encodings and plugin compatibility. Save work before closing. Sessions restore saved files and cursors, and unsaved text has no crash recovery yet.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --locked --release -p mindslate
```

The [desktop workflow](.github/workflows/desktop.yml) builds and tests x64 and ARM64 Windows and Linux packages, plus Intel and Apple silicon macOS bundles. Each run checks the combined archives and produces `SHA256SUMS`. Pushing a `v*` tag enables GitHub Release publication.
