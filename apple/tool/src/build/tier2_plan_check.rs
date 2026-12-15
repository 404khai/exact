use super::{core_product, scene_headers, swift_hooks, BuildAction};
use std::path::PathBuf;

pub(crate) fn core_product_tier2_plan_check(
    plan: &exact_plan::Plan,
) -> (bool, bool, bool, String, Vec<PathBuf>) {
    let mut own = core_product::Selected::of(&BuildAction::LinkOwn(core_product::Own::Core));
    let promotions = crate::selection::tier2_text_promotions(plan);
    if !promotions.is_empty() && !own.is_tier2() {
        let _ = own.promote_tier2();
    }
    let vectors = exact_apple_stamp::vectors::needed(plan);
    let images = crate::selection::native(plan, "Image");
    let typography = crate::selection::typography(plan);
    let native_hints = crate::selection::native_hints(plan);
    let scene_admission = crate::selection::native(plan, "Head")
        || crate::selection::landmarks(plan)
        || crate::selection::colour_scopes(plan);
    let (h, swift) = scene_headers::scene_headers(
        scene_admission,
        vectors,
        native_hints,
        typography,
        images,
        own.is_tier2(),
    );
    let expected_idx = if scene_admission {
        3
    } else if native_hints {
        2
    } else if typography {
        1
    } else {
        0
    };
    let uses_vectors_tier2_headers = own.is_tier2()
        && vectors
        && (h, swift) == exact_scene_images::TIER2_VECTORS_HEADERS[expected_idx];
    let mut links_swift = String::new();
    swift_hooks::SwiftHooks {
        tier2_text: own.is_tier2(),
        tier2_stress_lab: own.has_tier2_stress_lab(),
        ..Default::default()
    }
    .emit(&mut links_swift);
    let mut sources = Vec::new();
    own.mark(&mut sources);
    (
        own.is_tier2(),
        own.has_tier2_stress_lab(),
        uses_vectors_tier2_headers,
        links_swift,
        sources,
    )
}
