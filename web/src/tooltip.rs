use crate::{plan::Plan, projection::Page, routes::select_template};
use serde::Deserialize;

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Placement {
    #[default]
    Above,
    Below,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Policy {
    dismiss_on_keydown: bool,
    placement: Placement,
    viewport_inset: u16,
    show_shortcuts: bool,
}

impl Policy {
    pub(crate) fn publish(self, plan: &Plan, page: &mut Page) {
        let rules = &mut *plan.facts.part_rules.borrow_mut();
        rules.insert("[role=tooltip][popover=manual]:popover-open{position:fixed;inset:auto;margin:0;pointer-events:none;max-height:100vh;box-sizing:border-box}:where([role=tooltip][popover=manual]:popover-open){max-width:100vw;white-space:normal;overflow-wrap:anywhere}".into());
        if self.show_shortcuts {
            rules.insert("[role=tooltip][data-tooltip-shortcut]::after{content:attr(data-tooltip-shortcut);margin-inline-start:.5em;white-space:nowrap}".into());
        }
        let source = select_template(include_str!("tooltip.js"), "chord", self.show_shortcuts);
        let source = select_template(&source, "keydown", self.dismiss_on_keydown);
        let source = select_template(&source, "below", matches!(self.placement, Placement::Below));
        page.html.push_str("<script>");
        page.html
            .push_str(&source.replace("/*inset*/0", &self.viewport_inset.to_string()));
        page.html.push_str("</script>");
        page.has_inline_script = true;
    }
}
