use chart::{Chart, DT, Frame, Helm, PORT, RANGE, Vessel, bearing, forward, right, wrap};
use glam::Vec2;
use std::f32::consts::FRAC_PI_2;

/// Follow the first light out and back in the demonstration. Only public
/// observations and the same controls as a human helm are used.
pub fn autopilot(f: &Frame) -> Helm {
    autopilot_with_chart(f, &Chart::for_voyage(f.seed, f.tide.max(f.voyages)))
}

/// Reuse the session's chart when driving the helm every tick.
pub fn autopilot_with_chart(f: &Frame, chart: &Chart) -> Helm {
    if !f.alive() {
        return Helm::default();
    }
    if f.dawn() {
        return Helm {
            sail: 0,
            repair: f.ship.hp < 100.,
            ..Helm::default()
        };
    }
    let outbound = f.cargo == 0;
    let target = if outbound {
        chart.stations[f.nearest_with_chart(chart).unwrap_or(0)]
    } else {
        PORT
    };
    let v = f.ship;
    let distance = v.pos().distance(target);
    let error = avoid(v, target, chart);
    let mut helm = Helm {
        sail: if outbound && distance < 30. {
            0
        } else if error.abs() > 1.15 || outbound && distance < 55. {
            1
        } else {
            2
        },
        rudder: (error * 2.6 - f.rudder * 0.32).clamp(-1., 1.),
        gather: outbound && distance < 52.,
        // Use the whole slow approach and turn to repair before the next chase.
        repair: v.hp < 100.,
        dim: !outbound && v.hp < 42.,
        ..Helm::default()
    };
    for e in &f.enemies {
        let to = e.pos() - v.pos();
        let angle = wrap(bearing(to) - v.yaw);
        let side = usize::from(angle > 0.);
        if to.length() < RANGE - 12. && (angle.abs() - FRAC_PI_2).abs() < 0.73 {
            helm.fire[side] = true;
            helm.aim[side] = angle - angle.signum() * FRAC_PI_2;
        }
    }
    helm
}

// Choose a tangent on the near side of the first obstruction.
fn avoid(v: Vessel, target: Vec2, chart: &Chart) -> f32 {
    let route = target - v.pos();
    let dir = route.normalize_or_zero();
    let heading = bearing(dir);
    let mut course = heading;
    let mut nearest = route.length();
    for i in &chart.islands {
        let delta = i.pos - v.pos();
        let ahead = dir.dot(delta);
        let cross = dir.perp_dot(delta);
        let radius = i.radius + 16.;
        if ahead > 0. && ahead < nearest && cross.abs() < radius {
            nearest = ahead;
            let offset = (radius / delta.length()).min(1.).asin() + 0.10;
            course = bearing(delta) - cross.signum() * offset;
        }
    }
    wrap(course - v.yaw)
}

#[derive(Default)]
pub(crate) struct Brain {
    last_seen: Option<Vec2>,
    warning: f32,
    side: usize,
}

pub(crate) struct Order {
    pub rudder: f32,
    pub sail: u8,
    pub fire: Option<usize>,
    pub warning: bool,
}

impl Brain {
    pub fn think(&mut self, v: Vessel, f: &Frame, chart: &Chart) -> Order {
        let delta = f.ship.pos() - v.pos();
        let distance = delta.length();
        let range = (300. + 150. * f.cargo as f32)
            * (1. - 0.5 * f.storm)
            * if f.dimmed { 0.24 } else { 1. };
        let visible = distance < range
            && !chart.islands.iter().any(|i| {
                let t = (i.pos - v.pos()).dot(delta) / delta.length_squared().max(0.01);
                (0.0..1.).contains(&t) && (v.pos() + t * delta).distance(i.pos) < i.radius
            });
        let mut sail = 2;
        let target = if visible {
            self.last_seen = Some(f.ship.pos());
            // Come up on a parallel course, maintaining a clear firing lane.
            let side = right(f.ship.yaw);
            let beam = -side.dot(delta).signum();
            let lane = f.ship.pos() + side * beam * 62.;
            if distance < 100. && delta.dot(forward(f.ship.yaw)) < 4. {
                sail = 1;
            }
            lane + forward(f.ship.yaw) * (25. + f.ship.speed * 3.)
        } else if let Some(p) = self.last_seen {
            if p.distance(v.pos()) < 30. {
                self.last_seen = None;
            }
            p
        } else {
            sail = 1;
            v.pos() + forward(v.yaw) * 75.
        };
        let angle = wrap(bearing(delta) - v.yaw);
        let side = usize::from(angle > 0.);
        let mut fire = None;
        if visible
            && distance < 208.
            && (angle.abs() - FRAC_PI_2).abs() < 0.78
            && v.cooldown[side] <= 0.
            && v.cooldown[1 - side] <= 0.
            && (self.warning == 0. || self.side == side)
        {
            self.side = side;
            self.warning += DT;
            if self.warning >= 0.95 {
                fire = Some(side);
                self.warning = 0.;
            }
        } else {
            self.warning = 0.;
        }
        Order {
            rudder: (avoid(v, target, chart) * 2.4).clamp(-1., 1.),
            sail,
            fire,
            warning: self.warning > 0.,
        }
    }
}
