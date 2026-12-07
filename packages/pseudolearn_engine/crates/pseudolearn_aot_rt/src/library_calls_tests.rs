use crate::{
    AotConfig, AotLimits, AotSession, AotStreams, BooleanWords, FaultSite, KIND_BOOLEAN,
    KIND_REFERENCE, STATUS_CONTINUE, SourceRange, effect_operation_index, rt_aot_cell_load,
    rt_aot_cell_local, rt_aot_effect_call, rt_aot_library_call, rt_aot_text_literal,
};
use pseudolearn_diagnostics::DiagnosticCode;
use std::io::Cursor;

fn session() -> AotSession {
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
            input: Box::new(Cursor::new(Vec::new())),
            output: Box::new(std::io::sink()),
        },
    )
}

fn new_cell(session: &mut AotSession, kind: u32) -> u64 {
    let status = rt_aot_cell_local(session.context_pointer(), 0, kind);
    assert_eq!(status, STATUS_CONTINUE);
    session.context().result_word
}

fn read_cell(session: &mut AotSession, cell: u64) -> u64 {
    let cell_index = u32::try_from(cell).unwrap_or_default();
    let status = rt_aot_cell_load(session.context_pointer(), 0, cell_index);
    assert_eq!(status, STATUS_CONTINUE);
    session.context().result_word
}

fn literal(session: &mut AotSession, content: &str) -> u64 {
    let status = rt_aot_text_literal(
        session.context_pointer(),
        0,
        content.as_ptr(),
        content.len(),
    );
    assert_eq!(status, STATUS_CONTINUE);
    session.context().result_word
}

fn descriptor(identity: &str) -> u32 {
    effect_operation_index(identity).unwrap_or(u32::MAX)
}

#[test]
fn pure_library_calls_match_effect_call_without_touching_tape() {
    let mut library_session = session();
    let mut effect_session = session();
    let cell_a = new_cell(&mut library_session, KIND_REFERENCE);
    let cell_b = new_cell(&mut effect_session, KIND_REFERENCE);
    let mut frame_a = [0, 1, 0, 42, cell_a];
    let mut frame_b = [0, 1, 0, 42, cell_b];
    assert_eq!(
        rt_aot_library_call(
            library_session.context_pointer(),
            0,
            descriptor("json_integer"),
            frame_a.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_eq!(
        rt_aot_effect_call(
            effect_session.context_pointer(),
            0,
            descriptor("json_integer"),
            frame_b.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_eq!(
        read_cell(&mut library_session, cell_a),
        read_cell(&mut effect_session, cell_b)
    );
    assert_eq!(
        library_session
            .engine()
            .effects
            .session()
            .tape()
            .entries()
            .len(),
        0
    );
}

#[test]
fn pure_contains_and_with_field_and_zero_arg_object_succeed() {
    let mut run = session();
    let haystack = literal(&mut run, "pseudolearn");
    let needle = literal(&mut run, "learn");
    let bool_cell = new_cell(&mut run, KIND_BOOLEAN);
    let mut contains_frame = [0, 1, 0, haystack, needle, bool_cell];
    assert_eq!(
        rt_aot_library_call(
            run.context_pointer(),
            0,
            descriptor("contains"),
            contains_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_eq!(read_cell(&mut run, bool_cell), 1);

    let mut buffer_contains_frame = [0, 1, 0, haystack, needle, 0];
    assert_eq!(
        rt_aot_library_call(
            run.context_pointer(),
            0,
            descriptor("contains"),
            buffer_contains_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_eq!(buffer_contains_frame.get(5).copied(), Some(1));

    let object_cell = new_cell(&mut run, KIND_REFERENCE);
    let mut object_frame = [0, 1, 0, object_cell];
    assert_eq!(
        rt_aot_library_call(
            run.context_pointer(),
            0,
            descriptor("json_object"),
            object_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    let object_word = read_cell(&mut run, object_cell);
    let key = literal(&mut run, "id");
    let updated_cell = new_cell(&mut run, KIND_REFERENCE);
    let mut with_field_frame = [object_word, 1, 0, key, object_word, updated_cell];
    assert_eq!(
        rt_aot_library_call(
            run.context_pointer(),
            0,
            descriptor("json_with_field"),
            with_field_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_ne!(read_cell(&mut run, updated_cell), 0);
    assert_eq!(run.engine().effects.session().tape().entries().len(), 0);
}

#[test]
fn library_call_rejects_invalid_descriptor_host_effect_and_kind_mismatch() {
    let mut run = session();
    let mut empty_frame = [0, 1, 0];
    assert_ne!(
        rt_aot_library_call(run.context_pointer(), 0, u32::MAX, empty_frame.as_mut_ptr()),
        STATUS_CONTINUE
    );
    assert_eq!(
        run.engine().fault().and_then(|fault| fault.code),
        Some(DiagnosticCode::InternalFault)
    );

    let mut host_run = session();
    let mut host_frame = [0, 1, 0, 0, 0, 0];
    assert_ne!(
        rt_aot_library_call(
            host_run.context_pointer(),
            0,
            descriptor("clock_now"),
            host_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_eq!(
        host_run.engine().fault().and_then(|fault| fault.code),
        Some(DiagnosticCode::InternalFault)
    );

    let mut mismatch_run = session();
    let array_cell = new_cell(&mut mismatch_run, KIND_REFERENCE);
    let mut array_frame = [0, 1, 0, array_cell];
    assert_eq!(
        rt_aot_library_call(
            mismatch_run.context_pointer(),
            0,
            descriptor("json_array"),
            array_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    let array_word = read_cell(&mut mismatch_run, array_cell);
    let key = literal(&mut mismatch_run, "k");
    let out_cell = new_cell(&mut mismatch_run, KIND_REFERENCE);
    let mut bad_frame = [array_word, 1, 0, key, array_word, out_cell];
    assert_ne!(
        rt_aot_library_call(
            mismatch_run.context_pointer(),
            0,
            descriptor("json_with_field"),
            bad_frame.as_mut_ptr(),
        ),
        STATUS_CONTINUE
    );
    assert_eq!(
        mismatch_run.engine().fault().and_then(|fault| fault.code),
        Some(DiagnosticCode::JsonKindMismatch)
    );
}
