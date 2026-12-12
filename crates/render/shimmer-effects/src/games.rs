//! The game effects, one function per game. Each draws its parts (`draw_parts`) from the game's
//! state (`game`) and its moments (`clock` stamps), with shapes that read on a grid of keys as
//! well as on a strip: stars circling while stunned, a cross while silenced, rings closing in
//! during a teleport, fireworks on a win.

use super::*;

// ─── Shapes and patterns ────────────────────────────────────────────

/// Each part's box as its width over its height, so round shapes stay round in a wide box.
fn aspects(e: &Effect) -> [f32; PARTS] {
    std::array::from_fn(|bit| {
        let [_, _, w, h] = e.place(bit as u8);
        w / h
    })
}

/// (u, v) as distances from the box's centre, in units of its shorter side.
fn centred(u: f32, v: f32, aspect: f32) -> (f32, f32) {
    if aspect >= 1.0 {
        ((u - 0.5) * aspect, v - 0.5)
    } else {
        (u - 0.5, (v - 0.5) / aspect)
    }
}

/// Distance from the box's centre, in units of its shorter side.
fn radius(u: f32, v: f32, aspect: f32) -> f32 {
    let (dx, dy) = centred(u, v, aspect);
    (dx * dx + dy * dy).sqrt()
}

/// 1 at distance 0, easing to 0 at `width` either side.
fn soft(d: f32, width: f32) -> f32 {
    let x = (1.0 - d.abs() / width).max(0.0);
    x * x * (3.0 - 2.0 * x)
}

/// `a` lightened by `b` at strength `v` (each channel added, kept to 255).
fn add(a: Rgb, b: Rgb, v: f32) -> Rgb {
    let v = v.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + f32::from(b[i]) * v).min(255.0) as u8)
}

/// Where across a bar that fills as `fill` (`FILLS`) the point (u, v) is: 0 at the bottom (or
/// the left for bars filling up or down), 1 at the other side.
fn across(u: f32, v: f32, fill: u16) -> f32 {
    match fill {
        2 | 3 => u,
        _ => 1.0 - v,
    }
}

/// A heartbeat at `bpm`: two beats close together, then a rest; 0 to 1.
fn heartbeat(t: f32, bpm: f32) -> f32 {
    let p = (t * bpm / 60.0).fract();
    soft(p - 0.08, 0.08).max(0.6 * soft(p - 0.3, 0.08))
}

/// Points shimmering now and then on a grid of `cells` (across, down): a share `density` of the
/// cells shimmer, each about `rate` times a second at its own pace; 0 to 1.
fn sparkle(u: f32, v: f32, t: f32, cells: (f32, f32), rate: f32, density: f32) -> f32 {
    let (cx, cy) = ((u * cells.0).floor() as i32, (v * cells.1).floor() as i32);
    let n = noise((cx as u32).wrapping_mul(7919) ^ (cy as u32).wrapping_mul(104_729));
    if noise(n.to_bits()) > density {
        return 0.0;
    }
    let p = (t * rate * (0.6 + 0.8 * n) + n * 13.0).fract();
    soft(p - 0.06, 0.06)
}

/// Drifting fog, 0 to 1.
fn fog(u: f32, v: f32, aspect: f32, t: f32) -> f32 {
    let x = u * aspect;
    0.6 * value_noise(x * 2.5 + t * 0.25, v * 2.5 - t * 0.1)
        + 0.4 * value_noise(x * 6.0 - t * 0.4, v * 6.0 + t * 0.2)
}

/// Near the box's edge: 1 on it, 0 from `width` (of its shorter side) in.
fn rim(u: f32, v: f32, aspect: f32, width: f32) -> f32 {
    let (dx, dy) = centred(u, v, aspect);
    let (hx, hy) = centred(1.0, 1.0, aspect);
    soft((hx - dx.abs()).min(hy - dy.abs()), width)
}

/// Three stars circling the box's centre, each with a short fading trail; 0 to 1.
fn stars(u: f32, v: f32, aspect: f32, t: f32) -> f32 {
    let (dx, dy) = centred(u, v, aspect);
    let (rx, ry) = if aspect >= 1.0 {
        (0.3 * aspect.min(2.0), 0.28)
    } else {
        (0.3, 0.28 / aspect.max(0.5))
    };
    let mut lit = 0.0f32;
    for k in 0..3 {
        for s in 0..4 {
            let a = TAU * (0.6 * t - 0.035 * s as f32 + k as f32 / 3.0);
            let d = ((dx - rx * a.cos()).powi(2) + (dy - ry * a.sin()).powi(2)).sqrt();
            lit = lit.max(soft(d, 0.12 - 0.02 * s as f32) * (1.0 - 0.22 * s as f32));
        }
    }
    lit
}

