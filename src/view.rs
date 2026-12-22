use chart::{Chart, Frame, forward, wrap, xyz};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, Vec4};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Lens {
    #[default]
    Chase,
    Deck,
    Helm,
    Orbit,
    Survey,
    Port,
    Broadside(usize),
    Lens,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub focus: Vec3,
    pub view: Mat4,
    pub inv: Mat4,
    pub sun: Vec3,
    pub fov: f32,
    pub aspect: f32,
    pub yaw: f32,
    pub side: Vec3,
    pub up: Vec3,
    pub solar: Vec3,
    pub night: f32,
    pub morning: f32,
    pub under_sail: bool,
}
impl Camera {
    pub fn new(eye: Vec3, focus: Vec3, fov: f32, aspect: f32, sun: Vec3) -> Self {
        let dir = (focus - eye).normalize();
        let side = dir.cross(Vec3::Y).normalize();
        let up = side.cross(dir);
        let view =
            Mat4::perspective_rh(fov, aspect, 0.18, 4500.) * Mat4::look_at_rh(eye, focus, Vec3::Y);
        Self {
            eye,
            focus,
            view,
            inv: view.inverse(),
            sun,
            fov,
            aspect,
            yaw: chart::bearing(dir.xz()),
            side,
            up,
            solar: sun,
            night: 0.,
            morning: 0.,
            under_sail: false,
        }
    }
    pub fn project(&self, p: Vec3, size: Vec2) -> Option<Vec2> {
        let q = self.view * p.extend(1.);
        (q.w > 0.05).then(|| (Vec2::new(q.x, -q.y) / q.w + Vec2::ONE) * 0.5 * size)
    }
    pub fn visible(&self, p: Vec3, radius: f32) -> bool {
        let rel = p - self.eye;
        let z = rel.dot((self.focus - self.eye).normalize());
        let y = z * (self.fov * 0.5).tan();
        z > -radius
            && rel.dot(self.side).abs() < y * self.aspect + radius * 2.
            && rel.dot(self.up).abs() < y + radius * 1.5
    }
    pub fn light_matrix(&self, ship: Vec3) -> Mat4 {
        let center = ship + (self.focus - self.eye).normalize() * 10.0;
        let light = (self.sun + Vec3::Y * 0.42).normalize();
        let rot = Mat4::look_at_rh(light * 170., Vec3::ZERO, Vec3::Y);
        let coord = rot * center.extend(1.);
        let texel = 104. / 2048.;
        let snap = Vec3::new(
            (coord.x / texel).round() * texel,
            (coord.y / texel).round() * texel,
            0.,
        );
        Mat4::orthographic_rh(-52., 52., -52., 52., 0.25, 380.)
            * Mat4::from_translation(-snap)
            * rot
    }
    pub fn right4(&self) -> Vec4 {
        self.side.extend(0.)
    }
}
/// Celestial motion follows the crew's watch. No new per-frame network
/// fields are necessary. Dawn is timed by the captain's simulation tick.
#[derive(Default, Clone, Copy, Debug)]
pub struct Almanac {
    seed: Option<u32>,
    level: u8,
    from: f32,
    transition: u64,
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Almanac {
    fn value(&self, tick: u64) -> f32 {
        let u = smooth(tick.saturating_sub(self.transition) as f32 / (8. * 60.));
        self.from + (self.level as f32 - self.from) * u
    }
    fn light(&mut self, f: &Frame) -> (Vec3, Vec3, f32, f32) {
        let stage = f.watch() - 1;
        if self.seed != Some(f.seed) || self.transition > f.tick {
            *self = Self {
                seed: Some(f.seed),
                level: stage,
                from: stage as f32,
                transition: f.tick,
            };
        } else if self.level != stage {
            self.from = self.value(f.tick);
            self.level = stage;
            self.transition = f.tick;
        }
        let age = if f.dawn() {
            f.tick.saturating_sub(f.dawn_tick) as f32 / 1200.
        } else {
            0.
        };
        let morning = smooth(age);
        let level = self.value(f.tick);
        let i = level.floor() as usize;
        let elevations = [6_f32, 2., -2., -8., -12., -12.];
        let altitude = elevations[i] + (elevations[i + 1] - elevations[i]) * level.fract();
        // The sun changes sides below the horizon. Only the last part of
        // the sunrise brings its disk back into view, over the home port.
        let elevation = (altitude + (4. - altitude) * smooth((age - 0.22) / 0.78)).to_radians();
        let azimuth = 0.159 + (f.time * 0.0027).sin() * 0.185 + 2.57 * smooth(age * 2.25);
        let solar = Vec3::new(
            azimuth.sin() * elevation.cos(),
            elevation.sin(),
            -azimuth.cos() * elevation.cos(),
        );
        let night = smooth((level - 0.36) / 2.8) * (1. - smooth((age - 0.12) / 0.81));
        let moon = Vec3::new(-0.41, 0.31, -0.88).normalize();
        let key = solar.lerp(moon, night).normalize_or_zero();
        (key, solar, night, morning)
    }
}
pub struct Rig {
    pub almanac: Almanac,
    pub free: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub sway: f32,
    pub lens: Lens,
    pub recoil: f32,
    pub shake: f32,
    pub motion: bool,
    pub aim: [f32; 2],
    pub elevate: [f32; 2],
    pub follow: f32,
    pub look_delay: f32,
    pub time: f32,
    pub still: bool,
    pub prev: Option<Camera>,
    /// Where the crew's deck is on the hull in use, as [`crate::world::Fit::crew`]. The helm and
    /// broadside eyes stand on it.
    pub deck: Mat4,
    /// Ship-local eye of the broadside view on a bought hull, x outboard on the side being aimed.
    pub gunner: Option<Vec3>,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            almanac: Almanac::default(),
            free: 0.,
            tilt: 0.,
            zoom: 1.,
            sway: 0.,
            lens: Lens::Chase,
            recoil: 0.,
            shake: 0.,
            motion: true,
            aim: [0.; 2],
            elevate: [0.16; 2],
            follow: 0.,
            look_delay: 0.,
            time: 0.,
            still: false,
            prev: None,
            deck: Mat4::IDENTITY,
            gunner: None,
        }
    }
}
impl Rig {
    pub fn look(&mut self, dx: f32, dy: f32) {
        self.look_delay = 2.15;
        if let Lens::Broadside(i) = self.lens {
            self.aim[i] = (self.aim[i] + dx * 0.0028).clamp(-0.79, 0.79);
            self.elevate[i] = (self.elevate[i] - dy * 0.00112).clamp(0.01, 0.41);
        } else {
            self.free = wrap(self.free + dx * 0.0046);
            self.tilt = (self.tilt + dy * 0.0034).clamp(-0.29, 0.98);
        }
    }
    pub fn reset(&mut self) {
        *self = Self {
            motion: self.motion,
            almanac: self.almanac,
            deck: self.deck,
            gunner: self.gunner,
            ..Self::default()
        }
    }
    /// A four-shot loop for the local fleet. The mast-height tracking shot
    /// follows the gap between two counter-rotating lanes. Its height guard
    /// accounts for islands generated by every chart seed.
    pub fn festival(
        &mut self,
        map: &Chart,
        aspect: f32,
        count: usize,
        age: f32,
        dt: f32,
    ) -> Camera {
        let r = match count {
            0..=1_000 => 380.,
            1_001..=10_000 => 1180.,
            _ => 3740.,
        };
        self.look_delay = (self.look_delay - dt).max(0.);
        let manual = self.look_delay > 0. || self.still;
        let shot = if !self.motion {
            3
        } else {
            (age / 12.) as u32 % 4
        };
        let cut = age % 12.;
        let a = if self.motion { age * 0.033 } else { 0. };
        let offset = |a: f32, rad: f32, h: f32| Vec3::new(rad * a.sin(), h, rad * a.cos());
        let (mut eye, mut target, mut fov) = match shot {
            0 => {
                let scale = (r * 0.52_f32).min(1220.);
                (
                    offset(
                        0.73 + a,
                        scale * 1.32,
                        scale * (0.42 + 0.16 * (cut * 0.26).sin()),
                    ),
                    Vec3::Y * (scale * 0.028),
                    54_f32,
                )
            }
            1 => {
                let arc = 0.089 * cut - 1.68;
                let rad = 190.;
                let mut at = offset(arc, rad, 13.7 + 1.72 * (cut * 0.51).sin());
                for i in &map.islands {
                    let d = i.pos.distance(at.xz());
                    at.y =
                        at.y.max((1. - smooth((d - i.radius) / 26.)) * (i.height + 18.));
                }
                (at, offset(arc + 0.46, rad + 3., at.y - 9.3), 65.)
            }
            2 => {
                let lamp = xyz(map.islands[0].pos, 0.) + atelier::coast::beacon();
                let side = offset(0.89 + cut * 0.063, 1., 0.);
                (
                    lamp + side * (18. + cut * 0.83) + Vec3::Y * (13. + 1.28 * cut),
                    lamp - side * 27. + Vec3::Y * (5. - 0.65 * cut),
                    60.,
                )
            }
            _ => {
                let rad = r * 1.75 / aspect.min(1.);
                (
                    offset(a, r * 0.016, rad * (1.08 - 0.057 * (0.26 * cut).sin())),
                    Vec3::ZERO,
                    64.,
                )
            }
        };
        if manual && (self.free.abs() + self.tilt.abs() + (self.zoom - 1.).abs()) > 0.0001 {
            let d = eye.distance(target);
            let from = eye - target;
            let pitch = (from.y / d).asin() + self.tilt;
            let pitch = pitch.clamp(0.065, 1.561);
            let yaw = from.x.atan2(from.z) + self.free;
            let size = (d * self.zoom).clamp(36., 7900.);
            eye = target + offset(yaw, size * pitch.cos(), size * pitch.sin());
            fov = 60.;
        } else if !manual {
            self.free = 0.;
            self.tilt = 0.;
            self.zoom = 1.;
        }
        if (eye.xz() - target.xz()).length_squared() < 0.001 {
            target.z -= 1.;
        }
        let sun = Vec3::new(-0.41, 0.31, -0.88).normalize();
        let mut cam = Camera::new(eye, target, fov.to_radians(), aspect, sun);
        cam.solar = Vec3::new(0.18, -0.21, -0.96).normalize();
        cam.night = 1.;
        let near = (eye.y * 0.0024).clamp(0.25, 10.);
        let far = (eye.length() + r * 1.65).max(9_000.);
        cam.view = Mat4::perspective_rh(cam.fov, aspect, near, far)
            * Mat4::look_at_rh(eye, target, Vec3::Y);
        cam.inv = cam.view.inverse();
        cam
    }
    pub fn camera(&mut self, f: &Frame, map: &Chart, aspect: f32, dt: f32, snap: bool) -> Camera {
        let s = f.ship;
        let t = f.time;
        let at = s.xyz();
        let speed = (s.speed / 10.).clamp(0., 1.);
        let (sun, solar, night, morning) = self.almanac.light(f);
        self.time += dt;
        self.look_delay = (self.look_delay - dt).max(0.);
        let mut y = at.y * 0.28;
        if snap || self.prev.is_none() {
            self.follow = s.yaw;
            self.sway = y
        }
        self.sway += (y - self.sway) * (1. - (-3. * dt).exp());
        y = self.sway;
        self.follow = wrap(self.follow + wrap(s.yaw - self.follow) * (1. - (-5.5 * dt).exp()));
        if self.lens == Lens::Chase && self.look_delay <= 0.0 && !self.still {
            self.free *= (-2. * dt).exp();
            self.tilt *= (-2. * dt).exp();
        }
        let yaw = self.follow + self.free;
        let dir = xyz(forward(yaw), 0.);
        let rear = yaw - 0.28;
        let high = 0.29 + self.tilt;
        let radius = self.zoom * (23.55 + speed * 1.2);
        let narrow = (1.4 / aspect).clamp(1., 1.75);
        let mut fov = (50. + 4. * speed) * narrow.sqrt();
        let home = Vec3::new(at.x, y, at.z);
        let t0 = if self.motion {
            (t / 3.8).clamp(0., 1.)
        } else {
            1.
        };
        let intro = (1. - t0) * (1. - t0);
        let mut eye = home - xyz(forward(rear), 0.) * radius * high.cos() * narrow
            + Vec3::Y * (1.65 + radius * high.sin() - intro * 2.5);
        let mut target = home + dir * 6.0 + Vec3::Y * (4.8 - self.tilt * 1.7 - intro * 0.8);
        let mut smooth = 8.;
        match self.lens {
            Lens::Chase => {}
            Lens::Deck => {
                let prow = crate::world::pose(s).transform_point3(Vec3::new(0.84, 4.33, -5.01));
                eye = prow;
                target = eye + dir * 16. - Vec3::Y * (0.8 + 12. * self.tilt);
                fov = 73.;
                smooth = 14.;
            }
            Lens::Helm => {
                eye = crate::world::pose(s)
                    .transform_point3(self.deck.transform_point3(Vec3::new(0.55, 5.24, 6.59)));
                target = eye + dir * 16. - Vec3::Y * (1.62 + 16. * self.tilt);
                fov = 71.;
                smooth = 18.;
            }
            Lens::Lens => {
                eye = home + Vec3::Y * 12.7 + dir * 4.6;
                target = eye + dir * 35. - Vec3::Y * (2.4 + 35. * self.tilt);
                fov = 20.;
            }
            Lens::Survey => {
                eye = home + Vec3::new(0., 122., 38.) * self.zoom;
                target = home + Vec3::new(0., 0., -35.);
                fov = 63.;
            }
            Lens::Port => {
                let rock = map.islands[0].pos;
                eye = xyz(rock + Vec2::new(42., 32.), 19.);
                target = xyz(rock, 19.);
                fov = 60.;
            }
            Lens::Orbit => {
                let a = if self.still {
                    yaw
                } else {
                    yaw + 0.5 + (self.time * 0.139) % std::f32::consts::TAU
                };
                let d = 25.7 * self.zoom;
                let h = if self.still {
                    0.22 + self.tilt
                } else {
                    0.23 + self.tilt + 0.17 * (self.time * 0.4).sin()
                };
                eye = home - xyz(forward(a), 0.) * d * h.cos() + Vec3::Y * (1.65 + d * h.sin());
                target = home + Vec3::Y * 4.75;
                fov = 44.;
                smooth = 5.;
            }
            Lens::Broadside(i) => {
                let ad = s.yaw + if i == 0 { -FRAC_PI_2 } else { FRAC_PI_2 } + self.aim[i];
                let a = xyz(forward(ad), 0.);
                let b = xyz(forward(s.yaw), 0.);
                eye = match self.gunner {
                    // Over the rail of a bought hull, clear of its mizzen.
                    Some(g) => {
                        let side = if i == 0 { -1. } else { 1. };
                        home + glam::Quat::from_rotation_y(-s.yaw) * Vec3::new(side * g.x, g.y, g.z)
                    }
                    None => home - a * 0.9 + Vec3::Y * 5.75 - b * 4.3,
                };
                target = home + a * 50. + Vec3::Y * (3.1 + 0.7 * (self.elevate[i] - 0.16) * 50.);
                fov = 44.;
                smooth = 13.;
            }
        }
        if let Some(prev) = self.prev.filter(|_| !snap) {
            let k = 1. - (-smooth * dt).exp();
            eye = prev.eye.lerp(eye, k);
            target = prev.focus.lerp(target, k);
            fov = prev.fov.to_degrees() + (fov - prev.fov.to_degrees()) * k;
        }
        let flat = eye.xz() - at.xz();
        if flat.length_squared() > 1. && !matches!(self.lens, Lens::Survey | Lens::Port) {
            for i in map.islands {
                let along = ((i.pos - at.xz()).dot(flat) / flat.length_squared()).clamp(0., 1.);
                let blocked =
                    (i.radius + 1.2 - (at.xz() + flat * along).distance(i.pos)).clamp(0., 9.);
                if blocked > 0. && along > 0.0 {
                    eye.y = eye.y.max(4. + blocked * 2.5);
                }
            }
        }
        eye.y = eye.y.max(f.wave(eye.xz()) + 1.6);
        self.recoil *= (-6.5 * dt).exp();
        self.shake *= (-7.7 * dt).exp();
        let mut cam = Camera::new(eye, target, fov.to_radians(), aspect, sun);
        cam.solar = solar;
        cam.night = night;
        cam.morning = morning;
        self.prev = Some(cam);
        if self.motion && self.shake + self.recoil > 0.005 {
            let jitter =
                Vec3::new((t * 126.).sin(), (t * 154.).cos(), (t * 145.).sin()) * self.shake * 0.12;
            eye += jitter + ((eye - target).normalize()) * self.recoil;
            cam = Camera::new(eye, target - jitter * 0.75, cam.fov, aspect, sun);
            cam.solar = solar;
            cam.night = night;
            cam.morning = morning;
        }
        cam.under_sail = self.lens == Lens::Helm;
        cam
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dusk_blends_for_eight_seconds_then_sunrise_tracks_the_dawn_tick() {
        let mut a = Almanac::default();
        let mut f = Frame {
            seed: 21,
            ..Frame::default()
        };
        let (_, sun, night, _) = a.light(&f);
        assert_eq!(night, 0.);
        assert!((sun.y.asin().to_degrees() - 6.).abs() < 0.01);
        f.tick = 60;
        f.night_lamps = 4;
        assert_eq!(a.light(&f).1, sun);
        f.tick += 240;
        assert!((a.light(&f).1.y.asin().to_degrees() - 4.).abs() < 0.01);
        f.tick += 240;
        assert!((a.light(&f).1.y.asin().to_degrees() - 2.).abs() < 0.01);
        f.night_lamps = 16;
        a.light(&f);
        f.tick += 480;
        assert_eq!(a.light(&f).2, 1.);
        f.night_lamps = 20;
        f.dawn_tick = f.tick;
        for i in 0..=1200 {
            f.tick = f.dawn_tick + i;
            let (key, solar, night, dawn) = a.light(&f);
            assert!(key.is_normalized() && solar.is_normalized());
            assert!((0.0..=1.).contains(&dawn) && (0.0..=1.).contains(&night));
        }
        let (_, rise, late, dawn) = a.light(&f);
        assert_eq!((late, dawn), (0., 1.));
        assert!(rise.z > 0.8 && rise.y > 0.);
    }
}
