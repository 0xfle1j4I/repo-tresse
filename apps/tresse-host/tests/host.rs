//! Hôte natif lancé comme par le navigateur : message sur l'entrée standard, réponse sur la sortie
//! standard (BRW-09, BRW-10). Le serveur d'essai est bâti sur `tresse-ipc` (Linux).

#[cfg(test)]
#[cfg(unix)]
mod host {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::path::Path;
    use std::process::{Command, Stdio};

    use serde_json::Value;
    use tresse_ipc::{
        Endpoint, HELLO_LEN, MAX_REQUEST, PROOF_LEN, Secret, ServerChallenge, encode_frame,
        read_frame, secret_path, write_frame,
    };

    /// Lance l'hôte avec `data` comme dossier de données ; renvoie la réponse décodée.
    fn ask(data: &Path, app: &Path, message: &str) -> Value {
        let mut host = Command::new(env!("CARGO_BIN_EXE_tresse-host"))
            .env("TRESSE_DATA_DIR", data)
            .env("TRESSE_APP", app)
            .env("TRESSE_HOST_PATIENCE_MS", "1500")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        host.stdin
            .take()
            .unwrap()
            .write_all(&encode_frame(message.as_bytes(), MAX_REQUEST).unwrap())
            .unwrap();
        let output = host.wait_with_output().unwrap();
        let reply = read_frame(&mut output.stdout.as_slice(), MAX_REQUEST)
            .unwrap()
            .unwrap();
        serde_json::from_slice(&reply).unwrap()
    }

    /// Programme "application" d'essai : laisse une trace s'il est lancé.
    fn fake_application(dir: &Path) -> std::path::PathBuf {
        let script = dir.join("application.sh");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\n", dir.join("lancee").display()),
        )
        .unwrap();
        let mut permissions = std::fs::metadata(&script).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(&script, permissions).unwrap();
        script
    }

    #[test]
    fn brw_10_native_host_answers_ping_without_starting_the_application() {
        let dir = tempfile::tempdir().unwrap();
        let app = fake_application(dir.path());
        for message in [
            r#"{"type":"ping"}"#,
            r#"{"type":"prepare","url":"https://www.youtube.com/watch?v=x"}"#,
        ] {
            let reply = ask(dir.path(), &app, message);
            assert_eq!(reply["ok"], true);
            assert_eq!(reply["running"], false);
        }
        assert!(
            !dir.path().join("lancee").exists(),
            "application lancée à tort"
        );
        // Message invalide : refusé, sans lancer l'application non plus.
        let refused = ask(
            dir.path(),
            &app,
            r#"{"type":"download","url":"file:///etc/passwd"}"#,
        );
        assert_eq!(refused["ok"], false);
        assert!(!dir.path().join("lancee").exists());
    }

    #[test]
    fn brw_09_native_host_relays_browser_messages_to_the_application() {
        let dir = tempfile::tempdir().unwrap();
        let app = fake_application(dir.path());
        let secret = [4_u8; 32];
        std::fs::write(secret_path(dir.path()), secret).unwrap();
        // Avec TRESSE_DATA_DIR (posé pour l'hôte), le canal est dans le dossier de données.
        let endpoint = Endpoint::socket_at(dir.path().join("canal.sock"));
        let listener = UnixListener::bind(endpoint.socket()).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let secret = Secret::from_bytes(secret);
            let mut hello = [0_u8; HELLO_LEN];
            stream.read_exact(&mut hello).unwrap();
            let (challenge, answer) = ServerChallenge::answer(&secret, &hello).unwrap();
            stream.write_all(&answer).unwrap();
            let mut proof = [0_u8; PROOF_LEN];
            stream.read_exact(&mut proof).unwrap();
            challenge.verify(&secret, &proof).unwrap();
            let request = read_frame(&mut stream, MAX_REQUEST).unwrap().unwrap();
            write_frame(&mut stream, br#"{"ok":true,"running":true}"#, MAX_REQUEST).unwrap();
            request
        });
        let message = r#"{"type":"download","url":"https://exemple.org/f.zip","cookies":"s=1"}"#;
        let reply = ask(dir.path(), &app, message);
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["running"], true);
        // Relayé tel quel, octet pour octet.
        assert_eq!(server.join().unwrap(), message.as_bytes());
        assert!(!dir.path().join("lancee").exists(), "elle tournait déjà");
    }

    #[test]
    fn a_download_starts_the_application_when_it_is_not_running() {
        let dir = tempfile::tempdir().unwrap();
        let app = fake_application(dir.path());
        let reply = ask(
            dir.path(),
            &app,
            r#"{"type":"download","url":"https://exemple.org/f.zip"}"#,
        );
        // L'application d'essai ne sert pas le canal : refus clair, après l'avoir lancée.
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["error"], "Tresse n'a pas pu démarrer.");
        assert!(dir.path().join("lancee").exists(), "application non lancée");
    }
}
