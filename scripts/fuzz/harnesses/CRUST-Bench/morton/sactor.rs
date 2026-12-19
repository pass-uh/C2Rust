use std::io::Read;

fn main() {
    let mut b = Vec::new();
    std::io::stdin().read_to_end(&mut b).unwrap();
    let n = b.len();
    let mut p = 0usize;
    while p < n {
        let op = b[p];
        p += 1;
        if n - p < 8 {
            break;
        }
        if op & 1 == 0 {
            let hi = u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
            let lo = u32::from_le_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]);
            p += 8;
            let z = sactor_lib::morton(hi, lo);
            print!("{}\n", z);
        } else {
            let mut a = [0u8; 8];
            a.copy_from_slice(&b[p..p + 8]);
            p += 8;
            let z = u64::from_le_bytes(a);
            let m = sactor_lib::unmorton(z);
            print!("{}\n{}\n", m.lo, m.hi);
        }
    }
}
