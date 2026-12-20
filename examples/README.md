# MindSlate screenshot tour

These Windows captures use the native editor and [sample workspace](workspace). The files are small enough to inspect by hand. Open a copy of the folder if you want to try batch writes. Git examples require a checkout with a committed version of the file.

```sh
cargo run --locked -p mindslate -- examples/workspace examples/workspace/Notebook.md examples/workspace/staging.json examples/workspace/production.json examples/workspace/main.go
```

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

Install Go and `gopls`. In `main.go` enable the server in the Code menu, wait for it to become ready and press **Shift+F12** on `pending`. The two rows point to the declaration and call.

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
