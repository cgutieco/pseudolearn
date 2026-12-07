#![forbid(unsafe_code)]

use pseudolearn_bytecode::SourceSpan;
use pseudolearn_diagnostics::DiagnosticCode;

pub(crate) type Fault = &'static str;

#[cfg(test)]
#[path = "trap_tests.rs"]
mod tests;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VmTrap {
    pub code: &'static str,
    pub span: Option<SourceSpan>,
    pub related: Vec<SourceSpan>,
    pub arguments:
        std::collections::BTreeMap<&'static str, pseudolearn_diagnostics::DiagnosticArgument>,
}

impl VmTrap {
    #[cold]
    #[inline(never)]
    pub(crate) fn new(code: &'static str, span: Option<SourceSpan>) -> Self {
        Self {
            code: catalogued_code(code),
            span,
            related: Vec::new(),
            arguments: std::collections::BTreeMap::new(),
        }
    }
}

fn catalogued_code(code: &'static str) -> &'static str {
    DiagnosticCode::from_name(code)
        .unwrap_or(DiagnosticCode::InternalFault)
        .as_str()
}
