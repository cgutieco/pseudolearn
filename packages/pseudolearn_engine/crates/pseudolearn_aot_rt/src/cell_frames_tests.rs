use super::rt_aot_cell_release;
use crate::{
    AotConfig, AotLimits, AotSession, AotStreams, BooleanWords, FaultSite, KIND_INTEGER,
    STATUS_CONTINUE, STATUS_FAILED, SourceRange, rt_aot_cell_local,
};
use pseudolearn_diagnostics::DiagnosticCode;
use std::io::Cursor;

fn session() -> AotSession {
    AotSession::new(
        AotConfig {
            limits: AotLimits::default(),
            seed: 1,
            boolean_words: BooleanWords {
                truth: "true".to_owned(),
                falsity: "false".to_owned(),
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

#[test]
fn releasing_cells_below_quarter_capacity_shrinks_to_floor_and_republishes_context() {
    let mut session = session();
    for _ in 0..262_144 {
        assert_eq!(
            rt_aot_cell_local(session.context_pointer(), 0, KIND_INTEGER),
            STATUS_CONTINUE
        );
    }
    assert!(session.engine().cells.capacity() >= 262_144);
    assert_eq!(
        rt_aot_cell_release(session.context_pointer(), 0, 1_000),
        STATUS_CONTINUE
    );
    assert_eq!(session.engine().cells.len(), 1_000);
    assert!(session.engine().cells.capacity() <= 65_536);
    assert_eq!(session.context().cells_length, 1_000);
    assert_eq!(
        session.context().cells_pointer,
        session.engine().cells.as_ptr().cast()
    );
}

#[test]
fn releasing_below_floor_keeps_capacity() {
    let mut session = session();
    for _ in 0..10_000 {
        assert_eq!(
            rt_aot_cell_local(session.context_pointer(), 0, KIND_INTEGER),
            STATUS_CONTINUE
        );
    }
    let before = session.engine().cells.capacity();
    assert_eq!(
        rt_aot_cell_release(session.context_pointer(), 0, 10),
        STATUS_CONTINUE
    );
    assert_eq!(session.engine().cells.capacity(), before);
}

#[test]
fn releasing_past_current_length_fails_with_internal_fault() {
    let mut session = session();
    assert_eq!(
        rt_aot_cell_release(session.context_pointer(), 0, 5),
        STATUS_FAILED
    );
    assert_eq!(
        session.engine().fault().and_then(|record| record.code),
        Some(DiagnosticCode::InternalFault)
    );
}
