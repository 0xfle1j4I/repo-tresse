//! Démarrage avec le système (T7.4) : entrée de démarrage automatique de la session, créée ou
//! retirée selon le réglage (désactivé par défaut). Tresse démarre alors dans la zone de
//! notification (argument [`ARGUMENT`]).
//!
//! Linux : fichier `autostart/tresse.desktop` du dossier de configuration (spécification XDG de
//! démarrage automatique, suivie par GNOME, KDE, Xfce, Cinnamon...) ; `TryExec` le fait ignorer si
//! le programme a disparu (paquet retiré). Windows : valeur `Tresse` de
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` ; son nom est celui du produit
//! (`productName`), que le désinstallateur NSIS de Tauri retire de lui-même (hors mise à jour).

use std::io;
use std::path::Path;

/// Argument donné au programme lancé par la session : démarrer sans fenêtre.
pub const ARGUMENT: &str = "--demarrage";

/// Nom du fichier de démarrage automatique (Linux).
#[cfg(not(windows))]
const FILE_NAME: &str = "tresse.desktop";

/// Crée (`enabled`) ou retire l'entrée qui lance `program` à l'ouverture de session.
#[cfg(not(windows))]
pub fn apply(enabled: bool, program: &Path) -> io::Result<()> {
    let config = crate::browsers::config_home()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "dossier de configuration"))?;
    apply_in(&config, enabled, program)
}

/// Comme [`apply`], dans un dossier de configuration donné (tests).
#[cfg(not(windows))]
pub fn apply_in(config_home: &Path, enabled: bool, program: &Path) -> io::Result<()> {
    let target = config_home.join("autostart").join(FILE_NAME);
    if !enabled {
        return match std::fs::remove_file(&target) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    crate::browsers::write_atomically(&target, &desktop_entry(program)?)
}

/// Entrée de bureau (spécification Desktop Entry 1.5). Le chemin doit être absolu, sans caractère
/// de contrôle, ni `%`, ni `\` : `GLib` vérifie la présence du programme avant de traiter les codes de
/// champ (`100%%` y désigne un autre dossier) et le générateur de systemd déséchappe encore chaque
/// argument à la manière du C (un `\` y forme une séquence invalide) ; aucune écriture ne convient
/// aux deux, l'entrée n'est donc pas écrite (constaté avec `GLib` 2.80 et systemd 255, 2026-12-01).
/// `"`, `` ` `` et `$` sont échappés dans l'ordre inverse de la lecture : règle des arguments entre
/// guillemets (`\"`), puis règle des chaînes, qui double la barre oblique inverse (`\\"`).
#[cfg(not(windows))]
fn desktop_entry(program: &Path) -> io::Result<String> {
    let path = program
        .to_str()
        .filter(|path| {
            program.is_absolute()
                && !path
                    .chars()
                    .any(|c| c.is_control() || c == '%' || c == '\\')
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "chemin du programme"))?;
    let mut exec = String::with_capacity(path.len() + 2);
    exec.push('"');
    for c in path.chars() {
        if matches!(c, '"' | '`' | '$') {
            exec.push_str("\\\\");
        }
        exec.push(c);
    }
    exec.push('"');
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Tresse\nComment=Gestionnaire de téléchargements \
         (démarrage avec la session)\nTryExec={path}\nExec={exec} {ARGUMENT}\n\
         Icon=tresse-desktop\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    ))
}

/// Crée (`enabled`) ou retire la valeur de démarrage automatique (Windows).
#[cfg(windows)]
pub fn apply(enabled: bool, program: &Path) -> io::Result<()> {
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Tresse";
    let key = windows_registry::CURRENT_USER
        .create(RUN)
        .map_err(io::Error::other)?;
    if !enabled {
        // Valeur absente : rien à retirer.
        let _ = key.remove_value(VALUE);
        return Ok(());
    }
    let path = program
        .to_str()
        .filter(|path| !path.contains('"'))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "chemin du programme"))?;
    key.set_string(VALUE, format!("\"{path}\" {ARGUMENT}"))
        .map_err(io::Error::other)
}

