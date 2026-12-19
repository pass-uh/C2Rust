#[derive(Clone, Debug)]
pub struct Morton {
    pub lo: u32,
    pub hi: u32,
}
pub fn morton(hi: u32, lo: u32) -> u64 {
    fn spread_bits(mut x: u64) -> u64 {
        x = (x | x << 16) & 0x0000FFFF0000FFFF;
        x = (x | x << 8) & 0x00FF00FF00FF00FF;
        x = (x | x << 4) & 0x0F0F0F0F0F0F0F0F;
        x = (x | x << 2) & 0x3333333333333333;
        x = (x | x << 1) & 0x5555555555555555;
        x
    }
    let xu = spread_bits(lo as u64);
    let yu = spread_bits(hi as u64);
    xu | (yu << 1)
}
pub fn unmortoner(x: u64) -> u32 {
    let mut x = x & 0x5555555555555555;
    x = (x | x >> 1) & 0x3333333333333333;
    x = (x | x >> 2) & 0x0F0F0F0F0F0F0F0F;
    x = (x | x >> 4) & 0x00FF00FF00FF00FF;
    x = (x | x >> 8) & 0x0000FFFF0000FFFF;
    x = (x | x >> 16) & 0x00000000FFFFFFFF;
    x as u32
}
pub fn unmorton(z: u64) -> Morton {
    Morton {
        hi: unmortoner(z),
        lo: unmortoner(z >> 1),
    }
}
