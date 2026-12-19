pub fn compute_indexes(startbit: u16, len: u8, endianness: u8) -> (u16, u16, u16) {
    let mut msb: u16 = 0;
    let mut lsb: u16 = 0;
    let mut current_bit_nr: u16 = 0;
    if endianness == 5 {
        msb = startbit;
        current_bit_nr = startbit;
        for _ in 0..len - 1 {
            if current_bit_nr % 8 == 0 {
                current_bit_nr += 15;
            } else {
                current_bit_nr -= 1;
            }
        }
        lsb = current_bit_nr;
    } else {
        lsb = startbit;
        msb = lsb + len as u16 - 1;
    }
    let byte_idx_lsb = lsb / 8;
    let byte_idx_msb = msb / 8;
    let offset_lsb = lsb % 8;
    (offset_lsb, byte_idx_lsb, byte_idx_msb)
}
pub fn frame_to_local(frame: &[u8], byte_idx_lsb: u16, byte_idx_msb: u16, endianness: u8) -> u64 {
    let mut target: u64 = 0;
    let mut dest = [0u8; 8];
    dest[0] = frame[byte_idx_lsb as usize];
    if endianness == 5 {
        let mut i = byte_idx_lsb as i32 - 1;
        let mut dest_idx = 1;
        while i >= byte_idx_msb as i32 {
            dest[dest_idx] = frame[i as usize];
            dest_idx += 1;
            i -= 1;
        }
    } else {
        let mut i = byte_idx_lsb as i32 + 1;
        let mut dest_idx = 1;
        while i <= byte_idx_msb as i32 {
            dest[dest_idx] = frame[i as usize];
            dest_idx += 1;
            i += 1;
        }
    }
    for (i, &byte) in dest.iter().enumerate() {
        target |= (byte as u64) << (i * 8);
    }
    target
}
pub fn extract(frame: &[u8], startbit: u16, len: u8, signedness: u8, endianness: u8) -> u64 {
    let (offset_lsb, byte_idx_lsb, byte_idx_msb) = compute_indexes(startbit, len, endianness);
    let mut target = frame_to_local(frame, byte_idx_lsb, byte_idx_msb, endianness);
    target >>= offset_lsb;
    let mask = (1u64 << len) - 1;
    target &= mask;
    if signedness == 3 && (1u64 << (len - 1)) & target != 0 {
        let sign_ext_mask = !mask;
        target |= sign_ext_mask;
    }
    target
}
pub fn insert(frame: &mut [u8], startbit: u16, len: u8, can_value: u64, endianness: u8) {
    let (offset_lsb, byte_idx_lsb, byte_idx_msb) = compute_indexes(startbit, len, endianness);
    let mut target = frame_to_local(frame, byte_idx_lsb, byte_idx_msb, endianness);
    let mask = ((1u64) << len) - 1;
    let erase_mask = !(mask << offset_lsb);
    target = (target & erase_mask) | (can_value << offset_lsb);
    let src = target.to_le_bytes();
    if endianness == 5 {
        for (i, byte) in (byte_idx_msb..=byte_idx_lsb).rev().enumerate() {
            frame[byte_idx_lsb as usize - i] = src[i];
        }
    } else {
        for (i, byte) in (byte_idx_lsb..=byte_idx_msb).enumerate() {
            frame[byte_idx_lsb as usize + i] = src[i];
        }
    }
}
pub fn encode_uint64_t(
    frame: &mut [u8],
    phy_value: u64,
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) {
    let can_value = ((phy_value as f64 - offset) / factor) as u64;
    insert(frame, startbit, len, can_value, endianness);
}
pub fn encode_int64_t(
    frame: &mut [u8],
    phy_value: i64,
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) {
    let can_value: u64 = ((phy_value as f64 - offset) / factor) as i64 as u64;
    insert(frame, startbit, len, can_value, endianness);
}
pub fn encode_double(
    frame: &mut [u8],
    phy_value: f64,
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) {
    let can_value: u64 = ((phy_value - offset) / factor) as i64 as u64;
    let required_bytes = (startbit as usize + len as usize + 7) / 8;
    if frame.len() < required_bytes {
        panic!("Frame is too small for the given startbit and length");
    }
    insert(frame, startbit, len, can_value, endianness);
}
pub fn encode_float(
    frame: &mut [u8],
    phy_value: f32,
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) {
    let can_value: u64 = ((phy_value as f64 - offset) / factor) as i64 as u64;
    insert(frame, startbit, len, can_value, endianness);
}
pub fn decode_uint64_t(
    frame: &[u8],
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) -> u64 {
    let can_value: u64 = extract(frame, startbit, len, 2, endianness);
    ((can_value as f64 * factor) + offset) as u64
}
pub fn decode_int64_t(
    frame: &[u8],
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) -> i64 {
    let can_value = {
        let extracted_value = extract(frame, startbit, len, 3, endianness);
        extracted_value as i64
    };
    ((can_value as f64) * factor + offset) as i64
}
pub fn decode_double(
    frame: &[u8],
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) -> f64 {
    let can_value: i64 = extract(frame, startbit, len, 3, endianness) as i64;
    (can_value as f64 * factor) + offset
}
pub fn decode_float(
    frame: &[u8],
    startbit: u16,
    len: u8,
    endianness: u8,
    factor: f64,
    offset: f64,
) -> f32 {
    let can_value: i64 = extract(frame, startbit, len, 3, endianness) as i64;
    (can_value as f64 * factor + offset) as f32
}
