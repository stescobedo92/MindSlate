use super::*;

#[test]
fn file_icons_are_independent_of_tools_and_theme() {
    for light in [false, true] {
        let icon = |name: &str| path_icon(std::path::Path::new(name), Colors::get(light)).0;
        assert_eq!(icon("Catalog.CS"), ico::CSHARP);
        for name in [
            "detector.cpp",
            "module.CPP",
            "stb_decode_memory.hpp",
            "ui.cxx",
            "app.cc",
            "core.hh",
            "view.HXX",
            "math.c++",
            "convert.ipp",
            "lib.cppm",
            "io.ixx",
        ] {
            assert_eq!(icon(name), ico::CPP, "{name}");
        }
        assert!(ico::get(ico::CPP).is_some());
        assert_eq!(icon("reader.c"), ico::C_LANG);
        assert_eq!(icon("reader.h"), ico::C_LANG);
        assert_ne!(ico::CPP, ico::C_LANG);
        assert_ne!(ico::CPP, ico::CODE);
        assert_eq!(icon("CMakeLists.txt"), ico::PROJECT);
        assert_eq!(icon("ReadingList.csproj"), ico::PROJECT);
        assert_eq!(icon("Demo.slnx"), ico::SOLUTION);
        assert_eq!(icon(".gitignore"), ico::BRANCH);
        assert_eq!(icon("index.tsx"), ico::TYPESCRIPT);
        assert_eq!(icon("README"), ico::FILE);
    }
}
