use super::Heap;
use crate::MemoryOptions;

const WORDS_SHRINK_FLOOR: usize = 65_536;
const WORDS_SHRINK_RATIO: usize = 4;
const MINIMUM_SLACK_WORDS: usize = 1 << 14;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeapTuning {
    pub collection_growth: u64,
    pub bump_retreat: bool,
}

impl Default for HeapTuning {
    fn default() -> Self {
        Self {
            collection_growth: 1,
            bump_retreat: false,
        }
    }
}

impl HeapTuning {
    pub fn build_heap(self, options: MemoryOptions) -> Heap {
        Heap::from_options_and_tuning(options, self)
    }
}

pub(super) fn retreat_bump(heap: &mut Heap) {
    if !heap.tuning.bump_retreat {
        return;
    }
    let mut popped = false;
    while heap.blocks.last().is_some_and(|block| block.is_released()) {
        heap.blocks.pop();
        popped = true;
    }
    if !popped {
        return;
    }
    let new_used = heap.blocks.last().map_or(1, |block| {
        usize::try_from(block.handle.0)
            .unwrap_or(0)
            .saturating_add(usize::try_from(block.physical).unwrap_or(0))
    });
    if new_used < heap.used {
        heap.used = new_used;
        heap.free.truncate_above(new_used);
        shrink_words_if_oversized(heap);
    }
}

fn shrink_words_if_oversized(heap: &mut Heap) {
    let target = heap.used.saturating_add(MINIMUM_SLACK_WORDS);
    let capacity = heap.words.capacity();
    let threshold = capacity.checked_div(WORDS_SHRINK_RATIO).unwrap_or(0);
    if capacity >= WORDS_SHRINK_FLOOR && target <= threshold {
        heap.words.truncate(target.min(heap.words.len()));
        heap.words.shrink_to(target.max(WORDS_SHRINK_FLOOR));
    }
}
