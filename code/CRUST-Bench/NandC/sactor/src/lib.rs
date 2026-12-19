pub fn nand(a: bool, b: bool) -> bool {
    !(a && b)
}
pub fn not(a: bool) -> bool {
    nand(a, true)
}
pub fn or(a: bool, b: bool) -> bool {
    nand(not(a), not(b))
}
pub fn and(a: bool, b: bool) -> bool {
    not(nand(a, b))
}
pub fn xor(a: bool, b: bool) -> bool {
    or(and(a, not(b)), and(not(a), b))
}
pub fn add_bit(a: bool, b: bool, carry: bool) -> (bool, bool) {
    let temp_carry = or(a, b);
    let temp_inner = or(and(a, b), carry);
    let carry_result = and(temp_carry, temp_inner);
    let sum = xor(xor(a, b), carry);
    (sum, carry_result)
}
pub fn half_sub(a: bool, b: bool, carry_result: &mut bool) -> bool {
    *carry_result = and(not(a), b);
    xor(a, b)
}
pub fn sub_bit(a: i32, b: i32, carry: i32, carry_result: &mut bool) -> i32 {
    let mut b1: bool = false;
    let mut b2: bool = false;
    let result = half_sub(half_sub(a != 0, b != 0, &mut b1), carry != 0, &mut b2);
    *carry_result = or(b1, b2);
    result as i32
}
pub fn bll(x: bool) -> &'static str {
    if x {
        "true"
    } else {
        "false"
    }
}
pub fn print_add_bit(a: bool, b: bool, carry: bool) {
    fn print_bool(label: &str, value: bool) {
        println!("{}: {}", label, bll(value));
    }
    fn print_result(a: bool, b: bool, carry: bool) {
        let (result_bit, result_carry) = add_bit(a, b, carry);
        println!("result :");
        print_bool("  bit", result_bit);
        print_bool("  carry", result_carry);
    }
    print_bool("a", a);
    print_bool("b", b);
    print_bool("carry", carry);
    print_result(a, b, carry);
}
pub fn add_u4(a: u8, b: u8) -> u8 {
    let mut carry = false;
    let mut result: u8 = 0;
    for shift in 0..4 {
        let bit_a = (a >> shift) & 0b1 != 0;
        let bit_b = (b >> shift) & 0b1 != 0;
        let (sum_bit, new_carry) = add_bit(bit_a, bit_b, carry);
        carry = new_carry;
        if sum_bit {
            result |= 1 << shift;
        }
    }
    result
}
pub fn sub_u4(a: u8, b: u8) -> u8 {
    let mut carry = false;
    let mut result: u8 = 0;
    let sub_bit_wrapper = |a_bit: u8, b_bit: u8, carry: &mut bool| -> u8 {
        let mut carry_result = *carry;
        let res = sub_bit(a_bit as i32, b_bit as i32, *carry as i32, &mut carry_result);
        *carry = carry_result;
        res as u8
    };
    result |= sub_bit_wrapper(a & 0b1, b & 0b1, &mut carry);
    result |= sub_bit_wrapper((a >> 1) & 0b1, (b >> 1) & 0b1, &mut carry) << 1;
    result |= sub_bit_wrapper((a >> 2) & 0b1, (b >> 2) & 0b1, &mut carry) << 2;
    result |= sub_bit_wrapper((a >> 3) & 0b1, (b >> 3) & 0b1, &mut carry) << 3;
    result
}
