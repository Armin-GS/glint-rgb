//! Start at login: a Task Scheduler task with a logon trigger for the current user only, run with
//! administrator rights (needed for RAM lighting over the SMBus) so Windows asks only when the task
//! is made or removed; the window starts the program through it too. A logon task is not held
//! back by Windows' delay for startup apps.

use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn schtasks(args: &[&str]) -> io::Result<Output> {
    Command::new("schtasks")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

fn checked(out: Output) -> io::Result<()> {
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ))
    }
}

/// Whether the logon task `name` exists and starts the program with administrator rights (an older
/// task without them counts as none).
pub fn starts_at_login(name: &str) -> io::Result<bool> {
    let out = schtasks(&["/Query", "/TN", name, "/XML"])?;
    Ok(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("HighestAvailable"))
}

/// Whether the logon task `name` starts `exe` with administrator rights.
pub fn login_task_runs(name: &str, exe: &Path) -> bool {
    schtasks(&["/Query", "/TN", name, "/XML"]).is_ok_and(|out| {
        let xml = String::from_utf8_lossy(&out.stdout);
        out.status.success()
            && xml.contains("HighestAvailable")
            && xml.contains(&escape(&exe.to_string_lossy()))
    })
}

/// Starts the logon task `name` now: the program runs with the task's rights, without asking.
pub fn run_login_task(name: &str) -> io::Result<()> {
    checked(schtasks(&["/Run", "/TN", name])?)
}

/// Runs `schtasks` with administrator rights (Windows asks the user once).
fn schtasks_elevated(args: &str) -> io::Result<()> {
    crate::run_elevated(Path::new("schtasks.exe"), args)
}

/// Creates (or replaces) the logon task `name` that starts `exe` with administrator rights, or
/// removes it; either way Windows asks the user once.
pub fn set_start_at_login(name: &str, exe: &Path, on: bool) -> io::Result<()> {
    if !on {
        let exists = schtasks(&["/Query", "/TN", name])?.status.success();
        return if exists {
            schtasks_elevated(&format!("/Delete /TN \"{name}\" /F"))
        } else {
            Ok(())
        };
    }
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").map_err(io::Error::other)?
    );
    let xml = task_xml(&user, &exe.to_string_lossy());
    // schtasks reads task XML as UTF-16 with a byte-order mark
    let bytes: Vec<u8> = std::iter::once(0xFEFF)
        .chain(xml.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    let file = std::env::temp_dir().join(format!("shimmer-rgb-task-{}.xml", std::process::id()));
    let _ = std::fs::remove_file(&file);
    // a new file, held open while the task is made so nothing can change or swap it (read only)
    let mut held = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ)
            .open(&file)?
    };
    std::io::Write::write_all(&mut held, &bytes)?;
    let result = schtasks_elevated(&format!(
        "/Create /TN \"{name}\" /XML \"{}\" /F",
        file.display()
    ));
    drop(held);
    let _ = std::fs::remove_file(&file);
    result
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The task: logon of `user` only, with administrator rights, normal priority (Task Scheduler's default 7 is
/// below normal), no time limit, also on battery, one copy at a time.
fn task_xml(user: &str, exe: &str) -> String {
    let (user, exe) = (escape(user), escape(exe));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts the Shimmer RGB background program when you sign in.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command></Exec></Actions>
</Task>
"#
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn task_names_the_user_and_escapes_the_path() {
        let xml = super::task_xml(r"PC\Sam", r"C:\Tools & Apps\rgbd.exe");
        assert!(xml.contains(r"<UserId>PC\Sam</UserId></LogonTrigger>"));
        assert!(xml.contains(r"<Command>C:\Tools &amp; Apps\rgbd.exe</Command>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
    }
}
