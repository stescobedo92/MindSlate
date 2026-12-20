//! User-adjustable boundaries are fractions, keeping the same proportions
//! when the OS changes the window size or display scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divider {
    Explorer,
    Inspector,
    Terminal,
    Compare,
}

#[derive(Default)]
pub struct Panes {
    explorer: Option<f32>,
    inspector: Option<f32>,
    terminal: Option<f32>,
    compare: Option<f32>,
    pub dragging: Option<Divider>,
    pub selecting: bool,
}

pub struct Bounds {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub split: f32,
}

impl Panes {
    pub fn bounds(&self, w: f32, h: f32, sidebar: bool, inspect: bool, terminal: bool) -> Bounds {
        let left = if sidebar && w >= 640. {
            self.explorer
                .map_or((w * 0.205).clamp(198., 312.), |v| v * w)
                .clamp(152., (w - if inspect { 450. } else { 290. }).max(152.))
        } else {
            0.
        };
        let available = (w - left).max(0.);
        let right = if inspect {
            let width = (available * self.inspector.unwrap_or(0.43))
                .clamp(190., (available - 220.).max(190.));
            w - width.min(available * 0.86)
        } else {
            w
        };
        let bottom = h
            - 28.
            - if terminal {
                self.terminal
                    .map_or((h * 0.31).clamp(165., 340.), |v| v * h)
                    .clamp(104., (h - 220.).max(104.))
            } else {
                0.
            };
        let split = left + available * self.compare.unwrap_or(0.5).clamp(0.18, 0.82);
        Bounds {
            left,
            right,
            bottom,
            split,
        }
    }
    pub fn begin(&mut self, d: Divider, reset: bool) {
        self.selecting = false;
        self.dragging = (!reset).then_some(d);
        if reset {
            match d {
                Divider::Explorer => self.explorer = None,
                Divider::Inspector => self.inspector = None,
                Divider::Compare => self.compare = None,
                Divider::Terminal => self.terminal = None,
            }
        }
    }
    pub fn drag(&mut self, x: f32, y: f32, w: f32, h: f32, left: f32) {
        let available = (w - left).max(1.);
        match self.dragging {
            Some(Divider::Explorer) => self.explorer = Some((x / w.max(1.)).clamp(0., 1.)),
            Some(Divider::Inspector) => self.inspector = Some(((w - x) / available).clamp(0., 1.)),
            Some(Divider::Compare) => self.compare = Some(((x - left) / available).clamp(0., 1.)),
            Some(Divider::Terminal) => {
                self.terminal = Some(((h - 28. - y) / h.max(1.)).clamp(0., 1.))
            }
            None => {}
        }
    }
    pub fn end(&mut self) {
        self.dragging = None;
        self.selecting = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragging_stops_on_release_and_respects_editor_space() {
        let mut p = Panes::default();
        let before = p.bounds(1200., 800., true, true, true);
        for (d, x, y) in [
            (Divider::Explorer, 310., 0.),
            (Divider::Inspector, 920., 0.),
            (Divider::Terminal, 0., 430.),
            (Divider::Compare, 600., 0.),
        ] {
            p.begin(d, false);
            p.drag(x, y, 1200., 800., 310.);
            p.end();
            p.drag(0., 0., 1200., 800., 310.);
        }
        let after = p.bounds(1200., 800., true, true, true);
        for (actual, expected) in [
            (after.left, 310.),
            (after.right, 920.),
            (after.bottom, 430.),
            (after.split, 600.),
        ] {
            assert!((actual - expected).abs() < 0.01);
        }
        p.begin(Divider::Explorer, true);
        assert_eq!(p.bounds(1200., 800., true, true, true).left, before.left);
        let small = p.bounds(660., 350., true, true, true);
        assert!(small.right - small.left >= 220. && small.bottom >= 180.);
    }
}
