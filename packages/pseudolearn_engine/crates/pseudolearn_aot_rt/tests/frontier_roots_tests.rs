use pseudolearn_aot_rt::*;
use pseudolearn_diagnostics::DiagnosticCode;
use pseudolearn_runtime::{
    Handle, HostReply, HostValue, TextPart, concat_cells, heap_allocated_cells, reply_cells_bound,
    text_cells, text_content,
};
use std::io::Cursor;

fn session_reading(input: &str) -> AotSession {
    AotSession::new(
        AotConfig {
            limits: AotLimits::default(),
            seed: 7,
            boolean_words: BooleanWords {
                truth: "verdadero".to_owned(),
                falsity: "falso".to_owned(),
            },
        },
        vec![FaultSite {
            lexeme: String::new(),
            code: DiagnosticCode::InternalFault,
            range: SourceRange::default(),
        }],
        AotStreams {
            input: Box::new(Cursor::new(input.as_bytes().to_vec())),
            output: Box::new(std::io::sink()),
        },
    )
}

fn allocated(session: &AotSession) -> u64 {
    heap_allocated_cells(session.engine().heap())
}

fn expect_continue(session: &AotSession, status: u32) -> Result<u64, String> {
    if status == STATUS_CONTINUE {
        return Ok(session.context().result_word);
    }
    Err(format!("entry failed: {:?}", session.engine().fault()))
}

fn literal(session: &mut AotSession, content: &str) -> Result<u64, String> {
    let pointer = session.context_pointer();
    let status = rt_aot_text_literal(pointer, 0, content.as_ptr(), content.len());
    expect_continue(session, status)
}

fn handle_of(word: u64) -> Result<Handle, String> {
    u32::try_from(word)
        .map(Handle)
        .map_err(|_| format!("word {word} is not a handle"))
}

fn content_of(session: &AotSession, word: u64) -> Result<String, String> {
    text_content(session.engine().heap(), handle_of(word)?)
        .map(str::to_owned)
        .map_err(|error| format!("{error:?}"))
}

fn points(text: &str) -> Result<u64, String> {
    u64::try_from(text.chars().count()).map_err(|error| error.to_string())
}

fn allocation_of(
    session: &mut AotSession,
    entry: impl FnOnce(&mut AotSession) -> u32,
) -> Result<(u64, u64), String> {
    let before = allocated(session);
    let status = entry(session);
    let word = expect_continue(session, status)?;
    let delta = allocated(session)
        .checked_sub(before)
        .ok_or("allocated cells decreased")?;
    Ok((word, delta))
}

#[test]
fn concatenation_never_allocates_more_than_its_bound() -> Result<(), String> {
    let mut session = session_reading("");
    let cases = [("", ""), ("abcdefgh", ""), ("abcd", "efghi"), ("añ", "😀b")];
    for (left, right) in cases {
        let (left_word, right_word) = (literal(&mut session, left)?, literal(&mut session, right)?);
        let parts = (
            TextPart::Text(handle_of(left_word)?),
            TextPart::Text(handle_of(right_word)?),
        );
        let bound = concat_cells(session.engine().heap(), parts.0, parts.1)
            .map_err(|error| format!("{error:?}"))?;
        let (word, delta) = allocation_of(&mut session, |session| {
            rt_aot_text_concat(session.context_pointer(), 0, left_word, right_word)
        })?;
        assert!(delta <= bound && delta > 0);
        assert_eq!(content_of(&session, word)?, format!("{left}{right}"));
    }
    Ok(())
}

#[test]
fn concatenation_with_a_character_operand_stays_within_its_bound() -> Result<(), String> {
    let mut session = session_reading("");
    let left = literal(&mut session, "abcdefgh")?;
    let parts = (TextPart::Text(handle_of(left)?), TextPart::Character('ñ'));
    let bound = concat_cells(session.engine().heap(), parts.0, parts.1)
        .map_err(|error| format!("{error:?}"))?;
    let right = u64::from(u32::from('ñ')) | CHARACTER_OPERAND_FLAG;
    let (word, delta) = allocation_of(&mut session, |session| {
        rt_aot_text_concat(session.context_pointer(), 0, left, right)
    })?;
    assert_eq!((delta, bound), (3, 3));
    assert_eq!(content_of(&session, word)?, "abcdefghñ");
    Ok(())
}

#[test]
fn formatting_never_allocates_more_than_the_rendered_text_bound() -> Result<(), String> {
    let mut session = session_reading("");
    let cases = [
        (u64::from_ne_bytes(i64::MIN.to_ne_bytes()), KIND_INTEGER),
        (0, KIND_INTEGER),
        (1.5_f64.to_bits(), KIND_REAL),
        (1, KIND_BOOLEAN),
        (u64::from(u32::from('😀')), KIND_CHARACTER),
    ];
    for (value, kind) in cases {
        let (word, delta) = allocation_of(&mut session, |session| {
            rt_aot_text_format(session.context_pointer(), 0, value, kind)
        })?;
        let bound = text_cells(points(&content_of(&session, word)?)?)
            .map_err(|error| format!("{error:?}"))?;
        assert!(delta <= bound && delta > 0);
    }
    Ok(())
}

