use super::*;

fn press(v: &mut Voyage, key: Key) {
    v.key(key, true);
    v.key(key, false);
}

fn advance(v: &mut Voyage, frames: usize) {
    for _ in 0..frames {
        v.advance(DT, 16. / 9.);
        v.sounds.clear();
    }
}

#[test]
fn prize_survives_a_checkpoint_and_a_guest_snapshot_without_consuming_a_station() {
    let mut f = Game::new(579).frame().clone();
    let previous = wire::snapshot(&f, 12, 0, 0);
    let mut guest = Voyage::new(777);
    guest.link(Role::Guest, 1, 3, 579);
    assert!(guest.receive(&previous));
    f.tick = 6;
    f.time = 0.1;
    f.cargo = 1;
    f.kills = 1;
    f.total_score = 60;
    f.events.push(chart::Event {
        seq: 1,
        time: f.time,
        kind: EventKind::Prize,
        value: 1,
        ..Default::default()
    });
    let data = wire::snapshot(&f, 12, 0, 0);
    assert!(guest.receive(&data));
    assert_eq!(guest.crew.stream.latest(), Some(&f));
    let mut solo = Voyage::new(579);
    assert!(solo.restore(&data));
    assert_eq!(solo.live.frame().cargo, 1);
    assert_eq!(solo.live.frame().taken, [false; 4]);
    assert!(solo.restore(&previous));
    f.kills = 0;
    assert!(wire::unseal(&wire::snapshot(&f, 12, 0, 0)).is_none());
    f.kills = 1;
    f.taken = [true, true, false, false];
    assert!(wire::unseal(&wire::snapshot(&f, 12, 0, 0)).is_none());
    f.taken = [false; 4];
    f.events[0].value = 5;
    assert!(wire::unseal(&wire::snapshot(&f, 12, 0, 0)).is_none());
}

#[test]
fn a_helmsman_can_take_a_prize_in_the_drill_and_keep_the_real_voyage() {
    let mut v = Voyage::new(2026);
    let before = v.live.frame().clone();
    press(&mut v, Key::F6);
    v.key(Key::KeyD, true);
    advance(&mut v, 105);
    v.key(Key::KeyD, false);
    advance(&mut v, 165);
    v.key(Key::Space, true);
    advance(&mut v, 455);
    v.key(Key::Space, false);
    assert_eq!((v.display.cargo, v.display.kills), (4, 1));
    assert_eq!(v.display.taken, [true, true, true, false]);
    assert!(
        v.display
            .events
            .iter()
            .any(|e| e.kind == EventKind::Prize && e.value == 4)
    );
    assert!(
        v.highlight
            .as_ref()
            .is_some_and(|(text, _)| text.contains("灯を奪った"))
    );
    assert_eq!(v.target(), (None, PORT));
    press(&mut v, Key::F6);
    assert_eq!(v.live.frame(), &before);
}

#[test]
fn exhibitions_preserve_the_active_voyage_and_resume_it() {
    for key in [Key::F2, Key::F4, Key::F6] {
        let mut v = Voyage::new(77);
        v.interact();
        advance(&mut v, 120);
        let before = v.live.frame().clone();
        press(&mut v, key);
        assert!(v.demo(), "{key:?}");
        advance(&mut v, 120);
        assert_eq!(v.live.frame(), &before, "{key:?}");
        assert!(v.display.tick > 0);
        if key == Key::F4 {
            for expected in [10_000, 100_000, 0] {
                press(&mut v, key);
                assert_eq!(v.crowd, expected);
            }
        } else {
            press(&mut v, key);
        }
        assert!(!v.demo());
        assert_eq!(v.live.frame(), &before);
        advance(&mut v, 1);
        assert_eq!(v.live.frame().tick, before.tick + 1);
    }
}

