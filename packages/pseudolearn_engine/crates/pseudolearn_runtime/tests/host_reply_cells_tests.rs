use pseudolearn_abi::IoErrorKind;
use pseudolearn_runtime::{
    DateTimeValue, EffectOperation, EffectValueKind, HostCapability, HostFailure, HostReply,
    HostValue, HttpMethod, JsonFailure, JsonResultValue, MemoryError, MemoryOptions,
    heap_allocated_cells, host_reply_words, reply_cells_bound, text_cells,
};

fn operation(result: EffectValueKind, fallible: bool) -> EffectOperation {
    EffectOperation {
        id: 0,
        identity: "reply_cells_probe",
        family: "probe",
        receiver: None,
        spanish: "sonda",
        english: "probe",
        parameters: &[],
        result,
        effect: true,
        fallible,
        spanish_aliases: &[],
        english_aliases: &[],
    }
}

fn committed(value: HostValue) -> HostReply {
    HostReply::Committed(value)
}

fn failure(code: &str, uncertain: bool) -> HostReply {
    let failure = HostFailure {
        code: code.to_owned(),
        uncertain,
    };
    if uncertain {
        HostReply::Uncertain(failure)
    } else {
        HostReply::Failed(failure)
    }
}

fn json_error() -> HostValue {
    HostValue::JsonResult(JsonResultValue::Error(JsonFailure {
        code: "invalidSyntax".to_owned(),
        line: 1,
        column: 2,
    }))
}

fn date_time() -> DateTimeValue {
    DateTimeValue {
        nanos: 0,
        offset_seconds: 0,
    }
}

fn non_allocating_replies() -> Vec<(HostReply, EffectOperation)> {
    vec![
        (
            committed(HostValue::Integer(-7)),
            operation(EffectValueKind::Integer, false),
        ),
        (
            committed(HostValue::Real(0)),
            operation(EffectValueKind::Real, false),
        ),
        (
            committed(HostValue::Boolean(true)),
            operation(EffectValueKind::Boolean, true),
        ),
        (
            committed(HostValue::HttpMethod(HttpMethod::Patch)),
            operation(EffectValueKind::HttpMethod, false),
        ),
        (
            committed(HostValue::JsonKind(3)),
            operation(EffectValueKind::JsonKind, false),
        ),
        (
            committed(HostValue::OptionalBoolean(Some(false))),
            operation(EffectValueKind::OptionalBoolean, false),
        ),
        (
            committed(HostValue::OptionalInteger(None)),
            operation(EffectValueKind::OptionalInteger, false),
        ),
        (
            committed(HostValue::OptionalReal(Some(1))),
            operation(EffectValueKind::OptionalReal, false),
        ),
        (
            committed(HostValue::OptionalText(None)),
            operation(EffectValueKind::OptionalText, true),
        ),
        (
            committed(HostValue::OptionalJsonValue(None)),
            operation(EffectValueKind::OptionalJsonValue, false),
        ),
        (
            committed(HostValue::OptionalDateTime(None)),
            operation(EffectValueKind::OptionalDateTime, false),
        ),
        (
            committed(json_error()),
            operation(EffectValueKind::JsonResult, true),
        ),
    ]
}

fn text_replies() -> Vec<(HostReply, EffectOperation, u64)> {
    vec![
        (
            committed(HostValue::Text(String::new())),
            operation(EffectValueKind::Text, false),
            0,
        ),
        (
            committed(HostValue::Text("12345678".to_owned())),
            operation(EffectValueKind::Text, true),
            8,
        ),
        (
            committed(HostValue::Text("123456789".to_owned())),
            operation(EffectValueKind::Text, false),
            9,
        ),
        (
            committed(HostValue::Text("ñandú🦀".to_owned())),
            operation(EffectValueKind::Text, false),
            6,
        ),
        (
            committed(HostValue::OptionalText(Some("é".repeat(17)))),
            operation(EffectValueKind::OptionalText, false),
            17,
        ),
        (
            committed(HostValue::OptionalText(Some(String::new()))),
            operation(EffectValueKind::OptionalText, true),
            0,
        ),
    ]
}

