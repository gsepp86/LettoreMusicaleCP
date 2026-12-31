// Icona dei file audio/playlist associati: foglio con angolo piegato e disco
// vinile sopra, distinta dall'icona dell'app. Viene generata qui in
// target/file-audio.ico (e salvata anche in assets/file-audio.ico) cosi'
// installer ed eseguibile la trovano sempre dopo `cargo build`.
fn disegna_icona_file(dim: u32, colore: [u8; 3], piega_col: [u8; 3]) -> image::RgbaImage {
    // Disegno a 4x e riduco: bordi morbidi anche alle dimensioni piccole.
    let ss = 4u32;
    let n = dim * ss;
    let s = n as f32 / 256.0;
    let mut img = image::RgbaImage::new(n, n);
    let blu = [colore[0], colore[1], colore[2], 255];
    let bianco = [255u8, 255, 255, 255];
    let piega = [piega_col[0], piega_col[1], piega_col[2], 255];
    let righe = [148u8, 163, 184, 255];
    let nero = [17u8, 24, 39, 255];
    let solchi = [75u8, 85, 99, 255];
    for y in 0..n {
        for x in 0..n {
            let (px, py) = (x as f32 / s, y as f32 / s);
            let mut col = [0u8, 0, 0, 0];
            // Foglio: rettangolo arrotondato (36,22)-(172,234), raggio 18.
            let dx = (36.0 + 18.0 - px).max(px - (172.0 - 18.0)).max(0.0);
            let dy = (22.0 + 18.0 - py).max(py - (234.0 - 18.0)).max(0.0);
            let dentro_foglio = px >= 36.0 && px <= 172.0 && py >= 22.0 && py <= 234.0
                && (dx * dx + dy * dy) <= 18.0 * 18.0;
            if dentro_foglio {
                let bordo = px < 46.0 || px > 162.0 || py < 32.0 || py > 224.0;
                col = if bordo { blu } else { bianco };
                // Angolo piegato in alto a destra.
                if px >= 132.0 && py <= 62.0 && (px - 132.0) + (62.0 - py) >= 40.0 {
                    col = piega;
                }
                if px >= 130.0 && px <= 134.0 && py >= 22.0 && py <= 64.0 {
                    col = blu;
                }
                if py >= 60.0 && py <= 64.0 && px >= 130.0 && px <= 172.0 {
                    col = blu;
                }
                // Righe di testo.
                for ry in [96.0f32, 124.0, 152.0] {
                    if px >= 58.0 && px <= 128.0 && (py - ry).abs() <= 5.0 {
                        col = righe;
                    }
                }
            }
            // Disco vinile in basso a destra, sopra il foglio.
            let d = ((px - 172.0).powi(2) + (py - 172.0).powi(2)).sqrt();
            if d <= 72.0 {
                col = nero;
                if (d - 58.0).abs() <= 2.0 || (d - 46.0).abs() <= 2.0 {
                    col = solchi;
                }
                if d <= 26.0 {
                    col = blu;
                }
                if d <= 7.0 {
                    col = bianco;
                }
            }
            img.put_pixel(x, y, image::Rgba(col));
        }
    }
    image::imageops::resize(&img, dim, dim, image::imageops::FilterType::Triangle)
}


/// Icona app: disco vinile con etichetta del colore tema.
fn disegna_icona_app(dim: u32, colore: [u8; 3]) -> image::RgbaImage {
    let ss = 4u32;
    let n = dim * ss;
    let mut img = image::RgbaImage::new(n, n);
    let c = n as f32 / 2.0;
    let r = c - ss as f32;
    for y in 0..n {
        for x in 0..n {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = ((r + ss as f32 * 0.5 - d).clamp(0.0, ss as f32) / ss as f32 * 255.0) as u8;
            let col = if d <= r * 0.07 {
                [14, 14, 16, alpha]
            } else if d <= r * 0.38 {
                [colore[0], colore[1], colore[2], alpha]
            } else {
                let g = (d / ss as f32 * 1.6).sin() * 0.5 + 0.5;
                let v = (20.0 + g * 18.0) as u8;
                [v, v, v + 4, alpha]
            };
            img.put_pixel(x, y, image::Rgba(col));
        }
    }
    image::imageops::resize(&img, dim, dim, image::imageops::FilterType::Triangle)
}

