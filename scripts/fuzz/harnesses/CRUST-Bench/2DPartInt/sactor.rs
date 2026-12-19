use std::io::Read;
use sactor_lib::{Contact, Particle, ParticleProperties, Vector};

struct R { b: Vec<u8>, p: usize }
impl R {
    fn u8(&mut self) -> usize { if self.p < self.b.len() { let v = self.b[self.p]; self.p += 1; v as usize } else { 0 } }
    fn f64(&mut self) -> f64 { let mut v: u64 = 0; for i in 0..8 { v |= (self.u8() as u64) << (8 * i); } f64::from_bits(v) }
}
fn pr(d: f64) { print!("{:016x}\n", d.to_bits()); }

fn main() {
    let mut b = Vec::new();
    std::io::stdin().read_to_end(&mut b).unwrap();
    let mut r = R { b, p: 0 };
    let op = r.u8() % 4;
    let dt = r.f64();
    let n = r.u8();
    let k = r.u8();
    let mut l = n;
    let mut a = vec![0usize; k];
    let mut bb = vec![0usize; k];
    let mut ov = vec![0f64; k];
    for i in 0..k {
        a[i] = r.u8(); bb[i] = a[i];
        if op == 3 { bb[i] = r.u8(); ov[i] = r.f64(); }
        if a[i] >= l { l = a[i] + 1; }
        if bb[i] >= l { l = bb[i] + 1; }
    }
    let w = [3usize, 4, 4, 8][op];
    let rec: Vec<f64> = (0..l * w).map(|_| r.f64()).collect();
    let mut p: Vec<Particle> = (0..l).map(|i| Particle { x_coordinate: 0.0, y_coordinate: 0.0, radius: 0.0, next: None, idx: i as i32 }).collect();
    let z = Vector { x_component: 0.0, y_component: 0.0 };
    let mut v1 = vec![z.clone(); l];
    let mut v2 = vec![z.clone(); l];
    let mut f = vec![z.clone(); l];
    let mut pp = vec![ParticleProperties { mass: 0.0, kn: 0.0, ks: 0.0 }; l];
    for i in 0..l {
        let q = &rec[i * w..(i + 1) * w];
        match op {
            0 => { v1[i] = Vector { x_component: q[0], y_component: q[1] }; pp[i].mass = q[2]; }
            1 => { v1[i] = Vector { x_component: q[0], y_component: q[1] }; v2[i] = Vector { x_component: q[2], y_component: q[3] }; }
            2 => { p[i].x_coordinate = q[0]; p[i].y_coordinate = q[1]; v1[i] = Vector { x_component: q[2], y_component: q[3] }; }
            _ => {
                p[i].x_coordinate = q[0]; p[i].y_coordinate = q[1]; p[i].radius = q[2];
                v1[i] = Vector { x_component: q[3], y_component: q[4] };
                pp[i] = ParticleProperties { mass: q[5], kn: q[6], ks: q[7] };
            }
        }
    }
    if op == 3 {
        let mut nf: Vec<f64> = (0..l * l).map(|_| r.f64()).collect();
        let mut tf: Vec<f64> = (0..l * l).map(|_| r.f64()).collect();
        let c: Vec<Contact> = (0..k).map(|i| Contact { p1_idx: a[i], p2_idx: bb[i], overlap: ov[i] }).collect();
        sactor_lib::compute_forces(dt, &p, &pp, &c, &v1, &mut nf, &mut tf, &mut f);
        for x in &f { pr(x.x_component); pr(x.y_component); }
        for x in &nf { pr(*x); }
        for x in &tf { pr(*x); }
    } else {
        for j in 0..k {
            match op {
                0 => sactor_lib::compute_acceleration(a[j], &pp, &v1, &mut v2),
                1 => sactor_lib::compute_velocity(dt, a[j], &v1, &mut v2),
                _ => sactor_lib::displace_particle(a[j], &v1, &mut p),
            }
        }
        for i in 0..l {
            if op == 2 { pr(p[i].x_coordinate); pr(p[i].y_coordinate); }
            else { pr(v2[i].x_component); pr(v2[i].y_component); }
        }
    }
}
