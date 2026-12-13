use exact_core_eval::{native_props, untyped};
use exact_plan::Value;

#[test]
fn writes_and_native_props_preserve_string_bytes() {
    let controls: String = ('\0'..=' ').collect();
    let escaped = concat!(
        r"\u0000\u0001\u0002\u0003\u0004\u0005\u0006\u0007\u0008\t\n\u000b\u000c\r\u000e\u000f",
        r"\u0010\u0011\u0012\u0013\u0014\u0015\u0016\u0017\u0018\u0019\u001a\u001b\u001c\u001d\u001e\u001f ",
    );
    let preview = "Résumé 🏔️ e\u{301} 次回 / ".repeat(256);
    for (text, expected) in [
        ("", ""),
        ("\"\\\n\r\t", r#"\"\\\n\r\t"#),
        (&controls, escaped),
        (&preview, preview.as_str()),
        ("🦉\0mañana\\中\"א\n", r#"🦉\u0000mañana\\中\"א\n"#),
    ] {
        let mut record = String::from("prefix:");
        untyped(
            &Value::record(vec![Value::str(text), Value::str("")]),
            &mut record,
        );
        assert_eq!(record, format!(r#"prefix:["{expected}",""]"#));
        let props = native_props::serialize(&[Value::str(text), Value::str(text)]).unwrap();
        assert_eq!(props, format!(r#"{{"{expected}":"{expected}"}}"#));
    }
}
