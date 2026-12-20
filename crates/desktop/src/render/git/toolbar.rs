//! SVG action targets for Source Control. The hit area is larger than the
//! glyph so the user can select a small icon without precise positioning.
use super::*;

pub(super) struct Tool {
    pub(super) icon: &'static str,
    pub(super) tip: &'static str,
    pub(super) action: Action,
}

impl Tool {
    pub(super) fn command(icon: &'static str, cmd: Cmd) -> Self {
        Self {
            icon,
            tip: cmd.info().1,
            action: Action::Run(cmd),
        }
    }
    pub(super) fn operation(icon: &'static str, tip: &'static str, op: Op) -> Self {
        Self {
            icon,
            tip,
            action: execute(op),
        }
    }
    pub(super) fn paint(self, c: &mut Canvas, p: Colors, bounds: [f32; 4], active: bool) {
        let [x, y, w, h] = bounds;
        let hover = c.hit(bounds, self.action);
        if hover {
            c.tooltip = Some((bounds, self.tip));
        }
        if active || hover {
            c.rounded(bounds, if active { p.tint } else { p.edge }, 5.);
        }
        let color = match self.icon {
            ico::ABORT | ico::TRASH => p.red,
            ico::COMMIT | ico::CHECK => p.accent,
            _ if active => p.accent,
            _ if hover => p.fg,
            _ => p.soft,
        };
        let side = if h < 28. { 18. } else { 20. };
        c.icon(
            (x + (w - side) * 0.5).round(),
            (y + (h - side) * 0.5).round(),
            side,
            self.icon,
            color,
        );
    }
}

/// Lay out from the right so each file retains as much room as possible.
pub(super) fn toolbar<I>(c: &mut Canvas, p: Colors, right: f32, top: f32, tools: I) -> f32
where
    I: IntoIterator<Item = Tool>,
    I::IntoIter: DoubleEndedIterator,
{
    let mut left = right;
    for tool in tools.into_iter().rev() {
        left -= 31.;
        tool.paint(c, p, [left, top, 29., 26.], false);
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_tools_keep_distinct_glyphs_and_correct_hover_labels() {
        let actions = [
            (ico::FETCH, Cmd::GitFetch),
            (ico::PULL, Cmd::GitPull),
            (ico::PUSH, Cmd::GitPush),
        ];
        for light in [false, true] {
            for (index, (icon, cmd)) in actions.iter().enumerate() {
                assert!(ico::get(icon).is_some());
                assert!(!actions[..index].iter().any(|(other, _)| other == icon));
                let mut canvas = Canvas::default();
                // Actions are registered from right to left.
                canvas.hover = Some(actions.len() - 1 - index);
                let left = toolbar(
                    &mut canvas,
                    Colors::get(light),
                    190.,
                    10.,
                    actions.map(|(asset, command)| Tool::command(asset, command)),
                );
                let (area, label) = canvas.tooltip.unwrap();
                assert_eq!(label, cmd.info().1);
                assert_eq!(area, [left + index as f32 * 31., 10., 29., 26.]);
            }
        }
    }
}
