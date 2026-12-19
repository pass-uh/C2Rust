use std::io::Read;

fn main() {
    let mut data = Vec::new();
    std::io::stdin().read_to_end(&mut data).unwrap();
    let mut seed: u32 = 0;
    for i in 0..data.len().min(4) {
        seed |= (data[i] as u32) << (8 * i);
    }
    let key: Vec<u8> = if data.len() > 4 { data[4..].to_vec() } else { Vec::new() };
    let h = sactor_lib::murmurhash(&key, seed);
    print!("{}\n", h);
}