/// An X from corner to corner; 0 to 1.
fn cross(u: f32, v: f32, width: f32) -> f32 {
    soft((u - v).abs().min((u + v - 1.0).abs()), width)
}

/// Diagonal stripes sliding along; 0 to 1.
fn hatch(u: f32, v: f32, aspect: f32, t: f32) -> f32 {
    soft(
        ((u * aspect + v) * 4.0 - t * 1.5).rem_euclid(1.0) - 0.25,
        0.25,
    )
}

/// Rings spreading out from the centre, fading towards the edge; 0 to 1.
fn ripples(u: f32, v: f32, aspect: f32, t: f32) -> f32 {
    let r = radius(u, v, aspect);
    (0.5 + 0.5 * (TAU * (r * 3.0 - t * 0.8)).cos()) * (1.0 - r).max(0.0)
}

/// Fireworks: three bursts at a time, each a flash then a ring spreading and fading, a new
/// one somewhere else every `every` seconds; 0 to 1.
fn fireworks(u: f32, v: f32, aspect: f32, t: f32, every: f32) -> f32 {
    let (dx, dy) = centred(u, v, aspect);
    let mut lit = 0.0f32;
    for k in 0..3u32 {
        let cycle = t / every + k as f32 / 3.0;
        let (n, age) = (cycle.floor() as u32 * 3 + k, cycle.fract());
        let (ex, ey) = centred(0.15 + 0.7 * noise(n), 0.2 + 0.6 * noise(n ^ 0x5BD1), aspect);
        let r = ((dx - ex).powi(2) + (dy - ey).powi(2)).sqrt();
        let ring = soft(r - 0.45 * age.sqrt(), 0.09) * (1.0 - age * age);
        lit = lit.max(ring).max(soft(r, 0.1) * soft(age, 0.15));
    }
    lit
}

/// Where a level up stamped `at` is: its line's height (1 at the bottom) and strength, while it
/// plays (worked out once a frame: reading the clock for each pixel is slow).
fn levelling(at: f32) -> Option<(f32, f32)> {
    since(at, 1.2).map(|p| (1.0 - p, burst(at, 1.2)))
}

/// A level up (`levelling`): a gold line rising from the bottom over 1.2 s, sparkles falling
/// behind it.
fn level_up(levelling: Option<(f32, f32)>, u: f32, v: f32, t: f32) -> Option<(Rgb, f32)> {
    let (rise, fade) = levelling?;
    let line = soft(v - rise, 0.15) * fade;
    let behind = if v > rise && v < rise + 0.4 {
        0.8 * fade * sparkle(u, v, t, (24.0, 8.0), 4.0, 0.5)
    } else {
        0.0
    };
    let a = line.max(behind);
    (a > 0.0).then_some((mix([255, 190, 40], [255, 245, 200], line * line), a))
}

/// The brightest of `layers` (colour, how much it covers), if any covers anything.
fn top(layers: &[(Rgb, f32)]) -> Option<(Rgb, f32)> {
    layers
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|m| m.1 > 0.0)
}

// ─── Bars ───────────────────────────────────────────────────────────

/// A health bar: filled to the health in a colour from `low` to `full`, the health just lost
/// fading out behind it, a heartbeat below a quarter, red when hurt and sparkles rising when
/// healed.
struct Health {
    level: f32,
    trail: f32,
    colour: Rgb,
    hurt: f32,
    healed: f32,
}

impl Health {
    fn new(game: Kind, g: &Game, full: Rgb, low: Rgb, t: f32) -> Health {
        let beat = if g.health < 0.25 {
            0.45 + 0.55 * heartbeat(t, 70.0 + 200.0 * (0.25 - g.health))
        } else {
            1.0
        };
        Health {
            level: g.health,
            trail: glide(game, 4, g.health),
            colour: scale(blend(low, full, g.health), beat),
            hurt: burst(g.hurt_at, 0.4),
            healed: burst(g.healed_at, 1.0),
        }
    }

