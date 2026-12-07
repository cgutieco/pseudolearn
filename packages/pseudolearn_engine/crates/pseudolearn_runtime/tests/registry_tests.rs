use pseudolearn_runtime::{
    CollectionPolicy, Handle, Heap, MemoryError, MemoryOptions, ValueKind, heap_ordinal,
    heap_used_words, live_allocation_handles, new_array, new_text,
};
use std::collections::{BTreeMap, BTreeSet};

const OPERATIONS: usize = 10_000;
const TEXT_SHAPE: usize = usize::MAX;

#[derive(Default)]
struct ReferencePlacement {
    live: BTreeMap<u32, usize>,
    free: BTreeMap<usize, BTreeSet<u32>>,
    literals: BTreeSet<u32>,
    physical: BTreeMap<usize, usize>,
    used: u64,
}

impl ReferencePlacement {
    fn predict(&self, shape: usize) -> Option<u32> {
        let physical = *self.physical.get(&shape)?;
        match self.free.get(&physical).and_then(|class| class.first()) {
            Some(address) => Some(*address),
            None => u32::try_from(self.used).ok(),
        }
    }

    fn place(&mut self, shape: usize, handle: Handle, used: u64) -> Option<()> {
        let physical = match self.physical.get(&shape) {
            Some(physical) => *physical,
            None => {
                let learned = usize::try_from(used.checked_sub(self.used)?).ok()?;
                self.physical.insert(shape, learned);
                learned
            }
        };
        if let Some(class) = self.free.get_mut(&physical) {
            class.remove(&handle.0);
            if class.is_empty() {
                self.free.remove(&physical);
            }
        }
        self.live.insert(handle.0, physical);
        self.used = used;
        Some(())
    }

    fn collect(&mut self, roots: &[Handle]) {
        let rooted: BTreeSet<u32> = roots.iter().map(|root| root.0).collect();
        let dead: Vec<u32> = self
            .live
            .keys()
            .copied()
            .filter(|address| !rooted.contains(address) && !self.literals.contains(address))
            .collect();
        for address in dead {
            if let Some(physical) = self.live.remove(&address) {
                self.free.entry(physical).or_default().insert(address);
            }
        }
    }

    fn mask(&self) -> u64 {
        self.free.keys().fold(0_u64, |mask, physical| {
            let bit = u32::try_from((*physical).min(63)).unwrap_or(63);
            mask | 1_u64.wrapping_shl(bit)
        })
    }

    fn handles(&self) -> Vec<Handle> {
        self.live.keys().map(|address| Handle(*address)).collect()
    }
}

struct Generator(u64);

impl Generator {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let bound = u64::try_from(bound.max(1)).unwrap_or(1);
        usize::try_from(self.0.wrapping_shr(33).checked_rem(bound).unwrap_or(0)).unwrap_or(0)
    }
}

struct Scenario {
    heap: Heap,
    model: ReferencePlacement,
    roots: Vec<Handle>,
    lengths: Vec<i64>,
}

impl Scenario {
    fn new(lengths: Vec<i64>) -> Self {
        let heap = Heap::new(MemoryOptions {
            cells: 1 << 40,
            collection_minimum: 4096,
            collection: CollectionPolicy::Disabled,
        });
        let model = ReferencePlacement {
            used: u64::try_from(heap_used_words(&heap)).unwrap_or(0),
            ..ReferencePlacement::default()
        };
        Self {
            heap,
            model,
            roots: Vec::new(),
            lengths,
        }
    }

    fn array(&mut self, length: i64) -> Result<Handle, MemoryError> {
        let shape = usize::try_from(length).map_err(|_| MemoryError::Internal)?;
        let predicted = self.model.predict(shape);
        let ordinal = heap_ordinal(&self.heap);
        let handle = new_array(&mut self.heap, ValueKind::Integer, &[length], &self.roots)?;
        assert_eq!(heap_ordinal(&self.heap), ordinal.wrapping_add(1));
        self.settle(shape, handle, predicted)
    }

    fn text(&mut self, content: &str, literal: bool) -> Result<Handle, MemoryError> {
        let predicted = self.model.predict(TEXT_SHAPE);
        let ordinal = heap_ordinal(&self.heap);
        let handle = new_text(&mut self.heap, content, literal, &self.roots)?;
        assert_eq!(heap_ordinal(&self.heap), ordinal);
        if literal {
            self.model.literals.insert(handle.0);
        }
        self.settle(TEXT_SHAPE, handle, predicted)
    }

    fn settle(
        &mut self,
        shape: usize,
        handle: Handle,
        predicted: Option<u32>,
    ) -> Result<Handle, MemoryError> {
        if let Some(predicted) = predicted {
            assert_eq!(handle.0, predicted);
        }
        let used = u64::try_from(heap_used_words(&self.heap)).map_err(|_| MemoryError::Internal)?;
        self.model
            .place(shape, handle, used)
            .ok_or(MemoryError::Internal)?;
        self.roots.push(handle);
        Ok(handle)
    }

