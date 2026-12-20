use super::*;

#[test]
fn file_icons_are_independent_of_tools_and_theme() {
    for light in [false, true] {
        let icon = |name: &str| path_icon(std::path::Path::new(name), Colors::get(light)).0;
        assert_eq!(icon("Catalog.CS"), ico::CSHARP);
        assert_eq!(icon("ReadingList.csproj"), ico::PROJECT);
        assert_eq!(icon("Demo.slnx"), ico::SOLUTION);
        assert_eq!(icon(".gitignore"), ico::BRANCH);
        assert_eq!(icon("index.tsx"), ico::TYPESCRIPT);
        assert_eq!(icon("README"), ico::FILE);
    }
}
