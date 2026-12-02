//! Moteur de téléchargement HTTP multi-connexions.
//!
//! Rôle (phase 2) : sonde du serveur, plan des segments, connexions HTTP/1.1 parallèles avec
//! reprise et découpage dynamique, écrivain disque (écritures positionnelles, `sync_data` avant
//! toute validation de progression), limiteur de débit global, finalisation sans écrasement.
//!
//! Invariants : la progression publiée ne dépasse jamais les données synchronisées sur le disque ;
//! `Cookie` et `Authorization` ne quittent jamais l'origine exacte (schéma, hôte, port).
//!
//! Références : ADR-0004 (pile HTTP), ADR-0005 (concurrence), `docs/03-methodologie.md` 3.7.

mod client;
mod download;
mod error;
mod finish;
mod limiter;
mod probe;
mod writer;

pub use client::{
    ClientConfig, DEFAULT_USER_AGENT, Fetched, Http, MAX_REDIRECTS, ProxyChoice, RequestContext,
    Secret, same_origin,
};
pub use download::{Engine, EngineOptions, Finished, Job, Resume, Update};
pub use error::EngineError;
pub use finish::{
    DISK_MARGIN, ORIGIN_ATTRIBUTE, OriginNote, Placed, REFERRER_ATTRIBUTE, finalize,
    mark_of_the_web, partial_path, reserve_name, same_volume,
};
pub use limiter::Limiter;
pub use probe::RemoteFile;
pub use writer::{SyncPolicy, write_all_at};
