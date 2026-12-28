//! Spielstart über den offiziellen Minecraft Launcher: Er übernimmt Anmeldung und Java.
use crate::{modrinth::Modrinth, mods};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command, time::Duration};

const META: &str = "https://meta.fabricmc.net/v2/versions/loader";

pub fn play(api: &Modrinth, mc: &str) -> Result<String> {
    let data = dirs::data_dir().context("kein Datenordner")?;
    let minecraft = data.join(".minecraft");
    let profiles: Vec<_> = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"]
        .iter()
        .map(|file| minecraft.join(file))
        .filter(|path| path.is_file())
        .collect();
    ensure!(!profiles.is_empty(), "Bitte den offiziellen Minecraft Launcher installieren und einmal starten");

    let note = mods::sync_core(api, mc)?;
    let game = data.join("Vexil").join("instances").join(mc);

    // Fabric-Version unter eigenem Namen anlegen.
    let http = reqwest::blocking::Client::builder()
        .user_agent("vexil-launcher")
        .timeout(Duration::from_secs(60))
        .build()?;
    let get = |url: String| -> Result<Value> { Ok(http.get(url).send()?.error_for_status()?.json()?) };
    let list = get(format!("{META}/{mc}"))?;
    let loaders = list.as_array().context("Fabric-Liste ungültig")?;
    let loader = loaders.iter().find(|l| l["loader"]["stable"] == true).or(loaders.first())
        .and_then(|l| l["loader"]["version"].as_str())
        .context("Fabric gibt es für diese Version nicht")?;
    let mut version = get(format!("{META}/{mc}/{loader}/profile/json"))?;
    ensure!(version.is_object(), "Fabric-Profil ungültig");
    let id = format!("vexil-{mc}");
    version["id"] = json!(id);
    // Core-Mods liegen getrennt und werden über dieses Argument mitgeladen.
    let core = format!("-Dfabric.addMods={}", game.join("core-mods").display());
    version["arguments"]["jvm"].as_array_mut()
        .map(|args| args.push(json!(core)))
        .unwrap_or_else(|| version["arguments"]["jvm"] = json!([core]));
    let dir = minecraft.join("versions").join(&id);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(format!("{id}.json")), serde_json::to_vec_pretty(&version)?)?;

    for path in profiles {
        let mut file: Value = serde_json::from_slice(&fs::read(&path)?)?;
        ensure!(file.is_object(), "Profildatei des Minecraft Launchers ist beschädigt");
        fs::copy(&path, path.with_extension("json.vexil-backup"))?;
        file["profiles"][id.as_str()] = json!({
            "name": format!("Vexil {mc}"),
            "type": "custom",
            "icon": "Grass",
            "lastVersionId": id,
            "gameDir": game,
        });
        fs::write(&path, serde_json::to_vec_pretty(&file)?)?;
    }
    open_launcher()?;
    Ok(format!("{note}. Wähle im Minecraft Launcher das Profil „Vexil {mc}“ und klick auf Spielen."))
}

fn open_launcher() -> Result<()> {
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(dir) = std::env::var_os(var) {
            let exe = Path::new(&dir).join("Minecraft Launcher").join("MinecraftLauncher.exe");
            if exe.is_file() {
                Command::new(exe).spawn()?;
                return Ok(());
            }
        }
    }
    // Version aus dem Microsoft Store.
    Command::new("explorer.exe")
        .arg(r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft")
        .spawn()?;
    Ok(())
}