#[test]
fn changing_chart_requires_two_distinct_presses_within_the_window() {
    let mut v = Voyage::new(77);
    v.interact();
    advance(&mut v, 120);
    let before = v.live.frame().clone();
    press(&mut v, Key::F5);
    assert_eq!(v.live.frame(), &before);
    advance(&mut v, 240);
    press(&mut v, Key::F5);
    assert_eq!(v.live.frame().seed, before.seed);
    press(&mut v, Key::F5);
    assert_ne!(v.live.frame().seed, before.seed);
    assert_eq!(v.live.frame().tick, 0);
    assert_eq!(v.page, Page::Sail);
}

#[test]
fn crew_orders_reach_their_assigned_stations_and_expire() {
    let mut captain = Voyage::new(77);
    captain.link(Role::Captain, 0, 15, 77);
    let mut crew: Vec<_> = (1..=3)
        .map(|seat| {
            let mut v = Voyage::new(88);
            v.link(Role::Guest, seat, 15, 77);
            v
        })
        .collect();
    for (i, guest) in crew.iter_mut().enumerate() {
        guest.helm = Helm {
            sail: 2,
            rudder: 1.,
            dim: true,
            repair: true,
            fire: [true; 2],
            aim: [0.1, -0.1],
            elevation: [0.2; 2],
            ..Default::default()
        };
        let data = guest.orders();
        assert!(captain.command(i as u8 + 1, &data));
        assert!(!captain.command(i as u8 + 1, &data));
    }
    advance(&mut captain, 1);
    assert!(captain.live.frame().dimmed);
    assert_eq!(
        captain.live.frame().rudder,
        0.,
        "the captain retains the helm"
    );
    let fired: Vec<_> = captain
        .live
        .frame()
        .events
        .iter()
        .filter(|e| e.kind == EventKind::Cannon)
        .collect();
    assert!(fired.iter().any(|e| e.dir[0] < 0.), "port gunner fires");
    assert!(
        fired.iter().any(|e| e.dir[0] > 0.),
        "starboard gunner fires"
    );
    advance(&mut captain, 30);
    assert!(
        !captain.live.frame().dimmed,
        "expired keeper orders release the controls"
    );
    captain.link(Role::Captain, 0, 1, 77);
    assert!(!captain.command(1, &crew[0].orders()));
}

#[test]
fn four_seats_share_song_and_chorus_through_real_datagrams() {
    let mut captain = Voyage::new(77);
    captain.link(Role::Captain, 0, 15, 77);
    captain.sing(0, 0., false);
    captain.tap();
    let mut crew: Vec<_> = (1..=3)
        .map(|seat| {
            let mut v = Voyage::new(88);
            v.link(Role::Guest, seat, 15, 77);
            v
        })
        .collect();
    let data = captain.snapshot();
    for guest in &mut crew {
        assert!(guest.receive(&data));
        assert_eq!(guest.songs.id, captain.songs.id);
        guest.tap();
        assert_eq!(guest.songs.tap, 1);
        let data = guest.orders();
        assert!(captain.command(guest.crew.seat, &data));
    }
    advance(&mut captain, 1);
    assert_eq!(captain.songs.chorus, 15);
    assert!(captain.songs.voyage_bonus > 0.);
    let data = captain.snapshot();
    for guest in &mut crew {
        assert!(guest.receive(&data));
        assert_eq!(guest.songs.chorus, 15);
        assert_eq!(guest.songs.start, captain.songs.start);
        assert_eq!(
            guest.live.frame().tick,
            0,
            "guests never step authoritative physics"
        );
    }
}

