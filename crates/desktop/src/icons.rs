//! SVG line icons for WarpUI's tinted mask renderer. No icon font is required.
macro_rules! icons {
    ($($id:ident = $path:literal;)+) => {
        $(pub const $id:&str=concat!(stringify!($id), ".svg");)+
        pub fn get(path:&str)->Option<&'static [u8]>{
            match path {
                $($id=>Some(concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path fill="none" stroke="white" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" d=""#,
                    $path, r#""/></svg>"#
                ).as_bytes()),)+
                _=>None
            }
        }
    }
}
icons! {
    CPP="M10 5H8a7 7 0 0 0 0 14h2M10 12h5m-2.5-2.5v5M17.5 12h5M20 9.5v5";
    C_LANG="M18 6a8 8 0 1 0 0 12";
    CSHARP="M11 6H8a6 6 0 1 0 0 12h3M16 6l-2 12M21 6l-2 12M13 10h10M12 14h10";
    PROJECT="M3 5h18v14H3zM3 9h18M7 9v10M13 12l-2 2 2 2M16 12l2 2-2 2";
    SOLUTION="M3 7l4-2 12 13 2-1V6l-3-1L6 18l-3-2V7M17 7v10";
    PYTHON="M5 10H3v7h5v-3h7V4H7v3h8M19 14h2V7h-5M9 15v5h8v-3H9";
    TYPESCRIPT="M2 6h10M7 6v13M22 7q-8-4-8 2c0 4 8 2 8 6q0 6-8 2";
    JAVASCRIPT="M9 6v9q0 7-7 2M22 7q-8-4-8 2c0 4 8 2 8 6q0 6-8 2";
    CLONE="M5 16H3V3h13v2M8 8h13v13H8zM14.5 11v7m-3-3 3 3 3-3";
    FETCH="M6 17H5a4 4 0 0 1-1-7.9A7 7 0 0 1 17.5 8a4.5 4.5 0 0 1 .5 9h-1M12 10v11m-4-4 4 4 4-4";
    PULL="M12 3v13m-5-5 5 5 5-5M4 17v4h16v-4";
    PUSH="M12 16V3M7 8l5-5 5 5M4 17v4h16v-4";
    REMOTE="M8 17H6a4 4 0 0 1-1-8 7 7 0 0 1 13-1 4.5 4.5 0 0 1 1 9M13 12v9m-4.5-4.5h9";
    CHANGES="M5 3h10l4 4v14H5zM14 3v5h5M8 10h4m-2-2v4m-2 4h7";
    HISTORY="M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v5l4 2";
    STASH="M3 4h18v5H3zM5 9v11h14V9m-9 4h4";
    STASH_ADD="M3 4h18v5H3zM5 9v11h6M19 9v2M17 13v8m-4-4h8";
    DIFF="M3 4h18v16H3zM12 4v16M5 12h5m-2.5-2.5v5M15 12h4";
    STAGE_ALL="M2 12h8m-4-4v8M14 12h8m-4-4v8";
    UNSTAGE_ALL="M2 12h8M14 12h8";
    COMMIT="M2 12h5m10 0h5M7 12a5 5 0 1 0 10 0 5 5 0 1 0-10 0";
    MERGE="M6 8v8M3 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M3 19a3 3 0 1 0 6 0 3 3 0 0 0-6 0M18 8c0 7-12 1-12 8M15 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0";
    FORK="M5 8v1c0 5 7 1 7 7M19 8v1c0 5-7 1-7 7M2 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M16 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M9 19a3 3 0 1 0 6 0 3 3 0 0 0-6 0";
    NEW_BRANCH="M6 8v8M6 16C6 10 17 16 17 10M3 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M3 19a3 3 0 1 0 6 0 3 3 0 0 0-6 0M17 2v6m-3-3h6";
    PENCIL="M4 16 16 4l4 4L8 20l-5 1zM13 7l4 4";
    TRASH="M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7";
    CHECK="m4 12 5 5L20 6";
    SWITCH="M3 12h16m-5-5 5 5-5 5M21 3v18";
    CHERRY_PICK="M8 12c0-5 6-6 7-10m0 0c-2 5 1 6 2 10M3 17a5 5 0 1 0 10 0 5 5 0 0 0-10 0M14 13a4 4 0 1 1 0 7M15 3q4-1 6 3-4 1-6-3Z";
    ABORT="M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M8.5 8.5l7 7m-7 0 7-7";
    BRANCH="M6 8v8M6 15C6 10 18 15 18 8M3 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M15 5a3 3 0 1 0 6 0 3 3 0 0 0-6 0M3 19a3 3 0 1 0 6 0 3 3 0 0 0-6 0";
    FILE="M5 3h9l5 5v13H5zM14 3v6h5M9 13h6M9 17h4";
    CODE="M7 6l-5 6 5 6M17 6l5 6-5 6M14 3l-4 18";
    RUST="M5 18V6h8a4 4 0 0 1 0 8H5m8 0 5 4M2 6h3M2 18h6M18 18h3";
    GO="M1 9h7M4 13h3M5 17h3M14 9a4 4 0 1 0 0 7v-4h-2M17 12a3 4 0 1 0 6 0 3 4 0 1 0-6 0";
    JSON="M9 3H7a2 2 0 0 0-2 2v4l-3 3 3 3v4a2 2 0 0 0 2 2h2M15 3h2a2 2 0 0 1 2 2v4l3 3-3 3v4a2 2 0 0 1-2 2h-2";
    MARKDOWN="M2 18V6l5 7 5-7v12M19 6v12M15 14l4 4 4-4";
    TABLE="M3 4h18v16H3zM3 9h18M3 14h18M9 9v11M15 9v11";
    CONFIG="M3 6h4m5 0h9M3 12h9m5 0h4M3 18h4m5 0h9M7 4h5v4H7zM12 10h5v4h-5zM7 16h5v4H7z";
    DATABASE="M4 6a8 3.5 0 1 0 16 0 8 3.5 0 1 0-16 0v12a8 3.5 0 0 0 16 0V6M4 12a8 3.5 0 0 0 16 0";
    FOLDER="M2 5h7l3 3h10v12H2z";
    OPEN="M2 18V5h7l3 3h8v3M2 19l3-8h17l-3 8z";
    SAVE="M4 3h12l4 4v14H4zM8 3v6h8V3M8 21v-7h8v7";
    NEW="M5 3h9l5 5v4M5 3v18h7M14 3v6h5M18 14v8M14 18h8";
    PLUS="M5 12h14M12 5v14";
    CLOSE="M6 6l12 12M6 18 18 6";
    STOP="M5 5h14v14H5z";
    MAXIMIZE="M4 4h16v16H4z";
    MINIMIZE="M4 12h16";
    DOWN="M5 9l7 7 7-7";
    RIGHT="M9 5l7 7-7 7";
    LEFT="M15 5l-7 7 7 7";
    UP="M5 15l7-7 7 7";
    TERMINAL="M3 5l7 7-7 7M13 19h8";
    PLAY="M6 3l14 9-14 9z";
    REFRESH="M4 9a8 8 0 1 1 0 6M4 4v5h5";
    SEARCH="M3 10a7 7 0 1 0 14 0 7 7 0 1 0-14 0M15 15l6 6";
    REPLACE="M4 7h15l-4-4m4 4-4 4M20 17H5l4-4m-4 4 4 4";
    SPLIT="M3 4h18v16H3zM12 4v16";
    EYE="M2 12Q12-3 22 12 12 27 2 12ZM9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0";
    UNDO="M9 4L3 10l6 6M3 10h11a7 7 0 0 1 7 7v2";
    REDO="M15 4l6 6-6 6M21 10H10a7 7 0 0 0-7 7v2";
    FORMAT="M3 5h18M7 10h11M7 15h8M3 20h18";
    BOOKMARK="M6 3h12v18l-6-4-6 4z";
    SUN="M7 12a5 5 0 1 0 10 0 5 5 0 1 0-10 0M12 1v2m0 18v2M1 12h2m18 0h2M4 4l2 2m12 12 2 2M4 20l2-2M18 6l2-2";
    MOON="M20 15A9 9 0 0 1 9 3a9 9 0 1 0 11 12Z";
}
