use super::{
    atomic, css_whitespace, inline, Build, Child, ClearSide, Display, FloatSide, Position, Writing,
};

impl Build<'_, '_, '_> {
    fn plain_block(&self, id: usize) -> bool {
        let s = &self.styles[id];
        s.unstyled && s.display == Display::Block && s.writing == Writing::default()
    }

    // A preceding line can move the whole group of floats. Each float still
    // sizes against the same containing block, including after clearance.
    pub(super) fn precedes_only_floats(&self, index: usize) -> bool {
        let elements = &self.doc.elements;
        let Some(body) = elements[index].parent else {
            return false;
        };
        let floated = |i: usize| !self.styles[i].hidden && self.styles[i].float != FloatSide::None;
        elements[body].name == "body"
            && [0, body, index].into_iter().all(|i| self.plain_block(i))
            && !self.styles[index].font.monospace
            && elements[index]
                .children
                .iter()
                .all(|c| matches!(c, Child::Text(_)))
            && self.before_boxes.iter().all(Option::is_none)
            && self.styles.iter().all(|s| !s.positioned)
            && elements[body].children.iter().all(|child| match *child {
                Child::Text(ref text) => css_whitespace(text),
                Child::Element(i) if i == index || self.styles[i].hidden => true,
                Child::Element(i) if i < index => {
                    self.plain_block(i) && elements[i].children.is_empty()
                }
                Child::Element(i) => {
                    floated(i)
                        || (elements[i].name == "br" && self.styles[i].clear == ClearSide::Both)
                }
            })
            && crate::compare::only_float_sizes(self.doc, body, floated)
    }

    pub(super) fn body_atomic_gaps(&self, body: usize, children: &[Child]) -> bool {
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
        only_inline_containers || self.independent_inline_spacing(body, children)
    }

    // Replaced inlines and inline containers take their available width from
    // the containing block. A space may move them to another line, so the
    // checker must observe only geometry local to each box.
    fn independent_inline_spacing(&self, body: usize, children: &[Child]) -> bool {
        self.plain_block(0)
            && self.plain_block(body)
            && self.before_boxes.iter().all(Option::is_none)
            && self
                .styles
                .iter()
                .all(|s| !s.positioned && s.float == FloatSide::None)
            && children.iter().all(|child| match child {
                Child::Text(t) => css_whitespace(t),
                Child::Element(id) => match self.styles[*id].display {
                    Display::InlineGrid | Display::InlineFlex | Display::InlineBlock => true,
                    Display::Inline => self.leaves[*id].is_some(),
                    Display::Block => {
                        self.plain_block(*id) && self.doc.elements[*id].children.is_empty()
                    }
                    _ => false,
                },
            })
            && crate::compare::only_atomic_geometry(self.doc, body, |id| {
                self.computed[id].style.position == Position::Relative
            })
    }
}
