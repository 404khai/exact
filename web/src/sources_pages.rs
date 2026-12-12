//! One source reply is one page. The aggregate is only materialized on a full read.
use super::*;

const RUNTIME: &str = include_str!("sources-pages.js");

// A transient gate closure would discard a committed prefix even if a later
// pass reopened it. Settle the inputs first, keeping the request slots fixed.
pub(crate) fn order_gates(plan: &Plan, head: &mut String, runtime: String) -> Checked<String> {
    use crate::active::events::replace_once;
    let order = exact_core_engine::resource_evaluation_order(plan)?;
    if order.iter().copied().eq(0..order.len()) {
        return Ok(runtime);
    }
    if super::keyed(plan) {
        return replace_once(
            &runtime,
            "resources.forEach((f,family)=>{",
            &format!("{order:?}.forEach(family=>{{const f=resources[family];"),
        );
    }
    if head.contains("function routeGates(){") {
        *head = replace_once(
            head,
            "for(const [index,row]of resources.entries()){",
            &format!("for(const index of {order:?}){{const row=resources[index];"),
        )?;
    }
    replace_once(
        &runtime,
        "for(const [index,r]of resources.entries()){",
        &format!("for(const index of {order:?}){{const r=resources[index];"),
    )
}

pub(crate) fn page_helpers(app: bool) -> String {
    use exact_plan::bytecode::{MAX_LIST_STEPS, MAX_VALUE_BYTES, MAX_VALUE_DEPTH, MAX_VALUE_NODES};
    let runtime = crate::routes::select_template(RUNTIME, "page-app", app);
    let measure = crate::expr::Helper::measure_value();
    format!(
        "const pageSteps={MAX_LIST_STEPS};\
         function pageSize(value,prefix){{\
         const maxBytes={MAX_VALUE_BYTES},maxNodes={MAX_VALUE_NODES},maxDepth={MAX_VALUE_DEPTH};\
         let bytes=prefix?.bytes??0,nodes=prefix?.nodes??1;\
         {measure}measure(value,1);return {{bytes,nodes}}}}{runtime}"
    )
}

// Validate each settled projection at the landing, including when its view
// is offscreen. Direct expressions are checked when the view reads them.
fn projection_checks(plan: &Plan, resource: exact_plan::ResourcesId) -> String {
    let mut checks = std::collections::BTreeSet::new();
    for (i, derive) in plan.derives.iter().enumerate() {
        let Some(view) = exact_plan::bytecode::page_derive(plan, i)
            .filter(|view| view.resource == resource.0 as usize)
        else {
            continue;
        };
        let call = format!("pageView(row,{})", view.field);
        checks.insert(match plan.list_maximum(derive.ty) {
            Some(max) => format!("if({call}.length>{max})throw Error('ValueTooLarge');"),
            None => format!("{call};"),
        });
    }
    if checks.is_empty() {
        String::new()
    } else {
        format!("check:row=>{{{}}},", checks.into_iter().collect::<String>())
    }
}

pub(crate) fn row(plan: &Plan, page: &exact_plan::ResourcePagesRow) -> Checked<String> {
    let row = plan.resource(page.resource);
    let elem = plan.type_(row.ty).elem.ok_or("page element type")?;
    let name = plan.str(row.source);
    let gate = row
        .gate
        .iter()
        .next()
        .map(|id| crate::expr::expr(plan, plan.arg(id).expr))
        .transpose()?
        .unwrap_or_else(|| "true".into());
    let checks = projection_checks(plan, page.resource);
    let query = crate::expr::expr(plan, page.query_key_expr)?;
    let next = crate::expr::expr(plan, page.next_expr)?;
    let (request, origin, selected) = if crate::app_data::esm::resource(plan, row) {
        let args = crate::app_data::esm::arguments(plan, row)?;
        (format!("({{pageArgs:[{args}]}})"), "", "v".into())
    } else {
        let (source, fetch) = plan
            .fetches
            .iter()
            .enumerate()
            .find(|(_, f)| plan.str(plan.sources[f.source.0 as usize].name) == name)
            .ok_or("paginated resource needs a declared source")?;
        let args = row
            .args
            .iter()
            .map(|id| crate::expr::expr(plan, plan.arg(id).expr))
            .collect::<Checked<Vec<_>>>()?
            .join(",");
        (
            format!("pageRequest({source},[{args}])"),
            plan.str(fetch.origin),
            super::selected(plan, fetch.pointer, "v"),
        )
    };
    let decode = decode(plan, elem, &selected, Some(plan.str(row.name)))?;
    let decode = crate::admission::auth::seen(plan, row, decode);
    Ok(format!(
        "pages({{{checks}pageLimit:{},source:{},origin:{},gate:()=>{gate},query:()=>{query},request:p0=>{request},next:(p0,p1)=>{next},decode:v=>{decode}}})",
        page.max_pages, quote(name), quote(origin)
    ))
}

