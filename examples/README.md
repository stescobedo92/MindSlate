# MindSlate screenshot tour

These Windows captures use the native editor and [sample workspace](workspace). The files are small enough to inspect by hand. Open a copy of the folder if you want to try batch writes. Git examples require a checkout with a committed version of the file.

```sh
cargo run --locked -p mindslate -- examples/workspace examples/workspace/Notebook.md examples/workspace/staging.json examples/workspace/production.json examples/workspace/main.go
```

## Quick test regressions

### Switch search modes

Open a file containing two `<item>…</item>` elements. Find `item`, then click **Replace** once. Click **Find** once to return to the single field. The query and match counter stay in place.

![Replace with the first of four matches selected](screenshots/switch-to-replace.png)

![Find after a single click with the same selected match](screenshots/switch-to-find.png)

### Rust startup

Open this repository and `crates/desktop/src/app.rs`. In this Windows test, the pinned toolchain lacked its analyzer and the installed stable toolchain supplied one. **Code → Language servers** shows the selected server. A working project analyzer takes priority.

![Rust ready with the analyzer from stable](screenshots/rust-server-stable.png)

### New files in the explorer

Start with an empty directory. Save four new tabs as `Destino.md`, `Origen.md`, `invalid.json` and `prueba.xml`. The tree and file count update after each save without a manual refresh.

![Four files in the explorer after the fourth save](screenshots/save-as-explorer.png)

### Edit an XML tree

Open **Data → JSON / XML tree**, select all and enter `<inventory><new>Delta</new></inventory>`. The unsaved buffer drives the tree. Save the file and check that the inspector stays open. Temporarily remove the closing tag to see a parser error. Undo restores the tree.

![The tree shows the new element before save](screenshots/tree-live.png)

![The same element remains visible after save](screenshots/tree-saved.png)

![An incomplete document replaces stale rows with a parser error](screenshots/tree-incomplete.png)

## MindSlate 0.1.7

### C++ file icons

Open the [Gauge sample](Gauge) and select [main.cpp](Gauge/main.cpp) and [gauge.hpp](Gauge/gauge.hpp). The C++ source icon is blue and the header uses the theme accent. The CMake file has a project icon. The C++ language server is optional.

![C++ icons in the explorer and tabs without clangd installed](screenshots/cpp-icons.png)

### Compare from Changes

Use a separate copy of [Gauge](Gauge) in a temporary Git repository. Commit the four sample files. In [gauge.cpp](Gauge/gauge.cpp), change `< 15` to `< 18` and stage the file. Then replace `< 18` with `<= 20` and `== 100` with `>= 95`. Save the file and leave both edits unstaged.

Press **Ctrl+Shift+G** and click **gauge.cpp**. The index contains 18 and the working file contains 20. Up and Down select a block. Left and Right move both columns horizontally. **Open file** goes to the selected change in the editable tab.

![Two unstaged changes in gauge.cpp beside Source Control](screenshots/cpp-compare.png)

The two-column icon on the **MM** row selects the staged comparison. Only the threshold change from 15 to 18 appears.

![HEAD and the index differ in one staged block](screenshots/cpp-staged.png)

Add a new `display.hpp` file in the same copy and select it from Changes. The left side is empty.

![New C++ header with every line marked as an addition](screenshots/cpp-new.png)

In [main.cpp](Gauge/main.cpp), insert a blank line after the first include. Click its **Unsaved** row to review the edit without writing it. Press **Esc** to return to the editor.

![Light theme showing a change that only exists in the open tab](screenshots/cpp-unsaved.png)

### Zoom in a comparison

Hold **Ctrl** and scroll up three steps from the default size. Both columns grow and the status bar reads 120%. Scroll down to reduce the size or click the percentage to return to 100%. **Ctrl+0** also resets the size.

![Zoom at 120 percent in the light comparison view](screenshots/cpp-compare-zoom.png)

## MindSlate 0.1.6

### Live Git changes

