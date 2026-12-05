use pseudolearn_aot_rt::*;
use pseudolearn_diagnostics::DiagnosticCode;
use std::io::Cursor;

const INTEGER_ARRAY_OF_RANK_ONE: u32 = KIND_INTEGER | (1 << RANK_SHIFT);

fn site(code: DiagnosticCode) -> FaultSite {
    FaultSite {
        lexeme: String::new(),
        code,
        range: SourceRange {
            source_id: 0,
            start_line: 2,
            start_column: 1,
            end_line: 2,
            end_column: 4,
        },
    }
}

fn session() -> AotSession {
    AotSession::new(
        AotConfig {
            limits: AotLimits::default(),
            seed: 11,
            boolean_words: BooleanWords {
                truth: "verdadero".to_owned(),
                falsity: "falso".to_owned(),
            },
        },
        vec![site(DiagnosticCode::InternalFault)],
        AotStreams {
            input: Box::new(Cursor::new(Vec::new())),
            output: Box::new(std::io::sink()),
        },
    )
}

#[derive(Debug, PartialEq)]
struct PublishedWindow {
    heap_words: usize,
    heap_used: u64,
    heap_limit: u64,
    heap_ordinal: u64,
    room_cells: i64,
    room_threshold: i64,
    free_size_mask: u64,
    pending_length: u64,
    cells_length: u64,
}

fn window(session: &AotSession) -> PublishedWindow {
    let context = session.context();
    PublishedWindow {
        heap_words: context.heap_words_pointer.addr(),
        heap_used: context.heap_used,
        heap_limit: context.heap_limit,
        heap_ordinal: context.heap_ordinal,
        room_cells: context.room_cells,
        room_threshold: context.room_threshold,
        free_size_mask: context.free_size_mask,
        pending_length: context.pending_length,
        cells_length: context.cells_length,
    }
}

fn allocate_arrays(session: &mut AotSession, extents: &[i64]) -> Result<(), String> {
    for extent in extents {
        let dimensions = [*extent];
        let status = rt_aot_array_new(
            session.context_pointer(),
            0,
            INTEGER_ARRAY_OF_RANK_ONE,
            dimensions.as_ptr(),
        );
        if status != STATUS_CONTINUE {
            return Err(format!("allocation of {extent} failed with {status}"));
        }
    }
    Ok(())
}

fn fault_code(session: &AotSession) -> Option<DiagnosticCode> {
    session.engine().fault().and_then(|record| record.code)
}

#[test]
fn successful_leaf_entries_keep_the_published_window() -> Result<(), String> {
    let mut session = session();
    allocate_arrays(&mut session, &[3, 8, 1])?;
    let before = window(&session);
    let live = pseudolearn_runtime::heap_live_cells(session.engine().heap());
    let context = session.context_pointer();
    assert_eq!(
        rt_aot_math_unary(context, 0, MATH_EXPONENTIAL, 0.0_f64.to_bits()),
        STATUS_CONTINUE
    );
    assert_eq!(f64::from_bits(session.context().result_word), 1.0);
    assert_eq!(rt_aot_random_below(context, 0, 10), STATUS_CONTINUE);
    assert_eq!(rt_aot_random_real(context, 0), STATUS_CONTINUE);
    assert_eq!(rt_aot_random_between(context, 0, -2, 2), STATUS_CONTINUE);
    assert_eq!(window(&session), before);
    assert_eq!(
        pseudolearn_runtime::heap_live_cells(session.engine().heap()),
        live
    );
    assert!(session.engine().fault().is_none());
    Ok(())
}

#[test]
fn a_failing_leaf_entry_reports_its_own_fault_without_touching_the_heap() -> Result<(), String> {
    let mut session = session();
    allocate_arrays(&mut session, &[2, 2])?;
    let before = window(&session);
    let live = pseudolearn_runtime::heap_live_cells(session.engine().heap());
    let status = rt_aot_random_below(session.context_pointer(), 0, 0);
    assert_eq!(status, STATUS_FAILED);
    assert_eq!(
        fault_code(&session),
        Some(DiagnosticCode::InvalidRandomBound)
    );
    assert_eq!(session.context().fault_status, STATUS_FAILED);
    assert_eq!(
        pseudolearn_runtime::heap_live_cells(session.engine().heap()),
        live
    );
    assert_eq!(window(&session).heap_ordinal, before.heap_ordinal);
    Ok(())
}

#[test]
fn a_leaf_entry_on_a_fresh_session_needs_no_prior_allocation() {
    let mut session = session();
    let before = window(&session);
    let status = rt_aot_math_unary(session.context_pointer(), 0, MATH_COSINE, 0.0_f64.to_bits());
    assert_eq!(status, STATUS_CONTINUE);
    assert_eq!(f64::from_bits(session.context().result_word), 1.0);
    assert_eq!(window(&session), before);
}

#[test]
fn a_leaf_entry_rejects_a_null_context() {
    assert_eq!(
        rt_aot_math_unary(std::ptr::null_mut(), 0, MATH_SINE, 1.0_f64.to_bits()),
        STATUS_FAILED
    );
}
