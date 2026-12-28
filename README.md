# Vexil

    launcher/          Rust-Launcher (egui)
    client-mod/        In-Game-Client (geplant)
    cosmetics-server/  Backend (geplant)
    installer/         Windows-Installer (Inno Setup)
    docs/              GitHub-Pages-Webseite
    .github/workflows/ Windows-Build

Start: `cargo run -p vexil-launcher`
Release: `git tag v0.1.0 && git push origin v0.1.0`
Webseite: Settings → Pages → Branch `main`, Ordner `/docs`.
Vorher `INVITE` in docs/index.html ersetzen.

Offen: Microsoft-Login, Spielstart (Fabric, `-Dfabric.addMods`), Tray-Modus.

## Lizenz
Code: GPL-3.0. The name "Vexil", the logo and cosmetic artwork are not covered by this license. All rights reserved. Forks must use a different name and logo.
