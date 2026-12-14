use super::*;
fn assets() -> crate::ModelAssets {
    crate::ModelAssets::new(
        exact_game_asset::Shelf::default(),
        &exact_game_asset::catalogue::write(256, [0; 2], &[], &[]),
    )
    .unwrap()
}

#[test]
fn lamps_before_sockets_are_refused() {
    let mut solids = Solids::new();
    solids.lamps();
    assert_eq!(
        solids.socket_models(assets(), 1, 1).err(),
        Some("A-socket-lamps-order: call socket_models(...), then socket_lamps()")
    );
}

#[test]
fn ordinary_lamps_on_sockets_are_refused_before_installing_hooks() {
    let (mut solids, _) = Solids::new().socket_models(assets(), 1, 1).unwrap();
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| solids.lamps()));
    assert!(solids.lamps.is_none());
    let refused = refused.expect_err("ordinary lamps must refuse sockets");
    let message = refused
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| refused.downcast_ref::<String>().map(String::as_str))
        .unwrap();
    assert_eq!(message, "A-socket-lamps: use socket_lamps()");
}

#[test]
fn ordinary_lamps_install_only_the_ordinary_table() {
    assert!(HOOKS.socket_frame.is_none());
    let mut rigid = Solids::new();
    rigid.lamps();
    assert!(std::ptr::eq(rigid.lamps.unwrap().1, &HOOKS));
    for lamps_first in [false, true] {
        let mut solids = Solids::new();
        if lamps_first {
            solids.lamps();
        }
        let (mut solids, _) = solids.animated_models(assets(), 1, 1).unwrap();
        if !lamps_first {
            solids.lamps();
        }
        assert!(std::ptr::eq(solids.lamps.unwrap().1, &HOOKS));
    }
}

#[test]
fn socket_lamps_require_sockets_before_installing_hooks() {
    let (mut solids, _) = Solids::new().animated_models(assets(), 1, 1).unwrap();
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| solids.socket_lamps()));
    assert!(solids.lamps.is_none());
    let refused = refused.expect_err("socket lamps must require sockets");
    let message = refused
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| refused.downcast_ref::<String>().map(String::as_str))
        .unwrap();
    assert_eq!(
        message,
        "A-socket-lamps-missing: call socket_models(...), then socket_lamps()"
    );
}

#[test]
fn socket_lamps_install_only_the_socket_table() {
    let (mut solids, _) = Solids::new().socket_models(assets(), 1, 1).unwrap();
    assert!(solids.lamps.is_none());
    solids.socket_lamps();
    let hooks = solids.lamps.unwrap().1;
    assert!(hooks.socket_frame.is_some());
    assert!(!std::ptr::eq(hooks, &HOOKS));
    assert!(!std::ptr::fn_addr_eq(hooks.frame, HOOKS.frame));
}
