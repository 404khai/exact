//! Seeded defect witness for `store-crash-cut-and-flush-durability-android` (`LLP 1207` D7):
//! builds a real Android hybrid ARM64 APK (`org.exact.storeprobe`) with a `keep` resource backed
//! by a local host HTTP replay server over `adb reverse`, verifies online fetch & persistence to
//! `ExactKeptStore` (`exact-kept.bin`), terminates the HTTP server, removes the reverse tunnel,
//! hard-kills the app via `am force-stop`, cold-reopens offline, and verifies outside-process via
//! `uiautomator dump` that the acknowledged kept record survived the process cut.
//!
//! It then repackages an out-of-band seeded APK whose temporary `ExactKeptStore.kt` copy omits
//! flushing/persisting the snapshot, runs the exact same online-write -> kill -> offline-reopen
//! journey on the live emulator, and asserts the durability check refuses the lost state.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const PKG: &str = "org.exact.storeprobe";
const DUMP_PATH: &str = "/sdcard/exact-store-probe.xml";
const SEED_NAME: &str = "android-store-crash-cut-and-flush-durability";
const EXPECTED_NOTE: &str = "Note | id=n1 | title=Durable Note V1";

const STORE_PROBE_APP: &str = r##"
type Note = {
  id: string,
  title: string,
}

source fetchNote() -> Note:
  url "https://storeprobe.example/note"

component App:
  resource note = fetchNote() as shape Note else empty() keep
  view:
    column width="100%" height="100%" box-sizing="border-box" background-color="-exact-background" padding=24 gap=16:
      text "Store Durability Probe" role="heading" aria-level=1 font-size=22 testId="store-hdr"
      text `Note | id=${note.id} | title=${note.title}` font-size=18 testId="store-note"
"##;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repo root")
}

