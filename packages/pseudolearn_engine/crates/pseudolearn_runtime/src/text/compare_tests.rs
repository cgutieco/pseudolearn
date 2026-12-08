use super::{compare_text, new_text};
use crate::{Heap, MemoryError, MemoryOptions};

#[test]
fn byte_comparison_matches_code_point_comparison_on_unicode_edges() -> Result<(), MemoryError> {
    let mut heap = Heap::new(MemoryOptions::default());
    let samples = ["", "a", "z", "á", "ñandú", "€", "😀", "a\u{0301}"];
    for first in samples {
        for second in samples {
            let left = new_text(&mut heap, first, false, &[])?;
            let right = new_text(&mut heap, second, false, &[left])?;
            assert_eq!(
                compare_text(&heap, left, right)?,
                first.chars().cmp(second.chars())
            );
        }
    }
    Ok(())
}

#[test]
fn byte_comparison_matches_chars_cmp_across_ten_thousand_pairs() -> Result<(), MemoryError> {
    let alphabet = ['a', 'z', '0', 'é', 'ñ', '€', '中', '😀'];
    let mut heap = Heap::new(MemoryOptions::default());
    let mut seed = 1234567_u64;
    let mut next_word = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let length = usize::try_from(seed % 6).unwrap_or(0);
        let mut text = String::new();
        for _ in 0..length {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let index = usize::try_from(seed % 8).unwrap_or(0);
            if let Some(character) = alphabet.get(index) {
                text.push(*character);
            }
        }
        text
    };
    for _ in 0..10_000 {
        let first = next_word();
        let second = next_word();
        let left = new_text(&mut heap, &first, false, &[])?;
        let right = new_text(&mut heap, &second, false, &[left])?;
        assert_eq!(
            compare_text(&heap, left, right)?,
            first.chars().cmp(second.chars())
        );
    }
    Ok(())
}