    /// The colour at `at` along the bar and `v` down its box.
    fn at(&self, at: f32, v: f32, t: f32) -> Option<(Rgb, f32)> {
        if let Some(a) = cover(at, self.level) {
            let flow = 0.8 + 0.2 * value_noise(at * 10.0 - t * 1.5, v * 2.0 + t * 0.4);
            let mut c = mix(scale(self.colour, flow), [255, 0, 0], self.hurt);
            if self.healed > 0.0 {
                let shimmer = sparkle(at, v + t * 0.8, t, (24.0, 6.0), 3.0, 0.6);
                c = add(c, [200, 255, 220], self.healed * shimmer);
            }
            return Some((c, a));
        }
        cover(at, self.trail).map(|a| ([255, 170, 120], a * 0.8))
    }
}

/// A resource bar over `back`: filled to `level` in `colour` with a slow flowing sheen, what
/// was just spent fading out behind it, breathing below a fifth.
fn resource(level: f32, trail: f32, colour: Rgb, back: Rgb, at: f32, v: f32, t: f32) -> Rgb {
    let colour = if level < 0.2 {
        scale(colour, 0.4 + 0.6 * pulse(t, 0.7))
    } else {
        colour
    };
    let flow = 0.75 + 0.25 * value_noise(at * 6.0 - t * 0.8, v * 3.0);
    match (cover(at, level), cover(at, trail)) {
        (Some(a), _) => mix(back, scale(colour, flow), a),
        (None, Some(a)) => mix(back, add(colour, [255; 3], 0.4), 0.6 * a),
        _ => back,
    }
}

// ─── Cooldowns ──────────────────────────────────────────────────────

/// Per Dota 2 cooldown (abilities 0 to 5, items 6 to 11), as f32 bits: the seconds left the
/// game last sent, the `clock` second that arrived, the cooldown's full length, and when it
/// last began and ended.
static COOLDOWNS: [[AtomicU32; 5]; 12] = [const { [const { AtomicU32::new(0) }; 5] }; 12];

/// A cooldown kept in `state` (one of `COOLDOWNS`) with `left` seconds to go as the game last
/// sent it: the share still to wait (0 when ready, counting down smoothly between the whole
/// seconds the game sends), and when it last began and ended (`clock` seconds).
fn cooldown(state: &[AtomicU32; 5], left: f32) -> (f32, f32, f32) {
    let [sent, at, full, began, ended] = state;
    let get = |a: &AtomicU32| f32::from_bits(a.load(Relaxed));
    let now = clock();
    let old = get(sent);
    if left != old {
        if left > old + 0.5 {
            full.store(left.to_bits(), Relaxed);
            began.store(now.to_bits(), Relaxed);
        }
        if left <= 0.0 && old > 0.0 {
            ended.store(now.to_bits(), Relaxed);
        }
        sent.store(left.to_bits(), Relaxed);
        at.store(now.to_bits(), Relaxed);
    }
    let est = (left - (now - get(at))).max(left - 1.0).max(0.0);
    let share = if left > 0.0 {
        (est / get(full).max(left)).min(1.0)
    } else {
        0.0
    };
    (share, get(began), get(ended))
}

// ─── Dota 2 ─────────────────────────────────────────────────────────

