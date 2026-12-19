use std::io::Read;
use sactor_lib::Point;

fn rd_f64(buf: &[u8], pos: &mut usize) -> f64 {
    let mut b = [0u8; 8];
    let avail = buf.len().saturating_sub(*pos);
    let take = avail.min(8);
    b[..take].copy_from_slice(&buf[*pos..*pos + take]);
    *pos += take;
    f64::from_le_bytes(b)
}

fn main() {
    let mut buf = Vec::new();
    std::io::stdin().read_to_end(&mut buf).unwrap();
    let mut pos = 0usize;
    let mut mode: u8 = 0;
    if !buf.is_empty() { mode = buf[0]; pos = 1; }
    let px = rd_f64(&buf, &mut pos);
    let py = rd_f64(&buf, &mut pos);
    let p = Point { x: px, y: py };
    let nv = (buf.len() - pos) / 16;
    let mut verts: Vec<Point> = Vec::with_capacity(nv);
    for _ in 0..nv {
        let x = rd_f64(&buf, &mut pos);
        let y = rd_f64(&buf, &mut pos);
        verts.push(Point { x, y });
    }
    let res = if mode & 1 != 0 {
        sactor_lib::is_position_in_geofence(&p, &verts)
    } else {
        sactor_lib::is_point_in_polygon(&p, &verts)
    };
    print!("{}\n", if res { 1 } else { 0 });
    use std::io::Write;
    std::io::stdout().flush().unwrap();
}
