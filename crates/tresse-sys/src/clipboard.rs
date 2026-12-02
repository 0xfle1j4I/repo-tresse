//! Presse-papiers (UI-07) : signale chaque nouveau texte copié, sans jamais le journaliser ni le
//! garder (le service le filtre puis l'oublie).
//!
//! Linux : sélection `CLIPBOARD` de X11, donc aussi des sessions Wayland par `XWayland` (Hyprland,
//! GNOME, KDE). Les changements de propriétaire arrivent par l'extension `XFixes` : aucune lecture
//! périodique, et aucune lecture du tout quand la surveillance est désactivée. Le texte est demandé
//! en UTF-8 et borné ; un transfert incrémental (INCR, très gros texte) est ignoré.
//!
//! Windows : le numéro de séquence du presse-papiers (`GetClipboardSequenceNumber`) est relu toutes
//! les 500 ms, sans lire le contenu ; le texte n'est lu (UTF-16, taille vérifiée avant) que lorsque
//! ce numéro change et que la surveillance est activée (ADR-0016).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Taille maximale d'un texte copié transmis, en octets.
pub const MAX_TEXT_BYTES: usize = 64 * 1024;

/// Surveillance du presse-papiers, active tant qu'elle existe.
#[derive(Debug)]
pub struct Watcher {
    enabled: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    running: bool,
}

impl Watcher {
    /// Lance la surveillance ; `on_text` reçoit chaque nouveau texte copié, depuis un fil dédié,
    /// tant qu'elle est activée. Sans session graphique accessible, rien n'est surveillé.
    pub fn start(enabled: bool, on_text: impl FnMut(String) + Send + 'static) -> Self {
        let enabled = Arc::new(AtomicBool::new(enabled));
        let stop = Arc::new(AtomicBool::new(false));
        let running = platform::spawn(Arc::clone(&enabled), Arc::clone(&stop), Box::new(on_text));
        Self {
            enabled,
            stop,
            running,
        }
    }

    /// Active ou suspend la surveillance ; suspendue, le presse-papiers n'est plus lu du tout.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    /// La surveillance tourne (système pris en charge, session graphique joignable).
    pub fn is_running(&self) -> bool {
        self.running && !self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // Le fil s'arrête de lui-même au plus tard une pause après (100 ms, 500 ms sous Windows).
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(any(target_os = "linux", windows, test))]
/// Un même texte n'est pas signalé deux fois de suite (un gestionnaire de presse-papiers reprend
/// souvent la sélection juste après une copie). Seule une empreinte est gardée, jamais le texte.
#[derive(Debug, Default)]
struct Dedup {
    last: Option<u64>,
}

#[cfg(any(target_os = "linux", windows, test))]
impl Dedup {
    fn is_new(&mut self, text: &str) -> bool {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        let fingerprint = hasher.finish();
        if self.last == Some(fingerprint) {
            return false;
        }
        self.last = Some(fingerprint);
        true
    }
}

#[cfg(any(target_os = "linux", test))]
/// Texte reçu : UTF-8 valide, non vide, entier (pas de reste à lire), et pas un transfert
/// incrémental.
fn decode(incremental: bool, bytes_after: u32, value: Vec<u8>) -> Option<String> {
    if incremental || bytes_after > 0 || value.is_empty() || value.len() > MAX_TEXT_BYTES {
        return None;
    }
    String::from_utf8(value).ok()
}

#[cfg(target_os = "linux")]
mod platform {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
    use x11rb::protocol::xproto::{
        AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, WindowClass,
    };

    use super::{Dedup, MAX_TEXT_BYTES, decode};

    /// Attente entre deux regards sur la file d'événements (aucune requête au serveur).
    const PAUSE: Duration = Duration::from_millis(100);

    pub(super) fn spawn(
        enabled: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
        mut on_text: Box<dyn FnMut(String) + Send>,
    ) -> bool {
        std::thread::Builder::new()
            .name("presse-papiers".to_owned())
            .spawn(move || {
                // Connexion perdue ou session sans X : la surveillance s'arrête, sans bruit.
                let _ = run(&enabled, &stop, &mut *on_text);
            })
            .is_ok()
    }