#[test]
fn a_first_voyage_can_reach_dawn_save_and_sail_into_a_new_evening() {
    // Use the normal helm for the entire night. Never place the ship at a
    // station, award lamps directly, or force the clock to the final watch.
    let mut v = Voyage::new(2026);
    press(&mut v, Key::KeyG);
    assert!(v.self_steer);
    let mut returned = 0;
    let mut previous = 0;
    let mut deliveries = 0;
    for _ in 0..(60 * 60 * 4) {
        v.advance(0.25, 16. / 9.);
        v.sounds.clear();
        for receipt in v.docked.drain(..) {
            assert_eq!(receipt.voyage, deliveries + 1);
            assert!(receipt.tick > previous);
            previous = receipt.tick;
            returned += u32::from(receipt.cargo);
            deliveries += 1;
        }
        if v.display.dawn() {
            break;
        }
    }
    let f = v.live.frame();
    assert!(
        f.dawn(),
        "stuck at tick {}, after {} lamps and {} losses at {:?}",
        f.tick,
        f.night_lamps,
        f.losses,
        f.ship.pos()
    );
    assert_eq!(v.songs.id, Some(3));
    assert_eq!(v.collected, returned);
    assert!(returned >= 20 && previous > 0);
    assert_eq!(f.voyages, deliveries);
    assert!((0..LIST.len() as u8).all(|id| v.song_open(id)));
    let save = v.save_game().unwrap();
    let mut resumed = Voyage::new(17);
    assert!(resumed.load_game(&save));
    assert_eq!(resumed.live.frame(), v.live.frame());
    assert!(resumed.display.dawn());
    assert_eq!(resumed.collected, returned);
    resumed.key(Key::KeyE, true);
    advance(&mut resumed, 90);
    resumed.key(Key::KeyE, false);
    let next = &resumed.display;
    assert_ne!(next.seed, 2026);
    assert_eq!((next.night_lamps, next.night_score), (0, 0));
    assert_eq!(next.voyages, deliveries);
    assert_eq!(resumed.collected, returned);
    assert!((0..LIST.len() as u8).all(|id| resumed.song_open(id)));
    eprintln!(
        "{} deliveries, {} lights, {} ticks to dawn",
        deliveries, returned, previous
    );
}

#[test]
fn real_route_returns_lights_and_updates_every_guests_chart() {
    let mut captain = Voyage::new(77);
    captain.link(Role::Captain, 0, 15, 77);
    captain.self_steer = true;
    let initial_stations = captain.map().stations;
    let mut crew: Vec<_> = (1..=3)
        .map(|seat| {
            let mut v = Voyage::new(88);
            v.link(Role::Guest, seat, 15, 77);
            v
        })
        .collect();
    let mut collected_at_sea = false;
    for _ in 0..6000 {
        captain.advance(0.25, 16. / 9.);
        captain.sounds.clear();
        collected_at_sea |= captain.live.frame().cargo > 0;
        let data = captain.snapshot();
        for guest in &mut crew {
            assert!(guest.receive(&data));
            guest.advance(0.25, 16. / 9.);
            guest.sounds.clear();
        }
        if captain.live.frame().voyages > 0 {
            break;
        }
    }
    assert!(collected_at_sea);
    let f = captain.live.frame();
    assert_eq!(f.voyages, 1, "the pilot must finish a complete voyage");
    assert!(f.banked > 0);
    assert!(f.total_score > 0);
    assert!(captain.request_save);
    assert_eq!(captain.docked.len(), 1);
    assert_ne!(captain.map().stations, initial_stations);
    // Let the normal interpolation cursor reach the received bank frame.
    for guest in &mut crew {
        advance(guest, 60);
        assert_eq!(guest.display.voyages, f.voyages);
        assert_eq!(guest.display.banked, f.banked);
        assert_eq!(guest.display.total_score, f.total_score);
        assert_eq!(guest.display.night_lamps, f.night_lamps);
        assert_eq!(guest.display.night_score, f.night_score);
        assert_eq!(guest.map().stations, captain.map().stations);
        assert_eq!(guest.docked.len(), 1);
    }
}