/// Dota 2's parts (`Kind::params` names them, bits 0 to 7), each in its box, lowest first: day
/// and night, health, mana, abilities, items, status, death and respawn (over everything while
/// the hero is dead) and moments. Out of a match: dim when every part is on, else dark.
pub(crate) fn dota(e: &Effect, t: f32, c: &mut Canvas) {
    let g = game(Kind::Dota2);
    let tint = |i: usize| e.tint(i);
    if !g.live {
        return idle(e, tint(1), c);
    }
    let ar = aspects(e);
    let dead = g.respawn > 0.0;
    let health = Health::new(Kind::Dota2, &g, tint(0), tint(1), t);
    let mana_trail = glide(Kind::Dota2, 5, g.mana);
    let cds: [(f32, f32, f32); 12] =
        std::array::from_fn(|i| cooldown(&COOLDOWNS[i], g.cooldowns[i]));
    let (slots, ult) = (
        (g.ability_slots as usize).clamp(1, 6),
        g.ultimate_slot as usize,
    );
    let night = glide(Kind::Dota2, 2, if g.night { 1.0 } else { 0.0 });
    // the respawn bar fills towards the respawn
    let done = 1.0 - g.respawn / g.respawn_full.max(g.respawn).max(1.0);
    let winner = (g.winner > 0.0).then(|| if g.winner < 1.5 { tint(14) } else { tint(15) });
    let won = g.team > 0.0 && g.team == g.winner;
    let has = |bit: u8| g.status & bit != 0;
    let white = [255; 3];
    // a flash when cast and again when ready, per cooldown
    let flashes: [f32; 12] =
        std::array::from_fn(|i| burst(cds[i].2, 0.6).max(burst(cds[i].1, 0.35)));
    let now = Moments::new(&g);
    draw_parts(e, c, [0; 3], |bit, u, v| match bit {
        // by day a warm light from above, at night stars shimmering in the dark
        5 => {
            let sun = 0.7 + 0.3 * (1.0 - v) * value_noise(u * ar[5] * 2.0 + t * 0.1, v * 2.0);
            let stars = sparkle(u, v, t, (32.0, 10.0), 0.4, 0.35);
            let dark = add(tint(11), [200, 215, 255], 0.8 * stars);
            Some((mix(scale(tint(10), sun), dark, night), 1.0))
        }
        0 if !dead => health.at(along(u, v, e.number(0)), v, t),
        1 if !dead => {
            let at = along(u, v, e.number(1));
            let lit = resource(g.mana, mana_trail, tint(2), tint(3), at, v, t);
            Some((lit, 1.0))
        }
        // an ability fills back up from the bottom while it recovers, flashes white when cast
        // and again when it is ready; the ultimate breathes while ready
        2 => segment(along(u, v, e.number(2)), slots).map(|i| {
            let colour = if i + 1 == ult { tint(5) } else { tint(4) };
            let left = cds[i].0;
            let ready = !dead && g.abilities & 1 << i != 0;
            let lit = match () {
                _ if dead => scale(colour, 0.06),
                _ if ready && i + 1 == ult => {
                    let shimmer = sparkle(u, v, t, (18.0, 4.0), 1.5, 0.4);
                    add(
                        scale(colour, 0.7 + 0.3 * pulse(t, 0.5)),
                        white,
                        0.5 * shimmer,
                    )
                }
                _ if ready => scale(colour, 0.88 + 0.12 * value_noise(u * 8.0 + t, v * 3.0)),
                _ if left > 0.0 => {
                    let up = across(u, v, e.number(2));
                    let base = scale(colour, 0.06);
                    cover(up, 1.0 - left).map_or(base, |a| mix(base, scale(colour, 0.35), a))
                }
                _ => scale(colour, 0.06),
            };
            (add(lit, white, 0.8 * flashes[i]), 1.0)
        }),
        // items as abilities; muted, they are crossed by grey stripes
        3 => segment(along(u, v, e.number(3)), 6).and_then(|i| {
            if g.items_held & 1 << i == 0 {
                return None;
            }
            let left = cds[6 + i].0;
            let mut lit = if g.items & 1 << i != 0 {
                scale(tint(6), 0.88 + 0.12 * value_noise(u * 8.0 - t, v * 3.0))
            } else {
                let up = across(u, v, e.number(3));
                cover(up, 1.0 - left)
                    .filter(|_| left > 0.0)
                    .map_or(tint(7), |a| mix(tint(7), scale(tint(6), 0.45), a))
            };
            lit = add(lit, white, 0.8 * flashes[6 + i]);
            if has(Game::MUTED) {
                lit = mix(lit, [70, 70, 80], 0.7 * hatch(u, v, ar[3], t));
            }
            Some((lit, 1.0))
        }),
        // stunned: stars circling; hexed: green ripples; silenced: a cross; disarmed: red
        // stripes; smoked: drifting fog; magic immune: a golden edge over any of them
        4 if !dead => {
            let shown = match () {
                _ if g.stunned => {
                    let s = stars(u, v, ar[4], t);
                    let lit = add(mix(scale(tint(8), 0.3), tint(8), s), white, s * s * s * 0.5);
                    Some((lit, 0.35 + 0.65 * s))
                }
                _ if has(Game::HEXED) => {
                    let rings = ripples(u, v, ar[4], t);
                    Some((mix([10, 40, 10], [140, 255, 90], rings), 0.75))
                }
                _ if has(Game::SILENCED) => {
                    let x = cross(u, v, 0.08) * (0.6 + 0.4 * pulse(t, 1.5));
                    Some((tint(9), 0.15 + 0.75 * x))
                }
                _ if has(Game::DISARMED) => Some(([230, 50, 40], 0.55 * hatch(u, v, ar[4], t))),
                _ if g.smoked => Some(([60, 80, 120], 0.25 + 0.5 * fog(u, v, ar[4], t))),
                _ => None,
            };
            if !has(Game::MAGIC_IMMUNE) {
                return shown;
            }
            let gold = rim(u, v, ar[4], 0.25) * (0.6 + 0.4 * pulse(t, 1.0));
            match shown {
                Some((lit, a)) => Some((mix(lit, [255, 200, 60], gold), a.max(gold))),
                None => Some(([255, 200, 60], gold)),
            }
        }
        // dim embers drifting up, the bar filling towards the respawn with a glowing head
        // (quickening in the last three seconds), a golden edge while buyback is ready
        6 if dead => {
            let at = along(u, v, e.number(4));
            let embers = value_noise(u * ar[6] * 4.0, v * 4.0 + t * 0.5);
            let back = scale(tint(12), 0.06 + 0.14 * embers);
            let fill = match g.respawn < 3.0 {
                true => scale(tint(12), 0.6 + 0.4 * pulse(t, 2.0)),
                false => scale(tint(12), 0.75),
            };
            let mut lit = cover(at, done).map_or(back, |a| mix(back, fill, a));
            if done > 0.0 {
                lit = add(lit, [255, 220, 200], 0.8 * soft(at - done, 0.03));
            }
            if g.buyback {
                lit = add(
                    lit,
                    tint(13),
                    rim(u, v, ar[6], 0.25) * (0.4 + 0.6 * pulse(t, 0.8)),
                );
            }
            Some((lit, 1.0))
        }
        7 => match winner {
            // your team won: fireworks in its colour; the other team won: its colour sweeps by
            Some(w) if won => {
                let f = fireworks(u, v, ar[7], t, 1.4);
                Some((add(mix(scale(w, 0.2), w, f), white, f * f * f * 0.6), 1.0))
            }
            Some(w) => Some((
                scale(w, 0.15 + 0.35 * (0.5 + 0.5 * (u * TAU - t * 2.0).sin())),
                1.0,
            )),
            None => now.at(u, v, ar[7], t),
        },
        _ => None,
    })
}

