//! Planar rigid bodies carry momentum and collision response. Heave, pitch and
//! roll follow the wave plane independently so crests can't launch a hull.
use chart::{BOUNDARY, Chart, DT, EventKind, Vessel, bearing, forward, right, wrap};
use glam::{Vec2, Vec3};
use rapier3d::prelude::*;

#[derive(Default)]
pub(crate) struct Sea {
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad: BroadPhaseBvh,
    narrow: NarrowPhase,
    bodies: RigidBodySet,
    shapes: ColliderSet,
    joints: ImpulseJointSet,
    chains: MultibodyJointSet,
    ccd: CCDSolver,
}

pub(crate) struct Hull {
    pub v: Vessel,
    pub rudder: f32,
    body: RigidBodyHandle,
    rates: Vec3,
    clear: f32,
    outward: Vec2,
}

impl Sea {
    pub fn new(chart: &Chart) -> Self {
        let mut s = Self::default();
        for i in &chart.islands {
            s.shapes.insert(
                ColliderBuilder::cylinder(8., i.radius)
                    .translation(vector![i.pos.x, 0., i.pos.y])
                    .friction(0.12),
            );
        }
        s
    }

    #[cfg(test)]
    pub(super) fn counts(&self) -> (usize, usize) {
        (self.bodies.len(), self.shapes.len())
    }

    pub fn launch(&mut self, v: Vessel, rudder: f32) -> Hull {
        let vel = forward(v.yaw) * v.speed;
        let body = self.bodies.insert(
            RigidBodyBuilder::dynamic()
                .translation(vector![v.x, 0., v.z])
                .rotation(vector![0., -v.yaw, 0.])
                .linvel(vector![vel.x, 0., vel.y])
                .enabled_translations(true, false, true)
                .enabled_rotations(false, true, false)
                .can_sleep(false),
        );
        self.shapes.insert_with_parent(
            ColliderBuilder::capsule_z(4.8, 2.2)
                .mass(18_000.)
                .friction(0.1)
                .restitution(0.22),
            body,
            &mut self.bodies,
        );
        Hull {
            v,
            rudder,
            body,
            rates: Vec3::ZERO,
            clear: 0.,
            outward: Vec2::ZERO,
        }
    }

    pub fn remove(&mut self, h: &Hull) {
        self.bodies.remove(
            h.body,
            &mut self.islands,
            &mut self.shapes,
            &mut self.joints,
            &mut self.chains,
            true,
        );
    }

    pub fn steer(
        &mut self,
        h: &mut Hull,
        rudder: f32,
        sail: u8,
        brake: bool,
        wind: Vec2,
        chorus: bool,
    ) {
        let b = &mut self.bodies[h.body];
        let dir = forward(h.v.yaw);
        let vel = Vec2::new(b.linvel().x, b.linvel().z);
        let speed = dir.dot(vel);
        let target = [0., 4.6, 10.6][sail as usize] * (0.55 + 0.45 * wind.dot(dir).max(0.));
        // A held tow line or dropped sails bleeds speed, including after a pickup.
        let target = if brake {
            target.min(2.2)
        } else if chorus {
            target * 1.05
        } else {
            target
        };
        let tau = if brake {
            0.85
        } else if target < speed {
            1.65
        } else {
            3.2
        };
        let lateral = vel - dir * speed;
        let mut accel =
            dir * ((target - speed) / tau) - lateral * 2.4 + wind * 0.035 * (sail as f32);
        let mut desired = rudder;
        if h.clear > 0. {
            // Push off the contact normal and turn toward open water. This also
            // gives the rudder authority when pinned bow-first against a rock.
            h.clear = (h.clear - DT).max(0.);
            accel += h.outward * 8.;
            desired = (wrap(bearing(h.outward) - h.v.yaw) * 2.).clamp(-1., 1.);
        }
        h.rudder += (desired - h.rudder) * (DT / 0.32);
        let turn = (6. + 14. * (speed.abs() / 8.).min(1.)).to_radians();
        let omega = if h.clear > 0. { 0.76 } else { turn };
        let yaw_rate = b.angvel().y;
        b.set_angvel(
            vector![
                0.,
                (yaw_rate + (-h.rudder * omega - yaw_rate) * (DT / 0.16)).clamp(-0.9, 0.9),
                0.
            ],
            true,
        );
        let next = (vel + accel * DT).clamp_length_max(12.);
        b.set_linvel(vector![next.x, 0., next.y], true);
    }