    fn run(
        enabled: &AtomicBool,
        stop: &AtomicBool,
        on_text: &mut dyn FnMut(String),
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn
            .setup()
            .roots
            .get(screen)
            .ok_or("écran X11 introuvable")?;
        let window = conn.generate_id()?;
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root.root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?;
        let atom = |name: &[u8]| -> Result<u32, Box<dyn std::error::Error>> {
            Ok(conn.intern_atom(false, name)?.reply()?.atom)
        };
        let clipboard = atom(b"CLIPBOARD")?;
        let utf8 = atom(b"UTF8_STRING")?;
        let incr = atom(b"INCR")?;
        let property = atom(b"TRESSE_PRESSE_PAPIERS")?;
        conn.xfixes_query_version(5, 0)?.reply()?;
        conn.xfixes_select_selection_input(
            window,
            clipboard,
            SelectionEventMask::SET_SELECTION_OWNER,
        )?;
        conn.flush()?;

        let longs = u32::try_from(MAX_TEXT_BYTES / 4).unwrap_or(u32::MAX);
        let mut dedup = Dedup::default();
        while !stop.load(Ordering::Relaxed) {
            let Some(event) = conn.poll_for_event()? else {
                std::thread::sleep(PAUSE);
                continue;
            };
            match event {
                // Nouveau propriétaire : demander le texte, seulement si la surveillance est active.
                Event::XfixesSelectionNotify(notify)
                    if notify.selection == clipboard
                        && notify.owner != x11rb::NONE
                        && enabled.load(Ordering::Relaxed) =>
                {
                    conn.convert_selection(window, clipboard, utf8, property, notify.timestamp)?;
                    conn.flush()?;
                }
                Event::SelectionNotify(answer)
                    if answer.requestor == window && answer.property != x11rb::NONE =>
                {
                    let reply = conn
                        .get_property(true, window, property, AtomEnum::ANY, 0, longs)?
                        .reply()?;
                    let incremental = reply.type_ == incr;
                    if let Some(text) = decode(incremental, reply.bytes_after, reply.value)
                        && enabled.load(Ordering::Relaxed)
                        && dedup.is_new(&text)
                    {
                        on_text(text);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
mod platform {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use clipboard_win::{Clipboard, formats, raw};

    use super::{Dedup, MAX_TEXT_BYTES};

    /// Intervalle de relecture du numéro de séquence (le contenu n'est jamais relu à ce rythme).
    const PAUSE: Duration = Duration::from_millis(500);

    pub(super) fn spawn(
        enabled: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
        mut on_text: Box<dyn FnMut(String) + Send>,
    ) -> bool {
        std::thread::Builder::new()
            .name("tresse-presse-papiers".to_owned())
            .spawn(move || run(&enabled, &stop, &mut *on_text))
            .is_ok()
    }

    fn run(enabled: &AtomicBool, stop: &AtomicBool, on_text: &mut dyn FnMut(String)) {
        // Ce qui était copié avant le lancement n'est pas proposé.
        let mut seen = raw::seq_num();
        let mut dedup = Dedup::default();
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(PAUSE);
            let current = raw::seq_num();
            if current == seen {
                continue;
            }
            seen = current;
            // Suspendue : le changement est noté, le contenu n'est pas lu.
            if !enabled.load(Ordering::Relaxed) {
                continue;
            }
            if let Some(text) = read_text()
                && dedup.is_new(&text)
            {
                on_text(text);
            }
        }
    }

    /// Texte du presse-papiers, s'il y en a un et qu'il reste sous la borne (vérifiée avant de le
    /// lire, sur sa taille en UTF-16).
    fn read_text() -> Option<String> {
        let _open = Clipboard::new_attempts(10).ok()?;
        let size = raw::size(formats::CF_UNICODETEXT)?.get();
        if size > 2 * MAX_TEXT_BYTES + 2 {
            return None;
        }
        let text: String = clipboard_win::get(formats::Unicode).ok()?;
        (text.len() <= MAX_TEXT_BYTES).then_some(text)
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    /// Pas encore pris en charge sur ce système.
    pub(super) fn spawn(
        _enabled: Arc<AtomicBool>,
        _stop: Arc<AtomicBool>,
        _on_text: Box<dyn FnMut(String) + Send>,
    ) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{Dedup, MAX_TEXT_BYTES, decode};

    #[test]
    fn a_copied_text_is_signalled_once_in_a_row() {
        let mut dedup = Dedup::default();
        assert!(dedup.is_new("https://exemple.org/a.zip"));
        assert!(!dedup.is_new("https://exemple.org/a.zip"));
        assert!(dedup.is_new("https://exemple.org/b.zip"));
        assert!(dedup.is_new("https://exemple.org/a.zip"));
    }

    #[test]
    fn only_complete_utf8_texts_are_kept() {
        assert_eq!(decode(false, 0, b"lien".to_vec()).as_deref(), Some("lien"));
        assert_eq!(
            decode(true, 0, b"lien".to_vec()),
            None,
            "transfert incrémental"
        );
        assert_eq!(decode(false, 12, b"lien".to_vec()), None, "texte coupé");
        assert_eq!(decode(false, 0, Vec::new()), None);
        assert_eq!(decode(false, 0, vec![0xff, 0xfe]), None, "pas de l'UTF-8");
        assert_eq!(decode(false, 0, vec![b'a'; MAX_TEXT_BYTES + 1]), None);
    }
}