#[test]
fn literal_materialization_counts_no_cells_and_reuses_the_cached_handle() -> Result<(), String> {
    let mut session = session_reading("");
    let (first, delta) = allocation_of(&mut session, |session| {
        let content = "literal";
        rt_aot_text_literal(
            session.context_pointer(),
            0,
            content.as_ptr(),
            content.len(),
        )
    })?;
    assert_eq!(delta, 0);
    assert_eq!(literal(&mut session, "literal")?, first);
    assert_eq!(literal(&mut session, "")?, literal(&mut session, "")?);
    Ok(())
}

#[test]
fn quoting_never_allocates_more_than_the_quote_bound() -> Result<(), String> {
    let mut session = session_reading("");
    let cases = [
        "",
        "plain",
        "a\"b\\c",
        "line\nbreak\ttab\r",
        "\u{1}\u{7f}",
        "ñ😀",
    ];
    for text in cases {
        let word = literal(&mut session, text)?;
        let handle = handle_of(word)?;
        let bound = pseudolearn_library::quote_cells_bound(session.engine().heap(), handle)
            .map_err(|error| format!("{error:?}"))?;
        let (quoted, delta) = allocation_of(&mut session, |session| {
            rt_aot_text_quote(session.context_pointer(), 0, handle.0)
        })?;
        assert!(delta <= bound && delta > 0);
        assert!(content_of(&session, quoted)?.starts_with('"'));
    }
    Ok(())
}

#[test]
fn quoting_a_missing_text_fails_without_allocating() {
    let mut session = session_reading("");
    let before = allocated(&session);
    let status = rt_aot_text_quote(session.context_pointer(), 0, 999_999);
    assert_eq!(status, STATUS_FAILED);
    assert_eq!(allocated(&session), before);
}

#[test]
fn reading_text_never_allocates_more_than_the_line_bound() -> Result<(), String> {
    let lines = ["héllo wörld", "", "abcdefghi"];
    let mut session = session_reading(&format!("{}\n", lines.join("\n")));
    for line in lines {
        let (word, delta) = allocation_of(&mut session, |session| {
            rt_aot_read(session.context_pointer(), 0, KIND_REFERENCE)
        })?;
        let bound = text_cells(points(line)?).map_err(|error| format!("{error:?}"))?;
        assert!(delta <= bound && delta > 0);
        assert_eq!(content_of(&session, word)?, line);
    }
    Ok(())
}

fn local_effect(
    session: &mut AotSession,
    identity: &str,
    arguments: &[u64],
    cell_kind: u32,
) -> Result<(u32, u32), String> {
    let descriptor = effect_operation_index(identity).ok_or("unknown operation")?;
    let status = rt_aot_cell_local(session.context_pointer(), 0, cell_kind);
    let cell =
        u32::try_from(expect_continue(session, status)?).map_err(|error| error.to_string())?;
    let mut buffer = vec![0, 0, 0];
    buffer.extend_from_slice(arguments);
    buffer.push(u64::from(cell));
    let pointer = session.context_pointer();
    Ok((
        rt_aot_effect_call(pointer, 0, descriptor, buffer.as_mut_ptr()),
        cell,
    ))
}

fn load(session: &mut AotSession, cell: u32) -> Result<u64, String> {
    let status = rt_aot_cell_load(session.context_pointer(), 0, cell);
    expect_continue(session, status)
}

#[test]
fn a_text_effect_reply_never_allocates_more_than_its_reply_bound() -> Result<(), String> {
    let mut session = session_reading("");
    let text = literal(&mut session, "añbcd")?;
    let reply = HostReply::Committed(HostValue::Text("ñb".to_owned()));
    let bound = reply_cells_bound(&reply)
        .map_err(|error| format!("{error:?}"))?
        .ok_or("text replies must have a bound")?;
    let before = allocated(&session);
    let (status, cell) = local_effect(&mut session, "substring", &[text, 1, 2], KIND_REFERENCE)?;
    expect_continue(&session, status)?;
    let delta = allocated(&session).saturating_sub(before);
    assert!(delta <= bound && delta > 0);
    let word = load(&mut session, cell)?;
    assert_eq!(content_of(&session, word)?, "ñb");
    Ok(())
}

#[test]
fn a_scalar_effect_reply_allocates_nothing() -> Result<(), String> {
    let mut session = session_reading("");
    let text = literal(&mut session, "abc")?;
    let part = literal(&mut session, "b")?;
    let before = allocated(&session);
    let (status, cell) = local_effect(&mut session, "contains", &[text, part], KIND_BOOLEAN)?;
    expect_continue(&session, status)?;
    assert_eq!(allocated(&session), before);
    assert_eq!(load(&mut session, cell)?, 1);
    Ok(())
}

#[test]
fn a_failing_effect_reply_allocates_nothing() -> Result<(), String> {
    let mut session = session_reading("");
    let text = literal(&mut session, "abc")?;
    let before = allocated(&session);
    let (status, _) = local_effect(&mut session, "substring", &[text, 2, 9], KIND_REFERENCE)?;
    assert_eq!(status, STATUS_FAILED);
    assert_eq!(allocated(&session), before);
    let null_call = rt_aot_effect_call(session.context_pointer(), 0, 0, std::ptr::null_mut());
    assert_eq!(null_call, STATUS_FAILED);
    Ok(())
}
