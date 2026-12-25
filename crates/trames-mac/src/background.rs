// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-environment launchd lifetime. This path never handles guest syscalls or I/O.
use super::environments::{self, Result};
use std::{
    fs, io,
    os::unix::fs::OpenOptionsExt,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
fn label(root: &Path, name: &str) -> String {
    use sha2::{Digest, Sha256};
    use std::os::unix::ffi::OsStrExt;
    let hash = format!("{:x}", Sha256::digest(root.as_os_str().as_bytes()));
    format!(
        "org.trames.{}.env.{}.{name}",
        super::product::CHANNEL,
        &hash[..16]
    )
}
fn domain() -> String {
    format!("gui/{}", unsafe { libc::geteuid() })
}
fn target(root: &Path, name: &str) -> String {
    format!("{}/{}", domain(), label(root, name))
}
fn agent(root: &Path, name: &str) -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join("Library/LaunchAgents")
        .join(format!("{}.plist", label(root, name))))
}
fn xml(s: &str) -> Result<String> {
    if s.chars()
        .any(|c| c < ' ' && !matches!(c, '\t' | '\r' | '\n'))
    {
        return Err("launchd path contains an XML control character".into());
    }
    Ok(s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;"))
}
fn plist(root: &Path, name: &str) -> Result<String> {
    let exe = std::env::current_exe()?;
    let exe = fs::canonicalize(&exe).unwrap_or(exe);
    let error = root.join("logs").join(format!("{name}.log"));
    // The agent executes live terminal and GUI work over Unix sockets.
    // There are no XPC transactions for launchd to classify as interactive.
    // Standard service timer coalescing can turn a 5 ms sleep into 25 ms.
    Ok(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{}</string>\n<key>ProgramArguments</key><array><string>{}</string><string>env</string><string>_serve</string><string>{}</string></array>\n<key>EnvironmentVariables</key><dict><key>TRAMES_HOME</key><string>{}</string></dict>\n<key>ProcessType</key><string>Interactive</string>\n<key>RunAtLoad</key><true/>\n<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>\n<key>ThrottleInterval</key><integer>5</integer>\n<key>ExitTimeOut</key><integer>90</integer>\n<key>Umask</key><integer>63</integer>\n<key>SoftResourceLimits</key><dict><key>NumberOfFiles</key><integer>65536</integer></dict>\n<key>StandardOutPath</key><string>{}</string>\n<key>StandardErrorPath</key><string>{}</string>\n</dict></plist>\n",xml(&label(root,name))?,xml(exe.to_str().ok_or("executable path is not UTF-8")?)?,xml(name)?,xml(root.to_str().ok_or("registry path is not UTF-8")?)?,xml(error.to_str().ok_or("log path is not UTF-8")?)?,xml(error.to_str().unwrap())?))
}
// Socket pathnames survive a server exit. A live listener, rather than a stale
// inode, is the readiness boundary for management clients; no guest is created.
pub fn guest_service(root: &Path, name: &str) -> Result<bool> {
    let uuid = environments::identity(root, name)?;
    let job = root.join("services").join(format!("{uuid}.plist"));
    match fs::read_to_string(job) {
        Ok(text) => Ok(text.contains("<string>--guest</string>")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn readiness_socket(root: &Path, name: &str) -> Result<std::path::PathBuf> {
    let path = environments::console_socket(root, name)?;
    let c = environments::load(&environments::directory(root, name)?)?;
    Ok(
        if c.environment.kind == trames_distro::boot::Target::Android || guest_service(root, name)?
        {
            super::exec::path(&path)
        } else {
            path
        },
    )
}
fn console_ready(path: &Path) -> bool {
    UnixStream::connect(path).is_ok()
}
pub fn ready(root: &Path, name: &str) -> bool {
    readiness_socket(root, name).is_ok_and(|path| console_ready(&path))
}
fn loaded(root: &Path, name: &str) -> bool {
    Command::new("/bin/launchctl")
        .args(["print", &target(root, name)])
        .output()
        .is_ok_and(|r| r.status.success())
}
fn ctl(args: &[&str]) -> Result<()> {
    let r = Command::new("/bin/launchctl").args(args).output()?;
    if !r.status.success() {
        return Err(format!(
            "launchctl {} failed: {}",
            args[0],
            String::from_utf8_lossy(&r.stderr)
        )
        .into());
    }
    Ok(())
}
fn ensure_dirs(root: &Path) -> Result<()> {
    environments::private_dir(&root.join("services"))?;
    environments::private_dir(&root.join("logs"))?;
    Ok(())
}
pub fn registered(root: &Path, name: &str) -> bool {
    let Ok(identity) = environments::identity(root, name) else {
        return false;
    };
    let name = identity.as_str();
    root.join("services")
        .join(format!("{name}.plist"))
        .is_file()
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deployment {
    pub kernel: String,
    pub network: String,
    pub shares: bool,
}

const DEPLOYMENT_FILE: &str = "deployment.json";

impl Deployment {
    pub fn defaults(config: &trames_distro::environment::Manifest) -> Self {
        Self {
            kernel: "hosted".into(),
            network: if config.network.mode == trames_distro::environment::NetworkMode::Host {
                "outbound".into()
            } else {
                "offline".into()
            },
            shares: false,
        }
    }
    pub fn load(dir: &Path, config: &trames_distro::environment::Manifest) -> Result<Self> {
        match fs::read(dir.join(DEPLOYMENT_FILE)) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::defaults(config)),
            Err(e) => Err(e.into()),
        }
    }
    pub fn options(&self) -> Result<Option<Vec<String>>> {
        match self.kernel.as_str() {
            "hosted" => Ok(None),
            "guest" => {
                let net = match self.network.as_str() {
                    "host" => "--host",
                    "outbound" => "--outbound",
                    "offline" => "--offline",
                    _ => return Err("Guest network must be host, outbound or offline".into()),
                };
                let mut args = vec![net.into()];
                if self.shares {
                    args.push("--shares".into());
                }
                Ok(Some(args))
            }
            _ => Err("kernel must be hosted or guest".into()),
        }
    }
    pub fn save(&self, dir: &Path, config: &trames_distro::environment::Manifest) -> Result<()> {
        if let Some(options) = self.options()? {
            let available = std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(trames_hvf::max_parallel_cpus());
            trames_distro::resident::Foreground::service(&options)?
                .check_service(config, dir, available)?;
        }
        environments::atomic_write(
            &dir.join(DEPLOYMENT_FILE),
            &serde_json::to_vec_pretty(self)?,
        )
    }
}

pub fn start(root: &Path, name: &str) -> Result<()> {
    let dir = environments::directory(root, name)?;
    let config = environments::load(&dir)?;
    let options = Deployment::load(&dir, &config)?.options()?;
    start_mode(root, name, options.as_deref())
}
pub fn start_mode(root: &Path, name: &str, guest: Option<&[String]>) -> Result<()> {
    let display = name;
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    environments::load(&environments::directory(root, name)?)?;
    // Management only: serialize concurrent starts of this environment. This
    // file is distinct from the guest owner's lifetime lock, and is never
    // held by a running guest or used on any guest I/O path.
    let guard = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(root.join("locks").join(format!(".background-{name}")))?;
    guard.lock()?;
    if environments::running(root, name) {
        if guest.is_some() && !guest_service(root, name)? {
            return Err("stop the current deployment before starting Guest".into());
        }
        if console_ready(&readiness_socket(root, name)?) {
            return Ok(());
        }
        if !loaded(root, name) {
            return Err("environment has a foreground/maintenance owner; stop it before starting a managed background session".into());
        }
        // A login-started server can own the store while binding its
        // listener. Joining it must not overwrite the running deployment.
        let until = Instant::now() + Duration::from_secs(60);
        while Instant::now() < until && environments::running(root, name) {
            if console_ready(&readiness_socket(root, name)?) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        return Err("existing background owner did not become ready".into());
    }
    ensure_dirs(root)?;
    let log = root.join("logs").join(format!("{name}.log"));
    if fs::metadata(&log).is_ok_and(|m| m.len() > 8 * 1024 * 1024) {
        let _ = fs::remove_file(log.with_extension("log.1"));
        fs::rename(&log, log.with_extension("log.1"))?;
    }
    let mut log_offset = fs::metadata(&log).map_or(0, |m| m.len());
    let mode_label = if guest.is_some() { "Guest" } else { "Hosted" };
    eprintln!("Starting {display} ({mode_label})…");
    let mut text = plist(root, name)?;
    if let Some(options) = guest {
        trames_distro::resident::Foreground::service(options)?;
        let mut extra = String::from("<string>--guest</string>");
        for option in options {
            extra.push_str(&format!("<string>{}</string>", xml(option)?));
        }
        text = text.replacen("</array>", &format!("{extra}</array>"), 1);
    }
    let job = root.join("services").join(format!("{name}.plist"));
    let autostart = agent(root, name)?;
    if guest.is_none() && autostart.is_file() {
        environments::atomic_write(&autostart, text.as_bytes())?;
    }
    // A stopped job retains its original executable path and resource limits
    // inside launchd. Re-register it so an updated bundle/plist actually takes
    // effect; never replace an already running environment during start.
    if !environments::running(root, name) && loaded(root, name) {
        unload(root, name)?;
    }
    environments::atomic_write(&job, text.as_bytes())?;
    if !loaded(root, name) {
        ctl(&[
            "bootstrap",
            &domain(),
            job.to_str().ok_or("job path is not UTF-8")?,
        ])?;
    } else {
        ctl(&["kickstart", &target(root, name)])?;
    }
    eprintln!("Waiting for {display} to become ready…");
    let stream_log = |offset: &mut u64| {
        use std::io::{Read, Seek, Write};
        let Ok(mut file) = fs::File::open(&log) else {
            return;
        };
        let Ok(len) = file.metadata().map(|m| m.len()) else {
            return;
        };
        if len < *offset {
            *offset = 0;
        }
        if len > *offset && file.seek(io::SeekFrom::Start(*offset)).is_ok() {
            let mut buf = Vec::new();
            if file.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                let _ = io::stderr().write_all(&buf);
                let _ = io::stderr().flush();
                *offset += buf.len() as u64;
            }
        }
    };
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until {
        stream_log(&mut log_offset);
        if environments::running(root, name) && console_ready(&readiness_socket(root, name)?) {
            stream_log(&mut log_offset);
            eprintln!("Started {display} in background");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    stream_log(&mut log_offset);
    let _ = unload(root, name);
    Err(format!(
        "background startup did not become ready; inspect {}",
        log.display()
    )
    .into())
}
pub fn serve(root: &Path, name: &str) -> Result<u8> {
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    let path = environments::console_socket(root, name)?;
    let c = environments::load(&environments::directory(root, name)?)?;
    environments::start(
        root,
        name,
        &[
            if c.environment.kind == trames_distro::boot::Target::Android {
                "--exec-socket"
            } else {
                "--console-socket"
            }
            .into(),
            path.to_string_lossy().into_owned(),
        ],
    )
}
pub fn attach(root: &Path, name: &str, args: &[String]) -> Result<u8> {
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    environments::load(&environments::directory(root, name)?)?;
    let id = match args {
        [] => 0,
        [flag, id] if flag == "--terminal" => id.parse()?,
        _ => return Err("usage: env attach NAME [--terminal ID]".into()),
    };
    super::console::attach(&environments::console_socket(root, name)?, id)?;
    Ok(0)
}
pub(super) fn login_enabled(root: &Path, uuid: &str) -> bool {
    agent(root, uuid).is_ok_and(|p| p.is_file())
}
pub fn autostart(root: &Path, name: &str, value: &str) -> Result<()> {
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    environments::load(&environments::directory(root, name)?)?;
    let path = agent(root, name)?;
    match value {
        "on" => {
            ensure_dirs(root)?;
            environments::private_dir(path.parent().unwrap())?;
            environments::atomic_write(&path, plist(root, name)?.as_bytes())?;
            println!("Enabled {name} at Mac user login; env start {name} --detach starts it now");
        }
        "off" => {
            match fs::remove_file(path) {
                Ok(()) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
            println!("Disabled {name} at login; current environment lifetime is unchanged");
        }
        _ => return Err("usage: env autostart NAME on|off".into()),
    }
    Ok(())
}
pub fn unload(root: &Path, name: &str) -> Result<()> {
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    if loaded(root, name) {
        ctl(&["bootout", &target(root, name)])?;
    }
    // A one-shot Guest selection must not outlive the managed service,
    // including when a normal login agent starts it on the next login.
    if guest_service(root, name)? {
        let job = root.join("services").join(format!("{name}.plist"));
        environments::atomic_write(&job, plist(root, name)?.as_bytes())?;
    }
    Ok(())
}
pub fn status(root: &Path, name: &str) -> Result<()> {
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    environments::load(&environments::directory(root, name)?)?;
    println!(
        "{}",
        serde_json::json!({"running":environments::running(root,name),"background_registered":registered(root,name),"autostart":agent(root,name)?.is_file(),"console":environments::console_socket(root,name)?,"log":root.join("logs").join(format!("{name}.log"))})
    );
    Ok(())
}
pub fn remove(root: &Path, name: &str) -> Result<()> {
    let identity = environments::identity(root, name)?;
    let name = identity.as_str();
    if registered(root, name) {
        unload(root, name)?;
    }
    for path in [
        agent(root, name)?,
        root.join("services").join(format!("{name}.plist")),
    ] {
        match fs::remove_file(path) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_console_readiness_rejects_a_stale_socket_path() {
        let path = PathBuf::from("/tmp").join(format!(
            "tr-bg-{}-{}.sock",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert!(console_ready(&path));
        drop(listener);
        assert!(path.exists());
        assert!(!console_ready(&path));
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn registry_and_channel_are_part_of_job_identity_and_paths_are_xml_escaped() {
        let a = Path::new("/tmp/stable space");
        let b = Path::new("/tmp/dev");
        assert_ne!(label(a, "docker"), label(b, "docker"));
        assert_ne!(label(a, "docker"), label(a, "other"));
        assert_eq!(xml("a&b<\"'>").unwrap(), "a&amp;b&lt;&quot;&apos;&gt;");
        assert!(xml("bad\0path").is_err());
        let text = plist(a, "docker").unwrap();
        assert!(text.contains("<string>_serve</string>"));
        assert!(text.contains("<key>ProcessType</key><string>Interactive</string>"));
        assert!(text.contains("<key>NumberOfFiles</key><integer>65536</integer>"));
        assert!(text.contains("<key>ExitTimeOut</key><integer>90</integer>"));
        assert!(!text.contains("/bin/sh"));
    }
}