fn failure_replies() -> Vec<(HostReply, EffectOperation, u64)> {
    let fallible = operation(EffectValueKind::Text, true);
    IoErrorKind::ALL
        .iter()
        .enumerate()
        .map(|(position, kind)| {
            let code = kind.code();
            let points = u64::try_from(code.chars().count()).unwrap_or(u64::MAX);
            (failure(code, position.is_multiple_of(2)), fallible, points)
        })
        .collect()
}

fn assert_bound_covers_growth(
    reply: &HostReply,
    operation: &EffectOperation,
    bound: u64,
) -> Result<u64, MemoryError> {
    let mut heap = pseudolearn_runtime::Heap::new(MemoryOptions::default());
    host_reply_words(&mut heap, reply, (operation, 0), &[])?;
    let growth = heap_allocated_cells(&heap);
    assert!(growth <= bound);
    Ok(growth)
}

#[test]
fn non_allocating_replies_are_bounded_by_zero_cells() -> Result<(), MemoryError> {
    for (reply, operation) in non_allocating_replies() {
        assert_eq!(reply_cells_bound(&reply)?, Some(0));
        assert_bound_covers_growth(&reply, &operation, 0)?;
    }
    Ok(())
}

#[test]
fn text_replies_are_bounded_by_their_code_points() -> Result<(), MemoryError> {
    for (reply, operation, points) in text_replies() {
        let expected = text_cells(points)?;
        assert_eq!(reply_cells_bound(&reply)?, Some(expected));
        assert_eq!(
            assert_bound_covers_growth(&reply, &operation, expected)?,
            expected
        );
    }
    Ok(())
}

#[test]
fn failure_codes_are_bounded_as_texts() -> Result<(), MemoryError> {
    for (reply, operation, points) in failure_replies() {
        let expected = text_cells(points)?;
        assert_eq!(reply_cells_bound(&reply)?, Some(expected));
        assert_eq!(
            assert_bound_covers_growth(&reply, &operation, expected)?,
            expected
        );
    }
    Ok(())
}

#[test]
fn multi_byte_failure_codes_count_code_points() -> Result<(), MemoryError> {
    let code = "año🦀".repeat(3);
    assert_eq!(
        reply_cells_bound(&failure(&code, false))?,
        Some(text_cells(12)?)
    );
    assert_eq!(
        reply_cells_bound(&failure(&code, true))?,
        Some(text_cells(12)?)
    );
    assert_eq!(reply_cells_bound(&failure("", true))?, Some(1));
    Ok(())
}

#[test]
fn replies_without_a_cheap_bound_report_none() -> Result<(), MemoryError> {
    let capability = HostCapability {
        slot: 1,
        generation: 1,
        rights: 1,
        kind: 1,
    };
    let unbounded = [
        HostValue::JsonValue("{}".to_owned()),
        HostValue::JsonResult(JsonResultValue::Value("[1]".to_owned())),
        HostValue::OptionalJsonValue(Some("null".to_owned())),
        HostValue::Bytes(Vec::new()),
        HostValue::Bytes(vec![1, 2, 3]),
        HostValue::TextList(Vec::new()),
        HostValue::TextList(vec!["a".to_owned()]),
        HostValue::DateTime(date_time()),
        HostValue::OptionalDateTime(Some(date_time())),
        HostValue::Capability(capability),
    ];
    for value in unbounded {
        assert_eq!(reply_cells_bound(&committed(value))?, None);
    }
    Ok(())
}

#[test]
fn the_bound_holds_when_the_reply_is_rejected() -> Result<(), MemoryError> {
    let reply = failure("not_a_known_code", false);
    assert_eq!(reply_cells_bound(&reply)?, Some(text_cells(16)?));
    let mut heap = pseudolearn_runtime::Heap::new(MemoryOptions::default());
    let fallible = operation(EffectValueKind::Text, true);
    assert_eq!(
        host_reply_words(&mut heap, &reply, (&fallible, 0), &[]),
        Err(MemoryError::Internal)
    );
    assert_eq!(heap_allocated_cells(&heap), 0);
    Ok(())
}