#[test]
fn saved_world_resumes_progress_without_restarting() {
    let mut original = Voyage::new(77);
    original.interact();
    original.self_steer = true;
    advance(&mut original, 600);
    let file = original.save_game().unwrap();
    let mut resumed = Voyage::new(88);
    assert!(resumed.load_game(&file));
    resumed.self_steer = true;
    let before = original.live.frame().clone();
    assert_eq!(resumed.live.frame(), &before);
    assert_eq!(original.map().stations, resumed.map().stations);
    advance(&mut resumed, 600);
    let after = resumed.live.frame();
    assert_eq!(after.tick, before.tick + 600);
    assert_eq!(after.seed, before.seed);
    assert!(after.voyages >= before.voyages);
    assert!(after.banked >= before.banked);
    assert!(after.ship.pos().distance(before.ship.pos()) > 1.);
    assert!(after.alive());
}

#[test]
fn a_late_snapshot_banks_once_at_the_captains_original_tick() {
    let mut host = Voyage::new(1234);
    let mut state = host.live.frame().clone();
    state.tick = 2700;
    state.time = 45.;
    state.cargo = 2;
    state.taken = [true, true, false, false];
    state.squall_ticks = 600;
    state.night_lamps = 11;
    state.ship.speed = 0.;
    let expected_bonus = state.haul_bonus();
    assert_eq!(expected_bonus, 187);
    host.live = Game::restore(&state);
    host.cut();
    host.link(Role::Captain, 0, 3, 1234);
    let mut guest = Voyage::new(12);
    guest.link(Role::Guest, 1, 3, 1234);
    assert!(guest.receive(&host.snapshot()));
    advance(&mut host, 72);
    let delayed = host.snapshot();
    assert!(guest.receive(&delayed));
    assert!(!guest.receive(&delayed));
    advance(&mut guest, 120);
    for player in [&host, &guest] {
        assert_eq!(player.docked.len(), 1);
        let receipt = player.docked[0];
        assert_eq!(
            (receipt.seed, receipt.tick, receipt.cargo, receipt.points),
            (1234, 2701, 2, 250)
        );
        assert_eq!(
            (receipt.night_lamps, receipt.night_score),
            (13, expected_bonus)
        );
        assert_eq!(player.collected, 2);
    }
    let parked = guest.checkpoint().unwrap();
    let mut restored = Voyage::new(999);
    assert!(restored.load_game(&parked));
    assert_eq!(restored.display.seed, 12);
    assert_eq!(restored.display.voyages, 0);
    assert_eq!((restored.collected, restored.visits), (2, 1));
}

#[test]
fn the_keeper_cannot_skip_dawn_and_the_captain_can_take_the_whole_crew_to_dusk() {
    let mut host = Voyage::new(321);
    let mut state = host.live.frame().clone();
    state.tick = 5400;
    state.time = 90.;
    state.night_lamps = 19;
    state.banked = 19;
    state.cargo = 1;
    state.taken[0] = true;
    state.ship.speed = 0.;
    state.sail = 0;
    assert!(host.restore(&wire::snapshot(&state, 0, 0, 0)));
    assert_eq!(host.collected, 19);
    host.link(Role::Captain, 0, 9, 321);
    let mut guest = Voyage::new(7);
    guest.link(Role::Guest, 3, 9, 321);
    assert!(guest.receive(&host.snapshot()));
    advance(&mut host, 1);
    assert_eq!(host.songs.id, Some(3));
    assert_eq!(host.display.night_lamps, 20);
    assert!(host.song_open(3));
    assert!(guest.receive(&host.snapshot()));
    advance(&mut guest, 10);
    assert!(guest.display.dawn());
    guest.key(Key::KeyE, true);
    for _ in 0..25 {
        advance(&mut guest, 5);
        assert!(host.command(3, &guest.orders()));
        advance(&mut host, 5);
        assert!(guest.receive(&host.snapshot()));
    }
    assert_eq!(host.display.next_dusk_ticks, 0);
    assert_eq!(host.display.seed, 321);
    host.key(Key::KeyE, true);
    advance(&mut host, 89);
    assert_eq!(host.display.next_dusk_ticks, 89);
    advance(&mut host, 1);
    assert_ne!(host.display.seed, 321);
    assert!(guest.receive(&host.snapshot()));
    advance(&mut guest, 20);
    assert_eq!(guest.display.seed, host.display.seed);
    assert_eq!(guest.map().stations, host.map().stations);
    assert_eq!(guest.songs.id, Some(0));
    assert_eq!(guest.display.night_lamps, 0);
    assert_eq!(guest.display.banked, 20);
}