    pub fn step(&mut self) {
        self.pipeline.step(
            &Vector::zeros(),
            &IntegrationParameters {
                dt: DT,
                ..Default::default()
            },
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.shapes,
            &mut self.joints,
            &mut self.chains,
            &mut self.ccd,
            &(),
            &(),
        );
    }

    pub fn read(&mut self, h: &mut Hull, frame: &chart::Frame) -> Option<EventKind> {
        let b = &mut self.bodies[h.body];
        let mut p = Vec2::new(b.translation().x, b.translation().z);
        let axis = b.rotation() * vector![0., 0., -1.];
        h.v.yaw = bearing(Vec2::new(axis.x, axis.z));
        let mut event = None;
        if p.length_squared() > BOUNDARY * BOUNDARY {
            h.outward = -p.normalize();
            p = -h.outward * (BOUNDARY - 0.5);
            b.set_translation(vector![p.x, 0., p.y], true);
            if h.clear <= 0. {
                event = Some(EventKind::Boundary);
            }
        } else if h.clear <= 0. {
            let shape = b.colliders()[0];
            if let Some(pair) = self
                .narrow
                .contact_pairs_with(shape)
                .find(|pair| pair.has_any_active_contact)
            {
                let other = if pair.collider1 == shape {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let center = self.shapes[other].translation();
                h.outward = (p - Vec2::new(center.x, center.z)).normalize_or_zero();
                event = Some(EventKind::Ground);
            }
        }
        if event.is_some() {
            h.clear = 2.8;
            b.apply_impulse(vector![h.outward.x, 0., h.outward.y] * b.mass() * 2.8, true);
        }
        h.v.x = p.x;
        h.v.z = p.y;
        h.v.speed = Vec2::new(b.linvel().x, b.linvel().z).length();
        let target = waterline_frame(p, h.v.yaw, frame);
        let mut pose = Vec3::new(h.v.y, h.v.pitch, h.v.roll);
        // Damped springs, slightly quicker in heave than in rotation.
        let frequency = Vec3::new(10., 6., 5.);
        h.rates += ((target - pose) * frequency - h.rates * 1.55) * frequency * DT;
        pose += h.rates * DT;
        h.v.y = pose.x;
        h.v.pitch = pose.y.clamp(-0.32, 0.32);
        h.v.roll = pose.z.clamp(-0.4, 0.4);
        event
    }
}

/// Recover stale snapshot positions before creating Rapier contacts. A valid
/// capsule has at least 2.2 m of beam clearance, allowing solver tolerance.
pub(crate) fn refloat(v: &mut Vessel, chart: &Chart, time: f32) -> bool {
    let p = v.pos();
    let Some(i) = chart
        .islands
        .iter()
        .find(|i| p.distance(i.pos) < i.radius + 1.9)
    else {
        return false;
    };
    let inward = -i.pos.normalize();
    let mut dir = (p - i.pos).try_normalize().unwrap_or(inward);
    let clearance = i.radius + 14.;
    // Only the original chart has shorelines crossing the world boundary.
    if (i.pos + dir * clearance).length() > BOUNDARY - 8. {
        dir = inward;
    }
    let safe = i.pos + dir * clearance;
    v.x = safe.x;
    v.z = safe.y;
    v.speed = 0.;
    v.yaw = bearing(dir);
    let water = waterline(safe, v.yaw, time);
    v.y = water.x;
    v.pitch = water.y;
    v.roll = water.z;
    true
}

pub(crate) fn waterline(pos: Vec2, yaw: f32, time: f32) -> Vec3 {
    waterline_frame(
        pos,
        yaw,
        &chart::Frame {
            time,
            ..Default::default()
        },
    )
}

fn waterline_frame(pos: Vec2, yaw: f32, frame: &chart::Frame) -> Vec3 {
    let (f, r) = (forward(yaw), right(yaw));
    let mut sum = Vec3::ZERO;
    // Least squares plane on a symmetric 4 x 3 grid. The diagonal entries
    // of X'X are 12, 3*(25+25/9+25/9+25) and 8*1.8^2.
    for bow in [-5., -5. / 3., 5. / 3., 5.] {
        for beam in [-1.8, 0., 1.8] {
            sum += Vec3::new(1., bow, beam) * frame.wave(pos + bow * f + beam * r);
        }
    }
    Vec3::new(
        sum.x / 12.,
        (sum.y / (500. / 3.)).atan(),
        (sum.z / 25.92).atan(),
    )
}