fn adb(serial: &str, args: &[&str]) -> (bool, String, String) {
    let out = Command::new("adb")
        .arg("-s")
        .arg(serial)
        .args(args)
        .output()
        .expect("invoke adb");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn pick_available_device() -> String {
    if let Ok(serial) = std::env::var("EXACT_ANDROID_SERIAL") {
        let trimmed = serial.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    let out = Command::new("adb")
        .arg("devices")
        .output()
        .expect("run adb devices");
    assert!(
        out.status.success(),
        "adb devices failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut online: Vec<String> = Vec::new();
    for line in stdout.lines().skip(1) {
        let mut parts = line.split_whitespace();
        if let (Some(serial), Some("device")) = (parts.next(), parts.next()) {
            online.push(serial.to_owned());
        }
    }
    if online.is_empty() {
        eprintln!(
            "Android emulator unavailable (exit 77): no online device in `adb devices`:\n{stdout}"
        );
        std::process::exit(77);
    }
    for serial in &online {
        let (ok, dump, _) = adb(serial, &["shell", "dumpsys", "accessibility"]);
        if ok && !dump.contains("Ui Automation[") {
            return serial.clone();
        }
    }
    eprintln!(
        "Android emulator unavailable (exit 77): every online device ({online:?}) holds a foreign UiAutomation connection"
    );
    std::process::exit(77);
}

struct TempStage(PathBuf);

impl TempStage {
    fn new(prefix: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp stage dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempStage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct InstalledApk {
    serial: String,
    pkg: String,
}

impl Drop for InstalledApk {
    fn drop(&mut self) {
        let _ = adb(&self.serial, &["shell", "am", "force-stop", &self.pkg]);
        let _ = adb(&self.serial, &["shell", "rm", "-f", DUMP_PATH]);
        let _ = adb(&self.serial, &["uninstall", &self.pkg]);
    }
}

struct ReverseServer {
    serial: String,
    port: u16,
    stop: Arc<AtomicBool>,
    served: Arc<AtomicUsize>,
    handle: Option<thread::JoinHandle<()>>,
    active: bool,
}

impl ReverseServer {
    fn start(serial: &str, port: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port))
            .unwrap_or_else(|e| panic!("bind local HTTP server on 127.0.0.1:{port}: {e}"));
        listener
            .set_nonblocking(true)
            .expect("set nonblocking listener");
        let port_spec = format!("tcp:{port}");
        let (ok, out, err) = adb(serial, &["reverse", &port_spec, &port_spec]);
        assert!(ok, "adb reverse {port_spec} failed: {out} {err}");

        let stop = Arc::new(AtomicBool::new(false));
        let served = Arc::new(AtomicUsize::new(0));
        let stop_bg = Arc::clone(&stop);
        let served_bg = Arc::clone(&served);
        let handle = thread::spawn(move || {
            let body = r#"{"id":"n1","title":"Durable Note V1"}"#;
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-cache\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            while !stop_bg.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buf = [0u8; 2048];
                        let _ = stream.read(&mut buf);
                        let _ = stream.write_all(reply.as_bytes());
                        let _ = stream.flush();
                        served_bg.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            serial: serial.to_owned(),
            port,
            stop,
            served,
            handle: Some(handle),
            active: true,
        }
    }

    fn served_count(&self) -> usize {
        self.served.load(Ordering::Relaxed)
    }

    fn shutdown(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        let port_spec = format!("tcp:{}", self.port);
        let _ = adb(&self.serial, &["reverse", "--remove", &port_spec]);
    }
}

impl Drop for ReverseServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[derive(Clone, Debug)]
struct AxNode {
    resource_id: String,
    text: String,
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn parse_uiautomator_nodes(xml: &str) -> Vec<AxNode> {
    let mut nodes = Vec::new();
    let mut cursor = xml;
    while let Some(pos) = cursor.find("<node ") {
        let rest = &cursor[pos + 6..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        cursor = &rest[end + 1..];

        let mut attrs: BTreeMap<String, String> = BTreeMap::new();
        let bytes = tag.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
                i += 1;
            }
            let key_start = i;
            while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'=' {
                break;
            }
            let key = &tag[key_start..i];
            i += 1;
            if i >= bytes.len() || bytes[i] != b'"' {
                break;
            }
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let val = decode_xml_entities(&tag[val_start..i]);
            if i < bytes.len() {
                i += 1;
            }
            attrs.insert(key.to_owned(), val);
        }

        nodes.push(AxNode {
            resource_id: attrs.remove("resource-id").unwrap_or_default(),
            text: attrs.remove("text").unwrap_or_default(),
        });
    }
    nodes
}

fn dump_tree(serial: &str) -> Vec<AxNode> {
    let (ok, out, err) = adb(serial, &["shell", "uiautomator", "dump", DUMP_PATH]);
    assert!(
        ok && (out.contains("UI hierchary dumped") || out.contains("dumped to")),
        "uiautomator dump failed on {serial}: stdout={out:?} stderr={err:?}"
    );
    let (ok, xml, err) = adb(serial, &["shell", "cat", DUMP_PATH]);
    assert!(ok, "cat {DUMP_PATH} failed: {err}");
    parse_uiautomator_nodes(&xml)
}

fn wait_for_tree(
    serial: &str,
    timeout: Duration,
    pred: impl Fn(&[AxNode]) -> bool,
) -> Result<Vec<AxNode>, Vec<AxNode>> {
    let deadline = Instant::now() + timeout;
    let mut last = Vec::new();
    while Instant::now() < deadline {
        let nodes = dump_tree(serial);
        if pred(&nodes) {
            return Ok(nodes);
        }
        last = nodes;
        thread::sleep(Duration::from_millis(200));
    }
    Err(last)
}

fn find_by_id<'a>(nodes: &'a [AxNode], id: &str) -> Option<&'a AxNode> {
    let full = format!("{PKG}:id/{id}");
    nodes.iter().find(|n| n.resource_id == full)
}

fn launch_app(serial: &str) {
    let (ok, out, err) = adb(
        serial,
        &[
            "shell",
            "am",
            "start",
            "-W",
            "-n",
            &format!("{PKG}/exact.android.ExactActivity"),
        ],
    );
    assert!(ok, "am start failed on {serial}: {out} {err}");
}

fn drive_durability_journey(serial: &str, apk: &Path, port: u16) -> Result<(), String> {
    let _ = adb(serial, &["shell", "am", "force-stop", PKG]);
    let (ok, out, err) = adb(serial, &["install", "-r", apk.to_str().unwrap()]);
    assert!(ok, "adb install failed on {serial}: {out} {err}");
    // Clear app cache/data so no prior exact-kept.bin leaks across runs.
    let (ok, out, err) = adb(serial, &["shell", "pm", "clear", PKG]);
    assert!(ok, "pm clear {PKG} failed: {out} {err}");

    // 1. Online launch: serve {"id":"n1","title":"Durable Note V1"} over adb reverse.
    let mut server = ReverseServer::start(serial, port);
    launch_app(serial);

    wait_for_tree(serial, Duration::from_secs(15), |nodes| {
        find_by_id(nodes, "store-hdr").is_some()
            && find_by_id(nodes, "store-note").is_some_and(|n| n.text == EXPECTED_NOTE)
    })
    .map_err(|last| format!("online launch did not load Durable Note V1: {last:#?}"))?;

    if server.served_count() == 0 {
        return Err("online launch did not fetch from local replay server".to_owned());
    }

    // Brief settle for async fsync+rename, then shut down the server and remove adb reverse
    // before killing the process so offline reopen cannot fetch from the network.
    thread::sleep(Duration::from_millis(400));
    server.shutdown();

    // 2. Hard process kill (`am force-stop`).
    let (ok, out, err) = adb(serial, &["shell", "am", "force-stop", PKG]);
    assert!(ok, "am force-stop failed: {out} {err}");

    // 3. Offline cold reopen: verify acknowledged kept record hydrated from exact-kept.bin.
    launch_app(serial);
    let reopened = wait_for_tree(serial, Duration::from_secs(15), |nodes| {
        find_by_id(nodes, "store-hdr").is_some() && find_by_id(nodes, "store-note").is_some()
    })
    .map_err(|last| format!("offline reopen did not mount UI: {last:#?}"))?;

    let note = find_by_id(&reopened, "store-note").expect("store-note");
    if note.text != EXPECTED_NOTE {
        return Err(format!(
            "cold reopen after process kill lost acknowledged kept state: observed {:?}",
            note.text
        ));
    }

    // Confirm the hydrated kept state stays intact even after the offline refresh attempt fails.
    thread::sleep(Duration::from_millis(400));
    let settled = dump_tree(serial);
    let settled_note = find_by_id(&settled, "store-note")
        .ok_or_else(|| "store-note disappeared after offline reopen settle".to_owned())?;
    if settled_note.text != EXPECTED_NOTE {
        return Err(format!(
            "cold reopen after process kill lost acknowledged kept state after offline settle: observed {:?}",
            settled_note.text
        ));
    }

    Ok(())
}

#[test]
#[ignore = "builds and drives unseeded and seeded Android hybrid APKs across process kill and offline reopen on an attached Android emulator"]
fn android_store_crash_cut_and_flush_durability_and_seeded_regression() {
    let root = repo_root();
    let serial = pick_available_device();

    // Reserve a free ephemeral host port for adb reverse.
    let probe_listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = probe_listener.local_addr().expect("local addr").port();
    drop(probe_listener);

    let stage = TempStage::new("exact-android-store-probe");
    let app_dir = stage.path().join("store-probe-app");
    fs::create_dir_all(&app_dir).expect("create probe app dir");
    fs::write(
        app_dir.join("app.json"),
        format!(
            "{{\n  \"app\": {{\n    \"id\": \"{PKG}\",\n    \"name\": \"Store Probe\"\n  }}\n}}\n"
        ),
    )
    .expect("write app.json");
    fs::write(app_dir.join("app.contract"), STORE_PROBE_APP).expect("write app.contract");

    // 1. Build the real unseeded ARM64 release APK outside the repository tree.
    let unseeded_apk = stage.path().join("store-probe-unseeded.apk");
    let origin_rewrite = format!("https://storeprobe.example=http://127.0.0.1:{port}");
    let build_out = Command::new(root.join("android/hybrid/build.sh"))
        .current_dir(&root)
        .arg(&app_dir)
        .args([
            "--out",
            unseeded_apk.to_str().unwrap(),
            "--profile",
            "release",
            "--allow-cleartext",
            "--origin",
            &origin_rewrite,
        ])
        .output()
        .expect("run android/hybrid/build.sh");
    assert!(
        build_out.status.success(),
        "android/hybrid/build.sh failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build_out.stdout),
        String::from_utf8_lossy(&build_out.stderr),
    );
    assert!(
        unseeded_apk.is_file(),
        "expected unseeded APK at {}",
        unseeded_apk.display()
    );

    let _installed = InstalledApk {
        serial: serial.clone(),
        pkg: PKG.to_owned(),
    };

    // 2. Drive the unseeded APK: online fetch -> fsync+rename -> force-stop -> offline reopen.
    drive_durability_journey(&serial, &unseeded_apk, port).expect(
        "unseeded Android APK must preserve kept state across process kill and offline reopen",
    );

    // 3. Repackage an out-of-band seeded APK whose temporary ExactKeptStore.kt copy omits the
    //    durable flush/write, reusing the exact native library and resources.
    let seeded_apk = stage.path().join("store-probe-seeded.apk");
    build_seeded_omitted_flush_apk(&root, stage.path(), &unseeded_apk, &seeded_apk);

    // 4. Drive the seeded APK and verify the offline-reopen check refuses the lost state.
    let seed_err = drive_durability_journey(&serial, &seeded_apk, port)
        .expect_err("seeded APK omitting durable flush must lose acknowledged state on reopen");
    assert!(
        seed_err.contains("cold reopen after process kill lost acknowledged kept state"),
        "unexpected seeded refusal diagnostic: {seed_err}"
    );
    eprintln!("seed refused: android-store-crash-cut-and-flush-durability :: {seed_err}");
    assert_eq!(SEED_NAME, "android-store-crash-cut-and-flush-durability");
}

fn latest_child_dir(parent: &Path, prefix: Option<&str>) -> PathBuf {
    let mut dirs: Vec<PathBuf> = fs::read_dir(parent)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", parent.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && prefix.is_none_or(|pfx| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with(pfx))
                })
        })
        .collect();
    dirs.sort_by(|a, b| {
        let an = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let bn = b.file_name().and_then(|n| n.to_str()).unwrap_or("");
        an.len().cmp(&bn.len()).then_with(|| an.cmp(bn))
    });
    dirs.pop()
        .unwrap_or_else(|| panic!("no matching subdirectory under {}", parent.display()))
}

