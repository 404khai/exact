use super::{
    atomic, css_whitespace, inline, Build, Child, Display, FloatSide, LengthValue, Position,
    Writing,
};

impl Build<'_, '_, '_> {
    // A label on its own line moves each inline block with its children.
    // The browser still lays out the labels when checking viewport overflow.
    pub(super) fn independent_label_lines(&self, body: usize) -> bool {
        let style = &self.styles[body];
        let elements = &self.doc.elements;
        let is_break = |child: &Child| {
            matches!(*child, Child::Element(i) if elements[i].name == "br"
                && elements[i].attrs.is_empty() && self.styles[i].unstyled)
        };
        // An intrinsically sized body could pass the label's width to a percentage minimum.
        self.styles[0].unstyled
            && style.only_margins
            && style.writing == Writing::default()
            && self.independent_inline_geometry(body)
            && elements[body].children.split(is_break).all(|line| {
                let label = line
                    .iter()
                    .any(|c| matches!(c, Child::Text(t) if !css_whitespace(t)));
                line.iter().all(|child| match *child {
                    Child::Text(_) => true,
                    Child::Element(i) if self.styles[i].hidden => true,
                    Child::Element(i) => {
                        let s = &self.computed[i].style;
                        !label
                            && s.display == Display::InlineBlock
                            && s.position == Position::Relative
                            && s.size.iter().all(|v| matches!(v, LengthValue::Px(_)))
                    }
                })
            })
    }

    fn independent_inline_geometry(&self, body: usize) -> bool {
        self.doc.actions.is_empty()
            && self.before_boxes.iter().all(Option::is_none)
            && self
                .styles
                .iter()
                .all(|s| !s.positioned && s.float == FloatSide::None)
            && crate::compare::only_atomic_geometry(self.doc, body, |id| {
                self.computed[id].style.position == Position::Relative
            })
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
        let plain_block = |id: usize| {
            let s = &self.styles[id];
            s.unstyled && s.display == Display::Block && s.writing == Writing::default()
        };
        plain_block(0)
            && plain_block(body)
            && self.independent_inline_geometry(body)
            && children.iter().all(|child| match child {
                Child::Text(t) => css_whitespace(t),
                Child::Element(id) => match self.styles[*id].display {
                    Display::InlineGrid | Display::InlineFlex | Display::InlineBlock => true,
                    Display::Inline => self.leaves[*id].is_some(),
                    Display::Block => {
                        plain_block(*id) && self.doc.elements[*id].children.is_empty()
                    }
                    _ => false,
                },
            })
    }
}