/// Dota 2's moments as they stand this frame: a kill slashes across in red, a level up rises
/// in gold, a teleport draws rings in towards the centre, quickening over the channel, then
/// bursts as the hero lands.
struct Moments {
    slash: Option<f32>,
    kill: f32,
    teleport: Option<f32>,
    level: Option<(f32, f32)>,
}

impl Moments {
    fn new(g: &Game) -> Moments {
        Moments {
            slash: since(g.killed_at, 0.45),
            kill: 0.3 * burst(g.killed_at, 0.9),
            teleport: since(g.teleported_at, TELEPORT + 0.6).map(|p| p * (TELEPORT + 0.6)),
            level: levelling(g.levelled_at),
        }
    }

    fn at(&self, u: f32, v: f32, aspect: f32, t: f32) -> Option<(Rgb, f32)> {
        let slash = self
            .slash
            .map_or(0.0, |p| soft(u - (p * 1.6 - 0.3) - (v - 0.5) * 0.5, 0.09));
        let kill = mix([255, 0, 0], [255, 230, 230], slash);
        let teleport = self.teleport.map_or(0.0, |age| {
            let (r, built) = (radius(u, v, aspect), age / TELEPORT);
            if built < 1.0 {
                let rings = 0.5 + 0.5 * (TAU * (r * 4.0 + age * (1.0 + 2.0 * built))).cos();
                built * (0.3 + 0.7 * rings) * (1.0 - 0.6 * r).max(0.0)
            } else {
                let q = (age - TELEPORT) / 0.6;
                soft(r - q * 0.9, 0.15).max(0.5 * (1.0 - q))
            }
        });
        let level = level_up(self.level, u, v, t).unwrap_or_default();
        top(&[
            (kill, self.kill.max(slash)),
            level,
            ([40, 230, 255], teleport),
        ])
    }
}

// ─── Counter-Strike 2 ───────────────────────────────────────────────

/// Seconds from a Counter-Strike 2 bomb's plant to its explosion.
const BOMB: f32 = 40.0;