fn scrivi_ico(percorso: &std::path::Path, disegna: &dyn Fn(u32) -> image::RgbaImage) {
    let dimensioni = [16u32, 24, 32, 48, 64, 128, 256];
    let mut pngs: Vec<Vec<u8>> = Vec::new();
    for dim in dimensioni {
        let img = disegna(dim);
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png)
            .expect("codifica PNG icona");
        pngs.push(buf.into_inner());
    }
    let mut ico: Vec<u8> = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&(dimensioni.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * dimensioni.len() as u32;
    for (i, dim) in dimensioni.iter().enumerate() {
        ico.push(if *dim >= 256 { 0 } else { *dim as u8 });
        ico.push(if *dim >= 256 { 0 } else { *dim as u8 });
        ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(pngs[i].len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += pngs[i].len() as u32;
    }
    for png in &pngs {
        ico.extend_from_slice(png);
    }
    std::fs::write(percorso, ico).expect("scrittura icona ico");
}

/// Varianti colore delle icone app e file audio, in target/icons/:
/// l'installer le mette in {app}\icons e il programma le abbina al
/// tema scelto. Stessa forma, solo colore diverso.
fn genera_varianti_icone() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("target")
        .join("icons");
    std::fs::create_dir_all(&dir).ok();
    let temi: [(&str, [u8; 3]); 6] = [
        ("azzurro", [58, 140, 235]),
        ("viola", [139, 92, 246]),
        ("verde", [34, 170, 110]),
        ("arancio", [242, 130, 40]),
        ("rosa", [236, 85, 150]),
        ("grafite", [105, 115, 130]),
    ];
    for (slug, colore) in temi {
        let piega = [
            (255.0 - (255.0 - colore[0] as f32) * 0.35) as u8,
            (255.0 - (255.0 - colore[1] as f32) * 0.35) as u8,
            (255.0 - (255.0 - colore[2] as f32) * 0.35) as u8,
        ];
        scrivi_ico(&dir.join(format!("app-{slug}.ico")), &|dim| {
            disegna_icona_app(dim, colore)
        });
        scrivi_ico(&dir.join(format!("file-{slug}.ico")), &|dim| {
            disegna_icona_file(dim, colore, piega)
        });
    }
}

fn genera_icona_file() -> std::path::PathBuf {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("target");
    std::fs::create_dir_all(&dir).ok();
    let percorso = dir.join("file-audio.ico");
    // ICO multi-risoluzione con immagini PNG (Windows Vista e successivi).
    let dimensioni = [16u32, 24, 32, 48, 64, 128, 256];
    let mut pngs: Vec<Vec<u8>> = Vec::new();
    for dim in dimensioni {
        let img = disegna_icona_file(dim, [37, 99, 235], [191, 219, 254]);
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png)
            .expect("codifica PNG icona file");
        pngs.push(buf.into_inner());
    }
    let mut ico: Vec<u8> = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&(dimensioni.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * dimensioni.len() as u32;
    for (i, dim) in dimensioni.iter().enumerate() {
        ico.push(if *dim >= 256 { 0 } else { *dim as u8 });
        ico.push(if *dim >= 256 { 0 } else { *dim as u8 });
        ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(pngs[i].len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += pngs[i].len() as u32;
    }
    for png in &pngs {
        ico.extend_from_slice(png);
    }
    std::fs::write(&percorso, ico).expect("scrittura target/file-audio.ico");
    percorso
}

fn main() {
    let icona_file = genera_icona_file();
    genera_varianti_icone();
    // Incorpora l'icona nell'eseguibile Windows (Esplora file, barra delle applicazioni).
    // Solo compilando da Windows: da altri sistemi manca rc.exe e la build
    // incrociata (controllo tipi) deve poter andare avanti senza icona.
    let target_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if target_windows && cfg!(windows) {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        // Seconda icona, distinta, per i file audio/playlist associati:
        // foglio con disco, non identica all'icona dell'app.
        res.set_icon_with_id(icona_file.to_str().unwrap(), "2");
        res.compile().expect("impossibile incorporare l'icona");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
}
