//! Intégration avec le système d'exploitation.
//!
//! Rôle (phases 2, 4 et 7) : emplacements des données, enregistrement de l'hôte de messagerie native
//! (registre Windows, manifestes Linux), Mark-of-the-Web, espace disque disponible.
//!
//! Seule crate où du code `unsafe` pourra un jour être autorisé, après une ADR acceptée par le
//! propriétaire du projet ; aujourd'hui `unsafe_code = "forbid"` s'applique comme partout.

pub mod autostart;
pub mod browsers;
pub mod clipboard;
pub mod installed;