#[test]
fn horn_display_uses_the_synth_and_expires_with_the_handshake_window() {
    let mut game = Voyage::new(8);
    game.crew.tag = 0x780ab;
    game.signal(1);
    let strip = game.bell.as_ref().unwrap();
    assert_eq!(strip.tag, 0x780ab);
    assert!(strip.bands.iter().flatten().any(|a| *a > 0.45));
    assert!(strip.bands.iter().flatten().all(|a| (0.0..=1.).contains(a)));
    advance(&mut game, 300);
    assert!(game.bell.is_some());
    advance(&mut game, 62);
    assert!(game.bell.is_none());
}

#[test]
fn song_previews_stay_in_the_book_and_wave_timing_never_mints_twice() {
    let mut v = Voyage::new(345);
    press(&mut v, Key::KeyW);
    assert_eq!(v.songs.id, Some(0));
    press(&mut v, Key::KeyF);
    press(&mut v, Key::KeyF);
    assert_eq!((v.songs.marks, v.songs.total), (100, 1));
    press(&mut v, Key::KeyT);
    assert_eq!(v.songs.id, Some(2));
    assert!(!v.song_open(3));
    press(&mut v, Key::F10);
    press(&mut v, Key::Digit4);
    assert_eq!(v.songs.id, Some(3));
    press(&mut v, Key::Escape);
    assert!(!v.song_open(3));
    assert!(v.songs.id.is_none());
    assert_eq!(v.collected, 0);
}

#[test]
fn the_highest_advertised_tide_cannot_invalidate_a_save() {
    let mut v = Voyage::new(456);
    let mut f = v.live.frame().clone();
    f.voyages = 1;
    v.live = Game::restore(&f);
    v.live.align_sea(chart::MAX_TIDE, 42.);
    assert_eq!(v.live.frame().tide, chart::MAX_TIDE);
    let mut next = v.live.frame().clone();
    next.cargo = 1;
    next.taken[0] = true;
    v.live = Game::restore(&next);
    v.cut();
    advance(&mut v, 1);
    assert_eq!(v.display.voyages, 2);
    assert!(v.checkpoint().is_some());
}

#[test]
fn exhibition_restores_controls_camera_progress_and_recording() {
    let mut v = Voyage::new(37);
    press(&mut v, Key::KeyW);
    press(&mut v, Key::KeyV);
    press(&mut v, Key::KeyV);
    v.focus_lamp = Some(2);
    v.helm.dim = true;
    v.shot_hits = 9;
    v.knot = 3;
    advance(&mut v, 30);
    let before = v.live.frame().clone();
    let music = (v.songs.id, v.songs.clock);
    assert_eq!(v.rig.lens, Lens::Helm);
    press(&mut v, Key::F2);
    let mut shots = [false; 8];
    for _ in 0..6600 {
        v.advance(DT, 16. / 9.);
        shots[v.scene as usize] = true;
        assert!(v.camera.view.is_finite() && v.camera.inv.is_finite());
        if v.scene == 5 {
            assert_eq!(v.crowd, 100_000);
            assert_eq!(v.camera.night, 1.);
        }
        v.sounds.clear();
    }
    assert!(shots.into_iter().all(|b| b));
    assert_eq!(v.live.frame(), &before);
    press(&mut v, Key::Escape);
    assert_eq!(v.focus_lamp, Some(2));
    assert_eq!(v.rig.lens, Lens::Helm);
    assert_eq!((v.songs.id, v.songs.clock), music);
    assert_eq!((v.shot_hits, v.knot), (9, 3));
    assert!(v.helm.dim);
    assert_eq!(v.crowd, 0);
    assert!(v.docked.is_empty());
    assert_eq!(v.collected, 0);
}