/// How bright the bomb's light is `e` seconds after the plant: short beeps that come faster
/// as the explosion nears (one a second at first, eight a second at the end) over a glow that
/// rises, then steady in the last second; 0 to 1.
fn bomb(e: f32) -> f32 {
    let x = (e / BOMB).clamp(0.0, 1.0);
    // the beeps counted so far: the integral of a rate rising from 1 to 8 a second
    let beeps = e + 70.0 * x.powi(4);
    let beep = (1.0 - beeps.fract() * 6.0).max(0.0);
    (0.08 + 0.3 * x * x)
        .max(beep * beep)
        .max(soft(1.0 - x, 0.03))
}

/// Counter-Strike 2's parts, each in its box, lowest first: the bomb, the health bar, armour,
/// the round's kills, fire, smoke, the round's end (the bomb's blast or defuse, then who won)
/// and a flash over everything. Dim out of
/// a match, or while dead with nothing else to show.
pub(crate) fn counter_strike(e: &Effect, t: f32, c: &mut Canvas) {
    let g = game(Kind::CounterStrike);
    let alive = g.health > 0.0;
    let defused = since(g.defused_at, 2.0);
    let exploded = since(g.exploded_at, 2.5);
    let bomb_shown = g.planted || defused.is_some() || exploded.is_some();
    if !g.live || (!alive && g.winner == 0.0 && !bomb_shown) {
        return idle(e, e.colour2, c);
    }
    let ar = aspects(e);
    let health = Health::new(Kind::CounterStrike, &g, e.colour, e.colour2, t);
    let armour_trail = glide(Kind::CounterStrike, 5, g.armour);
    let beep = match g.planted {
        true if g.planted_at != 0.0 => bomb(clock() - g.planted_at),
        true => 0.4 * pulse(t, 1.0),
        false => 0.0,
    };
    let kills = (g.kills.max(0.0) as usize).min(5);
    let side = |team: f32| if team < 1.5 { e.tint(5) } else { e.tint(6) };
    let new_kill = burst(g.killed_at, 0.8);
    draw_parts(e, c, [0; 3], |bit, u, v| match bit {
        // the bomb beeping faster as the explosion nears
        3 if g.planted => Some((e.tint(2), beep)),
        0 if alive => health.at(along(u, v, e.number(0)), v, t),
        // armour with a sheen passing along it now and then
        4 if alive && (g.armour > 0.0 || armour_trail > 0.0) => {
            let at = along(u, v, e.number(1));
            let sheen = 0.35 * soft((at * 3.0 - t * 0.6).rem_euclid(3.0) - 0.5, 0.25);
            let lit = cover(at, g.armour).map(|a| (add(e.tint(3), [255; 3], sheen), a));
            lit.or_else(|| cover(at, armour_trail).map(|a| ([200, 220, 255], 0.7 * a)))
        }
        // one light per kill this round, the newest flashing; five shimmer through the hues
        5 if alive && kills > 0 => segment(u, 5).filter(|&i| i < kills).map(|i| {
            let lit = match kills {
                5 => blend(e.tint(4), hue(u + t * 0.4), 0.6),
                _ => e.tint(4),
            };
            let new = if i + 1 == kills { new_kill } else { 0.0 };
            (add(lit, [255; 3], new), 1.0)
        }),
        // flames rising, yellow at their hottest
        2 if g.burning > 0.0 => {
            let heat = value_noise(u * ar[2] * 5.0, v * 4.0 + t * 2.5) * (0.3 + 0.9 * v);
            let lit = blend(e.tint(1), [255, 220, 80], (heat - 0.4).max(0.0) * 1.5);
            Some((lit, (g.burning * heat * 1.3).min(1.0)))
        }
        7 if alive && g.smoked => Some((e.tint(7), 0.35 + 0.5 * fog(u, v, ar[7], t))),
        // the bomb exploding: a blast spreading from the centre; defused: a blue wash
        6 if exploded.is_some() || defused.is_some() => {
            let r = radius(u, v, ar[6]);
            if let Some(p) = exploded {
                let front = p * 3.0;
                let lit = if r < front {
                    1.0 - p
                } else {
                    soft(r - front, 0.2)
                };
                Some((blend([255, 250, 220], [255, 80, 0], p * 1.5), lit))
            } else {
                let p = defused.unwrap_or(1.0);
                let lit = if r < p * 2.0 {
                    1.0
                } else {
                    soft(r - p * 2.0, 0.15)
                };
                Some((e.tint(5), lit * (1.0 - p)))
            }
        }
        // the round won: fireworks in your side's colour; lost: the winners' colour, dim
        6 if g.winner > 0.0 => {
            let w = side(g.winner);
            if g.team == g.winner {
                let f = fireworks(u, v, ar[6], t, 1.2);
                Some((
                    add(mix(scale(w, 0.2), w, f), [255; 3], f * f * f * 0.6),
                    1.0,
                ))
            } else {
                Some((scale(w, 0.1 + 0.2 * pulse(t, 0.4)), 1.0))
            }
        }
        1 if g.flashed > 0.0 => Some((e.tint(0), g.flashed)),
        _ => None,
    })
}