    fn collect(&mut self) -> Result<(), MemoryError> {
        self.heap.collect(&self.roots)?;
        self.model.collect(&self.roots);
        self.check_listing()
    }

    fn check_listing(&mut self) -> Result<(), MemoryError> {
        assert_eq!(live_allocation_handles(&self.heap), self.model.handles());
        assert_eq!(self.heap.inline_window()?.free_size_mask, self.model.mask());
        Ok(())
    }

    fn forget(&mut self, generator: &mut Generator) {
        if self.roots.is_empty() {
            return;
        }
        let position = generator.next(self.roots.len());
        self.roots.swap_remove(position);
    }

    fn step(&mut self, generator: &mut Generator) -> Result<(), MemoryError> {
        match generator.next(10) {
            0..=3 => {
                let length = *self
                    .lengths
                    .get(generator.next(self.lengths.len()))
                    .ok_or(MemoryError::Internal)?;
                self.array(length).map(drop)
            }
            4 | 5 => {
                let content = "x".repeat(generator.next(40));
                self.text(&content, generator.next(4) == 0).map(drop)
            }
            6 | 7 => {
                self.forget(generator);
                Ok(())
            }
            _ => self.collect(),
        }
    }
}

fn learned_lengths() -> Result<Vec<i64>, MemoryError> {
    let mut probe = Heap::new(MemoryOptions::default());
    let before = heap_used_words(&probe);
    new_array(&mut probe, ValueKind::Integer, &[1], &[])?;
    let single = heap_used_words(&probe).saturating_sub(before);
    let header = i64::try_from(single).map_err(|_| MemoryError::Internal)?;
    let exact = |physical: i64| physical.saturating_sub(header).saturating_add(1);
    Ok(vec![1, 2, 3, 5, 8, exact(63), exact(64), exact(70)])
}

#[test]
fn placement_matches_the_reference_model_over_a_long_sequence() -> Result<(), MemoryError> {
    let mut scenario = Scenario::new(learned_lengths()?);
    let mut generator = Generator(42);
    scenario.text("", false)?;
    for length in scenario.lengths.clone() {
        scenario.array(length)?;
    }
    for _ in 0..OPERATIONS {
        scenario.step(&mut generator)?;
    }
    scenario.roots.clear();
    scenario.collect()
}

#[test]
fn collection_without_roots_empties_the_listing_and_reuses_the_lowest_address()
-> Result<(), MemoryError> {
    let mut scenario = Scenario::new(learned_lengths()?);
    let first = scenario.array(4)?;
    scenario.array(4)?;
    scenario.array(4)?;
    scenario.roots.clear();
    scenario.collect()?;
    assert!(live_allocation_handles(&scenario.heap).is_empty());
    assert_eq!(scenario.array(4)?, first);
    Ok(())
}

#[test]
fn an_empty_heap_lists_nothing_and_publishes_no_free_sizes() -> Result<(), MemoryError> {
    let mut scenario = Scenario::new(Vec::new());
    scenario.collect()?;
    assert!(live_allocation_handles(&scenario.heap).is_empty());
    Ok(())
}

#[test]
fn a_single_block_is_listed_until_released() -> Result<(), MemoryError> {
    let mut scenario = Scenario::new(Vec::new());
    let only = scenario.array(1)?;
    scenario.collect()?;
    assert_eq!(live_allocation_handles(&scenario.heap), vec![only]);
    scenario.roots.clear();
    scenario.collect()
}

#[test]
fn sizes_from_sixty_three_up_share_the_top_mask_bit() -> Result<(), MemoryError> {
    let lengths = learned_lengths()?;
    let mut scenario = Scenario::new(lengths.clone());
    for length in lengths.iter().skip(5) {
        scenario.array(*length)?;
    }
    scenario.roots.clear();
    scenario.collect()?;
    assert_eq!(scenario.model.mask(), 1_u64.wrapping_shl(63));
    let reused = *lengths.get(5).ok_or(MemoryError::Internal)?;
    scenario.array(reused)?;
    scenario.check_listing()?;
    assert_eq!(scenario.model.mask(), 1_u64.wrapping_shl(63));
    Ok(())
}

#[test]
fn literal_and_empty_texts_survive_without_roots() -> Result<(), MemoryError> {
    let mut scenario = Scenario::new(Vec::new());
    let literal = scenario.text("constante", true)?;
    scenario.text("", false)?;
    scenario.roots.clear();
    scenario.collect()?;
    assert_eq!(live_allocation_handles(&scenario.heap), vec![literal]);
    Ok(())
}
