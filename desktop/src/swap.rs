//! A Mac update, put in place by the new loom itself (docs/updates.md, "Updates and versions").
//!
//! The core downloads the new release's `loom-mac.dmg` and checks it against the signed
//! manifest (core/update.calx). Restarting to update, the app copies the new `loom.app`
//! out of it beside the disk image (`stage`), starts that copy with `--swap`, and quits
//! (`hand_over`). The new loom waits for the old one to end, moves the old bundle aside
//! and itself into its place, starts itself from there and watches it for ten seconds
//! (`run`). If it ends with an error, the old bundle goes back and starts again, so the
//! person always gets a loom back. Each step is a line in `update.log` in the data folder.
//!
//! On Linux it's the same with one file in place of the bundle. The core downloads the
//! release's `loom-linux-x86_64.AppImage` for a loom run as an AppImage, or its
//! `loom-linux-x86_64.tar.gz` for one run from the tarball (`loom-linux-aarch64.*` on Arm). `stage` makes the AppImage
//! runnable, or unpacks the tarball beside it; the new loom copies itself beside the
//! old program (the AppImage, `$APPIMAGE`, or the tarball's `loom`), and swaps and
//! watches as on a Mac. An AppImage moved since loom started updates the one loom's
//! launcher entry starts, or the app says why and stays open (`pick_target`). One
//! moved after the app handed over gets the new loom in its old place, and if the new
//! loom can't go in at all, the old one starts again, or else the new one from its
//! update. The swap and the loom it starts take none of the old loom's open files, so
//! the old AppImage's runtime, and the update's, end with their apps (`outliving`).

use std::io;
use std::path::Path;
#[cfg(unix)]
use std::time::{Duration, Instant};

/// Moves the bundle at `target` aside to `aside`, and `new` into its place. If the
/// second move fails, the first is undone, and the old bundle is where it was.
pub fn swap_in(target: &Path, new: &Path, aside: &Path) -> io::Result<()> {
    std::fs::rename(target, aside)?;
    if let Err(e) = std::fs::rename(new, target) {
        std::fs::rename(aside, target)?;
        return Err(e);
    }
    Ok(())
}

/// Undoes `swap_in`: the new bundle at `target` goes back to `new`, and the old one at
/// `aside` back to `target`.
pub fn put_back(target: &Path, new: &Path, aside: &Path) -> io::Result<()> {
    std::fs::rename(target, new)?;
    std::fs::rename(aside, target)
}

/// Keeps the release that didn't start once it went in, `version`, and why, in the
/// core's folder for updates (`data/update/failed.json`, core/update.calx), so the old
/// loom, started again, doesn't put it in again on its own.
pub fn keep_failed(data: &Path, version: &str, why: &str) -> io::Result<()> {
    let dir = data.join("update");
    std::fs::create_dir_all(&dir)?;
    let text = serde_json::json!({"version": version, "why": why}).to_string();
    let part = dir.join("failed.json.part");
    std::fs::write(&part, text)?;
    std::fs::rename(part, dir.join("failed.json"))
}

/// How long the new loom has to start before it counts as started.
#[cfg(unix)]
const WATCH: Duration = Duration::from_secs(10);
/// How long the swap waits for the old loom to quit, as it stops its cores.
#[cfg(unix)]
const QUIT_WAIT: Duration = Duration::from_secs(60);

/// A line in `update.log` in the data folder, and on stderr.
#[cfg(unix)]
fn log(line: &str) {
    eprintln!("loom: {line}");
    let path = Path::new(&crate::app::data_dir()).join("update.log");
    let at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = std::io::Write::write_all(&mut f, format!("{at} {line}\n").as_bytes());
    }
}

