//! Checks a folder of user effects the way Shimmer RGB loads them. It prints each folder that
//! fails to load; for each effect that loads, how long a frame takes and the colours near the top
//! left, the centre and the bottom left over two seconds; and each effect that failed or filled
//! its memory while drawing. Effects that read inputs get steady sample ones: every sound band at
//! half, a grey screen, and a Dota 2 match with the hero at 60% health.
//!
//! `cargo run -p shimmer-effects --example check_effects -- <effects folder>`

use shimmer_canvas::{Canvas, HEIGHT, WIDTH};
use shimmer_effects::{
    Audio, BANDS, Game, Kind, Param, SCREEN, load_user_effects, set_audio, set_game, set_screen,
    user_effect,
};
use std::time::Instant;

fn main() {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("Give the folder that holds the effect folders.");
        std::process::exit(2);
    };
    let problems = load_user_effects(dir.as_ref()).unwrap_or_default();
    for p in &problems {
        println!("{p}");
    }
    let names = match Kind::User.defaults().params().first() {
        Some(&Param::Choice { options, .. }) if !options.is_empty() => options,
        _ => &[],
    };
    set_audio(Audio {
        level: 0.5,
        bands: [0.5; BANDS],
        ..Audio::default()
    });
    set_screen(&[[100; 3]; SCREEN.0 * SCREEN.1]);
    let dota = Game {
        live: true,
        health: 0.6,
        ..Game::default()
    };
    set_game(Kind::Dota2, dota);
    // health glides to a new value over 0.35 s from when it is first read
    shimmer_effects::game(Kind::Dota2);
    std::thread::sleep(std::time::Duration::from_millis(400));
    let mut c = Canvas::default();
    for (i, name) in names.iter().enumerate() {
        if *name == "None found" {
            break;
        }
        let e = user_effect(i as u16);
        let start = Instant::now();
        let mut centres = Vec::new();
        for f in 0..60 {
            e.render(f64::from(f) / 30.0, &mut c);
            if f % 15 == 0 {
                centres.push([
                    c.px[5 * WIDTH + 30],
                    c.px[HEIGHT / 2 * WIDTH + WIDTH / 2],
                    c.px[(HEIGHT - 5) * WIDTH],
                ]);
            }
        }
        let each = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
        println!(
            "{name}: {} settings, {each:.2} ms a frame, top left, centre and bottom left {centres:?}",
            e.params().len() - 1
        );
    }
    let failed = shimmer_effects::user_effect_problems();
    for p in &failed {
        println!("{p}");
    }
    if !problems.is_empty() || !failed.is_empty() {
        std::process::exit(1);
    }
}
