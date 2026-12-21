//! The palette, menus and shortcuts share one command registry.
use warpui::keymap::Keystroke;

macro_rules! commands {
    ($($id:ident, $group:literal, $title:literal, $keys:literal;)+)=>{
        #[derive(Debug,Clone,Copy,PartialEq,Eq)]
        pub enum Cmd{$($id,)+}
        impl Cmd{
            pub const ALL:&'static [Cmd]=&[$(Cmd::$id,)+];
            pub fn info(self)->(&'static str,&'static str,&'static str){match self{$(Self::$id=>($group,$title,$keys),)+}}
        }
    }
}
commands! {
    New,"File","New file","Ctrl+N";
    Open,"File","Open file","Ctrl+O";
    Folder,"File","Open folder","Ctrl+Shift+O";
    CloseFolder,"File","Close folder","";
    TabName,"File","Rename tab","";
    Save,"File","Save","Ctrl+S";
    SaveAs,"File","Save as","Ctrl+Shift+S";
    SaveAll,"File","Save all","Ctrl+Alt+S";
    Reload,"File","Reload from disk","";
    Close,"File","Close tab","Ctrl+W";
    NextTab,"File","Next tab","Ctrl+Tab";
    PreviousTab,"File","Previous tab","Ctrl+Shift+Tab";
    Undo,"Edit","Undo","Ctrl+Z";
    Redo,"Edit","Redo","Ctrl+Y";
    Copy,"Edit","Copy","Ctrl+C";
    Cut,"Edit","Cut","Ctrl+X";
    Paste,"Edit","Paste","Ctrl+V";
    All,"Edit","Select all","Ctrl+A";
    Duplicate,"Edit","Duplicate line","Ctrl+D";
    DeleteLine,"Edit","Delete line","Ctrl+L";
    Sort,"Edit","Sort lines","";
    Unique,"Edit","Remove duplicate lines","";
    Trim,"Edit","Trim trailing whitespace","";
    Upper,"Edit","Uppercase","Ctrl+Shift+U";
    Lower,"Edit","Lowercase","Ctrl+U";
    Comment,"Edit","Toggle line comment","Ctrl+/";
    Record,"Edit","Start or stop recording macro","Ctrl+Shift+R";
    Play,"Edit","Play macro","Ctrl+Shift+M";
    Palette,"Search","Command palette","Ctrl+Shift+P";
    Files,"Search","Quick open file","Ctrl+P";
    Symbols,"Search","Workspace symbols","Ctrl+T";
    Find,"Search","Find in document","Ctrl+F";
    Next,"Search","Find next","F3";
    Prev,"Search","Find previous","Shift+F3";
    Replace,"Search","Replace in document","Ctrl+H";
    Project,"Search","Find in files","Ctrl+Shift+F";
    Batch,"Search","Preview replacement in files","Ctrl+Shift+H";
    UndoBatch,"Search","Undo last batch","";
    Patterns,"Search","Saved regular expressions","";
    Goto,"Search","Go to line","Ctrl+G";
    Mark,"Search","Toggle bookmark","Ctrl+F2";
    Bookmark,"Search","Next bookmark","F2";
    ColorTheme,"View","Editor color theme","Ctrl+Alt+T";
    Theme,"View","Switch light / dark theme","Ctrl+Shift+L";
    Sidebar,"View","Toggle project sidebar","Ctrl+B";
    Settings,"View","Open settings","Ctrl+,";
    Refresh,"View","Rebuild workspace index","F5";
    ResetPanels,"View","Reset panel sizes","";
    Bigger,"View","Zoom in","Ctrl+=";
    Smaller,"View","Zoom out","Ctrl+-";
    ResetZoom,"View","Reset zoom","Ctrl+0";
    Compare,"View","Compare with previous tab","Alt+D";
    Clipboard,"View","Compare with clipboard","";
    Semantic,"View","Semantic JSON / XML comparison","";
    Eol,"View","Switch LF / CRLF","";
    Encoding,"View","Change text encoding","";
    Format,"Data","Format JSON / XML / SQL / YAML / CSV","Ctrl+Shift+I";
    PrettyJson,"Data","Format JSON","";
    Minify,"Data","Minify document","";
    Validate,"Data","Validate syntax","";
    Tree,"Data","JSON / XML tree","";
    Table,"Data","Edit CSV table","";
    Yaml,"Data","Convert JSON to YAML","";
    Csv,"Data","Convert JSON to CSV","";
    Extract,"Data","Extract JSON path","";
    Markdown,"Notes","Markdown preview","Ctrl+Shift+V";
    Headings,"Notes","Heading index","";
    Backlinks,"Notes","Backlinks","";
    Follow,"Notes","Follow wiki link","Ctrl+Enter";
    Task,"Notes","Toggle task checkbox","";
    Daily,"Notes","Open daily note","";
    Template,"Notes","Insert note template","";
    GitOpen,"Git","Source Control","Ctrl+Shift+G";
    GitClone,"Git","Clone repository","";
    GitInit,"Git","Initialize repository","";
    GitBranches,"Git","Branches","";
    GitCreate,"Git","New branch","";
    GitRename,"Git","Rename current branch","";
    GitMerge,"Git","Merge branch…","";
    GitHistory,"Git","Repository history","";
    GitFetch,"Git","Fetch all","";
    GitPull,"Git","Pull","";
    GitPush,"Git","Push","";
    GitOrigin,"Git","Add origin remote","";
    GitStage,"Git","Stage all changes","";
    GitUnstage,"Git","Unstage all","";
    GitCommit,"Git","Commit staged changes","";
    GitStashes,"Git","Stashes","";
    GitStash,"Git","Stash changes","";
    GitAbort,"Git","Abort merge","";
    GitDiff,"Git","Compare with HEAD","";
    Revert,"Git","Revert current change","";
    Blame,"Git","Blame current line","";
    History,"Git","File history","";
    ServerSetup,"Code","Language servers","";
    Lsp,"Code","Toggle current language server","";
    AutoLsp,"Code","Pause automatic language servers","";
    RetryServer,"Code","Restart language server","";
    Diagnostics,"Code","Show diagnostics","";
    Definition,"Code","Go to definition","F12";
    References,"Code","Find references","Shift+F12";
    Rename,"Code","Rename symbol","Ctrl+Shift+F2";
    AutoComplete,"Code","Toggle automatic suggestions","";
    Complete,"Code","Completion suggestions","Ctrl+Space";
    Signature,"Code","Parameter hints","Ctrl+Shift+Space";
    Shell,"Run","Toggle terminal","Ctrl+`";
    NewTerminal,"Run","New terminal","Ctrl+Shift+`";
    NextTerminal,"Run","Next terminal","";
    PreviousTerminal,"Run","Previous terminal","";
    PowerShell,"Run","New PowerShell terminal","";
    CommandPrompt,"Run","New CMD terminal","";
    Wsl,"Run","New WSL terminal","";
    RunFile,"Run","Run current file","Ctrl+F5";
}
pub fn shortcut(k: &Keystroke) -> Option<Cmd> {
    let key = match k.key.as_str() {
        " " => "Space",
        "+" => "=",
        "_" => "-",
        s => s,
    };
    if k.ctrl && matches!(k.key.as_str(), "+" | "=") {
        return Some(Cmd::Bigger);
    }
    Cmd::ALL.iter().copied().find(|cmd| {
        let binding = cmd.info().2;
        !binding.is_empty()
            && binding.contains("Ctrl+") == (k.ctrl || k.cmd)
            && binding.contains("Alt+") == k.alt
            && binding.contains("Shift+") == k.shift
            && binding
                .rsplit('+')
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case(key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_displayed_shortcut_routes_to_its_own_command() {
        for &cmd in Cmd::ALL {
            let (group, title, keys) = cmd.info();
            assert!(!title.is_empty() && !group.is_empty());
            if keys.is_empty() {
                continue;
            }
            let k = Keystroke {
                key: keys.rsplit('+').next().unwrap().to_ascii_lowercase(),
                ctrl: keys.contains("Ctrl+"),
                alt: keys.contains("Alt+"),
                shift: keys.contains("Shift+"),
                cmd: false,
                meta: false,
            };
            assert_eq!(shortcut(&k), Some(cmd), "{keys}");
            if k.ctrl {
                let mac = Keystroke {
                    cmd: true,
                    ctrl: false,
                    ..k
                };
                assert_eq!(shortcut(&mac), Some(cmd), "{keys} on macOS");
            }
        }
        assert_eq!(Cmd::Files.info().2, "Ctrl+P");
        assert_eq!(Cmd::Palette.info().2, "Ctrl+Shift+P");
    }
}
