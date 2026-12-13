use super::*;

fn check(vm: &mut Vm, value: JsValue, expected: &str, units: usize) {
    let frame = PlanValue::str(expected).to_bytes();
    let fuel = 3 + units as u64;
    for shape in [None, Some(&Shape::String)] {
        for limit in [frame.len(), frame.len() * 3] {
            vm.set_fuel_budget(fuel + 1);
            let start = vm.fuel_spent();
            let bytes = encode_js_reply_to_plan_bytes(
                vm,
                value,
                shape,
                limit,
                #[cfg(debug_assertions)]
                None,
            )
            .unwrap();
            assert_eq!(bytes, frame);
            assert_eq!(vm.fuel_spent() - start, fuel);
        }

        vm.set_fuel_budget(fuel + 1);
        let mut writer = ReplyWriter::new(frame.len());
        writer.push(3).unwrap();
        let err = write_reply_string(vm, value, &mut writer).unwrap_err();
        assert!(
            matches!(err, ReplyDecodeErr::Fault(RuntimeFault::MemoryLimitExceeded { limit_bytes }) if limit_bytes == frame.len())
        );
        assert_eq!(writer.out, [3]);
    }
}

#[test]
fn reply_text_matches_plan_bytes_and_charges_code_units() {
    let mut vm = Vm::new(ibex_vm::VmConfig::default()).unwrap();
    for text in [
        "",
        "Inbox",
        "A\0ÿé",
        "日程 🏔️",
        "A\u{301}\u{7ff}\u{800}\u{ffff}",
    ] {
        let value = JsValue::from_string(vm.alloc_str(text).unwrap());
        check(&mut vm, value, text, text.encode_utf16().count());
    }
    let latin = JsValue::from_string(vm.alloc_ascii(b"\x00\x80\xe9\xff").unwrap());
    check(&mut vm, latin, "\0\u{80}éÿ", 4);
    let long = "Memo 🏔️ and 日程. ".repeat(1024);
    let external = JsValue::from_string(vm.alloc_str(&long).unwrap());
    check(&mut vm, external, &long, long.encode_utf16().count());
    for n in 0..=32 {
        let mut units = vec![b'a' as u16; 64 + n];
        units.extend([0xd83e, 0xdd89, 0xd800, 0xd800, 0xdc00, 0xdfff, 0x80, 0x20ac]);
        units.extend("leading and trailing ASCII".encode_utf16());
        units.push(0xdfff);
        let value = JsValue::from_string(vm.alloc_utf16(&units).unwrap());
        check(
            &mut vm,
            value,
            &String::from_utf16_lossy(&units),
            units.len(),
        );
    }
}

#[test]
fn mixed_utf16_is_written_into_the_reply_when_there_is_room() {
    let mut writer = ReplyWriter::new(1024);
    writer.push(3).unwrap();
    let text = "Order 18 is ready for pickup. 🗻 现在就去. After 5 works too.";
    let raw: Vec<_> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let expected = PlanValue::str(text).to_bytes();
    assert!(writer.try_utf16(&raw));
    assert_eq!(writer.out[0], 3);
    assert_eq!(&writer.out[1..], expected);

    let mut tight = ReplyWriter::new(expected.len() - 1);
    assert!(!tight.try_utf16(&raw));
    assert!(tight.out.is_empty());
}