fn find_android_sdk() -> PathBuf {
    if let Ok(home) = std::env::var("ANDROID_HOME") {
        let p = PathBuf::from(home);
        if p.is_dir() {
            return p;
        }
    }
    let home = std::env::var("HOME").expect("HOME env");
    let mac = PathBuf::from(&home).join("Library/Android/sdk");
    if mac.is_dir() {
        return mac;
    }
    PathBuf::from(&home).join("Android/Sdk")
}

fn find_kotlin_toolchain() -> (Option<PathBuf>, PathBuf, Option<String>) {
    let home = std::env::var("HOME").expect("HOME env");
    let studio_kotlinc = PathBuf::from(
        "/Applications/Android Studio.app/Contents/plugins/Kotlin/kotlinc/bin/kotlinc",
    );
    let local_kotlinc = PathBuf::from(&home).join(".local/kotlinc/bin/kotlinc");
    let kotlinc = std::env::var("KOTLINC")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| studio_kotlinc.is_file().then_some(studio_kotlinc))
        .or_else(|| local_kotlinc.is_file().then_some(local_kotlinc))
        .or_else(|| {
            Command::new("which")
                .arg("kotlinc")
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
                .filter(|p| p.is_file())
        });

    let studio_stdlib = PathBuf::from(
        "/Applications/Android Studio.app/Contents/plugins/Kotlin/kotlinc/lib/kotlin-stdlib.jar",
    );
    let mut stdlib = std::env::var("KOTLIN_STDLIB")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| studio_stdlib.is_file().then_some(studio_stdlib));

    if stdlib.is_none() {
        if let Some(ref k) = kotlinc {
            if let Some(kroot) = k.parent().and_then(Path::parent) {
                let candidate = kroot.join("lib/kotlin-stdlib.jar");
                if candidate.is_file() {
                    stdlib = Some(candidate);
                }
            }
        }
    }

    let gradle_cache = PathBuf::from(&home).join(".gradle/caches/modules-2/files-2.1");
    let mut compiler_cp: Option<String> = None;
    if stdlib.is_none() {
        stdlib = find_latest_jar(
            &gradle_cache.join("org.jetbrains.kotlin/kotlin-stdlib"),
            "kotlin-stdlib-",
        );
    }
    let stdlib_path = stdlib.expect("locate kotlin-stdlib.jar");
    if kotlinc.is_none() {
        let compiler_jar = find_latest_jar(
            &gradle_cache.join("org.jetbrains.kotlin/kotlin-compiler-embeddable"),
            "kotlin-compiler-embeddable-",
        )
        .expect("locate kotlinc or kotlin-compiler-embeddable jar");
        let mut parts = vec![
            compiler_jar.to_string_lossy().into_owned(),
            stdlib_path.to_string_lossy().into_owned(),
        ];
        for (sub, pfx) in [
            (
                "org.jetbrains.kotlinx/kotlinx-coroutines-core-jvm",
                "kotlinx-coroutines-core-jvm-",
            ),
            (
                "org.jetbrains.kotlin/kotlin-script-runtime",
                "kotlin-script-runtime-",
            ),
            ("org.jetbrains.kotlin/kotlin-reflect", "kotlin-reflect-"),
            ("org.jetbrains/annotations", "annotations-"),
        ] {
            if let Some(jar) = find_latest_jar(&gradle_cache.join(sub), pfx) {
                parts.push(jar.to_string_lossy().into_owned());
            }
        }
        compiler_cp = Some(parts.join(":"));
    }
    (kotlinc, stdlib_path, compiler_cp)
}

