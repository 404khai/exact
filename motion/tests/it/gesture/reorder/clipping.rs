use super::*;
use exact_motion::gesture::reorder::REORDER_OVERLAY_NODE;

#[test]
fn clipped_group_target_uses_the_visible_edge_and_actual_document() {
    for empty in [false, true] {
        let mut engine = Engine::new();
        let mut rt = GestureRuntime::new();
        let reorder = rt.reorder_mut();
        let (source, handles) = make_list(
            10,
            "todo",
            Some("board"),
            0.,
            100.,
            140.,
            200.,
            0.,
            1,
            0..1,
            50.,
            100,
            200,
            &["a"],
        );
        let count = if empty { 0 } else { 5 };
        let (mut target, _) = make_list(
            11,
            "done",
            Some("board"),
            160.,
            100.,
            140.,
            200.,
            if empty { 0. } else { 20. },
            count,
            0..count,
            50.,
            110,
            210,
            &["b", "c", "d", "e", "f"],
        );
        target.top_clip = 80.;
        target.viewport_origin[1] += target.top_clip;
        target.viewport_size[1] -= target.top_clip;
        reorder.sync_lists(vec![source, target], handles, &mut engine, 0.);
        reorder.step_pointer_root(
            1,
            PointerPhase::Down,
            70.,
            125.,
            0.,
            &[200],
            8.,
            &mut engine,
        );
        reorder.step_pointer_root(
            1,
            PointerPhase::Move,
            230.,
            155.,
            0.05,
            &[],
            8.,
            &mut engine,
        );
        assert_eq!(reorder.lifted_visual(&engine).unwrap().target_list_node, 10);
        reorder.step_pointer_root(
            1,
            PointerPhase::Move,
            230.,
            190.,
            0.08,
            &[],
            8.,
            &mut engine,
        );
        let vis = reorder.lifted_visual(&engine).unwrap();
        assert_eq!(vis.target_list_node, 11);
        if empty {
            assert!(reorder.autoscroll_hint().is_none());
            assert_eq!(vis.target_before_key, None);
        } else {
            let hint = reorder.autoscroll_hint().unwrap();
            assert_eq!(hint.list_node, 11);
            assert!(hint.velocity_dp_s < 0.);
            assert_eq!(vis.target_before_key.as_deref(), Some("d"));
        }
        let (_, events) =
            reorder.step_pointer_root(1, PointerPhase::Up, 230., 190., 0.1, &[], 8., &mut engine);
        assert_eq!(commits(&events).len(), 1);
        let landing = engine
            .target(REORDER_OVERLAY_NODE, Property::Translate)
            .unwrap();
        // The first slot starts at 100. The third slot is at 100 + 100 - 20.
        assert_eq!(landing.y, if empty { 0. } else { 80. });
    }
}