// ─── League of Legends ──────────────────────────────────────────────

/// League of Legends' parts, each in its box: health, mana or energy, and level ups. Dead, the
/// health part breathes grey; dim out of a match.
pub(crate) fn league(e: &Effect, t: f32, c: &mut Canvas) {
    let g = game(Kind::League);
    if !g.live {
        return idle(e, e.colour2, c);
    }
    let alive = g.health > 0.0;
    let health = Health::new(Kind::League, &g, e.colour, e.colour2, t);
    let mana_trail = glide(Kind::League, 5, g.mana);
    let dead = scale(grey_to(e.colour2, 0.3), 0.1 + 0.1 * pulse(t, 0.3));
    let level = levelling(g.levelled_at);
    draw_parts(e, c, [0; 3], |bit, u, v| match bit {
        0 if !alive => Some((dead, 1.0)),
        0 => health.at(along(u, v, e.number(0)), v, t),
        1 if alive && (g.mana > 0.0 || mana_trail > 0.0) => {
            let at = along(u, v, e.number(1));
            let lit = resource(g.mana, mana_trail, e.tint(0), [0; 3], at, v, t);
            Some((lit, 1.0))
        }
        2 => level_up(level, u, v, t),
        _ => None,
    })
}

// ─── Forza ──────────────────────────────────────────────────────────

/// Forza's parts, lowest first: speed streaks, the rev lights (segments from the low colour to
/// the redline colour, all flashing past the shift point), the brake light, sliding and a
/// sweep at each gear change. Dim out of a race.
pub(crate) fn forza(e: &Effect, t: f32, c: &mut Canvas) {
    let g = game(Kind::Forza);
    if !g.live {
        return idle(e, e.colour, c);
    }
    let ar = aspects(e);
    let shift = f32::from(e.number(0).min(100)) / 100.0;
    let flash = g.revs > shift && (t * 8.0).fract() < 0.5;
    // streaks pass faster with speed, up to about 250 km/h
    let pace = (g.speed / 70.0).min(1.0);
    let gear = since(g.shifted_at, 0.3);
    draw_parts(e, c, [0; 3], |bit, u, v| match bit {
        4 if pace > 0.02 => {
            let streak = value_noise(u * ar[4] * 1.5 + t * pace * 12.0, v * 14.0);
            Some((e.tint(2), ((streak - 0.55) * 4.0).clamp(0.0, 1.0) * pace))
        }
        0 => {
            const LIGHTS: f32 = 12.0;
            segment(u, LIGHTS as usize).map(|i| {
                let lit = (g.revs * LIGHTS - i as f32).clamp(0.0, 1.0);
                let colour = match () {
                    _ if flash && g.revs > 0.98 => [255, 255, 255],
                    _ if flash => e.colour2,
                    _ => blend(e.colour, e.colour2, (i as f32 + 0.5) / LIGHTS),
                };
                (mix(scale(colour, 0.06), colour, lit), 1.0)
            })
        }
        // brighter at the outer edges, as brake lights sit; flickering while the tyres slide
        1 if g.brake > 0.02 => {
            let flicker = if g.slip > 0.3 && (t * 15.0).fract() < 0.5 {
                0.6
            } else {
                1.0
            };
            let edges = 0.6 + 0.4 * (2.0 * u - 1.0).abs();
            Some((e.tint(0), g.brake * edges * flicker))
        }
        // streaks of the sliding colour racing across
        3 if g.slip > 0.02 => {
            let n = value_noise(u * ar[3] * 3.0 + t * 8.0, v * 20.0);
            Some((e.tint(1), g.slip * ((n - 0.3) * 1.6).clamp(0.0, 1.0)))
        }
        2 => gear.map(|p| ([255; 3], 0.8 * soft(u - p * 1.3, 0.15))),
        _ => None,
    })
}