/// Whether the process `pid` is still running.
#[cfg(unix)]
fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Waits up to `QUIT_WAIT` for the old loom, `pid`, to end. Gives whether it did.
#[cfg(unix)]
fn wait_for_quit(pid: i32) -> bool {
    let waiting = Instant::now();
    while pid > 0 && alive(pid) {
        if waiting.elapsed() > QUIT_WAIT {
            log(&format!("loom {pid} didn't quit, so the update waits"));
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Whether the loom just started ended with an error within `WATCH`, and how.
#[cfg(unix)]
fn watch(mut child: std::process::Child) -> Option<String> {
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => {
                return Some(format!("ended at once, {status}"))
            }
            Ok(Some(_)) => return None,
            Ok(None) if began.elapsed() >= WATCH => return None,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Some(format!("can't be watched: {e}")),
        }
    }
}

/// `--swap TARGET --pid PID [--background]`, as the new loom is started with.
#[cfg(unix)]
fn swap_args() -> Option<(std::path::PathBuf, i32, bool)> {
    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let background = args.iter().any(|a| a == "--background");
    let (Some(target), Some(pid)) = (after("--swap"), after("--pid")) else {
        eprintln!("usage: loom --swap TARGET --pid PID [--background]");
        return None;
    };
    Some((target.into(), pid.parse().unwrap_or(0), background))
}

#[cfg(target_os = "macos")]
pub use mac::{check_update, hand_over, run, stage};

/// The designated requirement in what `codesign --display --requirements -` says of a
/// bundle, or none for one that's only implied, as an ad-hoc signature's is
/// (`# designated => cdhash H"…"`).
#[cfg(any(target_os = "macos", test))]
fn requirement_in(said: &str) -> Option<String> {
    said.lines()
        .find_map(|l| l.strip_prefix("designated => "))
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
}

#[cfg(target_os = "linux")]
pub use linux::{cant_update, hand_over, platform, run, stage, target};

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    fn run_tool(program: &str, args: &[&std::ffi::OsStr]) -> io::Result<()> {
        let out = Command::new(program).args(args).output()?;
        if out.status.success() {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }

    /// Copies the `loom.app` in the disk image at `dmg` out beside it, and gives where,
    /// once it's signed as the loom at `running` is (`refuses`). One that isn't is kept
    /// as a release that failed, so it isn't put in again on its own, and the update icon
    /// says why.
    pub fn stage(dmg: &Path, running: &Path) -> io::Result<PathBuf> {
        let dir = dmg
            .parent()
            .ok_or_else(|| io::Error::other("the update has no folder"))?;
        let staged = dir.join("loom.app");
        // Left from an update that didn't finish: this folder is the core's, for updates.
        if staged.exists() {
            std::fs::remove_dir_all(&staged)?;
        }
        copy_out(dmg, &staged)?;
        let Some(why) = refuses(&staged, running) else {
            return Ok(staged);
        };
        log(&format!("the update's loom {why}, so it doesn't go in"));
        let _ = std::fs::remove_dir_all(&staged);
        // The core keeps each release it downloads in update/VERSION/.
        if let Some(version) = dir.file_name().and_then(|v| v.to_str()) {
            let data = crate::app::data_dir();
            if let Err(e) = super::keep_failed(Path::new(&data), version, &why) {
                log(&format!("can't keep that loom {version} was refused: {e}"));
            }
        }
        Err(io::Error::other(format!("the new loom {why}")))
    }

    /// What `codesign` says of `bundle` with `args` before it, on stdout and stderr, and
    /// whether it was satisfied.
    fn codesign(args: &[&str], bundle: &Path) -> io::Result<(bool, String)> {
        let out = Command::new("codesign").args(args).arg(bundle).output()?;
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        Ok((out.status.success(), said.trim().to_string()))
    }

    /// Why the new loom at `staged` mustn't go in place of the one at `running`, or none
    /// when it may. Its signature has to hold. When the running loom is signed with a
    /// certificate, as a release is with loom's Developer ID, the new one has to meet the
    /// running one's designated requirement too, which names the app and the team that
    /// signed it, as macOS knows a new version as the same app by, and be notarized. A
    /// loom signed ad hoc (built from source, or 0.7.0 and older) has no team to hold the
    /// new one to, and takes what the signed manifest let through.
    pub fn refuses(staged: &Path, running: &Path) -> Option<String> {
        match codesign(&["--verify", "--deep", "--strict"], staged) {
            Ok((true, _)) => {}
            Ok((false, said)) => {
                log(&format!("codesign: {said}"));
                return Some("has a broken signature".into());
            }
            Err(e) => return Some(format!("can't be checked: {e}")),
        }
        let requirement = match codesign(&["--display", "--requirements", "-"], running) {
            Ok((true, said)) => super::requirement_in(&said)?,
            Ok((false, said)) => {
                log(&format!("this loom's signature can't be read: {said}"));
                return None;
            }
            Err(e) => return Some(format!("can't be checked: {e}")),
        };
        let test = format!("-R={requirement} and notarized");
        match codesign(&["--verify", "--strict", &test], staged) {
            Ok((true, _)) => None,
            Ok((false, said)) => {
                log(&format!("codesign {test}: {said}"));
                Some("isn't signed and notarized as this loom is".into())
            }
            Err(e) => Some(format!("can't be checked: {e}")),
        }
    }

    /// `loom --check-update DMG`: whether this loom would take the update in the disk
    /// image at DMG, as `stage` checks it, on stdout. Ends 0 if it would, 1 if it
    /// wouldn't, and 2 if it can't tell. CI runs it (tests/setup/mac_signature.calx).
    pub fn check_update() -> i32 {
        let Some(dmg) = std::env::args().nth(2) else {
            eprintln!("usage: loom --check-update DMG");
            return 2;
        };
        let Some(running) = crate::mac::bundle() else {
            eprintln!("this loom isn't in an app");
            return 2;
        };
        let dir = std::env::temp_dir().join(format!("loom-check-{}", std::process::id()));
        let staged = dir.join("loom.app");
        let copied =
            std::fs::create_dir_all(&dir).and_then(|()| copy_out(Path::new(&dmg), &staged));
        let refused = copied.map(|()| refuses(&staged, &running));
        let _ = std::fs::remove_dir_all(&dir);
        match refused {
            Ok(None) => {
                println!("loom takes the update in {dmg}");
                0
            }
            Ok(Some(why)) => {
                println!("loom refuses the update in {dmg}: the new loom {why}");
                1
            }
            Err(e) => {
                eprintln!("can't open the update in {dmg}: {e}");
                2
            }
        }
    }

    /// Copies the `loom.app` in the disk image at `dmg` to `staged`. The disk image is
    /// mounted where nothing shows it, and put away again after.
    fn copy_out(dmg: &Path, staged: &Path) -> io::Result<()> {
        let mount = std::env::temp_dir().join(format!("loom-update-{}", std::process::id()));
        std::fs::create_dir_all(&mount)?;
        run_tool(
            "hdiutil",
            &[
                "attach".as_ref(),
                "-nobrowse".as_ref(),
                "-readonly".as_ref(),
                "-noautoopen".as_ref(),
                "-noverify".as_ref(),
                "-mountpoint".as_ref(),
                mount.as_os_str(),
                dmg.as_os_str(),
            ],
        )?;
        let copied = std::fs::read_dir(&mount).and_then(|entries| {
            let app = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .find(|p| p.extension().is_some_and(|e| e == "app"))
                .ok_or_else(|| io::Error::other("the update's disk image has no app in it"))?;
            run_tool("ditto", &[app.as_os_str(), staged.as_os_str()])
        });
        let detached = run_tool("hdiutil", &["detach".as_ref(), mount.as_os_str()]).or_else(|_| {
            run_tool(
                "hdiutil",
                &["detach".as_ref(), "-force".as_ref(), mount.as_os_str()],
            )
        });
        if let Err(e) = detached {
            log(&format!("the update's disk image stays mounted: {e}"));
        }
        let _ = std::fs::remove_dir(&mount);
        copied
    }

    /// Starts the new loom at `staged` to put itself in place of the bundle at `target`
    /// once this loom has quit, in the menu bar when `background`.
    pub fn hand_over(staged: &Path, target: &Path, background: bool) -> io::Result<()> {
        let mut c = Command::new(staged.join("Contents/MacOS/loom"));
        c.arg("--swap")
            .arg(target)
            .arg("--pid")
            .arg(std::process::id().to_string());
        if background {
            c.arg("--background");
        }
        c.spawn()?;
        Ok(())
    }

    /// Starts the loom in the bundle at `bundle`, in the menu bar when `background`.
    fn start(bundle: &Path, background: bool) -> io::Result<std::process::Child> {
        let mut c = Command::new(bundle.join("Contents/MacOS/loom"));
        if background {
            c.arg("--background");
        }
        c.spawn()
    }

    /// `loom --swap TARGET --pid PID [--background]`: run by the new loom from where
    /// `stage` put it. Gives the exit status.
    pub fn run() -> i32 {
        let Some((target, pid, background)) = swap_args() else {
            return 2;
        };
        let Some(new) = crate::mac::bundle() else {
            log("the update isn't in an app, so it can't put itself in place");
            return 1;
        };
        let Some(aside) = new.parent().map(|d| d.join("previous.app")) else {
            return 1;
        };
        if !wait_for_quit(pid) {
            return 1;
        }
        // Left from an update that didn't finish, in the core's folder for updates.
        if aside.exists() {
            if let Err(e) = std::fs::remove_dir_all(&aside) {
                log(&format!("can't clear {}: {e}", aside.display()));
                return 1;
            }
        }
        let version = crate::VERSION;
        if let Err(e) = super::swap_in(&target, &new, &aside) {
            log(&format!(
                "can't put loom {version} in place of {}: {e}",
                target.display()
            ));
            let _ = start(&target, background);
            return 1;
        }
        log(&format!(
            "put loom {version} in place of {}",
            target.display()
        ));
        let failed = match start(&target, background) {
            Err(e) => Some(format!("didn't start: {e}")),
            Ok(child) => watch(child),
        };
        let Some(why) = failed else {
            if let Err(e) = std::fs::remove_dir_all(&aside) {
                log(&format!("the old loom stays at {}: {e}", aside.display()));
            }
            log(&format!("loom {version} started"));
            return 0;
        };
        log(&format!("loom {version} {why}, so the old loom goes back"));
        let data = crate::app::data_dir();
        if let Err(e) = super::keep_failed(Path::new(&data), version, &why) {
            log(&format!("can't keep that loom {version} didn't start: {e}"));
        }
        match super::put_back(&target, &new, &aside) {
            Ok(()) => {
                let _ = start(&target, background);
            }
            Err(e) => log(&format!("the old loom couldn't go back: {e}")),
        }
        1
    }
}

/// The program a Linux loom is: the AppImage it runs from (`$APPIMAGE`, which the
/// AppImage's runtime sets), or this program, as from the tarball.
#[cfg(any(target_os = "linux", test))]
fn program(
    appimage: Option<std::ffi::OsString>,
    exe: Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    appimage
        .filter(|a| !a.is_empty())
        .map(std::path::PathBuf::from)
        .or(exe)
}

/// The release's file a Linux loom updates from, as the manifest names it: the
/// AppImage for a loom run as one, the tarball for the rest, each for x86_64 or, with
/// `arm`, for Arm (aarch64).
#[cfg(any(target_os = "linux", test))]
fn platform_of(arm: bool, appimage: bool) -> &'static str {
    match (arm, appimage) {
        (false, true) => "linux-desktop",
        (false, false) => "linux-desktop-tarball",
        (true, true) => "linux-arm64-desktop",
        (true, false) => "linux-arm64-desktop-tarball",
    }
}

