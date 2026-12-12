use super::{atomic, css_whitespace, inline, Build, Child, Display, FloatSide, Position, Writing};

impl Build<'_, '_, '_> {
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

    fn plain_block(&self, id: usize) -> bool {
        let s = &self.styles[id];
        s.unstyled && s.display == Display::Block && s.writing == Writing::default()
    }

    fn independent_flow(&self, body: usize) -> bool {
        self.plain_block(0)
            && self.plain_block(body)
            && self.doc.actions.is_empty()
            && self.before_boxes.iter().all(Option::is_none)
            && self
                .styles
                .iter()
                .all(|s| !s.positioned && s.float == FloatSide::None)
    }

    // Replaced inlines and inline containers take their available width from
    // the containing block. A space may move them to another line, so the
    // checker must observe only geometry local to each box.
    fn independent_inline_spacing(&self, body: usize, children: &[Child]) -> bool {
        self.independent_flow(body)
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
            && crate::compare::only_local_geometry(
                self.doc,
                |id| id > body,
                |id| {
                    self.doc.elements[id].parent == Some(body)
                        && self.computed[id].style.position == Position::Relative
                },
            )
    }

    pub(super) fn plain_text_block(&self, id: usize) -> bool {
        self.plain_block(id)
            && !self.styles[id].font.monospace
            && self.doc.elements[id]
                .children
                .iter()
                .all(|c| matches!(c, Child::Text(_)))
    }

    // A scroll container establishes its own formatting context. Text in
    // sibling blocks can move it, but cannot size it or position its children.
    pub(super) fn local_scroll_checks(&self, body: usize) -> bool {
        let scroll = |id: usize| self.computed[id].style.is_scroll_container();
        let direct = |id: usize| self.doc.elements[id].parent == Some(body);
        self.independent_flow(body)
            && self.doc.elements[body]
                .children
                .iter()
                .all(|child| match child {
                    Child::Text(t) => css_whitespace(t),
                    Child::Element(id) => {
                        let s = &self.styles[*id];
                        s.hidden
                            || self.plain_text_block(*id)
                            || match s.display {
                                Display::Flex | Display::Grid => true,
                                Display::Block | Display::InlineBlock => scroll(*id),
                                _ => false,
                            }
                    }
                })
            && crate::compare::only_local_geometry(
                self.doc,
                |id| {
                    (direct(id) && scroll(id))
                        || self.doc.elements[id].parent.is_some_and(|p| {
                            direct(p)
                                && (scroll(p) || (atomic(self.styles[p].display) && scroll(id)))
                        })
                },
                |p| direct(p) && scroll(p) && self.computed[p].style.position == Position::Relative,
            )
    }
}
