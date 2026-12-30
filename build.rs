fn main() {
    // Incorpora l'icona nell'eseguibile Windows (Esplora file, barra delle applicazioni).
    // Solo compilando da Windows: da altri sistemi manca rc.exe e la build
    // incrociata (controllo tipi) deve poter andare avanti senza icona.
    let target_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if target_windows && cfg!(windows) {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().expect("impossibile incorporare l'icona");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