/// Where a staged Linux update goes beside the program it replaces, and where the old
/// one waits while the new one starts: the same folder, so each is a rename.
#[cfg(any(target_os = "linux", test))]
fn beside(target: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "loom".into());
    (
        target.with_file_name(format!(".{name}.new")),
        target.with_file_name(format!(".{name}.previous")),
    )
}

/// Whether the file at `path` is an AppImage of the kind loom's are: type 2, which has
/// `AI` and 2 at byte 8.
#[cfg(any(target_os = "linux", test))]
fn is_appimage(path: &Path) -> bool {
    let mut head = [0u8; 11];
    std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok()
        && head[8..] == *b"AI\x02"
}

/// The program an update puts the new loom in place of: this loom's, `program`, while
/// it's still where it started from. An AppImage moved or deleted since leaves the one
/// loom's launcher entry starts, `launcher`, when that's an AppImage; anything else
/// leaves none, and loom can't update until it's started again from where it is now.
#[cfg(any(target_os = "linux", test))]
fn pick_target(
    program: Option<std::path::PathBuf>,
    appimage: bool,
    launcher: Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    let program = program?;
    if program.is_file() {
        return Some(program);
    }
    launcher.filter(|l| appimage && l.is_file() && is_appimage(l))
}

/// Puts a copy of the new loom at `me` in place of the program at `target`, with the
/// old one kept aside (`beside`), and gives whether there was one. A program moved or
/// deleted after the old loom handed over leaves its place to the new one, with
/// nothing to put back. If it can't go in, nothing changed.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn put_in(me: &Path, target: &Path) -> io::Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    let (new, aside) = beside(target);
    let kept = target.exists();
    // A copy beside the old program, so the swap is two renames on one disk.
    let put = std::fs::copy(me, &new)
        .and_then(|_| std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| {
            if kept {
                swap_in(target, &new, &aside)
            } else {
                std::fs::rename(&new, target)
            }
        });
    if put.is_err() {
        let _ = std::fs::remove_file(&new);
    } else if let Err(e) = bring_web(me, target) {
        log(&format!("loom-web stays as it was: {e}"));
    }
    put.map(|()| kept)
}

