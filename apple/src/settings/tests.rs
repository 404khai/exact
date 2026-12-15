use super::*;

struct Cleanup(CFString);

impl Drop for Cleanup {
    fn drop(&mut self) {
        // SAFETY: A null value removes this test's process-specific preference.
        unsafe {
            CFPreferencesSetAppValue(
                self.0.as_concrete_TypeRef(),
                std::ptr::null(),
                kCFPreferencesCurrentApplication,
            );
        }
    }
}

#[test]
fn settings_read_only_the_current_app_and_keep_the_last_bounded_value() {
    let mut plan = contract::compile(
        "component App\n  state items: string[2] = [] persist\n  view\n    text `${items.length}`\n",
    )
    .unwrap();
    let id = SlotsId(0);
    let store = Preferences {
        bundle: "app.example".into(),
    };
    plan.app_id = store.bundle.clone();
    assert_eq!(
        store.key(&plan, id).unwrap().to_string(),
        "exact.state.items"
    );
    plan.app_id.clear();
    assert!(store.key(&plan, id).is_none());
    plan.app_id = format!("test.settings.{}", std::process::id());
    let key = Cleanup(store.key(&plan, id).unwrap());
    let value = Value::List(vec![Value::str("🌱"), Value::str("day")].into());
    store.save(&plan, id, &value);
    assert_eq!(store.load(&plan, id).as_ref(), Some(&value));
    let oversized = Value::List(vec![Value::str(&"ø".repeat(PERSIST_LIMIT))].into());
    store.save(&plan, id, &oversized);
    assert_eq!(store.load(&plan, id).as_ref(), Some(&value));
    let wrong = CFString::new("false");
    // SAFETY: Both CFStrings are live for this call.
    unsafe {
        CFPreferencesSetAppValue(
            key.0.as_concrete_TypeRef(),
            wrong.as_CFTypeRef(),
            kCFPreferencesCurrentApplication,
        );
    }
    assert_eq!(store.load(&plan, id), None);
    store.save(&plan, id, &value);
    plan.app_id.push_str(".other");
    assert_eq!(store.load(&plan, id), None);
}