// ─── Rocket League ──────────────────────────────────────────────────

/// Rocket League's parts, each in its box: the team colour (dark with sparks when
/// demolished), overtime beating over it, the boost as a bar, a goal bursting in rings of the
/// scorer's colour and fireworks on a win. `colour` is the blue team, `colour2` orange; the
/// fields of `Game` as `shimmer_inputs::rocket` fills them.
pub(crate) fn rocket_league(e: &Effect, t: f32, c: &mut Canvas) {
    let g = game(Kind::RocketLeague);
    let team = |n: f32| if n > 0.5 { e.colour2 } else { e.colour };
    if !g.live {
        let dim = if e.extra.parts_off == 0 {
            scale(e.colour, 0.1)
        } else {
            [0; 3]
        };
        return c.paint(|_, _| dim);
    }
    let ar = aspects(e);
    let mine = team(g.mana);
    let boost_trail = glide(Kind::RocketLeague, 4, g.health);
    // the goal input fades from 1 to 0 over the celebration
    let age = 1.0 - g.flashed;
    draw_parts(e, c, [0; 3], |bit, u, v| match bit {
        0 if g.stunned => {
            let sparks = sparkle(u, v, t, (30.0, 10.0), 2.0, 0.3);
            Some((add(scale(mine, 0.05), mine, sparks), 1.0))
        }
        0 => {
            let drift = value_noise(u * ar[0] * 3.0 + t * 0.3, v * 3.0);
            Some((scale(mine, 0.28 + 0.12 * drift), 1.0))
        }
        3 if g.planted => Some((mine, 0.35 * heartbeat(t, 80.0))),
        1 => {
            let at = along(u, v, e.number(0));
            let fire = 0.7 + 0.3 * value_noise(at * 8.0 - t * 3.0, v * 2.0);
            let lit = if g.health < 0.15 {
                scale(mine, 0.4 + 0.6 * pulse(t, 1.0))
            } else {
                scale(add(mine, [255; 3], 0.15), fire)
            };
            cover(at, g.health)
                .map(|a| (lit, a))
                .or_else(|| cover(at, boost_trail).map(|a| (add(mine, [255; 3], 0.5), 0.6 * a)))
        }
        2 if g.flashed > 0.0 => {
            let r = radius(u, v, ar[2]);
            let rings = soft(r - age * 1.6, 0.12).max(soft(r - age * 1.0, 0.1) * 0.7);
            let lit = (rings * g.flashed).max(g.flashed.powi(3) * 0.6);
            Some((add(team(g.burning), [255; 3], rings * 0.3), lit))
        }
        4 if g.night => {
            let f = fireworks(u, v, ar[4], t, 1.3);
            Some((
                add(mix(scale(mine, 0.2), mine, f), [255; 3], f * f * f * 0.6),
                1.0,
            ))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldowns_count_down_between_posts_and_bombs_beep_faster() {
        let state = [const { AtomicU32::new(0) }; 5];
        // a moment stamped at the clock's very start reads as none
        clock();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let (share, began, _) = cooldown(&state, 10.0);
        assert!(share > 0.99 && began > 0.0, "a new cooldown starts full");
        let start = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let (share, ..) = cooldown(&state, 10.0);
        let want = 1.0 - start.elapsed().as_secs_f32() / 10.0;
        assert!(
            share < 0.99 && (share - want).abs() < 0.01,
            "counts down between posts: {share}, about {want}"
        );
        let (share, _, ended) = cooldown(&state, 0.0);
        assert!(share == 0.0 && ended > 0.0, "ready");
        // beeps: one in a second at first, about seven a second near the end
        let count = |from: f32| {
            (0..1000)
                .map(|i| bomb(from + i as f32 / 1000.0))
                .collect::<Vec<_>>()
                .windows(2)
                .filter(|w| w[1] > 0.5 && w[0] <= 0.5)
                .count()
        };
        assert_eq!(count(0.5), 1);
        assert!((6..=8).contains(&count(38.0)), "{}", count(38.0));
        assert_eq!(bomb(40.0), 1.0, "steady at the end");
        assert_eq!((cross(0.5, 0.5, 0.1), cross(0.9, 0.5, 0.1)), (1.0, 0.0));
    }
}
