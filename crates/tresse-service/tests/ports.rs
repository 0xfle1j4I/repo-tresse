//! NEW-19 (Linux) : le service et son canal local n'ouvrent aucun port réseau entrant. Le canal du
//! navigateur est une socket Unix (un tube nommé sous Windows), jamais un port TCP ou UDP.
//!
//! Seul test de ce binaire : les sockets du processus sont donc toutes celles du service (le faux
//! serveur HTTP des autres tests, qui écoute, n'est pas lancé ici).

#[cfg(test)]
#[cfg(target_os = "linux")]
mod ports {
    use std::collections::HashSet;
    use std::time::Duration;

    use tresse_ipc::{Endpoint, Secret};
    use tresse_service::browser::serve_on;
    use tresse_service::queue::{Config, start};

    /// Sockets réseau de ce processus ouvertes aux entrées : TCP en écoute, UDP liées.
    fn inbound_sockets() -> Vec<String> {
        let inodes: HashSet<String> = std::fs::read_dir("/proc/self/fd")
            .unwrap()
            .filter_map(Result::ok)
            .filter_map(|fd| std::fs::read_link(fd.path()).ok())
            .filter_map(|target| {
                let target = target.to_str()?;
                let inode = target.strip_prefix("socket:[")?.strip_suffix(']')?;
                Some(inode.to_owned())
            })
            .collect();
        let mut found = Vec::new();
        for table in ["tcp", "tcp6", "udp", "udp6"] {
            let text = std::fs::read_to_string(format!("/proc/self/net/{table}")).unwrap();
            for line in text.lines().skip(1) {
                let fields: Vec<&str> = line.split_whitespace().collect();
                let (Some(local), Some(state), Some(inode)) =
                    (fields.get(1), fields.get(3), fields.get(9))
                else {
                    continue;
                };
                // TCP : 0A = LISTEN ; UDP : toute socket liée reçoit.
                let open = !table.starts_with("tcp") || *state == "0A";
                if open && inodes.contains(*inode) {
                    found.push(format!("{table} {local}"));
                }
            }
        }
        found
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn new_19_no_inbound_network_port_is_opened() {
        // Témoin : une écoute TCP est bien vue (le test n'est pas vide de sens).
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        assert_eq!(inbound_sockets().len(), 1, "témoin non détecté");
        drop(probe);
        assert_eq!(inbound_sockets(), Vec::<String>::new());

        let dir = tempfile::tempdir().unwrap();
        let (service, actor, _) = start(&Config {
            database: dir.path().join("tresse.db"),
            user_downloads: dir.path().join("Telechargements"),
            tools: Some(dir.path().join("outils")),
            idm_rea: None,
            temp: None,
        })
        .unwrap();
        let actor = tokio::spawn(actor);
        let endpoint = Endpoint::socket_at(dir.path().join("canal").join("canal.sock"));
        let server = tokio::spawn(
            serve_on(&endpoint, Secret::from_bytes([3; 32]), service.clone()).unwrap(),
        );
        // Service servi : réglages lus, canal en place.
        service.settings().await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(endpoint.socket().exists(), "canal local absent");

        assert_eq!(inbound_sockets(), Vec::<String>::new());

        service.shutdown().await.unwrap();
        actor.await.unwrap();
        server.abort();
    }
}