These captures use a copy of [ReadingList](ReadingList) in a temporary Git repository. Open **Source Control** with **Ctrl+Shift+G**. Insert a line in [ReadingList.csproj](ReadingList/ReadingList.csproj). The branch counter and Changes both show one file while `git status --short` still has no output. Undo removes the row.

![One unsaved project file and a matching branch count](screenshots/git-unsaved.png)

Redo the edit and click the disk icon on that row. The **M** comes from Git. The plus icon stages the file when you are ready.

![Saved project file with Git diff and stage actions](screenshots/git-saved.png)

Stage the project file, change [Book.cs](ReadingList/Book.cs) in a separate editor and edit both [Catalog.cs](ReadingList/Catalog.cs) and the project file in MindSlate. The panel stays open across tab switches. The project file has a staged change and an unsaved edit. It occupies one row.

![Two unsaved buffers and one externally changed file in a three-file list](screenshots/git-multi.png)

Click **Catalog.cs** in Changes, press Esc to leave the comparison, switch to the light theme and save that row. The new edit in **ReadingList.csproj** remains unsaved.

![Light theme after saving Catalog.cs with the project file still unsaved](screenshots/git-row-saved.png)

### Mouse wheel zoom

Hold **Ctrl** and roll the wheel over the editor. Starting from the default size of 15, four steps up give 19 and two steps down from the default give 13. The toolbar and explorer keep their original sizes. Scroll without Ctrl to move through the text.

![Project file at size 19 after four upward wheel steps](screenshots/zoom-up.png)

![Project file at size 13 after two downward wheel steps](screenshots/zoom-down.png)

## MindSlate 0.1.5

### Run availability

Open [ReadingList.slnx](ReadingList/ReadingList.slnx) in the sample folder. The editor highlights the XML tags, attributes and values. Hover over **Run** for an explanation of the disabled control. A C# workspace server can be ready while the solution itself remains a non-runnable document.

![A solution in VS Code Dark+ with the disabled Run tooltip](screenshots/run-disabled.png)

With Go installed, open [main.go](workspace/main.go). Edit the file to disable **Run**. Undo the edit or save the file, then click **Run** to list the pending tasks in a new terminal.

![The Go sample after execution in Visual Studio Light](screenshots/run-enabled.png)

### Color presets

Choose **View → Editor color theme** or press **Ctrl+Alt+T**. Search for a name, inspect the token samples and press Enter. **Ctrl+Shift+L** switches variants within the selected family. Reopen the folder to restore the selection.

![Color preset picker with syntax samples](screenshots/editor-themes.png)

