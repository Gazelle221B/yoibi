//! Recorded loops under the voyage, from the optional pak: the sea from the deck, wind and rain,
//! a shore close by, gulls over the harbour and the tavern. Each follows the scene, and the
//! timber, gulls and tavern table add a recorded moment now and then.
use crate::clip::Clip;
use crate::dsp::{BLOCK, Bus, Ramp, Rng, ease, mix, smooth};
use crate::samples::Samples;
use crate::stock::{BEDS, Bed, Pool};
use crate::tape::Tape;
use crate::{Place, Scene};

/// A loop sits at -23 LUFS. This brings it to the level of the sea that is synthesized.
const LEVEL: f32 = 0.75;

struct Loop {
    clip: Option<Clip>,
    at: f64,
    level: Ramp,
    /// Share of the loop that goes to the shared space.
    wet: f32,
}

pub struct Beds {
    loops: [Loop; BEDS],
    rng: Rng,
    creak: f32,
    gull: f32,
    table: f32,
    block_rate: f32,
}

impl Beds {
    pub fn new(rate: f32) -> Self {
        Self {
            loops: std::array::from_fn(|i| Loop {
                clip: None,
                at: 0.0,
                level: Ramp::new(0.0),
                wet: [0.06, 0.1, 0.08, 0.22, 0.25, 0.3, 0.12, 0.08][i],
            }),
            rng: Rng::new(0x0bed_5eed),
            creak: 3.0,
            gull: 2.0,
            table: 2.0,
            block_rate: rate / BLOCK as f32,
        }
    }

    /// Keeps a loop and starts it somewhere in the middle, so that two games never sound alike.
    pub fn stock(&mut self, bed: Bed, clip: Clip) {
        let at = (self.rng.unit() * clip.frames() as f32) as f64;
        let place = &mut self.loops[bed as usize];
        place.at = at;
        place.clip = Some(clip);
    }

    pub fn has(&self, bed: Bed) -> bool {
        self.loops[bed as usize].clip.is_some()
    }

    /// How far each bed should sound now.
    fn goals(scene: &Scene, place: &Place) -> [f32; BEDS] {
        let (speed, storm) = (scene.speed, scene.storm);
        let outside = 1.0 - 0.85 * place.tavern;
        let calm = 1.0 - smooth(0.25, 0.9, storm);
        [
            // Deck: always there, a little busier when making way.
            mix(0.85, 0.45, storm) * (0.85 + 0.3 * speed) * outside,
            // Wind rises with the storm, and some with speed.
            (smooth(0.12, 0.85, storm) * 1.1 + 0.12 * speed) * outside,
            smooth(0.35, 0.95, storm) * 0.95 * outside,
            place.coast * mix(0.75, 1.15, storm) * outside,
            place.coast * place.night * calm * 0.8 * outside,
            place.harbour * mix(1.0, 0.45, place.night) * calm * outside,
            place.tavern * 0.9,
            place.tavern * 0.7,
        ]
    }

    /// Recorded moments: timber working, gulls in the harbour, the tavern's table.
    pub fn moments(&mut self, scene: &Scene, place: &Place, samples: &mut Samples) {
        let dt = 1.0 / self.block_rate;
        let outside = 1.0 - 0.85 * place.tavern;
        let strain = (0.75 * scene.storm + 0.45 * scene.speed).min(1.0);
        self.creak -= dt;
        if self.creak <= 0.0 {
            self.creak = self.rng.range(2.6, 7.5) * mix(1.0, 0.4, strain);
            let gain = self.rng.range(0.16, 0.3) * mix(0.75, 1.3, strain) * outside;
            samples.fire(Pool::Creak, self.rng.range(-0.7, 0.7), gain, 0.35);
        }
        let birds = (place.harbour + 0.35 * place.coast).min(1.0)
            * mix(1.0, 0.3, place.night)
            * (1.0 - smooth(0.2, 0.8, scene.storm))
            * outside;
        self.gull -= dt;
        if self.gull <= 0.0 {
            self.gull = self.rng.range(1.5, 6.0) / birds.max(0.25);
            if birds > 0.08 {
                let far = self.rng.range(0.25, 0.8);
                let gain = 0.32 * birds * (1.0 - 0.6 * far);
                samples.fire(Pool::Gull, self.rng.range(-0.9, 0.9), gain, far);
            }
        }
        self.table -= dt;
        if self.table <= 0.0 {
            self.table = self.rng.range(2.0, 7.0);
            if place.tavern > 0.5 {
                let gain = self.rng.range(0.18, 0.34) * place.tavern;
                samples.fire(Pool::Tavern, self.rng.range(-0.6, 0.6), gain, 0.2);
            }
        }
    }

