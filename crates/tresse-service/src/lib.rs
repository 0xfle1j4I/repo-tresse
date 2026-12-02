//! Orchestration du backend de Tresse.
//!
//! [`ServiceHandle`] est l'API asynchrone utilisée par l'interface (commandes Tauri) et par la ligne
//! de commande. Derrière elle tourne un acteur (ADR-0005) : aujourd'hui la simulation
//! ([`simulation`], tâche T3.8), demain la file d'attente réelle (phase 3), avec la même API.
//!
//! Invariants : l'acteur possède seul son état ; canaux bornés ; une requête dont le demandeur a
//! disparu est abandonnée sans erreur ; aucune panique sur une donnée venue de l'interface.

pub mod browser;
pub mod clipboard;
mod contract;
pub mod direct;
mod handle;
pub mod queue;
mod rng;
pub mod rules;
pub mod simulation;

pub use handle::{BrowserNote, CaptureRequest, ServiceHandle, Subscription};

/// Filtre des journaux par défaut (6.8) : Tresse au niveau `info`, ses dépendances aux
/// avertissements seulement (elles écrivent parfois des adresses complètes en débogage) ;
/// `RUST_LOG` le remplace pour le développement.
pub const LOG_FILTER: &str = "warn,tresse_service=info,tresse_engine=info,tresse_media=info,\
                              tresse_store=info,tresse_ipc=info,tresse_desktop=info";
