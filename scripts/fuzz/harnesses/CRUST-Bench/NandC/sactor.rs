use std::io::Read;

fn main() {
    let mut buf = Vec::new();
    std::io::stdin().read_to_end(&mut buf).unwrap();
    let mut i = 0;
    while i + 3 <= buf.len() {
        let (op, a, b) = (buf[i], buf[i + 1], buf[i + 2]);
        let v: u8 = if op & 1 == 1 { sactor_lib::sub_u4(a, b) } else { sactor_lib::add_u4(a, b) };
        print!("{}\n", v);
        i += 3;
    }
}
