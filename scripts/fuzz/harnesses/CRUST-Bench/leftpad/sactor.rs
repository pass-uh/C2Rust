use std::io::Read;

struct R<'a> { d: &'a [u8], p: usize }

impl<'a> R<'a> {
    fn b(&mut self) -> u8 {
        if self.p < self.d.len() { let v = self.d[self.p]; self.p += 1; v } else { 0 }
    }
    fn s(&mut self) -> Vec<u8> {
        let len = (self.b() as usize).min(self.d.len() - self.p);
        let p = &self.d[self.p..self.p + len];
        self.p += len;
        let m = p.iter().position(|&c| c == 0).unwrap_or(len);
        let v = match std::str::from_utf8(&p[..m]) { Ok(_) => m, Err(e) => e.valid_up_to() };
        p[..v].to_vec()
    }
}

fn main() {
    let mut d = Vec::new();
    std::io::stdin().read_to_end(&mut d).unwrap();
    let mut r = R { d: &d, p: 0 };
    let flags = r.b();
    let mut min_len: u64 = 0;
    for i in 0..4 { let b = r.b() as u64; min_len |= b << (8 * i); }
    let mut dest_sz = r.b() as usize;
    dest_sz |= (r.b() as usize) << 8;
    let s = String::from_utf8(r.s()).unwrap();
    let pd = String::from_utf8(r.s()).unwrap();
    let mut dest = vec![0u8; dest_sz];
    let ret = {
        let ds: &mut [u8] = if flags & 4 != 0 { &mut dest[..0] } else { &mut dest[..] };
        sactor_lib::leftpad(
            if flags & 1 != 0 { None } else { Some(s.as_str()) },
            if flags & 2 != 0 { None } else { Some(pd.as_str()) },
            min_len as usize,
            ds,
        )
    };
    print!("{}\n", ret);
    if flags & 4 == 0 && dest_sz > 0 {
        let mut k = 0;
        while k < dest_sz && dest[k] != 0 { print!("{:02x}", dest[k]); k += 1; }
        print!("\n");
    }
}
