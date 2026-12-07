#![cfg(feature = "telemetry")]

use pseudolearn_aot_rt::*;
use pseudolearn_diagnostics::DiagnosticCode;
use std::io::Cursor;

type Site = fn(&mut AotSession) -> Result<u64, String>;

fn session_with(cells: u64) -> AotSession {
    AotSession::new(
        AotConfig {
            limits: AotLimits {
                cells,
                ..AotLimits::default()
            },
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
            input: Box::new(Cursor::new(b"hola\n".to_vec())),
            output: Box::new(std::io::sink()),
        },
    )
}

fn session() -> AotSession {
    session_with(AotLimits::default().cells)
}

fn root_builds(session: &AotSession) -> u64 {
    session.engine().statistics().root_builds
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

fn measured(
    session: &mut AotSession,
    entry: impl FnOnce(&mut AotSession) -> u32,
) -> Result<u64, String> {
    let before = root_builds(session);
    let status = entry(session);
    expect_continue(session, status)?;
    root_builds(session)
        .checked_sub(before)
        .ok_or_else(|| "root builds decreased".to_owned())
}

fn literal_site(session: &mut AotSession) -> Result<u64, String> {
    measured(session, |session| {
        let content = "fresh literal";
        rt_aot_text_literal(
            session.context_pointer(),
            0,
            content.as_ptr(),
            content.len(),
        )
    })
}

fn concat_site(session: &mut AotSession) -> Result<u64, String> {
    let (left, right) = (literal(session, "ab")?, literal(session, "cd")?);
    measured(session, |session| {
        rt_aot_text_concat(session.context_pointer(), 0, left, right)
    })
}

fn format_site(session: &mut AotSession) -> Result<u64, String> {
    measured(session, |session| {
        rt_aot_text_format(session.context_pointer(), 0, 42, KIND_INTEGER)
    })
}

fn quote_site(session: &mut AotSession) -> Result<u64, String> {
    let text = u32::try_from(literal(session, "a\"b")?).map_err(|error| error.to_string())?;
    measured(session, |session| {
        rt_aot_text_quote(session.context_pointer(), 0, text)
    })
}

fn read_site(session: &mut AotSession) -> Result<u64, String> {
    measured(session, |session| {
        rt_aot_read(session.context_pointer(), 0, KIND_REFERENCE)
    })
}

fn effect_site(
    session: &mut AotSession,
    identity: &str,
    arguments: &[u64],
    cell_kind: u32,
) -> Result<u64, String> {
    let descriptor = effect_operation_index(identity).ok_or("unknown operation")?;
    let status = rt_aot_cell_local(session.context_pointer(), 0, cell_kind);
    let cell = expect_continue(session, status)?;
    let mut buffer = vec![0, 0, 0];
    buffer.extend_from_slice(arguments);
    buffer.push(cell);
    measured(session, |session| {
        rt_aot_effect_call(
            session.context_pointer(),
            0,
            descriptor,
            buffer.as_mut_ptr(),
        )
    })
}

fn scalar_reply_site(session: &mut AotSession) -> Result<u64, String> {
    let (text, part) = (literal(session, "abc")?, literal(session, "b")?);
    effect_site(session, "contains", &[text, part], KIND_BOOLEAN)
}

fn text_reply_site(session: &mut AotSession) -> Result<u64, String> {
    let text = literal(session, "  padded  ")?;
    effect_site(session, "trim", &[text], KIND_REFERENCE)
}

const BOUNDED_SITES: [(&str, Site); 7] = [
    ("literal", literal_site),
    ("concat", concat_site),
    ("format", format_site),
    ("quote", quote_site),
    ("read", read_site),
    ("scalar reply", scalar_reply_site),
    ("text reply", text_reply_site),
];

#[test]
fn bounded_sites_build_no_roots_when_no_collection_can_happen() -> Result<(), String> {
    for (name, site) in BOUNDED_SITES {
        let mut session = session();
        assert_eq!(site(&mut session)?, 0, "{name}");
    }
    Ok(())
}

#[test]
fn bounded_sites_build_roots_under_forced_collection() -> Result<(), String> {
    for (name, site) in BOUNDED_SITES {
        let mut session = session();
        session.engine_mut().force_collection();
        assert!(site(&mut session)? > 0, "{name}");
    }
    Ok(())
}

#[test]
fn a_reply_without_a_static_bound_still_builds_roots() -> Result<(), String> {
    let mut session = session();
    let (text, separator) = (literal(&mut session, "a,b")?, literal(&mut session, ",")?);
    let builds = effect_site(&mut session, "split", &[text, separator], KIND_REFERENCE)?;
    assert!(builds > 0);
    Ok(())
}

#[test]
fn concatenation_filling_the_budget_exactly_builds_no_roots() -> Result<(), String> {
    let mut session = session_with(2);
    assert_eq!(concat_site(&mut session)?, 0);
    Ok(())
}

#[test]
fn concatenation_exceeding_the_budget_builds_roots() -> Result<(), String> {
    let mut session = session_with(3);
    concat_site(&mut session)?;
    assert!(concat_site(&mut session)? > 0);
    let mut exhausted = session_with(1);
    let (left, right) = (
        literal(&mut exhausted, "ab")?,
        literal(&mut exhausted, "cd")?,
    );
    let status = rt_aot_text_concat(exhausted.context_pointer(), 0, left, right);
    assert_eq!(status, STATUS_FAILED);
    assert!(root_builds(&exhausted) > 0);
    Ok(())
}