/// The tarball's `loom-web` (panel_linux.rs), beside the new loom at `me`, put beside the
/// program at `target` in place of the one there, if it's there: an AppImage carries its
/// own. Copied beside it first, so it goes in with one rename.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn bring_web(me: &Path, target: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let (Some(from), Some(to)) = (me.parent(), target.parent()) else {
        return Ok(());
    };
    let web = from.join("loom-web");
    if !web.is_file() {
        return Ok(());
    }
    let part = to.join(".loom-web.new");
    let done = std::fs::copy(&web, &part)
        .and_then(|_| std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::rename(&part, to.join("loom-web")));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// A command for `program` that outlives this loom: one that gets none of the files
/// this loom has open past stdin, stdout and stderr. An AppImage's runtime gives its
/// app a pipe and its mount (fds 3 and 1023), and keeps running, with the mount, while
/// any process holds them. A swap, and the loom it starts, that took them along kept
/// the old loom's runtime, and the update's, running as long as the new loom ran.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn outliving(program: &Path) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    // Each fd that could be open, for a Linux older than 5.11, which has no
    // CLOSE_RANGE_CLOEXEC; found before the fork, since the child mayn't ask.
    // SAFETY: sysconf only reads.
    let most = match unsafe { libc::sysconf(libc::_SC_OPEN_MAX) } {
        n if n > 3 => n.min(65_536) as libc::c_int,
        _ => 1024,
    };
    let mut c = std::process::Command::new(program);
    // SAFETY: the closure only makes system calls, which are async-signal-safe, and
    // changes nothing but the child's own fds' close-on-exec flag.
    unsafe {
        c.pre_exec(move || {
            #[cfg(target_os = "linux")]
            {
                const CLOSE_RANGE_CLOEXEC: libc::c_uint = 1 << 2;
                let first: libc::c_uint = 3;
                if libc::syscall(
                    libc::SYS_close_range,
                    first,
                    libc::c_uint::MAX,
                    CLOSE_RANGE_CLOEXEC,
                ) == 0
                {
                    return Ok(());
                }
            }
            for fd in 3..most {
                let flags = libc::fcntl(fd, libc::F_GETFD);
                if flags >= 0 && flags & libc::FD_CLOEXEC == 0 {
                    libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
                }
            }
            Ok(())
        });
    }
    c
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::Command;

    fn this_program() -> Option<PathBuf> {
        program(std::env::var_os("APPIMAGE"), std::env::current_exe().ok())
    }

    fn appimage() -> bool {
        std::env::var_os("APPIMAGE").is_some_and(|a| !a.is_empty())
    }

    /// What the core fetches for an update (`platform` in its config).
    pub fn platform() -> &'static str {
        platform_of(cfg!(target_arch = "aarch64"), appimage())
    }

    /// Why this loom can't update itself where it is, or none when it can: its
    /// program has to be where it started from, or the launcher entry has to start an
    /// AppImage (`pick_target`), and loom has to be able to change that one's folder.
    /// The app asks before it quits to update, so a loom moved since it started says
    /// why and stays open.
    pub fn cant_update() -> Option<&'static str> {
        let Some(target) = target() else {
            return Some("loom was moved or deleted since it started. Start it again from where it is now, then update.");
        };
        // A loom the swap started from its update (`start_back`), which the core
        // removes once a newer one runs.
        let updates = Path::new(&crate::app::data_dir()).join("update");
        if target.starts_with(&updates) {
            return Some("loom is running from its update folder. Download it again from loom.rip into a folder of yours, such as ~/Applications, and start it from there.");
        }
        let dir = target.parent()?.to_path_buf();
        let c = std::ffi::CString::new(dir.to_string_lossy().as_bytes()).ok()?;
        // SAFETY: a NUL-terminated path; access only reads.
        if unsafe { libc::access(c.as_ptr(), libc::W_OK) } != 0 {
            return Some("loom can't change the folder it's in. Move it to a folder of yours, such as ~/Applications, or ask whoever runs this computer to update it.");
        }
        None
    }

    /// The new loom's program from the update the core downloaded and checked: the
    /// AppImage itself, made runnable, or the `loom` in the tarball, unpacked beside it.
    pub fn stage(download: &Path) -> io::Result<PathBuf> {
        let name = download.to_string_lossy();
        if name.ends_with(".AppImage") {
            std::fs::set_permissions(download, std::fs::Permissions::from_mode(0o755))?;
            return Ok(download.to_path_buf());
        }
        let dir = download
            .parent()
            .ok_or_else(|| io::Error::other("the update has no folder"))?
            .join("unpacked");
        // Left from an update that didn't finish: this folder is the core's, for updates.
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::create_dir_all(&dir)?;
        let out = Command::new("tar")
            .arg("-xzf")
            .arg(download)
            .arg("-C")
            .arg(&dir)
            .output()?;
        if !out.status.success() {
            return Err(io::Error::other(format!(
                "tar couldn't unpack the update: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let program = dir.join("loom").join("loom");
        if !program.is_file() {
            return Err(io::Error::other(
                "the update's tarball has no loom/loom in it",
            ));
        }
        Ok(program)
    }

    /// Starts the new loom at `staged` to put itself in place of the program at
    /// `target` once this loom has quit.
    pub fn hand_over(staged: &Path, target: &Path, background: bool) -> io::Result<()> {
        let mut c = outliving(staged);
        c.arg("--swap")
            .arg(target)
            .arg("--pid")
            .arg(std::process::id().to_string());
        if background {
            c.arg("--background");
        }
        c.spawn()?;
        Ok(())
    }

    /// The program this loom replaces (`pick_target`).
    pub fn target() -> Option<PathBuf> {
        pick_target(this_program(), appimage(), crate::shell::launcher_program())
    }

    fn start(program: &Path, background: bool) -> io::Result<std::process::Child> {
        let mut c = outliving(program);
        if background {
            c.arg("--background");
        }
        c.spawn()
    }

    /// Starts the old loom at `target` again, after the new one couldn't go in; or, if
    /// that can't start, as when it was moved or deleted, the new one from its update,
    /// `me`, so the person still gets a loom back.
    fn start_back(target: &Path, me: &Path, background: bool) {
        let Err(e) = start(target, background) else {
            return;
        };
        let version = crate::VERSION;
        log(&format!(
            "the old loom can't start from {}: {e}, so loom {version} starts from {}",
            target.display(),
            me.display()
        ));
        if let Err(e) = start(me, background) {
            log(&format!("loom {version} can't start either: {e}"));
        }
    }

    /// `loom --swap TARGET --pid PID [--background]`, run by the new loom. Gives the
    /// exit status.
    pub fn run() -> i32 {
        let Some((target, pid, background)) = swap_args() else {
            return 2;
        };
        let Some(me) = this_program() else {
            log("the update can't find its own program");
            return 1;
        };
        if !wait_for_quit(pid) {
            return 1;
        }
        let version = crate::VERSION;
        let (new, aside) = beside(&target);
        let kept = match put_in(&me, &target) {
            Ok(kept) => kept,
            Err(e) => {
                log(&format!(
                    "can't put loom {version} in place of {}: {e}",
                    target.display()
                ));
                start_back(&target, &me, background);
                return 1;
            }
        };
        if kept {
            log(&format!(
                "put loom {version} in place of {}",
                target.display()
            ));
        } else {
            log(&format!(
                "the old loom was gone from {}, so loom {version} went there",
                target.display()
            ));
        }
        let failed = match start(&target, background) {
            Err(e) => Some(format!("didn't start: {e}")),
            Ok(child) => watch(child),
        };
        let Some(why) = failed else {
            if kept {
                if let Err(e) = std::fs::remove_file(&aside) {
                    log(&format!("the old loom stays at {}: {e}", aside.display()));
                }
            }
            log(&format!("loom {version} started"));
            return 0;
        };
        let data = crate::app::data_dir();
        if let Err(e) = super::keep_failed(Path::new(&data), version, &why) {
            log(&format!("can't keep that loom {version} didn't start: {e}"));
        }
        if !kept {
            log(&format!(
                "loom {version} {why}, and there's no old loom to go back"
            ));
            return 1;
        }
        log(&format!("loom {version} {why}, so the old loom goes back"));
        match super::put_back(&target, &new, &aside) {
            Ok(()) => {
                let _ = std::fs::remove_file(&new);
                let _ = start(&target, background);
            }
            Err(e) => log(&format!("the old loom couldn't go back: {e}")),
        }
        1
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// A Linux loom is its AppImage when it runs as one, and updates from the
    /// release's AppImage; otherwise it's its own program, from the tarball.
    #[test]
    fn a_linux_loom_knows_what_it_is() {
        let exe = Some(std::path::PathBuf::from("/opt/loom/loom"));
        assert_eq!(
            super::program(
                Some("/home/a/Applications/loom.AppImage".into()),
                exe.clone()
            ),
            Some("/home/a/Applications/loom.AppImage".into())
        );
        assert_eq!(super::program(None, exe.clone()), exe);
        assert_eq!(super::program(Some("".into()), exe.clone()), exe);
        assert_eq!(super::platform_of(false, true), "linux-desktop");
        assert_eq!(super::platform_of(false, false), "linux-desktop-tarball");
        assert_eq!(super::platform_of(true, true), "linux-arm64-desktop");
        assert_eq!(
            super::platform_of(true, false),
            "linux-arm64-desktop-tarball"
        );
        let (new, aside) = super::beside(Path::new("/home/a/Applications/loom.AppImage"));
        assert_eq!(new, Path::new("/home/a/Applications/.loom.AppImage.new"));
        assert_eq!(
            aside,
            Path::new("/home/a/Applications/.loom.AppImage.previous")
        );
    }

    /// One program goes in another's place, and back, as a bundle does.
    #[test]
    fn swaps_a_program_in_and_puts_the_old_one_back() {
        let dir = std::env::temp_dir().join(format!("loom-swap-file-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("loom.AppImage");
        let (new, aside) = super::beside(&target);
        std::fs::write(&target, "0.6.1").unwrap();
        std::fs::write(&new, "0.7.0").unwrap();
        super::swap_in(&target, &new, &aside).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "0.7.0");
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "0.6.1");
        super::put_back(&target, &new, &aside).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "0.6.1");
        assert!(!aside.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file that starts as a type 2 AppImage does, after its ELF header's first bytes.
    fn fake_appimage(at: &Path) {
        std::fs::write(at, b"\x7fELF\x02\x01\x01\x00AI\x02\x00rest").unwrap();
    }

    /// An update goes in place of the program loom started from while it's there. A
    /// moved AppImage leaves the one the launcher entry starts, if that's an AppImage,
    /// and otherwise nothing, so the app says why rather than quitting (GH #616).
    #[test]
    fn picks_what_an_update_replaces() {
        let dir = std::env::temp_dir().join(format!("loom-target-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let moved = dir.join("Downloads/loom-linux-x86_64.AppImage");
        let launcher = dir.join("loom.AppImage");
        let other = dir.join("other");
        fake_appimage(&launcher);
        std::fs::write(&other, "#!/bin/sh\n").unwrap();
        assert!(super::is_appimage(&launcher));
        assert!(!super::is_appimage(&other));
        assert!(!super::is_appimage(&moved));
        // Where it started from.
        assert_eq!(
            super::pick_target(Some(launcher.clone()), true, Some(other.clone())),
            Some(launcher.clone())
        );
        // Moved since: the launcher entry's AppImage, and nothing else.
        assert_eq!(
            super::pick_target(Some(moved.clone()), true, Some(launcher.clone())),
            Some(launcher.clone())
        );
        assert_eq!(
            super::pick_target(Some(moved.clone()), true, Some(other.clone())),
            None
        );
        assert_eq!(super::pick_target(Some(moved.clone()), true, None), None);
        // The tarball's program has no launcher entry of loom's.
        assert_eq!(
            super::pick_target(Some(moved.clone()), false, Some(launcher.clone())),
            None
        );
        assert_eq!(super::pick_target(None, true, Some(launcher)), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The new loom goes in the old one's place, which is kept aside; or, with the old
    /// one gone, where it was, with nothing aside. One that can't go in changes nothing.
    #[test]
    #[cfg(unix)]
    fn puts_the_new_loom_in_place_even_when_the_old_one_is_gone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("loom-put-in-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("update")).unwrap();
        let me = dir.join("update/loom-linux-x86_64.AppImage");
        let target = dir.join("loom.AppImage");
        let (new, aside) = super::beside(&target);
        std::fs::write(&me, "0.7.1").unwrap();
        std::fs::write(&target, "0.7.0").unwrap();
        assert!(super::put_in(&me, &target).unwrap());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "0.7.1");
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "0.7.0");
        let mode = std::fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert!(!new.exists());
        std::fs::remove_file(&target).unwrap();
        std::fs::remove_file(&aside).unwrap();
        assert!(!super::put_in(&me, &target).unwrap());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "0.7.1");
        assert!(!aside.exists());
        assert!(!new.exists());
        // Its folder gone too: nothing is left behind, and the update is still there.
        let nowhere = dir.join("gone/loom.AppImage");
        assert!(super::put_in(&me, &nowhere).is_err());
        assert!(!dir.join("gone").exists());
        assert_eq!(std::fs::read_to_string(&me).unwrap(), "0.7.1");
        // A tarball's loom brings its loom-web along, in place of the old one.
        std::fs::write(dir.join("update/loom-web"), "web 0.7.1").unwrap();
        std::fs::write(dir.join("loom-web"), "web 0.7.0").unwrap();
        assert!(super::put_in(&me, &target).unwrap());
        assert_eq!(
            std::fs::read_to_string(dir.join("loom-web")).unwrap(),
            "web 0.7.1"
        );
        assert!(!dir.join(".loom-web.new").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A loom started to outlive this one gets none of the files this one has open past
    /// stdin, stdout and stderr, as an AppImage runtime's pipe and mount (GH #616); a
    /// plain command gets them all.
    #[test]
    #[cfg(unix)]
    fn starts_a_loom_without_this_ones_files() {
        const HELD: libc::c_int = 917;
        let mut ends = [0 as libc::c_int; 2];
        // SAFETY: a pipe for this test, its read end put at HELD without close-on-exec,
        // as a runtime hands its app one; all closed at the end.
        unsafe {
            assert_eq!(libc::pipe(ends.as_mut_ptr()), 0);
            assert_eq!(libc::dup2(ends[0], HELD), HELD);
        }
        let check = format!("if [ -e /dev/fd/{HELD} ]; then echo held; else echo gone; fi");
        let said = |mut c: std::process::Command| {
            let out = c.arg("-c").arg(&check).output().unwrap();
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        let plain = said(std::process::Command::new("/bin/sh"));
        let outliving = said(super::outliving(Path::new("/bin/sh")));
        // SAFETY: the fds this test opened.
        unsafe {
            libc::close(HELD);
            libc::close(ends[0]);
            libc::close(ends[1]);
        }
        assert_eq!(plain, "held");
        assert_eq!(outliving, "gone");
    }

    fn bundle(at: &Path, version: &str) {
        std::fs::create_dir_all(at.join("Contents")).unwrap();
        std::fs::write(at.join("Contents/version"), version).unwrap();
    }

    fn version(at: &Path) -> String {
        std::fs::read_to_string(at.join("Contents/version")).unwrap()
    }

    /// The new bundle goes in the old one's place, which waits aside, and back again.
    #[test]
    fn swaps_a_bundle_in_and_puts_the_old_one_back() {
        let dir = std::env::temp_dir().join(format!("loom-swap-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("update")).unwrap();
        let target = dir.join("loom.app");
        let new = dir.join("update/loom.app");
        let aside = dir.join("update/previous.app");
        bundle(&target, "0.2.5");
        bundle(&new, "0.2.6");
        super::swap_in(&target, &new, &aside).unwrap();
        assert_eq!(version(&target), "0.2.6");
        assert_eq!(version(&aside), "0.2.5");
        assert!(!new.exists());
        super::put_back(&target, &new, &aside).unwrap();
        assert_eq!(version(&target), "0.2.5");
        assert_eq!(version(&new), "0.2.6");
        assert!(!aside.exists());
        // A new bundle that isn't there leaves the old one in its place.
        std::fs::remove_dir_all(&new).unwrap();
        assert!(super::swap_in(&target, &new, &aside).is_err());
        assert_eq!(version(&target), "0.2.5");
        assert!(!aside.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A loom signed with a Developer ID holds a new one to its designated requirement,
    /// as codesign gives it; one signed ad hoc, whose requirement is only implied, doesn't.
    #[test]
    fn reads_the_requirement_a_new_loom_has_to_meet() {
        let developer_id = "Executable=/Applications/loom.app/Contents/MacOS/loom\ndesignated => identifier \"no.aaenz.loom.desktop\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] /* exists */ and certificate leaf[field.1.2.840.113635.100.6.1.13] /* exists */ and certificate leaf[subject.OU] = ABCDE12345\n";
        assert_eq!(
            super::requirement_in(developer_id).as_deref(),
            Some("identifier \"no.aaenz.loom.desktop\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] /* exists */ and certificate leaf[field.1.2.840.113635.100.6.1.13] /* exists */ and certificate leaf[subject.OU] = ABCDE12345")
        );
        let ad_hoc = "Executable=/Applications/loom.app/Contents/MacOS/loom\n# designated => cdhash H\"f8d09dff09c499b8dcdbd401e3b4e331b5023e77\"\n";
        assert_eq!(super::requirement_in(ad_hoc), None);
        assert_eq!(super::requirement_in(""), None);
    }

    /// The release that didn't start is kept where the core looks for it.
    #[test]
    fn keeps_the_release_that_didnt_start() {
        let dir = std::env::temp_dir().join(format!("loom-failed-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::keep_failed(&dir, "0.2.7", "ended at once, \"exit status: 3\"").unwrap();
        let text = std::fs::read_to_string(dir.join("update/failed.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["version"], "0.2.7");
        assert_eq!(v["why"], "ended at once, \"exit status: 3\"");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
