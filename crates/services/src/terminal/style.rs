//! Convert the emulator grid to positioned runs. The screen's plain text
//! drops colors and cell offsets, including the gap before a right prompt.
use vt100::{Color, Screen};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Style {
    pub fg: u32,
    pub bg: u32,
    pub underline: bool,
}

#[derive(Debug)]
pub struct Run {
    pub column: u16,
    pub cells: u16,
    pub text: String,
    pub style: Style,
}

fn indexed(n: u8) -> u32 {
    const BASIC: [u32; 16] = [
        0x0c0c0c, 0xc50f1f, 0x13a10e, 0xc19c00, 0x0037da, 0x881798, 0x3a96dd, 0xcccccc, 0x767676,
        0xe74856, 0x16c60c, 0xf9f1a5, 0x3b78ff, 0xb4009e, 0x61d6d6, 0xf2f2f2,
    ];
    match n {
        0..16 => BASIC[n as usize],
        16..232 => {
            let i = (n - 16) as usize;
            let levels = [0, 95, 135, 175, 215, 255];
            levels[i / 36] << 16 | levels[i / 6 % 6] << 8 | levels[i % 6]
        }
        _ => (8 + 10 * u32::from(n - 232)) * 0x010101,
    }
}

fn color(c: Color, default: u32, bright: bool) -> u32 {
    match c {
        Color::Default => default,
        Color::Idx(i) => indexed(if bright && i < 8 { i + 8 } else { i }),
        Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
    }
}

pub(super) fn runs(screen: &Screen, row: u16, foreground: u32, background: u32) -> Vec<Run> {
    let mut chunks: Vec<Run> = vec![];
    for column in 0..screen.size().1 {
        let Some(cell) = screen.cell(row, column) else {
            break;
        };
        if cell.is_wide_continuation() {
            continue;
        }
        let mut fg = color(cell.fgcolor(), foreground, cell.bold());
        let mut bg = color(cell.bgcolor(), background, false);
        if cell.inverse() {
            std::mem::swap(&mut fg, &mut bg);
        }
        if !cell.has_contents() && bg == background && !cell.underline() {
            continue;
        }
        let style = Style {
            fg,
            bg,
            underline: cell.underline(),
        };
        let cells = if cell.is_wide() { 2 } else { 1 };
        let text = if cell.has_contents() {
            cell.contents()
        } else {
            " "
        };
        if let Some(run) = chunks.last_mut()
            && run.style == style
            && run.column + run.cells == column
        {
            run.text.push_str(text);
            run.cells += cells;
        } else {
            chunks.push(Run {
                column,
                cells,
                text: text.into(),
                style,
            });
        }
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_retains_truecolor_indexed_backgrounds_and_right_alignment() {
        let mut p = vt100::Parser::new(4, 80, 0);
        p.process(
            "\x1b[38;2;12;100;207m\u{e0b6}\x1b[37;48;5;196m main \x1b[0m\x1b[65G中!\x1b[7;4mx"
                .as_bytes(),
        );
        let r = runs(p.screen(), 0, 0xeeeeee, 0x111111);
        assert_eq!(r[0].style.fg, 0x0c64cf);
        assert_eq!(r[0].text, "\u{e0b6}");
        assert_eq!(r[1].style.bg, 0xff0000);
        assert_eq!(r[1].cells, 6);
        assert_eq!(r[2].column, 64);
        assert_eq!(r[2].cells, 3);
        assert_eq!(r[3].style.bg, 0xeeeeee);
        assert!(r[3].style.underline);
        assert_eq!(indexed(255), 0xeeeeee);
    }
}