#[cfg(test)]
#[cfg(not(windows))]
mod tests {
    use std::path::Path;

    use super::{ARGUMENT, apply_in};

    /// Valeur d'une clé de l'entrée écrite.
    fn value<'a>(content: &'a str, key: &str) -> &'a str {
        content
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .unwrap()
    }

    /// Échappements de chaîne de la spécification (`\s`, `\n`, `\t`, `\r`, `\\`) ; tout autre
    /// échappement est invalide (`GLib` le signale).
    fn unescape_string(value: &str) -> String {
        let mut out = String::new();
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            out.push(match chars.next() {
                Some('s') => ' ',
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some('\\') => '\\',
                other => panic!("échappement invalide : {other:?}"),
            });
        }
        out
    }

    /// Lecture de `Exec` selon la spécification, indépendante de l'écriture : chaîne, codes de
    /// champ (`%%`), puis arguments (guillemets, `\` qui protège le caractère suivant).
    fn read_exec(value: &str) -> Vec<String> {
        let line = unescape_string(value).replace("%%", "%");
        let (mut args, mut current, mut quoted) = (Vec::new(), String::new(), false);
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => quoted = !quoted,
                '\\' if quoted => current.push(chars.next().unwrap()),
                ' ' if !quoted => args.push(std::mem::take(&mut current)),
                _ => current.push(c),
            }
        }
        args.push(current);
        args
    }

    #[test]
    fn the_session_entry_is_written_then_removed() {
        let config = tempfile::tempdir().unwrap();
        let entry = config.path().join("autostart/tresse.desktop");
        let program = Path::new("/usr/bin/tresse-desktop");

        apply_in(config.path(), true, program).unwrap();
        let content = std::fs::read_to_string(&entry).unwrap();
        assert!(content.starts_with("[Desktop Entry]\nType=Application\n"));
        assert_eq!(
            value(&content, "Exec"),
            format!("\"/usr/bin/tresse-desktop\" {ARGUMENT}")
        );
        assert_eq!(value(&content, "TryExec"), "/usr/bin/tresse-desktop");

        apply_in(config.path(), false, program).unwrap();
        assert!(!entry.exists());
        // Déjà retirée : pas une erreur.
        apply_in(config.path(), false, program).unwrap();
    }

    #[test]
    fn any_program_path_reads_back_identically() {
        let config = tempfile::tempdir().unwrap();
        let entry = config.path().join("autostart/tresse.desktop");
        // Le deuxième chemin a été relu à l'identique par `gio launch` (`GLib` 2.80) et par le
        // générateur de systemd 255 dans la VM de recette (2026-12-01).
        for path in [
            "/opt/Mes Applis/tresse",
            r#"/opt/Mes $Applis/tresse "bureau" `x`"#,
            "/home/élise/Applications/tresse-desktop",
        ] {
            apply_in(config.path(), true, Path::new(path)).unwrap();
            let content = std::fs::read_to_string(&entry).unwrap();
            assert_eq!(
                read_exec(value(&content, "Exec")),
                [path, ARGUMENT],
                "{content}"
            );
            assert_eq!(unescape_string(value(&content, "TryExec")), path);
        }
    }

    #[test]
    fn unusable_program_paths_are_refused() {
        let config = tempfile::tempdir().unwrap();
        for path in [
            "/opt/tresse\nX-Malin=1",
            "tresse-desktop",
            "./tresse",
            "/opt/100%/tresse",
            r"/opt/a\b/tresse",
        ] {
            assert!(
                apply_in(config.path(), true, Path::new(path)).is_err(),
                "{path:?}"
            );
        }
        assert!(!config.path().join("autostart/tresse.desktop").exists());
    }
}
