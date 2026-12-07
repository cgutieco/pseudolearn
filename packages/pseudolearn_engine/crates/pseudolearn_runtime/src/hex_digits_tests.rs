use crate::hex_digits::lowercase_hex;
use crate::tape_oracle_tests::reference_hex;

#[test]
fn formats_known_thirty_two_byte_digest() {
    let input: [u8; 32] = [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0,
        0xf0, 0xff,
    ];
    assert_eq!(
        lowercase_hex(input),
        "000102030405060708090a0b0c0d0e0f102030405060708090a0b0c0d0e0f0ff"
    );
}

#[test]
fn formats_empty_slice_as_empty_string() {
    assert_eq!(lowercase_hex([]), "");
}

#[test]
fn formats_nibble_boundaries_accurately() {
    assert_eq!(lowercase_hex([0x00, 0x0f, 0xf0, 0xff]), "000ff0ff");
}

#[test]
fn matches_reference_formatter_across_ten_thousand_inputs() {
    let mut state: u64 = 0x1234_5678_9abc_def0;
    for iteration in 0u64..10_000 {
        let size = usize::try_from(iteration.checked_rem(65).unwrap_or(0)).unwrap_or(0);
        let mut sample = Vec::with_capacity(size);
        for _ in 0..size {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let shifted = state.checked_shr(56).unwrap_or(0);
            sample.push(u8::try_from(shifted).unwrap_or(0));
        }
        assert_eq!(lowercase_hex(&sample), reference_hex(&sample));
    }
}