#[test]
fn festival_signal_is_local_and_look_stays_manual_for_six_seconds() {
    let mut v = Voyage::new(117);
    press(&mut v, Key::F4);
    press(&mut v, Key::F4);
    press(&mut v, Key::F4);
    advance(&mut v, 295);
    press(&mut v, Key::KeyH);
    let start = v.wave_start;
    assert_eq!(v.crowd, 100_000);
    assert_eq!(v.seat_signal, 0);
    assert!(v.bell.is_some());
    advance(&mut v, 6);
    press(&mut v, Key::KeyH);
    assert_eq!(v.wave_start, start);
    let age = v.festival_time;
    v.look(3., 7.);
    advance(&mut v, 300);
    assert_eq!(v.festival_time, age);
    advance(&mut v, 90);
    assert!(v.festival_time > age);
    assert!(v.is_gallery());
    press(&mut v, Key::F4);
    assert!(!v.demo());
    assert!(v.bell.is_none());
}

#[test]
fn the_same_drawn_controls_are_clickable_at_every_preference_scale() {
    fn paint(v: &mut Voyage, w: u32, h: u32) {
        let mut u = std::mem::take(&mut v.ink);
        u.begin(w, h, v.prefs.ui);
        crate::hud::draw(v, &mut u);
        v.ink = u;
    }
    for (w, h, ui) in [
        (960, 540, 10),
        (1920, 1080, 12),
        (1080, 1080, 8),
        (3440, 1440, 11),
    ] {
        let mut v = Voyage::new(17);
        v.prefs.ui = ui;
        press(&mut v, Key::KeyM);
        paint(&mut v, w, h);
        let size = v.ink.size();
        let at = size * 0.5 + Vec2::new(-457., -39.);
        assert_eq!(v.pointer(at.x / size.x, at.y / size.y, true), 3);
        assert_eq!(v.focus_lamp, Some(1));
        assert_eq!(v.pointer(f32::NAN, 0., true), 1);
        press(&mut v, Key::KeyT);
        assert_eq!(v.pointer(at.x / size.x, at.y / size.y, true), 1);
        paint(&mut v, w, h);
        assert_eq!(v.pointer(0.68, 0.5 - 154. / size.y, true), 3);
        assert_eq!(v.songs.id, Some(1));
        press(&mut v, Key::Escape);
        assert_eq!(v.pointer(0.5, 0.5, true), 0);
    }
}

