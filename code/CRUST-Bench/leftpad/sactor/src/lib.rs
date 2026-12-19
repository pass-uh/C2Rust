pub fn leftpad(str: Option<&str>, padding: Option<&str>, min_len: usize, dest: &mut [u8]) -> usize {
    let str = str.unwrap_or("");
    let padding = padding.unwrap_or(" ");
    let str_len = str.len();
    let npad = min_len.saturating_sub(str_len);
    let total_len = str_len + npad;
    if dest.is_empty() {
        return total_len;
    }
    let mut dest_len = 0;
    let mut pad_iter = padding.chars().cycle();
    while dest_len < npad && dest_len < dest.len() - 1 {
        if let Some(pad_char) = pad_iter.next() {
            dest[dest_len] = pad_char as u8;
            dest_len += 1;
        }
    }
    for (i, &byte) in str.as_bytes().iter().enumerate() {
        if dest_len < dest.len() - 1 {
            dest[dest_len] = byte;
            dest_len += 1;
        } else {
            break;
        }
    }
    if dest_len < dest.len() {
        dest[dest_len] = b'\0';
    }
    dest_len
}
