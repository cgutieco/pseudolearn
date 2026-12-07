const LOWERCASE_DIGITS: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn lowercase_hex(bytes: impl AsRef<[u8]>) -> String {
    let slice = bytes.as_ref();
    let capacity = slice.len().checked_mul(2).unwrap_or(slice.len());
    let mut output = String::with_capacity(capacity);
    for octet in slice {
        let high = usize::from(octet.checked_shr(4).unwrap_or(0));
        let low = usize::from(octet & 0x0f);
        if let Some(digit) = LOWERCASE_DIGITS.get(high) {
            output.push(char::from(*digit));
        }
        if let Some(digit) = LOWERCASE_DIGITS.get(low) {
            output.push(char::from(*digit));
        }
    }
    output
}

pub(crate) fn encode_sha256_hex(bytes: &[u8; 32]) -> [u8; 64] {
    let mut output = [0u8; 64];
    for (position, octet) in bytes.iter().enumerate() {
        let high = usize::from(octet.checked_shr(4).unwrap_or(0));
        let low = usize::from(octet & 0x0f);
        let offset = position.checked_mul(2).unwrap_or(0);
        if let (Some(slot), Some(digit)) = (output.get_mut(offset), LOWERCASE_DIGITS.get(high)) {
            *slot = *digit;
        }
        if let (Some(slot), Some(digit)) = (
            offset.checked_add(1).and_then(|next| output.get_mut(next)),
            LOWERCASE_DIGITS.get(low),
        ) {
            *slot = *digit;
        }
    }
    output
}

pub(crate) fn decode_sha256_hex(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut decoded = [0u8; 32];
    for (position, slot) in decoded.iter_mut().enumerate() {
        let offset = position.checked_mul(2)?;
        let high = decode_lowercase_nibble(*bytes.get(offset)?)?;
        let low = decode_lowercase_nibble(*bytes.get(offset.checked_add(1)?)?)?;
        *slot = high.checked_shl(4)? | low;
    }
    Some(decoded)
}

fn decode_lowercase_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => byte.checked_sub(b'0'),
        b'a'..=b'f' => byte
            .checked_sub(b'a')
            .and_then(|value| value.checked_add(10)),
        _ => None,
    }
}
