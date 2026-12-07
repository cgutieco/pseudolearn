#![forbid(unsafe_code)]

use pseudolearn_ir::BlockId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum YieldLanding {
    Cleanup(BlockId),
    InPlace,
    Empty,
}