/// Hands the voyage one moment of events and returns the lines it says.
fn witness(v: &mut Voyage, kinds: &[(EventKind, u32)]) -> Vec<u8> {
    v.sounds.clear();
    let (seq, time) = (v.last_seq, v.display.time);
    v.display.events = kinds
        .iter()
        .enumerate()
        .map(|(i, &(kind, value))| chart::Event {
            seq: seq + 1 + i as u32,
            time,
            kind,
            p: [0.; 3],
            dir: [0.; 3],
            value,
        })
        .collect();
    v.effects();
    v.sounds
        .iter()
        .filter_map(|s| match s {
            Sound::Voice(id, ..) => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn songs_and_lines_are_found_by_name_and_timed_from_one_table() {
    let file = |id: u8| songs::FILES[id as usize];
    assert_eq!(calls::FIRST as usize, LIST.len());
    assert_eq!(songs::FILES.len(), LIST.len() + songs::CALLS.len());
    assert_eq!(songs::CALLS.len(), calls::SECONDS.len());
    assert_eq!(file(music::COUNTING), "count.ogg");
    assert_eq!(file(music::DAWN), "dawn.ogg");
    assert_eq!(LIST[music::COUNTING as usize].unlock, 6);
    assert_eq!(LIST[music::DAWN as usize].unlock, 0);
    for (id, name) in [
        (calls::DEPART, "start.ogg"),
        (calls::LOST, "lost.ogg"),
        (calls::SUNK, "sunk.ogg"),
        (calls::MEND, "mend.ogg"),
        (calls::FULL, "full.ogg"),
        (calls::MORN, "morn.ogg"),
    ] {
        assert_eq!(file(id), name);
    }
    for (id, words) in [
        (calls::SUNK, "沈めたぞ"),
        (calls::MEND, "穴は塞いだ"),
        (calls::FULL, "満載だ"),
        (calls::MORN, "夜が明けるぞ"),
    ] {
        assert!(songs::CALLS[calls::index(id).unwrap()].starts_with(words));
    }
    assert_eq!(calls::index(calls::FIRST - 1), None);
    assert_eq!(calls::index(calls::MORN + 1), None);
    assert!(calls::SECONDS.iter().all(|s| (1.2..=5.0).contains(s)));
    let mut v = Voyage::new(5);
    v.elapsed = 40.;
    assert!(v.call(calls::MORN, 0.9));
    let morn = calls::index(calls::MORN).unwrap();
    let duration = calls::SECONDS[morn];
    assert_eq!(v.callout, Some((songs::CALLS[morn], 40. + duration)));
    // The same line waits until it is long over, another is said at once.
    assert!(!v.call(calls::MORN, 0.9));
    v.elapsed += duration + calls::REST - 0.01;
    assert!(!v.call(calls::MORN, 0.9));
    assert!(v.call(calls::FULL, 0.9));
    v.elapsed += 0.02;
    assert!(v.call(calls::MORN, 0.9));
    assert!(!v.call(3, 0.9), "a song is never spoken");
}

#[test]
fn a_sinking_without_a_prize_calls_for_one_and_a_full_hold_comes_first() {
    let mut v = Voyage::new(91);
    assert_eq!(
        witness(&mut v, &[(EventKind::EnemySunk, 60)]),
        [calls::SUNK]
    );
    assert_eq!(v.callout.unwrap().0, songs::CALLS[10]);
    let mut v = Voyage::new(91);
    let prize = [(EventKind::EnemySunk, 60), (EventKind::Prize, 1)];
    assert_eq!(witness(&mut v, &prize), [calls::ONE_LIGHT]);
    let mut v = Voyage::new(91);
    let full = [(EventKind::EnemySunk, 60), (EventKind::Prize, 4)];
    assert_eq!(witness(&mut v, &full), [calls::FULL]);
    // Nothing left to take, or another line still in the air: no call to close in.
    let mut v = Voyage::new(91);
    v.display.cargo = chart::MAX_CARGO;
    assert!(witness(&mut v, &[(EventKind::EnemySunk, 60)]).is_empty());
    let mut v = Voyage::new(91);
    v.callout = Some(("", 1.));
    assert!(witness(&mut v, &[(EventKind::EnemySunk, 60)]).is_empty());
    let mut v = Voyage::new(92);
    assert_eq!(
        witness(&mut v, &[(EventKind::Collect, 1)]),
        [calls::ONE_LIGHT]
    );
    assert_eq!(witness(&mut v, &[(EventKind::Collect, 2)]), [calls::FOES]);
    assert_eq!(witness(&mut v, &[(EventKind::Collect, 4)]), [calls::FULL]);
}

#[test]
fn the_twentieth_light_home_is_the_morning_and_others_are_welcomed() {
    for (lamps, line, song) in [
        (8, calls::WELCOME, music::HOMECOMING),
        (20, calls::MORN, music::THEME),
    ] {
        let mut v = Voyage::new(93);
        v.display.night_lamps = lamps;
        assert_eq!(witness(&mut v, &[(EventKind::Bank, 700)]), [line]);
        assert_eq!(v.songs.id, Some(song));
    }
}

#[test]
fn a_finished_repair_is_reported_once() {
    let mut v = Voyage::new(94);
    let mend = |v: &mut Voyage, repairing: bool, hp: f32| {
        v.display.repairing = repairing;
        v.display.ship.hp = hp;
        witness(v, &[])
    };
    assert!(mend(&mut v, true, 80.).is_empty());
    // Let go before the hull was whole.
    assert!(mend(&mut v, false, 90.).is_empty());
    assert!(mend(&mut v, true, 99.).is_empty());
    assert!(mend(&mut v, true, 100.).is_empty());
    assert_eq!(mend(&mut v, false, 100.), [calls::MEND]);
    assert!(mend(&mut v, false, 100.).is_empty());
}

#[test]
fn the_counting_song_joins_the_rotation_once_six_lights_are_home() {
    for (collected, joins) in [(5, false), (6, true), (20, true)] {
        let mut v = Voyage::new(95);
        v.collected = collected;
        let mut heard = vec![];
        for _ in 0..2 * music::ROTATION.len() {
            v.next_song();
            heard.push(v.songs.id.unwrap());
            v.silence(0.1);
        }
        assert_eq!(heard.contains(&music::COUNTING), joins, "{heard:?}");
        assert!(!heard.contains(&music::DAWN));
        assert!(heard.windows(2).all(|w| w[0] != w[1]), "{heard:?}");
    }
}

#[test]
fn dawn_has_its_song_once_after_a_quiet_spell() {
    for automatic in [true, false] {
        let mut v = Voyage::new(96);
        let mut f = v.live.frame().clone();
        f.night_lamps = 20;
        f.enemies.clear();
        v.live = Game::restore(&f);
        v.cut();
        v.christened = true;
        v.prefs.automatic_songs = automatic;
        let mut starts = vec![];
        let mut was = v.songs.id;
        for i in 0..150 * 60 {
            advance(&mut v, 1);
            if v.songs.id != was && v.songs.id == Some(music::DAWN) {
                starts.push(i as f32 * DT);
            }
            was = v.songs.id;
        }
        assert!(v.display.dawn());
        if automatic {
            assert_eq!(starts.len(), 1, "{starts:?}");
            // The hush after a cut, then twenty seconds of peace.
            assert!((36.5..38.5).contains(&starts[0]), "{starts:?}");
        } else {
            assert!(starts.is_empty());
        }
    }
}

#[test]
fn every_song_is_reachable_by_arrows_and_pointer_and_hotkeys_stay() {
    fn paint(v: &mut Voyage, w: u32, h: u32) {
        let mut u = std::mem::take(&mut v.ink);
        u.begin(w, h, v.prefs.ui);
        crate::hud::draw(v, &mut u);
        v.ink = u;
    }
    let mut v = Voyage::new(97);
    press(&mut v, Key::KeyT);
    assert_eq!(v.selected, 2);
    for _ in 0..3 {
        press(&mut v, Key::ArrowUp);
    }
    assert_eq!(v.selected as usize, LIST.len() - 1);
    press(&mut v, Key::ArrowDown);
    assert_eq!(v.selected, 0);
    press(&mut v, Key::Equal);
    assert_eq!(v.selected, 11);
    press(&mut v, Key::Digit1);
    assert_eq!((v.selected, v.songs.id), (0, Some(0)));
    press(&mut v, Key::F10);
    for (w, h, ui) in [(960, 540, 10), (1920, 1080, 12), (1080, 1080, 8)] {
        v.prefs.ui = ui;
        paint(&mut v, w, h);
        let size = v.ink.size();
        let row = |i: usize, dy: f32| {
            let y = size.y * 0.5 - 328. + 136. + i as f32 * 32. + dy;
            (0.68, y / size.y)
        };
        for i in 0..LIST.len() {
            for dy in [-15.5, 0., 15.5] {
                let (x, y) = row(i, dy);
                assert_eq!(v.pointer(x, y, true), 3);
                assert_eq!(v.selected as usize, i, "{w}x{h} row {i} {dy}");
            }
        }
        assert_eq!(v.songs.id, Some(LIST.len() as u8 - 1));
        paint(&mut v, w, h);
    }
}
