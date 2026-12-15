use super::{c_void, Viewport};

#[derive(Clone)]
pub struct AppHandle {
    pub(super) app: alloc::sync::Arc<exact_core_engine::ExactApp>,
    #[cfg(exact_host_appkit)]
    pub(super) window_name: Option<String>,
}

/// # Safety
/// The caller owns a live app handle for this call. Clone before handing off to a worker.
pub unsafe fn retain_app(raw: *mut c_void) -> Option<AppHandle> {
    raw.cast::<AppHandle>().as_ref().cloned()
}

/// Construct and register one window on its engine's owning thread.
pub fn styled_window(
    handle: AppHandle,
    id: u64,
    primary: bool,
    rooted: bool,
    viewport: Viewport,
    platform: Box<dyn exact_engine_api::StyledPlatform>,
    wake: impl Fn() + Send + Sync + 'static,
) -> Result<crate::CoreEngine, String> {
    let app = handle.app;
    let mut engine = crate::exact_engine_selected::engine_styled_in_app(
        app.clone(),
        id,
        platform,
        viewport,
        crate::exact_engine_selected::COLUMN,
    )?;
    engine.set_rooted(rooted);
    engine.attach_app(app, primary, wake);
    #[cfg(exact_host_appkit)]
    if let Some(name) = handle.window_name {
        engine.set_window_name(name);
    }
    Ok(engine)
}

/// A launch handle shares the app but binds one immutable window name. Each
/// worker can claim its own copy without racing another window's launch.
///
/// # Safety
/// `raw` is a live app handle and `bytes` is readable for `len`. Release
/// the returned handle with `exact_app_destroy` after creating the session.
#[cfg(exact_host_appkit)]
#[no_mangle]
pub unsafe extern "C" fn exact_app_for_window(
    raw: *mut c_void,
    bytes: *const u8,
    len: usize,
) -> *mut c_void {
    let (Some(mut handle), Ok(name)) = (retain_app(raw), super::read(bytes, len)) else {
        return core::ptr::null_mut();
    };
    handle.window_name = Some(name.to_owned());
    Box::into_raw(Box::new(handle)).cast()
}