    pub fn render(
        &mut self,
        scene: &Scene,
        place: &Place,
        tape: &Tape,
        dry: &mut Bus,
        send: &mut Bus,
    ) {
        let goals = Self::goals(scene, place);
        let mut part = Bus::new();
        for (bed, goal) in self.loops.iter_mut().zip(goals) {
            let Some(clip) = &bed.clip else { continue };
            let now = bed.level.end();
            let next = now + (goal * LEVEL - now) * ease(0.8, self.block_rate);
            bed.level.aim(if next < 1.0e-4 && goal == 0.0 {
                0.0
            } else {
                next
            });
            if now == 0.0 && bed.level.end() == 0.0 {
                continue;
            }
            tape.read_loop(clip, &mut bed.at, &mut part);
            for i in 0..BLOCK {
                let g = bed.level.at(i);
                let (l, r) = (part.l[i] * g, part.r[i] * g);
                dry.l[i] += l;
                dry.r[i] += r;
                send.l[i] += l * bed.wet;
                send.r[i] += r * bed.wet;
            }
        }
    }

    /// Whether the tavern has a sound of its own, behind whose walls the sea should go.
    pub fn indoors(&self) -> bool {
        self.has(Bed::Crowd) || self.has(Bed::Fire)
    }

    /// How much of the synthesized sea is now heard from recordings, 0..1.
    pub fn recorded(&self) -> f32 {
        if self.has(Bed::Deck) { 1.0 } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seconds: f32) -> Clip {
        let mut rng = Rng::new(3);
        let pcm: Vec<i16> = (0..(seconds * 48_000.0) as usize * 2)
            .map(|_| (rng.noise() * 3000.0) as i16)
            .collect();
        Clip::from_pcm(&pcm, true).unwrap()
    }
    fn power(beds: &mut Beds, scene: &Scene, place: &Place, blocks: usize) -> f32 {
        let tape = Tape::new(48_000.0);
        let mut total = 0.0;
        for _ in 0..blocks {
            let (mut dry, mut send) = (Bus::new(), Bus::new());
            beds.render(scene, place, &tape, &mut dry, &mut send);
            total += dry.l.iter().chain(&dry.r).map(|x| x * x).sum::<f32>();
        }
        total / blocks as f32
    }

    #[test]
    fn loops_follow_the_scene_and_go_on_forever() {
        let mut beds = Beds::new(48_000.0);
        beds.stock(Bed::Rain, noise(2.0));
        beds.stock(Bed::Crowd, noise(1.0));
        let calm = Scene::default();
        let storm = Scene {
            storm: 1.0,
            ..Scene::default()
        };
        let sea = Place::default();
        let tavern = Place {
            tavern: 1.0,
            ..Place::default()
        };
        assert_eq!(power(&mut beds, &calm, &sea, 4000), 0.0);
        // Far longer than either loop: it never runs out.
        let wet = power(&mut beds, &storm, &sea, 6000);
        let later = power(&mut beds, &storm, &sea, 3000);
        assert!(wet > 0.0 && later > wet * 0.8, "{wet} {later}");
        let inside = power(&mut beds, &storm, &tavern, 6000);
        let rain_inside = {
            let mut only = Beds::new(48_000.0);
            only.stock(Bed::Rain, noise(2.0));
            power(&mut only, &storm, &tavern, 6000)
        };
        assert!(
            inside > 0.0 && rain_inside < later * 0.1,
            "{inside} {rain_inside} {later}"
        );
        assert_eq!(beds.recorded(), 0.0);
        beds.stock(Bed::Deck, noise(1.0));
        assert_eq!(beds.recorded(), 1.0);
    }
}
