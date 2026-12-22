//! Android entry point: boots the emulator with the bundled Fish Hunter IPA.

use appemulon_macho::MachOImage;
use appemulon_runtime::{Bundle, Machine};
use std::io::Read;
use std::path::{Path, PathBuf};
use winit::platform::android::activity::AndroidApp;

const IPA_ASSET: &str = "fish-patched.ipa";

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // The activity can be recreated inside a live process; winit only ever
    // allows one event loop per process, so a second boot has to restart the
    // process instead of panicking.
    static BOOTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if BOOTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        std::process::exit(0);
    }
    appemulon_host::set_android_app(app.clone());
    let data = app.internal_data_path().unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&data);
    std::env::set_var("HOME", &data);
    std::env::set_var("XDG_DATA_HOME", data.join("share"));
    std::env::set_var("TMPDIR", data.join("tmp"));
    let _ = std::fs::create_dir_all(data.join("share"));
    let _ = std::fs::create_dir_all(data.join("tmp"));

    let ipa = match ensure_ipa(&app, &data) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("appemulon: {e}");
            return;
        }
    };
    let work = data.join("work");
    let _ = std::fs::create_dir_all(&work);
    eprintln!("appemulon: booting {} in {}", ipa.display(), work.display());
    if let Err(e) = run(&ipa, &work) {
        eprintln!("appemulon: {e}");
    }
}

/// Copies the IPA out of the APK once; the emulator wants a plain file path.
fn ensure_ipa(app: &AndroidApp, data: &Path) -> Result<PathBuf, String> {
    let out = data.join(IPA_ASSET);
    let mut asset = app.asset_manager().open(c"fish-patched.ipa").ok_or_else(|| format!("the APK is missing {IPA_ASSET}"))?;
    let len = asset.length();
    if std::fs::metadata(&out).map(|m| m.len() == len as u64).unwrap_or(false) {
        return Ok(out);
    }
    let mut bytes = Vec::with_capacity(len as usize);
    asset.read_to_end(&mut bytes).map_err(|e| format!("reading {IPA_ASSET}: {e}"))?;
    std::fs::write(&out, &bytes).map_err(|e| format!("writing {}: {e}", out.display()))?;
    Ok(out)
}

/// Unzips the IPA next to the work dir and returns the .app inside Payload/.
fn locate_app(ipa: &Path, work: &Path) -> Result<PathBuf, String> {
    let stem = ipa.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into());
    let dest = work.join(&stem);
    if !dest.join("Payload").is_dir() {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(ipa).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        archive.extract(&dest).map_err(|e| e.to_string())?;
    }
    let payload = dest.join("Payload");
    let entries = std::fs::read_dir(&payload).map_err(|e| format!("{}: {e}", payload.display()))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("app") {
            return Ok(p);
        }
    }
    Err(format!("no .app in {}", payload.display()))
}

fn load(ipa: &Path, work: &Path) -> Result<(Bundle, MachOImage), String> {
    let app = locate_app(ipa, work)?;
    let bundle = Bundle::from_app_dir(&app, &work.join("sandbox")).map_err(|e| e.to_string())?;
    let image = MachOImage::load_file(&bundle.executable).map_err(|e| e.to_string())?;
    Ok((bundle, image))
}

fn run(ipa: &Path, work: &Path) -> Result<(), String> {
    appemulon_runtime::set_render_scale(1);
    let (bundle, image) = load(ipa, work)?;
    let mut machine = Machine::new(bundle, image).map_err(|e| e.to_string())?;
    machine.open_window();
    machine.set_turbo(false);
    machine.options.network = false;
    machine.options.skip_unimplemented = true;
    machine.options.language = "en".to_string();
    machine.options.clock = Some(machine.now_seconds());
    let data = work.parent().unwrap_or(work).to_path_buf();
    machine.options.states_dir = Some(data.join("states"));
    machine.options.photos_dir = Some(data.join("photos"));
    let _ = std::fs::create_dir_all(data.join("photos"));
    // The autosave is written when the app is suspended, but restoring it in a
    // fresh process currently crashes while rebuilding the guest's GL state, so
    // it is kept for a future load instead of being applied here.
    let autosave = data.join("states").join("slot0.state");
    let age = std::fs::metadata(&autosave).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs());
    eprintln!("[autosave] {} age={age:?}s", autosave.display());
    machine.run()
}
