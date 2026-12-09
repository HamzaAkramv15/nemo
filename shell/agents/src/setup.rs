// Что ставит `neri-agents install`: файлы, вшитые в бинарь, и вопросы к человеку (neri_px::install).

use neri_px::install::{Asset, Choice, Spec};

pub const SPEC: Spec = Spec {
    name: "neri-agents",
    version: env!("CARGO_PKG_VERSION"),
    about: ["окна паролей, показ экрана, автоподключение", "password windows, screen sharing, automount", "senhas, compartilhar a tela, montagem automática"], // i18n-ok
    deps: "polkit; optional: udisks2, gvfs, niri (screen sharing)",
    assets: &[],
    choices: &[Choice {
        ask: ["Зарегистрировать выбор экрана для показа (портал)?", "Register the screen-share picker (portal)?", "Registrar o seletor de compartilhamento de tela (portal)?"], // i18n-ok
        assets: &[
            Asset { path: "xdg-desktop-portal/portals/neri-agents.portal", body: include_str!("../config/neri-agents.portal") },
            Asset { path: "dbus-1/services/org.freedesktop.impl.portal.desktop.neriagents.service", body: include_str!("../config/org.freedesktop.impl.portal.desktop.neriagents.service") },
        ],
        default_app: false,
        note: None,
    }],
};