pub(super) fn wire(mut runtime: String, keyed: bool, app: bool) -> Checked<String> {
    use crate::active::events::replace_once;
    if keyed {
        // Only mixed plans need to settle member requests against a changing page chain.
        let boundary = |hook: &str| {
            let mut sites = runtime.match_indices(hook);
            match (sites.next(), sites.next()) {
                (Some((at, _)), None) => Ok(at),
                _ => Err(format!("Expected one keyed request hook {hook:?}")),
            }
        };
        let start = boundary("const row=resources[index],enabled=f.gate(item)")?;
        let end = boundary("\n        }\n        order.push(index);")?;
        if start >= end {
            return Err("Settle the keyed request before recording its order".into());
        }
        runtime.replace_range(
            start..end,
            concat!(
                "const row=resources[index],enabled=f.gate(item);",
                "if(pageScalarGate(row,index,forced.has(family),enabled,enabled?f.args(item):null))changed=true;"
            ),
        );
        runtime = replace_once(
            &runtime,
            "if(!f.entries)return;",
            concat!(
                "if(f.pageLimit){if(pageGate(f,family))changed=true;return;}",
                "if(f.inputs){if(pageScalarGate(f,family,forced.delete(family)))changed=true;return;}",
                "if(!f.entries)return;"
            ),
        )?;
    } else {
        runtime = replace_once(
            &runtime,
            "for(const r of resources){const enabled=r.gate();if(enabled!==r.enabled){",
            concat!(
                "for(const [index,r]of resources.entries()){",
                "if(r.pageLimit){if(pageGate(r,index))changed=true;continue;}",
                "if(r.inputs){if(pageScalarGate(r,index,forced.delete(index)))changed=true;continue;}",
                "const enabled=r.gate();",
                "if(enabled!==r.enabled||enabled&&!r.platform&&!r.pending&&forced.has(index)){"
            ),
        )?;
        runtime = replace_once(
            &runtime,
            "else if(r.enabled!==before[index]||forced.has(index))",
            "else if(!r.pageLimit&&!r.inputs&&(r.enabled!==before[index]||forced.has(index)))",
        )?;
    }
    // Keep the prior page vector and its committed length. The getter is
    // non-enumerable so saving a turn never materializes the aggregate.
    runtime = replace_once(
        &runtime,
        "resources:resources.map(r=>(",
        "resources:resources.map(r=>r.pageLimit?pageResource({...r}):(",
    )?;
    runtime = replace_once(
        &runtime,
        "...saved.resources);",
        "...saved.resources);for(const row of resources)if(row.pageLimit)pageRestore(row);",
    )?;
    let scalar = concat!(
        "row.active=null;row.pending=false;row.failed=!success;",
        "row.failure=answer.failure||null;if(success)row.value=answer.value;"
    );
    runtime = replace_once(
        &runtime,
        scalar,
        &format!("if(row.pageLimit)pageAnswer(row,entry,answer);else{{{scalar}}}"),
    )?;
    if app {
        let launch = "for(const entry of wanted)if(!entry.capability){";
        let send = "if(entry.request.pageArgs){if(!entry.started)releasePageApp(entry);continue;}";
        runtime = replace_once(&runtime, launch, &format!("{launch}{send}"))?;
    }
    runtime.push_str(&page_helpers(app));
    Ok(runtime)
}

#[cfg(test)]
#[path = "sources_pages_tests.rs"]
mod tests;
