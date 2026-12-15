//! Windows (MSVC) : runtime Visual C++ lié dans le programme, Universal CRT de Windows en
//! dynamique (présente sur Windows 10 et 11). Sans cela, tresse-host.exe exige VCRUNTIME140.dll,
//! absente d'un Windows sans le redistribuable Visual C++ : il ne démarre pas (0xC0000135) et
//! l'extension affiche "Error when communicating with the native messaging host" (recette Windows 11
//! de la 0.2.0). Mêmes options que `tauri-build` pour tresse-desktop (crate `static_vcruntime` 3.0),
//! écrites ici pour ne pas ajouter de dépendance.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    // Bibliothèques en conflit écartées, puis celles voulues.
    for library in [
        "libvcruntimed.lib",
        "vcruntime.lib",
        "vcruntimed.lib",
        "libcmtd.lib",
        "msvcrt.lib",
        "msvcrtd.lib",
        "libucrt.lib",
        "libucrtd.lib",
    ] {
        println!("cargo:rustc-link-arg=/NODEFAULTLIB:{library}");
    }
    for library in ["libcmt.lib", "libvcruntime.lib", "ucrt.lib"] {
        println!("cargo:rustc-link-arg=/DEFAULTLIB:{library}");
    }
}
