//! Original editor presets. Syntax scopes follow Syntect's Sublime grammars.
//! A family keeps its identity when the user toggles between light and dark.
use slate_editor::ColorScheme::{self, *};
use syntect::highlighting::{Color, StyleModifier, Theme, ThemeItem};

pub const PRESETS: &[(ColorScheme, bool, &str)] = &[
    (MindSlate, false, "MindSlate Dark"),
    (MindSlate, true, "MindSlate Light"),
    (Darcula, false, "Darcula"),
    (Darcula, true, "IntelliJ Light"),
    (VsCode, false, "VS Code Dark+"),
    (VsCode, true, "VS Code Light+"),
    (VisualStudio, false, "Visual Studio Dark"),
    (VisualStudio, true, "Visual Studio Light"),
];

fn color(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color { r, g, b, a: 255 }
}

#[derive(Clone, Copy)]
pub struct Tokens {
    pub keyword: u32,
    pub string: u32,
    pub number: u32,
    comment: u32,
    function: u32,
    ty: u32,
    field: u32,
    control: u32,
    tag: u32,
    attr: u32,
}

impl Tokens {
    pub fn for_scheme(scheme: ColorScheme, light: bool) -> Self {
        // Each row defines the same ten semantic roles across both polarities.
        let [
            keyword,
            string,
            number,
            comment,
            function,
            ty,
            field,
            control,
            tag,
            attr,
        ] = match (scheme, light) {
            (Darcula, false) => [
                0xcc7832, 0x8fbc79, 0x6897bb, 0x929292, 0xffc66d, 0xb5c9da, 0x9876aa, 0xcc7832,
                0xe8bf6a, 0xbababa,
            ],
            (Darcula, true) => [
                0x0033b3, 0x067d17, 0x1750eb, 0x72767c, 0x00627a, 0x006e8a, 0x871094, 0x0033b3,
                0x000080, 0x174ad4,
            ],
            (VisualStudio, false) => [
                0x569cd6, 0xd69d85, 0xb5cea8, 0x6a9955, 0xdcdcaa, 0x4ec9b0, 0x9cdcfe, 0xd8a0df,
                0x569cd6, 0x9cdcfe,
            ],
            (VisualStudio, true) => [
                0x0000ff, 0xa31515, 0x098658, 0x008000, 0x74531f, 0x267f99, 0x1f377f, 0x8f08c4,
                0x800000, 0xff0000,
            ],
            (VsCode, false) => [
                0x569cd6, 0xce9178, 0xb5cea8, 0x6a9955, 0xdcdcaa, 0x4ec9b0, 0x9cdcfe, 0xc586c0,
                0x569cd6, 0x9cdcfe,
            ],
            (VsCode, true) => [
                0x0000ff, 0xa31515, 0x098658, 0x008000, 0x795e26, 0x267f99, 0x001080, 0xaf00db,
                0x800000, 0xe50000,
            ],
            (MindSlate, false) => [
                0xb2a4ff, 0xaad990, 0xffb875, 0x899bad, 0xffd479, 0x5ce1bb, 0x9fceff, 0xf49cc4,
                0x72d4fa, 0xffc179,
            ],
            (MindSlate, true) => [
                0x5844a6, 0x16704a, 0xa74f12, 0x5b7184, 0x805802, 0x006e70, 0x004f9d, 0x963996,
                0x005da8, 0x89372c,
            ],
        };
        Self {
            keyword,
            string,
            number,
            comment,
            function,
            ty,
            field,
            control,
            tag,
            attr,
        }
    }

    pub fn theme(self, fg: u32) -> Theme {
        let mut theme = Theme::default();
        theme.settings.foreground = Some(color(fg));
        for (scope, value) in [
            (
                "keyword, storage, constant.language, variable.language",
                self.keyword,
            ),
            ("keyword.control", self.control),
            ("keyword.operator", fg),
            (
                "string, punctuation.definition.string, markup.inline.raw",
                self.string,
            ),
            (
                "constant.numeric, constant.character, constant.other",
                self.number,
            ),
            ("comment, punctuation.definition.comment", self.comment),
            (
                "entity.name.function, support.function, variable.function, meta.function-call variable.function",
                self.function,
            ),
            (
                "entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, support.type, support.class, entity.other.inherited-class, storage.type.class",
                self.ty,
            ),
            (
                "variable.parameter, variable.other, support.type.property-name, meta.mapping.key string, meta.structure.dictionary.key string",
                self.field,
            ),
            (
                "entity.name.tag, punctuation.definition.tag, markup.heading, entity.name.section",
                self.tag,
            ),
            (
                "entity.other.attribute-name, support.type.property-name.css",
                self.attr,
            ),
        ] {
            theme.scopes.push(ThemeItem {
                scope: scope.parse().expect("built-in syntax selector"),
                style: StyleModifier {
                    foreground: Some(color(value)),
                    ..Default::default()
                },
            });
        }
        theme
    }
}
