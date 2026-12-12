//! `shimmerctl`: switches scenes, effects and brightness in a running Shimmer RGB, for scripts,
//! shortcuts and stream decks. It sends one line to the background program's control pipe and
//! never starts the background program or touches a device itself.

use shimmer_api::{CONTROL_PIPE, Kind};
use std::io::Write;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "Usage: shimmerctl <command>

  scene <name>        run a scene (shimmerctl list shows them)
  scene               stop the running scene
  effect <name>       run an effect with its default settings, such as \"effect Rainbow wave\"
  effect              stop the effect
  brightness <0-100>  set the brightness
  brighter, dimmer    brightness 10 up or down
  toggle              lights off, or back to the brightness before
  next                the next scene
  schedule            back to the schedule
  list                the scenes and effects";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let line = args.join(" ");
    let (word, name) = line
        .split_once(' ')
        .map_or((line.as_str(), ""), |(w, n)| (w, n.trim()));
    let scenes = || {
        let path = shimmer_platform::config_dir().map(|d| d.join("scenes.toml"));
        path.and_then(|p| shimmer_config::load::<shimmer_config::Scenes>(&p))
            .map(|s| s.scene)
            .unwrap_or_default()
    };
    let problem = match word {
        "list" => {
            println!("Scenes:");
            scenes().iter().for_each(|s| println!("  {}", s.name));
            println!("Effects:");
            Kind::ALL.iter().for_each(|k| println!("  {}", k.name()));
            return ExitCode::SUCCESS;
        }
        "scene"
            if !name.is_empty() && !scenes().iter().any(|s| s.name.eq_ignore_ascii_case(name)) =>
        {
            Some(format!(
                "No scene is called \"{name}\"; shimmerctl list shows them."
            ))
        }
        "effect"
            if !name.is_empty()
                && !Kind::ALL
                    .iter()
                    .any(|k| k.name().eq_ignore_ascii_case(name)) =>
        {
            Some(format!(
                "No effect is called \"{name}\"; shimmerctl list shows them."
            ))
        }
        "brightness" if name.parse::<u8>().is_ok_and(|v| v <= 100) => None,
        "brightness" => Some("Give the brightness as a number from 0 to 100.".into()),
        "scene" | "effect" => None,
        "brighter" | "dimmer" | "toggle" | "next" | "schedule" if name.is_empty() => None,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Some(p) = problem {
        eprintln!("{p}");
        return ExitCode::FAILURE;
    }
    match send(&line) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Writes `line` to the control pipe, waiting up to 2 s while another `shimmerctl` holds it.
fn send(line: &str) -> Result<(), String> {
    send_to(CONTROL_PIPE, line)
}

fn send_to(name: &str, line: &str) -> Result<(), String> {
    const PIPE_BUSY: Option<i32> = Some(231); // ERROR_PIPE_BUSY
    let path = format!(r"\\.\pipe\{name}");
    for _ in 0..20 {
        match std::fs::OpenOptions::new().write(true).open(&path) {
            Ok(mut pipe) => {
                return pipe
                    .write_all(format!("{line}\n").as_bytes())
                    .map_err(|e| format!("Could not send to Shimmer RGB: {e}"));
            }
            Err(e) if e.raw_os_error() == PIPE_BUSY => {
                std::thread::sleep(Duration::from_millis(100))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err("Shimmer RGB is not running.".into());
            }
            Err(e) => return Err(format!("Could not reach Shimmer RGB: {e}")),
        }
    }
    Err("Shimmer RGB is busy; try again.".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_reaches_the_pipe_and_no_server_means_not_running() {
        use std::io::Read;
        let name = format!("shimmerctl-test-{}", std::process::id());
        assert_eq!(
            super::send_to(&name, "next"),
            Err("Shimmer RGB is not running.".into())
        );
        let server = shimmer_platform::pipe_server(&name, true).unwrap();
        let client = std::thread::spawn(move || super::send_to(&name, "scene Gaming"));
        shimmer_platform::wait_for_client(&server).unwrap();
        let mut got = String::new();
        (&server).read_to_string(&mut got).unwrap();
        assert_eq!(client.join().unwrap(), Ok(()));
        assert_eq!(got, "scene Gaming\n");
    }
}
