//! Stands in for a device on systems this game has no sound for.
use super::desk::Errand;
use super::feeder::Line;
use super::{Delivery, Extras};

pub struct Outlet {
    told: bool,
}
impl Outlet {
    pub fn new() -> Self {
        Self { told: false }
    }
    pub fn now(&self) -> f64 {
        0.0
    }
    pub fn opened(&mut self) -> Option<Result<Line, String>> {
        let first = !std::mem::replace(&mut self.told, true);
        first.then(|| Err("この環境の再生には未対応".into()))
    }
    pub fn arrival(&mut self) -> Option<Delivery> {
        None
    }
    pub fn extras(&mut self) -> Option<Extras> {
        None
    }
    pub fn run(&mut self, _: Errand) {}
}
