use crate::json_source_scan::{ArrayElementSpan, scan_array_elements};
use pseudolearn_runtime::MemoryError;

fn spans(source: &str) -> Result<Vec<(usize, usize)>, MemoryError> {
    scan_array_elements(source).map(|spans| {
        spans
            .into_iter()
            .map(|ArrayElementSpan { start, end }| (start, end))
            .collect()
    })
}

#[test]
fn scans_empty_and_nested_arrays() {
    assert_eq!(spans("[]"), Ok(Vec::new()));
    assert_eq!(spans("[ ]"), Ok(Vec::new()));
    assert_eq!(
        spans("[1,[2,[3]],{\"a\":[4]}]"),
        Ok(vec![(1, 2), (3, 10), (11, 20)])
    );
}

#[test]
fn skips_brackets_and_escaped_quotes_inside_strings() {
    assert_eq!(spans(r#"["]\"[",true]"#), Ok(vec![(1, 7), (8, 12)]));
}

#[test]
fn scans_ten_thousand_levels_without_recursion() {
    let depth = 10_000;
    let source = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert_eq!(spans(&source).map(|spans| spans.len()), Ok(1));
}

#[test]
fn rejects_malformed_arrays() {
    for source in ["", "{}", "[1", "[1 2]", "[\"a]"] {
        assert_eq!(spans(source), Err(MemoryError::Internal), "{source:?}");
    }
}
