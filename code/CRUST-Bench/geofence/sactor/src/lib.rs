#[derive(Clone, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
pub fn geofence_tan(x: f64) -> f64 {
    x.tan()
}
pub fn geofence_log(x: f64) -> f64 {
    x.ln()
}
pub fn lat2y_m(lat: f64) -> f64 {
    fn geofence_tan(x: f64) -> f64 {
        x.tan()
    }
    fn geofence_log(x: f64) -> f64 {
        x.ln()
    }
    geofence_log(geofence_tan(
        (lat / (180.0 / std::f64::consts::PI)) / 2.0 + std::f64::consts::PI / 4.0,
    )) * 6378137.0
}
pub fn lon2x_m(lon: f64) -> f64 {
    const M_PI: f64 = std::f64::consts::PI;
    (lon.to_radians()) * 6378137.0
}
pub fn is_position_in_geofence(p: &Point, vertices: &[Point]) -> bool {
    let xy: Vec<Point> = vertices
        .iter()
        .map(|vertex| Point {
            x: lon2x_m(vertex.x),
            y: lat2y_m(vertex.y),
        })
        .collect();
    let p_m = Point {
        x: lon2x_m(p.x),
        y: lat2y_m(p.y),
    };
    is_point_in_polygon(&p_m, &xy)
}
pub fn is_point_in_polygon(p: &Point, vertices: &[Point]) -> bool {
    let mut number_of_intersections = 0;
    let x = p.x;
    let y = p.y;
    let number_of_vertices = vertices.len();
    if number_of_vertices < 3 {
        return false;
    }
    for i in 0..number_of_vertices {
        let current = &vertices[i];
        let next = &vertices[(i + 1) % number_of_vertices];
        let x1 = current.x;
        let y1 = current.y;
        let x2 = next.x;
        let y2 = next.y;
        if (y1 > y && y2 > y) || (y1 < y && y2 < y) {
            continue;
        } else {
            let s = x1 + (x2 - x1) * ((y - y1) / (y2 - y1));
            if s <= x {
                number_of_intersections += 1;
                if x == x1 && y == y1 {
                    number_of_intersections -= 1;
                } else if s == x1 && y == y1 {
                    number_of_intersections -= 1;
                }
            }
        }
    }
    number_of_intersections % 2 == 1
}
