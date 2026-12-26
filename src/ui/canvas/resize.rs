use super::*;
use eg::{Align, Align2, CursorIcon};

const GRIPS: [Align2; 8] = [
    Align2::LEFT_TOP,
    Align2::CENTER_TOP,
    Align2::RIGHT_TOP,
    Align2::LEFT_CENTER,
    Align2::RIGHT_CENTER,
    Align2::LEFT_BOTTOM,
    Align2::CENTER_BOTTOM,
    Align2::RIGHT_BOTTOM,
];

pub(super) fn cursor(grip: Align2) -> CursorIcon {
    match grip {
        Align2::LEFT_CENTER | Align2::RIGHT_CENTER => CursorIcon::ResizeHorizontal,
        Align2::CENTER_TOP | Align2::CENTER_BOTTOM => CursorIcon::ResizeVertical,
        Align2::RIGHT_TOP | Align2::LEFT_BOTTOM => CursorIcon::ResizeNeSw,
        _ => CursorIcon::ResizeNwSe,
    }
}

pub(super) fn can_flip(shape: &Shape, grip: Align2) -> bool {
    let corner = if shape.heading_bottom {
        Align2::RIGHT_TOP
    } else {
        Align2::RIGHT_BOTTOM
    };
    shape.container && grip == corner
}

impl Map {
    // The pointer and the overlay must agree even on an odd number of cells.
    pub(super) fn grips(self, s: &Shape) -> impl Iterator<Item = (Align2, Pos2)> {
        let r = self.rect(s.bounds.into());
        GRIPS
            .into_iter()
            .filter(move |a| {
                (a.x() != Align::Center || r.width() >= 24.)
                    && (a.y() != Align::Center || r.height() >= 24.)
            })
            .map(move |a| (a, a.pos_in_rect(&r)))
    }

    pub(super) fn resize_grip(self, s: &Shape, pos: Pos2) -> Option<Align2> {
        self.grips(s)
            .map(|(a, p)| (a, p.distance(pos)))
            .filter(|(_, d)| *d < 7.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(a, _)| a)
    }
}

impl App {
    pub(super) fn resize_preview(&self, s: &Shape, grip: Align2, to: Point) -> Shape {
        let preset = s.preset.and_then(|id| self.edit().doc().preset(id).ok());
        if can_flip(s, grip) && s.heading_bottom_at(to) != s.heading_bottom {
            return self.sheet().resize_container(s, to, preset);
        }
        let mut b = s.bounds;
        // The legend's entries set a minimum the shape alone cannot compute.
        let min = if s.kind == Kind::Legend {
            self.edit().doc().legend_size(s)
        } else {
            pt(1, 1)
        };
        let mut first = pt(b.right() - min.x, b.bottom() - min.y);
        let mut last = pt(b.x + min.x, b.y + min.y);
        if s.container {
            let content = s.content_area();
            for child in self.sheet().children(s.id) {
                first.x = first.x.min(child.bounds.x - (content.x - b.x));
                first.y = first.y.min(child.bounds.y - (content.y - b.y));
                last.x = last
                    .x
                    .max(child.bounds.right() + b.right() - content.right());
                last.y = last
                    .y
                    .max(child.bounds.bottom() + b.bottom() - content.bottom());
            }
        }
        match grip.x() {
            Align::Min => b.w = b.right() - to.x.min(first.x),
            Align::Max => b.w = to.x.max(last.x) - b.x,
            Align::Center => {}
        }
        match grip.y() {
            Align::Min => b.h = b.bottom() - to.y.min(first.y),
            Align::Max => b.h = to.y.max(last.y) - b.y,
            Align::Center => {}
        }
        let mut next = s.clone();
        next.resize(b, preset);
        next.fit(preset);
        // Fit ports and labels before pinning the opposite side.
        if grip.x() == Align::Min {
            next.bounds.x = s.bounds.right() - next.bounds.w;
        }
        if grip.y() == Align::Min {
            next.bounds.y = s.bounds.bottom() - next.bounds.h;
        }
        next
    }
}
