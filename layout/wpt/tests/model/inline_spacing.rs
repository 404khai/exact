use super::{atomic, css_whitespace, inline, Build, Child, Display, FloatSide, Position, Writing};
use crate::compare::only_local_geometry;

impl Build<'_, '_, '_> {
    pub(super) fn independent_body_text(&self, body: usize, children: &[Child]) -> bool {
        let only_inline_containers = children.iter().all(|child| match child {
            Child::Text(t) => css_whitespace(t),
            Child::Element(id) => {
                let s = &self.styles[*id];
                s.hidden
                    || s.positioned
                    || s.float != FloatSide::None
                    || self.doc.elements[*id].name == "br"
                    || (inline(s.display)
                        && s.display != Display::Inline
                        && (!self.subtree_has_text(*id)
                            || (s.font.ready(self.doc) && atomic(s.display))))
            }
        });
        only_inline_containers || self.independent_line_placement(body, children)
    }

    fn independent_line_placement(&self, body: usize, children: &[Child]) -> bool {
        let plain_block = |id: usize| {
            let s = &self.styles[id];
            s.unstyled && s.display == Display::Block && s.writing == Writing::default()
        };
        if !plain_block(0)
            || !plain_block(body)
            || !self.doc.actions.is_empty()
            || self.before_boxes.iter().any(Option::is_some)
            || self
                .styles
                .iter()
                .any(|s| s.positioned || s.float != FloatSide::None)
        {
            return false;
        }

        let relative = |id: usize| self.computed[id].style.position == Position::Relative;
        let mut boxes = children.iter().filter_map(|child| match child {
            Child::Element(id) => Some(*id),
            Child::Text(_) => None,
        });
        if children
            .iter()
            .any(|c| matches!(c, Child::Text(t) if !css_whitespace(t)))
        {
            // Each container establishes an offset parent, so even nested
            // items move with the ancestor from which their offsets are read.
            return boxes.all(|id| {
                relative(id) && matches!(self.styles[id].display, Display::Flex | Display::Grid)
            }) && only_local_geometry(self.doc, body, |parent| parent > body);
        }

        // A space may move a replaced inline or an inline container to
        // another line without changing its available width.
        boxes.all(|id| match self.styles[id].display {
            Display::InlineGrid | Display::InlineFlex | Display::InlineBlock => true,
            Display::Inline => self.leaves[id].is_some(),
            Display::Block => plain_block(id) && self.doc.elements[id].children.is_empty(),
            _ => false,
        }) && only_local_geometry(self.doc, body, |parent| {
            self.doc.elements[parent].parent == Some(body) && relative(parent)
        })
    }
}
