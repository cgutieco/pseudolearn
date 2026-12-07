use crate::program_output::{lost_output_line, present_output};

#[test]
fn a_lost_output_is_reported_without_position_in_spanish() {
    assert_eq!(
        lost_output_line("es", "p.pseudo"),
        "p.pseudo: error: La ejecución agotó la memoria o un recurso del anfitrión que necesita [executionResourcesExhausted]\n"
    );
}

#[test]
fn a_lost_output_is_reported_without_position_in_english() {
    assert_eq!(
        lost_output_line("en", "p.pseudo"),
        "p.pseudo: error: The execution ran out of memory or of a host resource it needs [executionResourcesExhausted]\n"
    );
}

#[test]
fn a_lost_output_keeps_an_empty_path() {
    assert!(lost_output_line("en", "").starts_with(": error: "));
}

#[test]
fn an_empty_output_is_always_presented() {
    assert_eq!(present_output("es", "p.pseudo", ""), None);
}