![The C# sample in Darcula](screenshots/editor-darcula.png)

### Completion at the caret

Open [Program.cs](ReadingList/Program.cs) in the ReadingList folder with the C# server running. Type `catalog.` on the blank line above the loop. Choose **Add** with Tab, then undo once. The cursor returns to the end of `catalog.`. The unfinished statement may briefly produce diagnostics.

![Member suggestions from the C# server at the caret](screenshots/editor-complete.png)

Without a server, type `pri` in a C# document to suggest `private`. Use **Ctrl+Space** to request suggestions manually. Press Esc to dismiss them without closing a side panel.

## MindSlate 0.1.4

### Closing the editor

On Windows, open the command palette with **Ctrl+Shift+P** and click the **×** in the title bar. With all documents saved, the editor should exit in one click. In a maximized window, the top-right corner is part of the button. In a restored window, the outer edge is reserved for resizing.

![The Close button highlighted above the open command palette](screenshots/close-window.png)

To check the unsaved changes prompt, start a fresh session with a copy of the sample workspace. Open a terminal and edit a document. Click the window's **×** and choose **No** to keep working. Verify that the edit and terminal are still available. Save the document and press **Alt+F4**. The window and its terminal process should both exit. Closing an individual tab should keep the editor open.

## MindSlate 0.1.3

### Source Control icons

Open a working copy with **Ctrl+Shift+G**. The top row pairs the branch name with Clone, Fetch, Pull and Push. Hover over the cloud icon for **Fetch all**. The action names are also available in the Git menu and command palette.

![Source Control with the Fetch all tooltip](screenshots/git-toolbar.png)

The following Windows captures use a disposable copy of MindSlate with sample changes. The SSH endpoint rejected the key. Fetch retried over HTTPS and succeeded. The remote retained its SSH URL. An HTTPS sign-in may be required depending on your Git configuration and repository permissions.

![Successful GitHub fetch over HTTPS with staged, modified and untracked files](screenshots/git-https.png)

Choose the fork icon to open Branches. Hover over a row action to distinguish Switch, Merge and Delete. The red trash icon only deletes a merged local branch after confirmation.

![Light theme showing the current, local and remote branches](screenshots/git-branches-light.png)

Drag the inspector divider to the right. The synchronization and per-file actions move to separate rows to preserve the available width for file names.

![A narrow Source Control panel with separate rows for actions](screenshots/git-compact.png)

## MindSlate 0.1.2

The following Windows captures show the [ReadingList](ReadingList) sample in a disposable Git repository. The feature branches and local changes exist only in that demonstration checkout.

```sh
cargo run --locked -p mindslate -- examples/ReadingList examples/ReadingList/Program.cs examples/ReadingList/Preview.ps1 examples/ReadingList/Catalog.cs
```

### Recognize a C# project

Install `csharp-ls` and an appropriate .NET SDK. Open `Catalog.cs` and click the LSP label in the lower bar. The active language appears first. Compare the C# file icons with the project icon beside `ReadingList.csproj`. Use the refresh button to repeat discovery after installing a server.

![C# ready and installed and missing executables in the language server list](screenshots/language-servers.png)

### Navigate and replace matches

With the cursor at the beginning of `Catalog.cs`, press **Ctrl+H**. Find `book`, turn on **Match case**, press **Tab** and enter `item`. Press **F3** four times. The search bar shows match five of ten and stays above the code.

![Search bar showing the current match with Previous, Next, Replace and Replace all](screenshots/replace-navigation.png)

Choose **Previous** and then **Replace**. The editor changes one occurrence and selects the next. Choose **Replace all** to change the other nine. Press **Ctrl+Z** twice to restore the original sample before testing other features.

![One match replaced with nine remaining and an unsaved tab indicator](screenshots/replace-current.png)

### Inspect changes and branches

Click the branch name on the status bar or press **Ctrl+Shift+G**. The demonstration has a staged `Program.cs`, two edited files and an untracked note. Choose **Diff** to inspect a tracked file. Select **History** for commit patches or **Stashes** for saved work.

![Staging controls for the four local changes and a highlighted status bar branch](screenshots/git-changes.png)

Open **Branches** to inspect the checked out branch. Use **Switch** to change branches or **Merge** on the branch to bring into the current one. Merge requires confirmation.

![Branch actions on a local feature branch with other branches available for merge](screenshots/git-branches.png)

### Display a PowerShell prompt

The sample requires PowerShell 7, Oh My Posh, an installed Nerd Font and a .NET SDK capable of building the .NET 10 sample. Run [Preview.ps1](ReadingList/Preview.ps1) with **Ctrl+F5**. It renders the [local theme](ReadingList/Slate.omp.json) around a real build without modifying any shell profile. Open an interactive PowerShell tab to see your own profile.

![Oh My Posh colors, branch and folder glyphs around a successful build](screenshots/oh-my-posh.png)

## Changes in 0.1.1

The images below record previous versions. The current language list and document search controls are shown above.

### Browse a folder and format compact JSON

Expand **services → api** and open [routes.json](workspace/services/api/routes.json). The explorer reads each directory on demand. Click its arrow again to collapse it. F5 refreshes external changes.

![Data menu on the compact routes file](screenshots/data-menu.png)

Right-click inside the file and select **Format JSON**. A dot in the tab marks the unsaved edit. Use **Ctrl+Z** to undo it.

![JSON actions in the editor context menu](screenshots/json-context.png)
![Formatted JSON and confirmation in the editor](screenshots/formatted-json.png)

Choose **Data → JSON / XML tree**. Drag the explorer or inspector divider to make more room. Double-click either divider to restore its default. The same gestures work on the comparison divider and terminal border.

![Expanded subfolders and JSON outline after resizing the explorer](screenshots/explorer-and-tree.png)

### Rename tabs and close the project

Double-click a tab to select its current name. Try `runner` on `main.go`. The explorer and language mode still use the saved file name. Clear the label to restore it.

![Selected tab label ready to be replaced](screenshots/rename-dialog.png)
![The runner tab still points to main.go](screenshots/tab-alias.png)

**File → Close folder** removes the directory from the explorer. Tabs stay open. Use the **Open folder** button to select another project.

![File menu with close folder and rename tab](screenshots/file-menu.png)
![Four documents remain open after closing the folder](screenshots/closed-folder.png)

### Try Code with the server off

Place the cursor inside `pending` on line 15 of `main.go`. Use **Code → Find references**. The results show lines containing that word. **Code → Language servers** identifies the server for semantic requests.

![Local references with the Go server off](screenshots/local-references.png)
![Language services for a saved Go file](screenshots/language-settings.png)

### Keep several terminals open

On Windows choose **Run → New CMD terminal**. Run the saved Go example twice. Switch tabs, minimize the panel, then click **Terminal** to show the same sessions. Closing one tab leaves the other processes and output available.

![Two completed runs and a CMD session in the resized terminal](screenshots/terminal-tabs.png)

## Original workflow tour

The following 0.1.0 captures show the initial toolbar and project list. The commands remain available in the current menus.

## 1. Editing and commands

The active Go tab shows syntax colors and the line margin. Press **Ctrl+Shift+P** and type `j` to narrow the command list. Enter runs the selected command.

![Go in the dark theme](screenshots/editor-dark.png)
![Command palette with JSON actions](screenshots/command-palette.png)

## 2. Project navigation

Press **Ctrl+P** to search paths, **Ctrl+T** to jump to a declaration and **Ctrl+Shift+F** to search for `note`. Each project result includes a line number and an excerpt.

![Quick open with the project file list](screenshots/quick-open.png)
![Workspace symbols from source and Markdown files](screenshots/symbols.png)
![Project search with matching lines](screenshots/project-search.png)

## 3. Language server

Install Go and `gopls`. In `main.go` wait for the automatic server to become ready and press **Shift+F12** on `pending`. The two rows point to the declaration and call.

![Live Go reference results on lines 15 and 31](screenshots/go-references.png)

## 4. Compare and merge

Select `production.json` immediately to the right of `staging.json` and press **Alt+D**. Follow the four differences with the up and down arrows. Either copy button edits the indicated tab.

![Staging and production side by side](screenshots/compare.png)

## 5. Inspect structured data

Open **Data → JSON / XML tree** for `production.json`. In `milestones.csv` choose **Edit CSV table** and click a cell to edit its contents.

![An expanded JSON tree beside its source](screenshots/json-tree.png)
![CSV source and editable table](screenshots/csv-table.png)

## 6. Markdown and linked notes

In `Notebook.md` press **Ctrl+Shift+V** to open the synchronized preview and **Ctrl+Shift+L** for the light theme. The Notes menu contains the heading index, backlinks, daily note and template commands.

![Light theme with Markdown tasks and wiki links](screenshots/markdown-light.png)

## 7. Search and review

**Ctrl+F** shows the match count for the current tab. In **Ctrl+Shift+H** use the expression `30|120` and replacement `5` to review two files. The image shows the preview before confirmation.

![Find with regex and case controls](screenshots/find.png)
![Proposed interval replacement and file exclusion controls](screenshots/batch-review.png)

## 8. Git in the margin

Change `120` to `12` in `production.json`. The blue bar beside line 16 marks the change against HEAD. Choose **Git → Compare with HEAD** to inspect it. Undo the edit to keep the sample intact.

![Modified interval with a change marker in the gutter](screenshots/git-gutter.png)

## 9. Integrated terminal

With Go on the system path, select the saved `main.go` and press **Ctrl+F5**. The output lists two pending tasks. Esc returns keyboard focus to the editor.

![Output from the sample Go program in the integrated terminal](screenshots/terminal.png)
