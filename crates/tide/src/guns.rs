use chart::{
    Chart, DT, Frame, GRAVITY, Helm, RANGE, SHOT_SPEED, Shot, Vessel, bearing, forward, right,
    wrap, xyz,
};
use glam::{EulerRot, Quat, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

pub(crate) fn select(f: &Frame, input: Helm, side: usize) -> Option<Vessel> {
    let yaw = f.ship.yaw + broadside(side) + input.aim[side];
    f.enemies
        .iter()
        .filter_map(|e| {
            let delta = e.pos() - f.ship.pos();
            let error = wrap(bearing(delta) - yaw).abs();
            (error < 0.46 && delta.length() < RANGE && input.elevation[side] < 0.36)
                .then_some((error + delta.length() * 0.0005, *e))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e)
}

fn broadside(side: usize) -> f32 {
    if side == 0 { -FRAC_PI_2 } else { FRAC_PI_2 }
}

pub(crate) fn aim(
    v: Vessel,
    side: usize,
    bow: f32,
    input: Helm,
    target: Option<Vessel>,
    miss: f32,
) -> (Vec3, Vec3) {
    // Match atelier's barrel tips in ship space, including heave and heel.
    let beam = if side == 0 { -2.57 } else { 2.57 };
    let pose = Quat::from_euler(EulerRot::YXZ, -v.yaw, v.pitch, v.roll);
    let p = v.xyz() + pose * Vec3::new(beam, 1.22, -bow);
    let axis = v.yaw + broadside(side);
    let mut yaw = axis + input.aim[side];
    let mut elevation = input.elevation[side];
    if let Some(t) = target {
        let vel = forward(t.yaw) * t.speed;
        let mut delta = t.pos() - p.xz();
        // Fixed-point interception at the lower ballistic arc, including
        // travel by the target. Each gun converges from its own muzzle.
        for _ in 0..4 {
            let flight = (delta.length() / (SHOT_SPEED * elevation.cos())).max(0.04);
            delta = t.pos() + vel * flight + right(t.yaw) * miss - p.xz();
            elevation = ((t.y + 1.35 - p.y + 0.5 * GRAVITY * flight * flight)
                / delta.length().max(1.))
            .atan()
            .clamp(-0.08, 0.40);
        }
        yaw = axis + wrap(bearing(delta) - axis).clamp(-1.05, 1.05);
    }
    (p, xyz(forward(yaw) * elevation.cos(), elevation.sin()))
}

pub(crate) enum Impact {
    Hit(u32),
    Splash,
}

pub(crate) fn advance(s: &mut Shot, f: &Frame, chart: &Chart) -> Option<Impact> {
    let mut v = Vec3::from(s.v);
    let p = Vec3::from(s.p) + v * DT - Vec3::Y * (0.5 * GRAVITY * DT * DT);
    v.y -= GRAVITY * DT;
    s.p = p.to_array();
    s.v = v.to_array();
    // The low four bits index the guns fired this tick. Keeping launch
    // time in the id also preserves remaining range across snapshot restores.
    let age = (f.tick as u32).wrapping_sub(s.id >> 4) & 0x0fff_ffff;
    if v.xz().length() * DT * age as f32 > RANGE {
        return Some(Impact::Splash);
    }
    // A 70 m/s step is <=1.17 m, smaller than hull radius and freeboard.
    let hit = |t: &Vessel| {
        let d = p.xz() - t.pos();
        let bow = forward(t.yaw).dot(d);
        let beam = right(t.yaw).dot(d);
        let height = p.y - t.y - bow * t.pitch.sin() - beam * t.roll.sin();
        (bow.abs() - 4.8).max(0.).powi(2) + beam * beam < 2.6 * 2.6 && (-1.7..4.2).contains(&height)
    };
    if s.hostile {
        if hit(&f.ship) {
            return Some(Impact::Hit(f.ship.id));
        }
    } else if let Some(t) = f.enemies.iter().find(|t| hit(t)) {
        return Some(Impact::Hit(t.id));
    }
    if p.y < f.wave(p.xz())
        || chart
            .islands
            .iter()
            .any(|i| p.y < i.height && p.xz().distance_squared(i.pos) < i.radius * i.radius)
    {
        return Some(Impact::Splash);
    }
    None
}
