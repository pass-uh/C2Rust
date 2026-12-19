#[derive(Clone, Debug)]
pub struct Particle {
    pub x_coordinate: f64,
    pub y_coordinate: f64,
    pub radius: f64,
    pub next: Option<Box<Particle>>,
    pub idx: i32,
}
#[derive(Clone, Debug)]
pub struct Vector {
    pub x_component: f64,
    pub y_component: f64,
}
#[derive(Clone, Debug)]
pub struct ParticleProperties {
    pub mass: f64,
    pub kn: f64,
    pub ks: f64,
}
#[derive(Clone, Debug)]
pub struct Contact {
    pub p1_idx: usize,
    pub p2_idx: usize,
    pub overlap: f64,
}
pub fn compute_distance(p1: &Particle, p2: &Particle) -> f64 {
    let x_diff = p1.x_coordinate - p2.x_coordinate;
    let y_diff = p1.y_coordinate - p2.y_coordinate;
    ((x_diff * x_diff) + (y_diff * y_diff)).sqrt()
}
pub fn compute_overlap(p1: &Particle, p2: &Particle) -> f64 {
    let d = p1.radius + p2.radius;
    let distance = compute_distance(p1, p2);
    d - distance
}
pub fn compute_acceleration(
    particle_index: usize,
    particles_properties: &[ParticleProperties],
    forces: &[Vector],
    accelerations: &mut [Vector],
) {
    if let (Some(particle), Some(force), Some(acceleration)) = (
        particles_properties.get(particle_index),
        forces.get(particle_index),
        accelerations.get_mut(particle_index),
    ) {
        let particle_mass = particle.mass;
        acceleration.x_component = force.x_component / particle_mass;
        acceleration.y_component = force.y_component / particle_mass;
    }
}
pub fn apply_gravity(particles_properties: &[ParticleProperties], forces: &mut [Vector]) {
    assert_eq!(
        particles_properties.len(),
        forces.len(),
        "The lengths of particles_properties and forces must be equal."
    );
    for (particle, force) in particles_properties.iter().zip(forces.iter_mut()) {
        force.y_component -= particle.mass * 9.81;
    }
}
pub fn collide_two_particles(
    dt: f64,
    distance: f64,
    p1: &Particle,
    p2: &Particle,
    velocity_p1: &Vector,
    velocity_p2: &Vector,
    properties_p2: &ParticleProperties,
    previous_normal: &mut f64,
    previous_tangent: &mut f64,
    force_p2: &mut Vector,
) {
    let normal = Vector {
        x_component: (p1.x_coordinate - p2.x_coordinate) / distance,
        y_component: (p1.y_coordinate - p2.y_coordinate) / distance,
    };
    let velocity_x_diff = velocity_p2.x_component - velocity_p1.x_component;
    let velocity_y_diff = velocity_p2.y_component - velocity_p1.y_component;
    let normal_velocity =
        (normal.x_component * velocity_x_diff) + (normal.y_component * velocity_y_diff);
    let tangent_velocity =
        (normal.y_component * velocity_x_diff) - (normal.x_component * velocity_y_diff);
    let dfn = normal_velocity * properties_p2.kn * dt;
    let dfs = tangent_velocity * properties_p2.ks * dt;
    let mut Fn_1_2 = *previous_normal + dfn;
    let mut Fs_1_2 = *previous_tangent + dfs;
    if Fn_1_2 < 0.0 {
        Fn_1_2 = 0.0;
        Fs_1_2 = 0.0;
    }
    let Fs_1_2_max = Fn_1_2 * 0.5773502691896257;
    if Fs_1_2.abs() > Fs_1_2_max {
        Fs_1_2 = (Fs_1_2_max.abs() * Fs_1_2.abs()) / Fs_1_2;
    }
    force_p2.x_component += (-normal.x_component * Fn_1_2) - (normal.y_component * Fs_1_2);
    force_p2.y_component += (-normal.y_component * Fn_1_2) + (normal.x_component * Fs_1_2);
    *previous_normal = Fn_1_2;
    *previous_tangent = Fs_1_2;
}
pub fn compute_forces(
    dt: f64,
    particles: &[Particle],
    properties: &[ParticleProperties],
    contacts: &[Contact],
    velocities: &[Vector],
    normal_forces: &mut [f64],
    tangent_forces: &mut [f64],
    forces: &mut [Vector],
) {
    let particles_size = particles.len();
    for contact in contacts {
        let p1_idx = contact.p1_idx;
        let p2_idx = contact.p2_idx;
        let p2_p1_idx = (p1_idx * particles_size) + p2_idx;
        let p1 = &particles[p1_idx];
        let p2 = &particles[p2_idx];
        let distance = compute_distance(p1, p2);
        collide_two_particles(
            dt,
            distance,
            p1,
            p2,
            &velocities[p1_idx],
            &velocities[p2_idx],
            &properties[p2_idx],
            &mut normal_forces[p2_p1_idx],
            &mut tangent_forces[p2_p1_idx],
            &mut forces[p2_idx],
        );
    }
    apply_gravity(properties, forces);
}
pub fn compute_velocity(
    dt: f64,
    particle_index: usize,
    accelerations: &[Vector],
    velocities: &mut [Vector],
) {
    if let (Some(acc), Some(vel)) = (
        accelerations.get(particle_index),
        velocities.get_mut(particle_index),
    ) {
        vel.x_component += acc.x_component * dt;
        vel.y_component += acc.y_component * dt;
    }
}
pub fn compute_displacement(
    dt: f64,
    particle_index: usize,
    velocities: &[Vector],
    displacements: &mut [Vector],
) {
    if let (Some(velocity), Some(displacement)) = (
        velocities.get(particle_index),
        displacements.get_mut(particle_index),
    ) {
        let update_displacement = |component: &mut f64, velocity_component: f64| {
            *component += velocity_component * dt;
        };
        update_displacement(&mut displacement.x_component, velocity.x_component);
        update_displacement(&mut displacement.y_component, velocity.y_component);
    }
}
pub fn displace_particle(
    particle_index: usize,
    displacements: &[Vector],
    particles: &mut [Particle],
) {
    if particle_index < displacements.len() && particle_index < particles.len() {
        let displacement = &displacements[particle_index];
        let particle = &mut particles[particle_index];
        particle.x_coordinate += displacement.x_component * 1000.0;
        particle.y_coordinate += displacement.y_component * 1000.0;
    }
}
pub fn fix_displacement(
    particle_index: usize,
    velocities: &mut [Vector],
    particles: &mut [Particle],
) {
    if let Some(particle) = particles.get_mut(particle_index) {
        let diff = particle.y_coordinate - particle.radius;
        if diff < 0.0 {
            particle.y_coordinate = particle.radius;
            if let Some(velocity) = velocities.get_mut(particle_index) {
                velocity.y_component = 0.0;
            }
        }
    }
}
pub fn find_col(x: f64, x_squares: i32, square_length: f64) -> i32 {
    let x_left_limit = -(x_squares as f64 * square_length / 2.0);
    let diff = x_left_limit - x;
    if diff > 0.0 {
        return -2;
    }
    let col_ind = (diff.abs() / square_length).floor() as i32;
    if col_ind >= x_squares {
        return -1;
    }
    col_ind
}
pub fn find_row(y: f64, y_squares: i32, square_length: f64) -> i32 {
    let row_ind = (y / square_length).floor() as i32;
    if row_ind >= y_squares {
        return -1;
    }
    if row_ind < 0 {
        return -2;
    }
    row_ind
}
pub fn find_square(x: f64, y: f64, x_squares: i32, y_squares: i32, square_length: f64) -> i32 {
    let row_ind = find_row(y, y_squares, square_length);
    let col_ind = find_col(x, x_squares, square_length);
    if col_ind < 0 || row_ind < 0 {
        return -1;
    }
    row_ind * x_squares + col_ind
}
pub fn compute_contacts(
    grid: &[Vec<Option<Box<Particle>>>],
    x_squares: i32,
    y_squares: i32,
    square_length: f64,
    contacts: &mut Vec<Contact>,
) -> usize {
    let mut k: usize = 0;
    for row in 0..y_squares {
        for col in 0..x_squares {
            if let Some(first) = &grid[row as usize][col as usize] {
                let mut p = Some(first.as_ref());
                while let Some(particle) = p {
                    let mut other = Some(first.as_ref());
                    while let Some(other_particle) = other {
                        if !std::ptr::eq(particle, other_particle) {
                            let overlap = compute_overlap(particle, other_particle);
                            if overlap > 0.0 && k < contacts.len() {
                                contacts[k].p1_idx = particle.idx as usize;
                                contacts[k].p2_idx = other_particle.idx as usize;
                                contacts[k].overlap = overlap;
                                k += 1;
                            }
                        }
                        other = other_particle.next.as_deref();
                    }
                    let left_col = find_col(
                        particle.x_coordinate - particle.radius * 2.0,
                        x_squares,
                        square_length,
                    )
                    .max(0);
                    let right_col = find_col(
                        particle.x_coordinate + particle.radius * 2.0,
                        x_squares,
                        square_length,
                    )
                    .min(x_squares - 1);
                    let bottom_row = find_row(
                        particle.y_coordinate - particle.radius * 2.0,
                        y_squares,
                        square_length,
                    )
                    .max(0);
                    let top_row = find_row(
                        particle.y_coordinate + particle.radius * 2.0,
                        y_squares,
                        square_length,
                    )
                    .min(y_squares - 1);
                    for neighbor_row in bottom_row..=top_row {
                        for neighbor_col in left_col..=right_col {
                            if neighbor_row == row && neighbor_col == col {
                                continue;
                            }
                            if let Some(neighbor_first) =
                                &grid[neighbor_row as usize][neighbor_col as usize]
                            {
                                let mut other = Some(neighbor_first.as_ref());
                                while let Some(other_particle) = other {
                                    let overlap = compute_overlap(particle, other_particle);
                                    if overlap > 0.0 && k < contacts.len() {
                                        contacts[k].p1_idx = particle.idx as usize;
                                        contacts[k].p2_idx = other_particle.idx as usize;
                                        contacts[k].overlap = overlap;
                                        k += 1;
                                    }
                                    other = other_particle.next.as_deref();
                                }
                            }
                        }
                    }
                    p = particle.next.as_deref();
                }
            }
        }
    }
    k
}
pub fn fill_grid(
    particles: &mut [Particle],
    x_squares: i32,
    y_squares: i32,
    square_length: f64,
    grid: &mut [Option<Box<Particle>>],
    grid_lasts: &mut [Option<Box<Particle>>],
) {
    for p in particles.iter_mut() {
        p.next = None;
        let square_ind = find_square(
            p.x_coordinate,
            p.y_coordinate,
            x_squares,
            y_squares,
            square_length,
        );
        if square_ind < 0 {
            continue;
        }
        let square_ind = square_ind as usize;
        if grid_lasts[square_ind].is_none() {
            grid[square_ind] = Some(Box::new(p.clone()));
            grid_lasts[square_ind] = Some(Box::new(p.clone()));
        } else {
            if let Some(last) = &mut grid_lasts[square_ind] {
                last.next = Some(Box::new(p.clone()));
            }
            grid_lasts[square_ind] = Some(Box::new(p.clone()));
        }
    }
}