fn find_latest_jar(dir: &Path, prefix: &str) -> Option<PathBuf> {
    let mut found = Vec::new();
    collect_jars(dir, prefix, &mut found);
    found.sort();
    found.pop()
}

fn collect_jars(dir: &Path, prefix: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_jars(&p, prefix, out);
        } else if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if name.starts_with(prefix)
                && name.ends_with(".jar")
                && !name.ends_with("-sources.jar")
                && !name.ends_with("-javadoc.jar")
            {
                out.push(p);
            }
        }
    }
}

fn build_seeded_omitted_flush_apk(root: &Path, stage: &Path, unseeded_apk: &Path, out_apk: &Path) {
    let sdk = find_android_sdk();
    let build_tools = latest_child_dir(&sdk.join("build-tools"), None);
    let platform = latest_child_dir(&sdk.join("platforms"), Some("android-"));
    let android_jar = platform.join("android.jar");
    let (kotlinc, kotlin_stdlib, compiler_cp) = find_kotlin_toolchain();

    let seed_work = stage.join("seed-work");
    let seed_classes = seed_work.join("classes");
    let seed_dex = seed_work.join("dex");
    fs::create_dir_all(&seed_classes).expect("mkdir seed classes");
    fs::create_dir_all(&seed_dex).expect("mkdir seed dex");

    // Mutate only a temporary out-of-band copy of ExactKeptStore.kt to omit the durable flush.
    let java_dir = root.join("android/hybrid/app/src/main/java/exact/android");
    let orig_store =
        fs::read_to_string(java_dir.join("ExactKeptStore.kt")).expect("read ExactKeptStore.kt");
    let seeded_store = orig_store.replace(
        "writeAtomically(cacheDir, bytes, tmpName)",
        "// seeded: omit durable flush and rename",
    );
    assert_ne!(
        orig_store, seeded_store,
        "out-of-band seed must mutate ExactKeptStore.kt durable write"
    );
    let seeded_kt = seed_work.join("ExactKeptStore.kt");
    fs::write(&seeded_kt, seeded_store).expect("write seeded ExactKeptStore.kt");

    let mut kt_sources: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&java_dir).expect("read exact/android dir") {
        let p = entry.expect("dir entry").path();
        if p.extension().and_then(|e| e.to_str()) != Some("kt") {
            continue;
        }
        let base = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(base, "ExactKeptStore.kt" | "Tier2Shaper.kt") {
            continue;
        }
        kt_sources.push(p);
    }
    kt_sources.push(seeded_kt);

    let compile_cp = format!(
        "{}:{}:{}",
        android_jar.display(),
        kotlin_stdlib.display(),
        seed_classes.display()
    );
    let mut kcmd = if let Some(cp) = compiler_cp {
        let mut c = Command::new("java");
        c.args([
            "-cp",
            &cp,
            "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
            "-jvm-target",
            "17",
            "-no-stdlib",
            "-no-reflect",
            "-classpath",
            &compile_cp,
            "-d",
            seed_classes.to_str().unwrap(),
        ]);
        c
    } else {
        let mut c = Command::new(kotlinc.expect("kotlinc"));
        c.args([
            "-jvm-target",
            "17",
            "-no-reflect",
            "-classpath",
            &compile_cp,
            "-d",
            seed_classes.to_str().unwrap(),
        ]);
        c
    };
    for src in &kt_sources {
        kcmd.arg(src);
    }
    let kout = kcmd.output().expect("compile seeded Kotlin");
    assert!(
        kout.status.success(),
        "seeded Kotlin compile failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&kout.stdout),
        String::from_utf8_lossy(&kout.stderr)
    );

    let classes_jar = seed_work.join("seeded-classes.jar");
    let zjar = Command::new("zip")
        .current_dir(&seed_classes)
        .args(["-q", "-r", classes_jar.to_str().unwrap(), "."])
        .output()
        .expect("zip seeded classes");
    assert!(zjar.status.success(), "zip seeded classes failed");

    let d8_out = Command::new(build_tools.join("d8"))
        .args([
            "--release",
            "--min-api",
            "29",
            "--lib",
            android_jar.to_str().unwrap(),
            "--output",
            seed_dex.to_str().unwrap(),
            classes_jar.to_str().unwrap(),
            kotlin_stdlib.to_str().unwrap(),
        ])
        .output()
        .expect("run d8 on seeded classes");
    assert!(
        d8_out.status.success(),
        "d8 failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&d8_out.stdout),
        String::from_utf8_lossy(&d8_out.stderr)
    );

    let unsigned = seed_work.join("unsigned.apk");
    fs::copy(unseeded_apk, &unsigned).expect("copy unseeded APK");
    let _ = Command::new("zip")
        .args(["-q", "-d", unsigned.to_str().unwrap(), "classes*.dex"])
        .output();
    let dex_files: Vec<String> = fs::read_dir(&seed_dex)
        .expect("read seed dex dir")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (name.starts_with("classes") && name.ends_with(".dex")).then_some(name)
        })
        .collect();
    assert!(!dex_files.is_empty(), "d8 produced no classes*.dex");
    let mut zadd = Command::new("zip");
    zadd.current_dir(&seed_dex)
        .args(["-q", "-0", "-u", unsigned.to_str().unwrap()]);
    for d in &dex_files {
        zadd.arg(d);
    }
    let zadd_out = zadd.output().expect("update APK with seeded dex");
    assert!(zadd_out.status.success(), "zip -u seeded dex failed");

    let aligned = seed_work.join("aligned.apk");
    let align_out = Command::new(build_tools.join("zipalign"))
        .args([
            "-f",
            "-P",
            "16",
            "4",
            unsigned.to_str().unwrap(),
            aligned.to_str().unwrap(),
        ])
        .output()
        .expect("zipalign seeded APK");
    assert!(align_out.status.success(), "zipalign seeded APK failed");

    let keystore = root.join("target/android/debug.keystore");
    let sign_out = Command::new(build_tools.join("apksigner"))
        .args([
            "sign",
            "--v1-signing-enabled",
            "false",
            "--ks",
            keystore.to_str().unwrap(),
            "--ks-pass",
            "pass:android",
            "--ks-key-alias",
            "exact",
            "--key-pass",
            "pass:android",
            "--out",
            out_apk.to_str().unwrap(),
            aligned.to_str().unwrap(),
        ])
        .output()
        .expect("apksigner seeded APK");
    assert!(
        sign_out.status.success(),
        "apksigner seeded APK failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&sign_out.stdout),
        String::from_utf8_lossy(&sign_out.stderr)
    );
}
