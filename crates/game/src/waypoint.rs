use crate::*;

pub const GPS_SLOTS_RVA: u64 = 0xab6_c7a8;

pub const VT_GPS_ROUTE: u64 = 0x632_4ba8;

pub fn waypoint(g: &Game) -> Option<[f32; 3]> {
    [4u64, 0, 1, 2, 3].into_iter().find_map(|i| {
        let p = g.u64_at(g.base + GPS_SLOTS_RVA + i * 8).filter(|&p| p != 0)?;
        if g.u64_at(p)? != g.base + VT_GPS_ROUTE {
            return None;
        }
        let d = g.read_f32x3_at(p + 0x20)?;
        (d.iter().all(|v| v.is_finite()) && d[0].abs() + d[1].abs() > 1.0 && d[0].abs() < 1e5 && d[1].abs() < 1e5)
            .then_some(d)
    })
}

pub fn to_waypoint(g: &Game) -> String {
    match waypoint(g) {
        Some(d) => teleport(g, [d[0], d[1], d[2] + 1.0]),
        None => "NO MAP DESTINATION, SET ONE IN THE MAP FIRST".into(),
    }
}
