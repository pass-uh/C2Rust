use std::io::Read;

const FRAME_SIZE: usize = 8224;
const REC: usize = 30;

fn rd(d: &[u8], p: &mut usize, k: usize) -> u64 {
    if d.len() - *p < k {
        return 0;
    }
    let mut v = 0u64;
    for i in 0..k {
        v |= (d[*p + i] as u64) << (8 * i);
    }
    *p += k;
    v
}

fn dump(f: &[u8], n: usize) {
    let mut s = String::with_capacity(2 * n + 1);
    for b in &f[..n] {
        s.push_str(&format!("{:02x}", b));
    }
    print!("{}\n", s);
}

fn main() {
    let mut d = Vec::new();
    std::io::stdin().read_to_end(&mut d).unwrap();
    let mut frame = vec![0u8; FRAME_SIZE];
    let mut p = 0usize;
    let k = (rd(&d, &mut p, 2) as usize).min(d.len() - p).min(FRAME_SIZE);
    frame[..k].copy_from_slice(&d[p..p + k]);
    p += k;
    let dl = (rd(&d, &mut p, 2) as usize).min(FRAME_SIZE);
    while d.len() - p >= REC {
        let op = rd(&d, &mut p, 1) as u8;
        let sb = rd(&d, &mut p, 2) as u16;
        let len = rd(&d, &mut p, 1) as u8;
        let sg = rd(&d, &mut p, 1) as u8;
        let en = rd(&d, &mut p, 1) as u8;
        let v = rd(&d, &mut p, 8);
        let fa = f64::from_bits(rd(&d, &mut p, 8));
        let of = f64::from_bits(rd(&d, &mut p, 8));
        match op % 10 {
            0 => print!("{}\n", sactor_lib::extract(&frame, sb, len, sg, en)),
            1 => { sactor_lib::insert(&mut frame, sb, len, v, en); dump(&frame, dl); }
            2 => { sactor_lib::encode_uint64_t(&mut frame, v, sb, len, en, fa, of); dump(&frame, dl); }
            3 => { sactor_lib::encode_int64_t(&mut frame, v as i64, sb, len, en, fa, of); dump(&frame, dl); }
            4 => { sactor_lib::encode_double(&mut frame, f64::from_bits(v), sb, len, en, fa, of); dump(&frame, dl); }
            5 => { sactor_lib::encode_float(&mut frame, f32::from_bits(v as u32), sb, len, en, fa, of); dump(&frame, dl); }
            6 => print!("{}\n", sactor_lib::decode_uint64_t(&frame, sb, len, en, fa, of)),
            7 => print!("{}\n", sactor_lib::decode_int64_t(&frame, sb, len, en, fa, of)),
            8 => print!("{:016x}\n", sactor_lib::decode_double(&frame, sb, len, en, fa, of).to_bits()),
            _ => print!("{:08x}\n", sactor_lib::decode_float(&frame, sb, len, en, fa, of).to_bits()),
        }
    }
}
