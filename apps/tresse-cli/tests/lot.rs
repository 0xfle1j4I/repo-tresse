//! `tresse-cli lot` : plusieurs fichiers par la file d'attente réelle, contre le faux serveur.

#[cfg(test)]
mod lot {
    use std::process::{Command, Stdio};

    use bytes::Bytes;
    use serde_json::Value;
    use tresse_testkit::{FakeServer, FileSpec};

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn several_files_go_through_the_real_queue() {
        let server = FakeServer::start().await.unwrap();
        let data: Bytes = (0..2 * 1024 * 1024_u32)
            .map(|i| u8::try_from(i % 241).unwrap())
            .collect::<Vec<u8>>()
            .into();
        let names = ["un.bin", "deux.bin", "trois.bin"];
        for name in names {
            server.serve(&format!("/{name}"), FileSpec::new(data.clone()));
        }
        let dir = tempfile::tempdir().unwrap();
        let binary = env!("CARGO_BIN_EXE_tresse-cli");
        let output = Command::new(binary)
            .arg("lot")
            .args(names.map(|name| server.url(&format!("/{name}"))))
            .args([
                "--connexions",
                "4",
                "--simultanes",
                "2",
                "--json",
                "--dossier",
            ])
            .arg(dir.path())
            .stderr(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.status);
        let summary: Value = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|event| event["event"] == "summary")
            .unwrap();
        assert_eq!(summary["completed"], 3);
        assert_eq!(summary["failed"], 0);
        for name in names {
            assert!(
                std::fs::read(dir.path().join(name)).unwrap() == data,
                "{name}"
            );
        }
        // Une adresse introuvable : code de sortie 1, la file est fermée proprement.
        let failed = Command::new(binary)
            .args(["lot", &server.url("/rien.bin"), "--dossier"])
            .arg(dir.path())
            .stderr(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(failed.status.code(), Some(1));
    }
}
