//! Renders the built pages to PNG files with demo data, without the daemon or any device, to
//! check layouts by eye: `cargo run -p glint-ui --example screens`. Each page is drawn at the
//! design size (1280 x 800) and at about the smallest window (1230 x 640), into `target/screens/`.

slint::include_modules!();

#[path = "../src/themes.rs"]
#[allow(dead_code)]
mod themes;
#[path = "../src/views.rs"]
#[allow(dead_code)]
mod views;

use glint_config::{Component, Place, Setup};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

struct Offscreen(Rc<MinimalSoftwareWindow>);

impl Platform for Offscreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// Two headers set up, two of the three fans placed.
fn demo_setup() -> Setup {
    let fan = |name: &str, place| Component {
        name: name.into(),
        kind: "Fan".into(),
        leds: 8,
        copies: 1,
        place,
        balance: Some([100, 85, 70]),
        gamma: Some(2.2),
        ..Default::default()
    };
    let mut s = Setup::default();
    s.header_mut(1).component = vec![
        fan(
            "Front fan",
            Some(Place {
                x: 120.0,
                y: 200.0,
                rotation: 45.0,
                ..Place::CENTRE
            }),
        ),
        fan(
            "Rear fan",
            Some(Place {
                x: 480.0,
                y: 160.0,
                rotation: 20.0,
                scale_x: -1.4,
                scale_y: 0.8,
                shape: None,
            }),
        ),
    ];
    s.header_mut(2).component = vec![
        fan("Top fan", None),
        Component {
            name: "Desk strip".into(),
            kind: "Strip".into(),
            leds: 30,
            copies: 1,
            place: Some(Place {
                x: 320.0,
                y: 360.0,
                ..Place::CENTRE
            }),
            ..Default::default()
        },
    ];
    // a pump placed LED by LED: a ring of 8 and one in the middle, which also lights a second spot
    let ring: Vec<[f32; 2]> = (0..8)
        .map(|i| glint_canvas::Shape::Ring.local(i, 8))
        .map(|(x, y)| [x * 0.6, y * 0.6])
        .collect();
    s.header_mut(3).component = vec![Component {
        name: "Pump".into(),
        kind: "Pump".into(),
        leds: 9,
        copies: 1,
        place: Some(Place {
            x: 560.0,
            y: 290.0,
            ..Place::CENTRE
        }),
        spots: ring.into_iter().chain([[0.0, 0.0]]).collect(),
        extra: vec![glint_config::Extra {
            led: 8,
            at: [0.0, 15.0],
        }],
        balance: None,
        order: Some("GRB".into()),
        gamma: Some(2.2),
        led_size: Some(24.0),
    }];
    // a network device placed along the bottom of the desk
    let n = s.add_network().unwrap();
    (s.header_mut(n).name, s.header_mut(n).address) = ("Desk strip".into(), "192.168.1.20".into());
    s.header_mut(n).component[0].place = Some(Place {
        x: 320.0,
        y: 385.0,
        scale_x: 0.75,
        ..Place::CENTRE
    });
    // two memory sticks lit through OpenRGB, upright beside the board
    let zones: Vec<(String, String, u16, Vec<[f32; 2]>)> =
        ["Kingston Fury DDR4", "Kingston Fury DDR4 #2"]
            .iter()
            .map(|d| (format!("{d}/Stick"), format!("Stick ({d})"), 5, Vec::new()))
            .collect();
    s.add_zones(glint_config::OPENRGB, &zones);
    for (i, n) in [glint_config::FIRST_OPENRGB, glint_config::FIRST_OPENRGB + 1]
        .into_iter()
        .enumerate()
    {
        s.header_mut(n).component[0].place = Some(Place {
            x: 540.0 + 40.0 * i as f32,
            y: 80.0,
            rotation: 90.0,
            scale_x: 0.3,
            ..Place::CENTRE
        });
    }
    // a keyboard lit through Windows Dynamic Lighting, its lamps on a 3 by 12 grid, top middle
    let keys: Vec<[f32; 2]> = (0..36)
        .map(|i| {
            [
                ((i % 12) as f32 - 5.5) * 19.0,
                ((i / 12) as f32 - 1.0) * 19.0,
            ]
        })
        .collect();
    s.add_zones(
        glint_config::LAMPS,
        &[("1532:0099".into(), "Desk keyboard".into(), 36, keys)],
    );
    s.header_mut(glint_config::FIRST_LAMPS).component[0].place = Some(Place {
        x: 280.0,
        y: 60.0,
        ..Place::CENTRE
    });
    // a USB keyboard driven from a protocol file, turned on, not confirmed on the device yet
    let grid: Vec<[f32; 2]> = (0..132)
        .map(|i| {
            [
                ((i % 22) as f32 - 10.5) * 19.0,
                ((i / 22) as f32 - 2.5) * 19.0,
            ]
        })
        .collect();
    let usb = [(
        "1532:0241".to_string(),
        "Razer BlackWidow 2019".to_string(),
        132,
        grid,
    )];
    s.add_zones(glint_config::USB, &usb);
    s.set_untested(&["usb:1532:0241".into()]);
    s.header_mut(glint_config::FIRST_USB).off = false;
    // a RAM stick in the Risky tier, its risk not accepted yet
    let stick = [(
        "0000:0001:stick1".to_string(),
        "G.Skill Trident Z5 RGB, stick 1".to_string(),
        8,
        Vec::new(),
    )];
    s.add_zones(glint_config::USB, &stick);
    s.set_risks(&[(
        "usb:0000:0001:stick1".into(),
        "memory of this kind has failed to boot after lighting software moved its controller to another address. Glint RGB sends the documented sequence once per start, never after sleep.".into(),
    )]);
    // the Gigabyte board: its three ARGB headers take over outputs 1 to 3 above, then two
    // single-colour zones
    let board: Vec<_> = ["1", "2", "3", "zone3", "zone5"]
        .iter()
        .zip([
            "header 1",
            "header 2",
            "header 3",
            "Chipset Accent",
            "LED_C",
        ])
        .map(|(part, name)| {
            (
                format!("048D:5711:{part}"),
                format!("B850 AORUS ELITE WIFI7, {name}"),
                u16::from(part.starts_with('z')),
                Vec::new(),
            )
        })
        .collect();
    s.add_zones(glint_config::USB, &board);
    s.set_untested(&[
        "usb:1532:0241".into(),
        "usb:048D:5711:zone3".into(),
        "usb:048D:5711:zone5".into(),
    ]);
    // one zone driven like a similar device (experimental), not accepted yet
    s.set_sources(&[("usb:048D:5711:zone5".into(), 4)]);
    // writes to device memory: one known safe, one not
    s.set_saves(&[
        ("usb:1532:0241".into(), true),
        ("usb:048D:5711:zone5".into(), false),
    ]);
    // a second saved layout, so the picker has a choice
    s.new_layout();
    s.rename_layout("Travel");
    s.switch_layout("Desk");
    s
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Offscreen(window.clone())))
        .map_err(|e| format!("{e:?}"))?;
    glint_api::sample_when_idle(true);
    let ui = MainWindow::new()?;
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    let mut setup = demo_setup();
    let headers = views::header_views(&mut setup, &[]);
    ui.set_headers(ModelRc::new(VecModel::from(headers)));
    views::set_targets(&ui, &mut setup);
    views::set_counts(&ui, &setup);
    ui.set_status("Ready".into());
    ui.set_memory("18.4 MB".into());
    ui.set_start_at_login(true);
    ui.set_spd_protection(3); // as an Intel board with the protection on reports it
    views::show_layout(&ui, &mut setup);
    ui.global::<LayoutState>().set_selected(0);
    let mut canvas = glint_canvas::Canvas::default();
    let (mut picture, mut scratch, mut out) =
        (glint_canvas::Canvas::default(), [[0; 3]; 96], [[0; 3]; 96]);
    let board: Vec<u8> = (1..=3)
        .map(|p| {
            let address = format!("usb:048D:5711:{p}");
            setup
                .header
                .iter()
                .find(|h| h.address == address)
                .unwrap()
                .number
        })
        .collect();
    let points: Vec<_> = board
        .iter()
        .map(|&n| setup.header_mut(n).points())
        .collect();
    let layers = [glint_api::Layer::whole(
        glint_api::Kind::RainbowWave.defaults(),
    )];
    glint_scenes::draw(
        &layers,
        2.0,
        &glint_canvas::Samples::headers(&points, &[], 32),
        32,
        &mut canvas,
        &mut scratch,
        &mut out,
        Some(&mut picture),
    );
    ui.global::<LayoutState>()
        .set_preview(views::canvas_image(&picture));
    views::colour_dots(&ui.global::<LayoutState>().get_items(), |h, led| {
        let i = board.iter().position(|&b| i32::from(b) == h)?;
        out.get(i * 32 + led).copied().filter(|_| led < 32)
    });
    ui.global::<LayoutState>().set_previewing(true);
    assert_eq!(
        ui.global::<EffectList>().get_tiles().row_count(),
        glint_api::Kind::ALL.len(),
        "one Effects tile per effect"
    );
    let effects = ui.global::<EffectState>();
    views::show_effect(&effects, &glint_api::Kind::Gradient.defaults());
    effects.set_running(2);
    // Fire playing as under the mouse, on the plain Effects render
    let fire = [glint_api::Layer::whole(glint_api::Kind::Fire.defaults())];
    glint_scenes::draw(
        &fire,
        2.0,
        &glint_canvas::Samples::headers(&points, &[], 32),
        32,
        &mut canvas,
        &mut scratch,
        &mut out,
        Some(&mut picture),
    );
    effects.set_live(views::canvas_image(&picture));
    let p = |name: &str, days, start, end, brightness, lighting| glint_api::Period {
        name: name.into(),
        days,
        start,
        end,
        brightness,
        fade: 120,
        fade_minutes: 0,
        lighting,
    };
    let (wk, all) = ([true, true, true, true, true, false, false], [true; 7]);
    let schedule = glint_api::Schedule {
        on: true,
        hold_until_back: false,
        rule: vec![
            glint_api::Rule {
                on: true,
                when: glint_api::When::App("RocketLeague.exe".into()),
                lighting: glint_api::Lighting::Scene("Gaming".into()),
                brightness: 100,
                fade: 0,
            },
            glint_api::Rule {
                on: true,
                when: glint_api::When::Idle(10),
                lighting: glint_api::Lighting::Effect(glint_api::Kind::Breathing.defaults()),
                brightness: 30,
                fade: 120,
            },
            glint_api::Rule {
                on: false,
                when: glint_api::When::Locked,
                lighting: glint_api::Lighting::Off,
                brightness: 0,
                fade: 0,
            },
        ],
        period: vec![
            p("Night", all, 23 * 60, 7 * 60, 0, glint_api::Lighting::Off),
            p("Morning", wk, 7 * 60, 9 * 60, 60, glint_api::Lighting::Own),
            p(
                "Focus",
                wk,
                9 * 60,
                18 * 60,
                40,
                glint_api::Lighting::Effect(glint_api::Kind::Breathing.defaults()),
            ),
            p(
                "Evening",
                all,
                18 * 60,
                23 * 60,
                80,
                glint_api::Lighting::Scene("Evening".into()),
            ),
        ],
    };
    let (rainbow, twinkle) = (
        glint_api::Kind::RainbowWave.defaults(),
        glint_api::Kind::Twinkle.defaults(),
    );
    // Dota 2 with only some parts on
    let dota_parts = |on: u16| {
        let mut e = glint_api::Kind::Dota2.defaults();
        e.extra.parts_off = 0xFF & !on;
        e
    };
    let gaming = glint_api::Scene {
        name: "Gaming".into(),
        layer: vec![
            glint_api::Layer::whole(dota_parts(1 | 1 << 2 | 1 << 3)),
            glint_api::Layer {
                target: glint_api::Target::Header(2),
                ..glint_api::Layer::whole(glint_api::Kind::Breathing.defaults())
            },
            glint_api::Layer {
                blend: glint_api::Blend::Add,
                opacity: 60,
                follows: glint_api::Follows::Bass,
                area: Some([24.0, 30.0, 150.0, 90.0]),
                ..glint_api::Layer::whole(twinkle)
            },
            glint_api::Layer::whole(rainbow),
        ],
        ..Default::default()
    };
    let evening = glint_api::Scene {
        name: "Evening".into(),
        layer: vec![glint_api::Layer::whole(glint_api::Kind::Fire.defaults())],
        ..Default::default()
    };
    let scenes = glint_config::Scenes {
        scene: vec![gaming, evening],
    };
    views::show_scenes(&ui, &scenes);
    views::show_schedule(&ui, &schedule, Some(3), None, Some(19 * 60 + 30), &scenes);
    ui.global::<ScheduleState>().set_selected(3);
    views::show_rules(
        &ui,
        &schedule,
        Some(0),
        &scenes,
        Some(vec!["Discord.exe".into(), "explorer.exe".into()]),
    );
    ui.global::<AutomaticState>().set_selected(0);
    // Diagnostics: a minute of frames, the mouse held back by its own pace, a network light failing
    let minute = |f: &dyn Fn(usize) -> [u32; 3]| {
        (0..views::DIAG_SECONDS)
            .map(f)
            .collect::<std::collections::VecDeque<_>>()
    };
    let devices = [
        ("Motherboard".to_string(), minute(&|_| [30, 30, 0])),
        (
            "Mouse".to_string(),
            minute(&|i| [30, 17 + (i % 5) as u32, 0]),
        ),
        (
            "192.168.1.40".to_string(),
            minute(&|i| if i > 40 { [30, 0, 30] } else { [30, 30, 0] }),
        ),
    ];
    views::show_diagnostics(&ui, &devices, 30);
    let scene_state = ui.global::<SceneState>();
    scene_state.set_running("Gaming".into());
    scene_state.set_selected(0);
    // the Gaming canvas: the desk's devices, the Abilities part picked
    let picked = [glint_scenes::Item::Part(0, 2)];
    let (boxes, pills) = views::scene_boxes(&scenes.scene[0], &picked);
    scene_state.set_items(ModelRc::new(VecModel::from(views::layout_items(
        &mut setup,
    ))));
    glint_scenes::draw(
        &scenes.scene[0].layer,
        2.0,
        &glint_canvas::Samples::headers(&points, &[], 32),
        32,
        &mut canvas,
        &mut scratch,
        &mut out,
        Some(&mut picture),
    );
    scene_state.set_preview(views::canvas_image(&picture));
    views::colour_dots(&scene_state.get_items(), |h, led| {
        let i = board.iter().position(|&b| i32::from(b) == h)?;
        out.get(i * 32 + led).copied().filter(|_| led < 32)
    });
    scene_state.set_boxes(ModelRc::new(VecModel::from(boxes)));
    scene_state.set_pills(ModelRc::new(VecModel::from(pills)));
    scene_state.set_picked_count(1);
    // Home: an hour of steady memory, brightness and the running scene
    let history: Vec<f32> = (0..60).map(|i| 18.2 + (i % 7) as f32 * 0.03).collect();
    views::show_resources(&ui, 18.4, &history, Some(0.0), 0.3, 30.0, 212);
    let keys: Vec<slint::SharedString> = ["Ctrl+Alt+L", "Ctrl+Alt+N", "", "", "F9"]
        .map(Into::into)
        .into();
    ui.global::<Shortcuts>()
        .set_keys(ModelRc::new(VecModel::from(keys)));
    // Devices, Other devices: one of each kind
    let found = |name: &str, kind: &str, vid, pid, status| glint_api::Found {
        name: name.into(),
        vid,
        pid,
        kind: kind.into(),
        status,
        usages: vec![[0xFF00, 1]],
    };
    use glint_api::FoundStatus::*;
    views::show_found(
        &ui,
        &[
            found(
                "Gigabyte RGB Fusion 2 USB",
                "motherboard",
                0x048D,
                0x5702,
                Controlled,
            ),
            found("ROG Omni receiver", "", 0x0B05, 0x1ACE, Controlled),
            found(
                "Example K70 keyboard",
                "keyboard",
                0x1B1C,
                0x1B13,
                Known("Example keyboard protocol".into()),
            ),
            found("Desk lamp", "", 0x045E, 0x0B00, DynamicLighting),
            found("USB device 1234:0002", "", 0x1234, 0x0002, Unknown),
        ],
    );
    ui.global::<HomeState>().set_brightness(80.0);
    views::show_now(
        &ui,
        views::scheduled(&schedule, Some(3), None, None),
        false,
        None,
        Some("Gaming"),
        &scenes,
    );
    ui.set_problem("".into());
    ui.show()?;

    ui.set_themes(
        std::rc::Rc::new(slint::VecModel::from(
            themes::THEMES
                .iter()
                .map(|t| t.0.into())
                .collect::<Vec<slint::SharedString>>(),
        ))
        .into(),
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&dir)?;
    // the small size is about the window's minimum (set by the widest page, Devices)
    for (w, h, tag) in [(1280, 800, "1280"), (1230, 640, "small")] {
        window.set_size(slint::PhysicalSize::new(w, h));
        for (page, name) in [
            (0, "home"),
            (1, "effects"),
            (2, "layout"),
            (3, "scenes"),
            (3, "scenes-dota"),
            (4, "schedule"),
            (8, "automatic"),
            (5, "devices"),
            (7, "settings"),
            (2, "led-editor"),
            (0, "first-run-1"),
            (0, "first-run-2"),
            (0, "first-run-3"),
            (0, "first-run-4"),
            (0, "close-note"),
            (5, "devices-board"),
            (5, "devices-experimental"),
            (0, "theme-3"),
            (0, "theme-4"),
            (0, "theme-7"),
            (1, "effects-screen"),
            (2, "layout-inches"),
            (6, "inputs"),
            (7, "settings-performance"),
            (7, "settings-updates"),
            (2, "led-editor-picked"),
            (5, "devices-other"),
            (7, "settings-safety"),
            (7, "settings-shortcuts"),
            (7, "settings-about"),
            (7, "settings-diagnostics"),
            (5, "devices-network"),
            (5, "devices-openrgb"),
            (5, "devices-lamps"),
            (5, "devices-risky"),
            (5, "devices-usb"),
            (1, "effects-game"),
            (1, "effects-favourites"),
            (1, "effects-dota"),
            (1, "effects-dota-parts"),
            (1, "effects-league"),
            (1, "effects-forza"),
            (1, "effects-typing"),
            (1, "effects-audio"),
        ] {
            // the LED editor opens over the Layout page, on the pump
            let editing = name.starts_with("led-editor");
            let picks = if name == "led-editor-picked" {
                vec![false, false, true, true, true, false, false, false]
            } else {
                Vec::new()
            };
            ui.global::<LayoutState>()
                .set_picked_count(picks.iter().filter(|&&p| p).count() as i32);
            ui.global::<LayoutState>()
                .set_picked(ModelRc::new(VecModel::from(picks)));
            ui.global::<LayoutState>().set_editing_leds(editing);
            if editing {
                ui.global::<LayoutState>().set_selected(4);
                ui.global::<LayoutState>().set_led(8);
            }
            ui.set_page(page);
            // the first-run steps (the second with an app to close, the third after the scan) and the close note
            let step = name
                .strip_prefix("first-run-")
                .map_or(0, |s| s.parse::<i32>().unwrap());
            ui.set_first_run(step > 0);
            ui.set_first_run_step((step - 1).max(0));
            ui.set_conflict(if step == 2 {
                "SignalRGB".into()
            } else {
                "".into()
            });
            ui.set_scanned(step == 3);
            ui.set_close_note(name == "close-note");
            ui.set_device(match name {
                "devices-other" => 4,
                "devices-board" => 16,
                "devices-experimental" => 20,
                "devices-network" => 10,
                "devices-openrgb" => 11,
                "devices-lamps" => 13,
                "devices-usb" => 14,
                "devices-risky" => 15,
                _ => 16,
            });
            ui.set_openrgb_state(if name == "devices-openrgb" { 2 } else { 0 });
            ui.set_lamps_state(if name == "devices-lamps" { 1 } else { 2 });
            ui.global::<LayoutState>().set_can_undo(true);
            let kind = match name {
                "effects-screen" => glint_api::Kind::Screen,
                "effects-game" => glint_api::Kind::CounterStrike,
                "effects-favourites" => glint_api::Kind::Plasma,
                "effects-dota" => glint_api::Kind::Dota2,
                "effects-league" => glint_api::Kind::League,
                "effects-forza" => glint_api::Kind::Forza,
                "effects-typing" => glint_api::Kind::Typing,
                "effects-audio" => glint_api::Kind::AudioPulse,
                _ => glint_api::Kind::Gradient,
            };
            ui.global::<EffectState>()
                .set_category(if name == "effects-favourites" { 1 } else { 0 });
            views::filter_effects(
                &ui.global::<EffectState>(),
                &[
                    glint_api::Kind::Fire,
                    glint_api::Kind::Plasma,
                    glint_api::Kind::Comet,
                ],
            );
            let shown = if name == "effects-dota-parts" {
                dota_parts(1 << 2 | 1 << 3)
            } else {
                kind.defaults()
            };
            views::show_effect(&ui.global::<EffectState>(), &shown);
            ui.global::<SceneState>()
                .set_layer(if name == "scenes-dota" { 0 } else { 2 });
            // Abilities, fifth of Dota 2's parts from the top
            ui.global::<SceneState>()
                .set_part(if name == "scenes-dota" { 4 } else { -1 });
            views::show_details(&ui, &scenes.scene[0]);
            ui.global::<EffectState>()
                .set_running(views::kind_index(kind));
            ui.global::<EffectState>()
                .set_receiving(slint::ModelRc::new(slint::VecModel::from(
                    glint_api::Kind::ALL
                        .map(|k| name == "effects-game" && k == glint_api::Kind::CounterStrike)
                        .to_vec(),
                )));
            ui.global::<EffectState>()
                .set_live_for(if name == "effects" { 1 } else { -1 });
            ui.global::<Units>().set_inches(name == "layout-inches");
            ui.set_settings_section(match name {
                "settings-safety" => 1,
                "settings-shortcuts" => 6,
                "settings-performance" => 4,
                "settings-updates" => 5,
                "settings-about" => 2,
                "settings-diagnostics" => 7,
                _ => 0,
            });
            if name == "inputs" {
                // audio and the sensors run; a sunset on the screen grid; Counter-Strike 2 set up and in a match
                let (w, h) = glint_api::SCREEN;
                let screen = (0..w * h)
                    .map(|p| {
                        if p / w < h / 2 {
                            0x1D_3F_8F + (p / w) as u32 * 0x02_03_05
                        } else {
                            0xE0_8A_3C - (p / w - h / 2) as u32 * 0x08_05_02
                        }
                    })
                    .collect();
                let inputs = glint_api::Inputs {
                    audio: std::array::from_fn(|i| {
                        [0.7, 0.9, 0.5, 0.3]
                            .get(i)
                            .copied()
                            .unwrap_or(0.9 - 0.05 * i as f32)
                    }),
                    load: 0.23,
                    graphics_load: 0.71,
                    screen,
                    ..Default::default()
                };
                views::show_inputs(
                    &ui,
                    &inputs,
                    glint_api::source::AUDIO
                        | glint_api::source::SENSORS
                        | glint_api::source::GAMES
                        | glint_api::source::SCREEN,
                );
                views::show_receiving(&ui, &[glint_api::Kind::CounterStrike]);
                views::show_games_set_up(&ui, &[glint_api::Kind::CounterStrike]);
                let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
                views::show_input_choices(
                    &ui,
                    &[
                        pair("s", "Speakers (Realtek Audio)"),
                        pair("h", "Headphones (USB Audio)"),
                    ],
                    &[
                        pair("1", "Display 1, 2560 x 1440 (main)"),
                        pair("2", "Display 2, 1920 x 1080"),
                    ],
                    "h",
                    "",
                    125,
                );
            }
            themes::apply(
                &ui,
                name.strip_prefix("theme-")
                    .map_or(0, |i| i.parse().unwrap()),
            );
            let mut buf = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
            window.request_redraw();
            window.draw_if_needed(|r| {
                r.render(&mut buf, w as usize);
            });
            let path = dir.join(format!("{name}-{tag}.png"));
            let mut enc =
                png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path)?), w, h);
            enc.set_color(png::ColorType::Rgba);
            let bytes: Vec<u8> = buf
                .iter()
                .flat_map(|p| [p.red, p.green, p.blue, 255])
                .collect();
            enc.write_header()?.write_image_data(&bytes)?;
            println!("{} ({w} x {h})", path.display());
        }
    }
    Ok(())
}
