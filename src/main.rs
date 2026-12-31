// Lettore Musicale CP 2.2.1: disco in vinile, playlist, tag e copertine.
// Formati: MP3, FLAC, WAV, OGG Vorbis, Opus, M4A/AAC/ALAC, AIFF, CAF, MP2,
// MKA/WebM/MP4 (audio) diretti; WMA tramite Media Foundation di Windows.
// ffmpeg resta solo un ripiego facoltativo, mai obbligatorio.
#![windows_subsystem = "windows"]

use eframe::egui::{
    self, Align2, Color32, FontId, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use lofty::prelude::*;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};
use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

/// Formati letti direttamente da rodio (Symphonia): include ALAC in M4A.
const NATIVE_EXTS: &[&str] = &[
    "mp3", "mp2", "flac", "wav", "wave", "ogg", "oga", "m4a", "aac", "alac", "aif", "aiff",
    "caf",
    "mka", "webm", "mp4",
];
/// Opus: decoder Rust puro + demux Ogg, niente ffmpeg e niente DLL.
const OPUS_EXTS: &[&str] = &["opus"];
/// WMA: Media Foundation di Windows (codec gia presente in Windows 10/11).
const WMA_EXTS: &[&str] = &["wma"];
/// Playlist standard, leggibili anche da altri lettori.
const PLAYLIST_EXTS: &[&str] = &["m3u8", "m3u"];

fn is_playlist(path: &Path) -> bool {
    PLAYLIST_EXTS.contains(&ext_of(path).as_str())
}

fn all_exts() -> Vec<&'static str> {
    NATIVE_EXTS
        .iter()
        .chain(OPUS_EXTS.iter())
        .chain(WMA_EXTS.iter())
        .copied()
        .collect()
}

fn ext_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Temi colore: (nome file/icona, accento, accento profondo).
/// Azzurro CP è quello di sempre ed è il default.
const ACCENTS: [(&str, (u8, u8, u8), (u8, u8, u8)); 6] = [
    ("azzurro", (58, 140, 235), (38, 106, 189)),
    ("viola", (139, 92, 246), (109, 40, 217)),
    ("verde", (34, 170, 110), (21, 128, 82)),
    ("arancio", (242, 130, 40), (205, 95, 20)),
    ("rosa", (236, 85, 150), (200, 50, 115)),
    ("grafite", (105, 115, 130), (75, 85, 100)),
];
static ACCENT_IDX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn accent() -> Color32 {
    let (_, (r, g, b), _) = ACCENTS[ACCENT_IDX.load(std::sync::atomic::Ordering::Relaxed) % 6];
    Color32::from_rgb(r, g, b)
}
fn accent_deep() -> Color32 {
    let (_, _, (r, g, b)) = ACCENTS[ACCENT_IDX.load(std::sync::atomic::Ordering::Relaxed) % 6];
    Color32::from_rgb(r, g, b)
}
#[cfg_attr(not(windows), allow(dead_code))]
fn accent_rgb() -> (u8, u8, u8) {
    ACCENTS[ACCENT_IDX.load(std::sync::atomic::Ordering::Relaxed) % 6].1
}
fn set_accent_idx(idx: usize) {
    ACCENT_IDX.store(idx % 6, std::sync::atomic::Ordering::Relaxed);
}
const PAYPAL: Color32 = Color32::from_rgb(0, 112, 186);
const ERROR: Color32 = Color32::from_rgb(214, 82, 82);
const VERSION: &str = "2.2.1";
// Misure finestra: interfaccia leggermente più compatta della 2.1.2
// (620x560). L'altezza si adatta al numero di brani, ma non supera mai
// il massimo attuale di 560: oltre, la playlist scorre al suo interno.
const WINDOW_WIDTH: f32 = 600.0;
/// Tema Moderno (stile CarPlayer): finestra larga, altezza fissa.
/// Con la tendina playlist aperta la finestra si allarga di
/// MODERN_DRAWER_WIDTH invece di coprire il disco.
const MODERN_WIDTH: f32 = 880.0;
const MODERN_HEIGHT: f32 = 560.0;
const MODERN_DRAWER_WIDTH: f32 = 260.0;
const MODERN_DRAWER_HEIGHT: f32 = 256.0;
const MODERN_MIN_WIDTH: f32 = 720.0;
/// Moderno 1 (disco sopra): finestra più stretta e alta, tendina a
/// destra che la allarga.
const MODERN1_WIDTH: f32 = 760.0;
const MODERN1_HEIGHT: f32 = 700.0;
const MODERN1_MIN_WIDTH: f32 = 640.0;
const WINDOW_MIN_HEIGHT: f32 = 492.0;
const WINDOW_MAX_HEIGHT: f32 = 560.0;

/// Altezza compatta per il numero di brani: con pochi brani resta al
/// minimo che contiene disco, titolo e comandi (niente grande area vuota
/// sotto la playlist); cresce solo quando le righe non ci stanno più,
/// fino al massimo della 2.1.2, poi la playlist scorre.
fn compact_window_height(track_count: usize, show_list: bool) -> f32 {
    if !show_list {
        return WINDOW_MIN_HEIGHT;
    }
    // Barra superiore + intestazione e pulsanti playlist + righe da 36 px
    // (34 di riga + 2 di spazio): circa 10 brani stanno già al minimo.
    let needed = 140.0 + track_count.max(1) as f32 * 36.0;
    needed.clamp(WINDOW_MIN_HEIGHT, WINDOW_MAX_HEIGHT)
}
/// Brano casuale diverso da quello attuale, da un seme dato: logica
/// pura e testabile (xorshift64*), nessuna dipendenza nuova. Con un
/// solo brano (o nessuno) non c'è niente da pescare.
fn random_next_index(len: usize, current: Option<usize>, seed: u64) -> Option<usize> {
    if len <= 1 {
        return None;
    }
    let mut x = seed | 1;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
    // Pesca tra gli altri brani: indice in [0, len-1) spostato oltre
    // quello attuale, così non ripete mai lo stesso brano.
    let pick = (r >> 32) as usize % (len - 1);
    Some(match current {
        Some(cur) if pick >= cur => pick + 1,
        _ => pick,
    })
}

/// Miscela due colori (t=0 -> a, t=1 -> b), per le tinte del Tema
/// Moderno ricavate dal colore scelto.
fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

const HOMEPAGE: &str = "https://github.com/gsepp86/LettoreMusicaleCP";
const RELEASES_URL: &str = "https://github.com/gsepp86/LettoreMusicaleCP/releases/latest";
const UPDATE_API: &str =
    "https://api.github.com/repos/gsepp86/LettoreMusicaleCP/releases/latest";
const DONATE_URL: &str = "https://paypal.me/PeppeCP";
const SPIN_SPEED: f32 = 1.6; // radianti al secondo

/// Passo di animazione per fotogramma: tempo reale con tetto di
/// 50 ms, così un fotogramma in ritardo non fa saltare il disco.
fn anim_step(dt: f32) -> f32 {
    dt.clamp(0.0, 0.05)
}
const OUT_RATE: u32 = 48_000;
const OUT_CHANNELS: u16 = 2;

// ---------------------------------------------------------------------------
// Lingue
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    It,
    En,
}

// Alcuni testi sono usati solo su una piattaforma (es. errori codec
// Windows/Linux-Mac): il campo non usato sul sistema corrente è normale.
#[allow(dead_code)]
struct Tr {
    window_title: &'static str,
    app_name: &'static str,
    menu_file: &'static str,
    menu_settings: &'static str,
    add_files: &'static str,
    open_playlist: &'static str,
    save_playlist: &'static str,
    clear_playlist: &'static str,
    playlist_filter: &'static str,
    audio_filter: &'static str,
    playlist: &'static str,
    playlist_empty: &'static str,
    tracks_count: &'static str, // "{n} brani" / "{n} tracks"
    drop_hint: &'static str,
    no_track: &'static str,
    untitled: &'static str,
    prev: &'static str,
    play: &'static str,
    pause: &'static str,
    stop: &'static str,
    next: &'static str,
    volume: &'static str,
    repeat: &'static str,
    shuffle: &'static str,
    crossfade: &'static str,
    crossfade_hint: &'static str,
    crossfade_duration: &'static str,
    screensaver: &'static str,
    screensaver_hint: &'static str,
    screensaver_after: &'static str,
    screensaver_style: &'static str,
    screensaver_full: &'static str,
    screensaver_minimal: &'static str,
    screensaver_style_hint: &'static str,
    screensaver_exit_hint: &'static str,
    scratch: &'static str,
    scratch_hint: &'static str,
    color_theme: &'static str,
    color_names: [&'static str; 6],
    show_solo: &'static str,
    show_playlist: &'static str,
    fullscreen: &'static str,
    exit_fullscreen: &'static str,
    next_up: &'static str, // contiene {title}
    track_position: &'static str, // contiene {i} e {n}
    about: &'static str,
    settings: &'static str,
    appearance: &'static str,
    interface: &'static str,
    theme_simple: &'static str,
    theme_modern1: &'static str,
    theme_modern2: &'static str,
    interface_hint: &'static str,
    disc_style: &'static str,
    disc_cover_large: &'static str,
    disc_cover_central: &'static str,
    disc_style_hint: &'static str,
    theme_dark: &'static str,
    theme_light: &'static str,
    language: &'static str,
    language_hint: &'static str,
    about_desc: &'static str,
    about_author: &'static str,
    donate_text: &'static str,
    donate_button: &'static str,
    source_code: &'static str,
    check_updates: &'static str,
    checking: &'static str,
    up_to_date: &'static str,
    update_available: &'static str, // contiene {v}
    open_release: &'static str,
    update_failed: &'static str,
    err_no_device: &'static str,
    err_missing_file: &'static str,
    err_playback: &'static str,
    err_drm: &'static str,
    err_codec: &'static str,
    err_codec_platform: &'static str,
    err_unsupported: &'static str,
    playlist_saved: &'static str,
    err_playlist_save: &'static str,
    err_playlist_open: &'static str,
    playlist_empty_file: &'static str,
    replace_playlist_title: &'static str,
    replace_playlist_body: &'static str,
    external_open_title: &'static str,
    external_open_body: &'static str,
    replace_button: &'static str,
    append_button: &'static str,
    cancel_button: &'static str,
    unsupported_ignored: &'static str, // contiene {n}
}

const TR_IT: Tr = Tr {
    window_title: "Lettore musicale CP",
    app_name: "Lettore Musicale CP",
    menu_file: "File",
    menu_settings: "Impostazioni",
    add_files: "Aggiungi file…",
    open_playlist: "Apri playlist…",
    save_playlist: "Salva playlist…",
    clear_playlist: "Svuota",
    playlist_filter: "Playlist M3U8",
    audio_filter: "Audio",
    playlist: "Playlist",
    playlist_empty: "Aggiungi dei file audio dal menu File, oppure trascinali qui.",
    tracks_count: "{n} brani",
    drop_hint: "Rilascia per aggiungere alla playlist",
    no_track: "Nessun brano",
    untitled: "Senza titolo",
    prev: "Brano precedente",
    play: "Riproduci",
    pause: "Pausa",
    stop: "Ferma e torna all'inizio",
    next: "Brano successivo",
    volume: "Volume",
    repeat: "Ripeti playlist",
    shuffle: "Riproduzione casuale",
    crossfade: "Dissolvenza incrociata",
    crossfade_hint: "A fine brano il successivo parte in sovrapposizione mentre il corrente sfuma.",
    crossfade_duration: "Durata",
    screensaver: "Salvaschermo automatico",
    screensaver_hint: "Se non usi il PC per i minuti scelti, l'animazione a schermo intero parte da sola. Muovi il mouse per uscire. Non parte se la finestra è minimizzata.",
    screensaver_after: "Parte dopo",
    screensaver_style: "Animazione",
    screensaver_full: "Completa",
    screensaver_minimal: "Minimale",
    screensaver_style_hint: "Minimale: sfondo calmo e scuro, come un salvaschermo. Completa: gli effetti di sempre.",
    screensaver_exit_hint: "Muovi il mouse per uscire",
    scratch: "Scratch sul disco (DJ)",
    scratch_hint: "Trascina il disco in cerchio per fare scratch accentuato e spostare il brano avanti e indietro: un giro sposta circa 3 secondi e il suono si piega forte seguendo la mano. Al rilascio la riproduzione riprende dalla nuova posizione.",
    color_theme: "Colore",
    color_names: ["Azzurro CP", "Viola", "Verde", "Arancio", "Rosa", "Grafite"],
    show_solo: "Mostra solo brano",
    show_playlist: "Mostra playlist",
    fullscreen: "Schermo intero con effetti",
    exit_fullscreen: "Esci da schermo intero",
    next_up: "Prossimo: {title}",
    track_position: "Brano {i} di {n}",
    about: "Informazioni",
    settings: "Impostazioni",
    appearance: "Aspetto",
    interface: "Interfaccia",
    theme_simple: "Semplice",
    theme_modern1: "Moderno 1 · disco sopra",
    theme_modern2: "Moderno 2 · disco a sinistra",
    interface_hint: "I Temi Moderni sono in stile CarPlayer: disco grande, copertine in basso e tendina playlist (a destra nel Moderno 1, da sotto nel Moderno 2). Si applicano subito, anche a musica in corso.",
    disc_style: "Stile disco",
    disc_cover_large: "Copertina grande",
    disc_cover_central: "Copertina centrale",
    disc_style_hint: "Copertina centrale come CarPlayer: vinile con solchi attorno, copertina nel cerchio centrale e nota musicale se la copertina manca.",
    theme_dark: "Scuro",
    theme_light: "Chiaro",
    language: "Lingua",
    language_hint: "La lingua si applica subito a tutta l'interfaccia e resta salvata.",
    about_desc: "Lettore musicale moderno e senza fronzoli: disco in vinile, playlist, tag e \
                 copertine. Legge MP3, FLAC, WAV, OGG, Opus, M4A/AAC/ALAC, WMA, AIFF e altri \
                 formati, senza programmi aggiuntivi. Lettore musicale multipiattaforma per Windows, Linux e Mac: interfaccia Semplice, Moderno 1 o Moderno 2 (stile CarPlayer), chiaro e scuro, italiano e inglese.",
    about_author: "Lettore Musicale CP, open source (MIT), creato da Peppe CP in collaborazione con IA.",
    donate_text: "Se vuoi sostenere il mio lavoro, premi il pulsante qui sotto per donare una \
                  somma a tua scelta. Ti ringrazio se lo farai!",
    donate_button: "Dona con PayPal",
    source_code: "Codice sorgente:",
    check_updates: "Cerca aggiornamenti",
    checking: "Controllo in corso…",
    up_to_date: "Hai già la versione più recente.",
    update_available: "È disponibile la versione {v}.",
    open_release: "Apri la pagina della release",
    update_failed: "Controllo non riuscito: verifica la connessione e riprova.",
    err_no_device: "Nessun dispositivo audio disponibile",
    err_missing_file: "File non trovato",
    err_playback: "Impossibile riprodurre questo file",
    err_drm: "File protetto da DRM: non può essere riprodotto",
    err_codec: "Codec non presente in questa edizione di Windows (manca il Media Feature Pack)",
    err_codec_platform: "Formato WMA non supportato su questo sistema (su Windows viene letto dal sistema; qui serve ffmpeg installato)",
    err_unsupported: "Formato non supportato",
    playlist_saved: "Playlist salvata.",
    err_playlist_save: "Impossibile salvare la playlist",
    err_playlist_open: "Impossibile aprire la playlist",
    playlist_empty_file: "La playlist non contiene brani leggibili.",
    replace_playlist_title: "Apri playlist",
    replace_playlist_body: "Vuoi aggiungere i brani alla playlist attuale o aprire una nuova playlist?",
    external_open_title: "File aperto",
    external_open_body: "Il programma è già in esecuzione. Vuoi aggiungere il file alla playlist attuale o aprire una nuova playlist?",
    replace_button: "Nuova playlist",
    append_button: "Aggiungi alla playlist attuale",
    cancel_button: "Annulla",
    unsupported_ignored: "{n} file non supportati ignorati.",
};

const TR_EN: Tr = Tr {
    window_title: "Music Player CP",
    app_name: "Music Player CP",
    menu_file: "File",
    menu_settings: "Settings",
    add_files: "Add files…",
    open_playlist: "Open playlist…",
    save_playlist: "Save playlist…",
    clear_playlist: "Clear",
    playlist_filter: "M3U8 playlist",
    audio_filter: "Audio",
    playlist: "Playlist",
    playlist_empty: "Add audio files from the File menu, or drag them here.",
    tracks_count: "{n} tracks",
    drop_hint: "Drop to add to the playlist",
    no_track: "No track",
    untitled: "Untitled",
    prev: "Previous track",
    play: "Play",
    pause: "Pause",
    stop: "Stop and back to the start",
    next: "Next track",
    volume: "Volume",
    repeat: "Repeat playlist",
    shuffle: "Shuffle",
    crossfade: "Crossfade",
    crossfade_hint: "Near the end of a track the next one starts overlapping while the current one fades out.",
    crossfade_duration: "Duration",
    screensaver: "Automatic screensaver",
    screensaver_hint: "If you do not use the PC for the chosen minutes, the full-screen animation starts by itself. Move the mouse to exit. It does not start while the window is minimized.",
    screensaver_after: "Starts after",
    screensaver_style: "Animation",
    screensaver_full: "Full",
    screensaver_minimal: "Minimal",
    screensaver_style_hint: "Minimal: a calm, dark background, like a screensaver. Full: the usual effects.",
    screensaver_exit_hint: "Move the mouse to exit",
    scratch: "Disc scratch (DJ)",
    scratch_hint: "Drag the disc in a circle for a stronger scratch and move the track forwards and backwards: one turn moves about 3 seconds and the sound bends strongly with your hand. On release, playback resumes from the new position.",
    color_theme: "Colour",
    color_names: ["CP Blue", "Purple", "Green", "Orange", "Pink", "Graphite"],
    show_solo: "Show track only",
    show_playlist: "Show playlist",
    fullscreen: "Full screen with effects",
    exit_fullscreen: "Exit full screen",
    next_up: "Next up: {title}",
    track_position: "Track {i} of {n}",
    about: "About",
    settings: "Settings",
    appearance: "Appearance",
    interface: "Interface",
    theme_simple: "Simple",
    theme_modern1: "Modern 1 · disc on top",
    theme_modern2: "Modern 2 · disc on the left",
    interface_hint: "The Modern themes are CarPlayer-style: big disc, cover strip at the bottom and a playlist drawer (on the right in Modern 1, from below in Modern 2). They apply right away, even while music is playing.",
    disc_style: "Disc style",
    disc_cover_large: "Large cover",
    disc_cover_central: "Central cover",
    disc_style_hint: "Central cover like CarPlayer: grooved vinyl around it, cover art in the centre circle and a musical note when cover art is missing.",
    theme_dark: "Dark",
    theme_light: "Light",
    language: "Language",
    language_hint: "The language is applied right away and is remembered.",
    about_desc: "A modern, no-frills music player: spinning vinyl, playlist, tags and cover art. \
                 Plays MP3, FLAC, WAV, OGG, Opus, M4A/AAC/ALAC, WMA, AIFF and more, with no \
                 extra programs needed. Cross-platform music player for Windows, Linux and Mac: Simple, Modern 1 or Modern 2 (CarPlayer-style) interface, light and dark, Italian and English.",
    about_author: "Music Player CP, open source (MIT), made by Peppe CP together with AI.",
    donate_text: "If you'd like to support my work, press the button below to donate an amount \
                  of your choice. Thank you if you do!",
    donate_button: "Donate with PayPal",
    source_code: "Source code:",
    check_updates: "Check for updates",
    checking: "Checking…",
    up_to_date: "You already have the latest version.",
    update_available: "Version {v} is available.",
    open_release: "Open the release page",
    update_failed: "Check failed: verify your connection and try again.",
    err_no_device: "No audio output device available",
    err_missing_file: "File not found",
    err_playback: "This file cannot be played",
    err_drm: "DRM-protected file: it cannot be played",
    err_codec: "Codec missing in this Windows edition (Media Feature Pack not installed)",
    err_codec_platform: "WMA format not supported on this system (on Windows it is read by the system; here it needs ffmpeg installed)",
    err_unsupported: "Unsupported format",
    playlist_saved: "Playlist saved.",
    err_playlist_save: "Could not save the playlist",
    err_playlist_open: "Could not open the playlist",
    playlist_empty_file: "The playlist contains no readable tracks.",
    replace_playlist_title: "Open playlist",
    replace_playlist_body: "Add the tracks to the current playlist, or open a new playlist?",
    external_open_title: "File opened",
    external_open_body: "The program is already running. Add the file to the current playlist, or open a new playlist?",
    replace_button: "New playlist",
    append_button: "Add to current playlist",
    cancel_button: "Cancel",
    unsupported_ignored: "{n} unsupported files ignored.",
};

impl Lang {
    fn tr(self) -> &'static Tr {
        match self {
            Lang::It => &TR_IT,
            Lang::En => &TR_EN,
        }
    }
}

// ---------------------------------------------------------------------------
// Impostazioni salvate (file semplice, niente dipendenze nuove)
// ---------------------------------------------------------------------------

/// Interfaccia scelta in Impostazioni. Semplice è quella di sempre
/// (default per chi aggiorna); Moderno 1 disco sopra con tendina a
/// destra, Moderno 2 orizzontale disco a sinistra con tendina sotto.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Interface {
    Simple,
    Modern1,
    Modern2,
}

impl Interface {
    fn is_modern(self) -> bool {
        self != Interface::Simple
    }
}

/// Stile del disco. Copertina grande è quello di sempre (default);
/// Copertina centrale è come CarPlayer Android/autoradio: vinile con
/// solchi, copertina nel cerchio centrale, nota se la copertina manca.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DiscStyle {
    LargeCover,
    CentralCover,
}

/// Misura finestra e minimo per i Temi Moderni, tendina compresa:
/// Moderno 1 la tendina a destra allarga, Moderno 2 quella sotto
/// allunga in altezza.
fn modern_window_size(interface: Interface, drawer_open: bool) -> Option<(Vec2, Vec2)> {
    match interface {
        Interface::Simple => None,
        Interface::Modern1 => Some((
            Vec2::new(
                MODERN1_WIDTH
                    + if drawer_open {
                        MODERN_DRAWER_WIDTH
                    } else {
                        0.0
                    },
                MODERN1_HEIGHT,
            ),
            Vec2::new(MODERN1_MIN_WIDTH, 620.0),
        )),
        Interface::Modern2 => Some((
            Vec2::new(
                MODERN_WIDTH,
                MODERN_HEIGHT
                    + if drawer_open {
                        MODERN_DRAWER_HEIGHT
                    } else {
                        0.0
                    },
            ),
            Vec2::new(MODERN_MIN_WIDTH, 500.0),
        )),
    }
}

struct Settings {
    dark: bool,
    lang: Lang,
    show_list: bool,
    volume: f32,
    repeat: bool,
    /// Dissolvenza incrociata tra un brano e il successivo (spenta di
    /// default: il comportamento resta quello di sempre finché Jos non
    /// la attiva in Impostazioni).
    crossfade: bool,
    crossfade_secs: f32,
    /// Salvaschermo: animazione a schermo intero automatica dopo
    /// inattività del PC (spento di default).
    screensaver: bool,
    screensaver_minutes: u32,
    /// Stile dell'attivazione automatica: true = minimale da
    /// salvaschermo (default), false = effetti completi di sempre.
    screensaver_minimal: bool,
    /// Scratch DJ trascinando il disco (spento di default).
    scratch: bool,
    /// Tema colore (indice in ACCENTS, 0 = Azzurro CP).
    accent: usize,
    interface: Interface,
    disc_style: DiscStyle,
    /// Tendina playlist dei Temi Moderni aperta o chiusa.
    drawer_open: bool,
    /// Riproduzione casuale (pulsante nel Tema Moderno, spenta di
    /// default: da spenta tutto resta come prima).
    shuffle: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            lang: Lang::It,
            show_list: true,
            volume: 0.9,
            repeat: true,
            crossfade: false,
            crossfade_secs: 3.0,
            screensaver: false,
            screensaver_minutes: 5,
            screensaver_minimal: true,
            scratch: false,
            accent: 0,
            interface: Interface::Simple,
            disc_style: DiscStyle::LargeCover,
            drawer_open: false,
            shuffle: false,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library").join("Application Support"));
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join("LettoreMusicaleCP").join("impostazioni.txt"))
}

impl Settings {
    fn load() -> Self {
        let mut s = Self::default();
        let Some(path) = settings_path() else {
            return s;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return s;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match (key.trim(), value.trim()) {
                ("tema", "chiaro") => s.dark = false,
                ("tema", "scuro") => s.dark = true,
                ("lingua", "en") => s.lang = Lang::En,
                ("lingua", "it") => s.lang = Lang::It,
                ("playlist", "no") => s.show_list = false,
                ("playlist", "si") => s.show_list = true,
                ("ripeti", "no") => s.repeat = false,
                ("ripeti", "si") => s.repeat = true,
                ("dissolvenza", "no") => s.crossfade = false,
                ("dissolvenza", "si") => s.crossfade = true,
                ("dissolvenza_secondi", v) => {
                    if let Ok(v) = v.parse::<f32>() {
                        s.crossfade_secs = v.clamp(1.0, 10.0);
                    }
                }
                ("salvaschermo", "no") => s.screensaver = false,
                ("salvaschermo", "si") => s.screensaver = true,
                ("salvaschermo_minuti", v) => {
                    if let Ok(v) = v.parse::<u32>() {
                        s.screensaver_minutes = nearest_screensaver_minutes(v);
                    }
                }
                ("salvaschermo_stile", "completa") => s.screensaver_minimal = false,
                ("salvaschermo_stile", "minimale") => s.screensaver_minimal = true,
                ("scratch", "no") => s.scratch = false,
                ("scratch", "si") => s.scratch = true,
                ("interfaccia", "moderno1") => s.interface = Interface::Modern1,
                ("interfaccia", "moderno2") | ("interfaccia", "moderno") => {
                    s.interface = Interface::Modern2
                }
                ("interfaccia", "semplice") => s.interface = Interface::Simple,
                ("stile_disco", "centrale") => s.disc_style = DiscStyle::CentralCover,
                ("stile_disco", "grande") => s.disc_style = DiscStyle::LargeCover,
                ("tendina", "si") => s.drawer_open = true,
                ("tendina", "no") => s.drawer_open = false,
                ("casuale", "si") => s.shuffle = true,
                ("casuale", "no") => s.shuffle = false,
                ("colore", v) => {
                    if let Some(i) = ACCENTS.iter().position(|(slug, _, _)| *slug == v) {
                        s.accent = i;
                    }
                }
                ("volume", v) => {
                    if let Ok(v) = v.parse::<f32>() {
                        s.volume = v.clamp(0.0, 1.0);
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn save(&self) {
        let Some(path) = settings_path() else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "tema={}\nlingua={}\nplaylist={}\nripeti={}\nvolume={:.2}\ndissolvenza={}\ndissolvenza_secondi={:.0}\nsalvaschermo={}\nsalvaschermo_minuti={}\nsalvaschermo_stile={}\nscratch={}\ncolore={}\ninterfaccia={}\nstile_disco={}\ntendina={}\ncasuale={}\n",
            if self.dark { "scuro" } else { "chiaro" },
            match self.lang {
                Lang::It => "it",
                Lang::En => "en",
            },
            if self.show_list { "si" } else { "no" },
            if self.repeat { "si" } else { "no" },
            self.volume,
            if self.crossfade { "si" } else { "no" },
            self.crossfade_secs,
            if self.screensaver { "si" } else { "no" },
            self.screensaver_minutes,
            if self.screensaver_minimal { "minimale" } else { "completa" },
            if self.scratch { "si" } else { "no" },
            ACCENTS[self.accent % 6].0,
            match self.interface {
                Interface::Simple => "semplice",
                Interface::Modern1 => "moderno1",
                Interface::Modern2 => "moderno2",
            },
            match self.disc_style {
                DiscStyle::LargeCover => "grande",
                DiscStyle::CentralCover => "centrale",
            },
            if self.drawer_open { "si" } else { "no" },
            if self.shuffle { "si" } else { "no" },
        );
        let _ = std::fs::write(path, text);
    }
}


// ---------------------------------------------------------------------------
// Salvaschermo automatico: logica pura + inattività di sistema
// ---------------------------------------------------------------------------

/// Minuti di inattività proposti in Impostazioni.
const SCREENSAVER_MINUTES: [u32; 6] = [1, 2, 3, 5, 10, 15];

fn nearest_screensaver_minutes(v: u32) -> u32 {
    *SCREENSAVER_MINUTES
        .iter()
        .min_by_key(|m| m.abs_diff(v))
        .unwrap_or(&5)
}

/// Millisecondi di inattività dai contatori tick di Windows (u32 che
/// gira ogni ~49 giorni): la sottrazione con wraparound resta giusta
/// anche a cavallo del giro.
#[cfg_attr(not(windows), allow(dead_code))]
fn idle_ms_from_ticks(now_tick: u32, last_input_tick: u32) -> u32 {
    now_tick.wrapping_sub(last_input_tick)
}

/// Il salvaschermo deve partire? Solo se attivo, fuori dallo schermo
/// intero (manuale o già automatico), finestra non minimizzata,
/// nessuna finestra modale aperta e inattività raggiunta.
fn screensaver_due(
    enabled: bool,
    idle: Duration,
    minutes: u32,
    fullscreen: bool,
    minimized: bool,
    modal_open: bool,
) -> bool {
    enabled
        && !fullscreen
        && !minimized
        && !modal_open
        && idle >= Duration::from_secs(u64::from(minutes.max(1)) * 60)
}

/// Uscita dal salvaschermo automatico: dopo una breve grazia iniziale
/// (niente uscita immediata), un movimento del mouse oltre la soglia
/// dall'ancora, un clic o un tasto fanno uscire. `input_seen` è il
/// segnale di sistema (inattività azzerata: input anche su un altro
/// schermo o da tastiera).
fn screensaver_should_exit(
    since_start: Duration,
    mouse_moved_px: f32,
    clicked_or_key: bool,
    input_seen: bool,
) -> bool {
    if since_start < Duration::from_millis(1500) {
        return false;
    }
    mouse_moved_px > 12.0 || clicked_or_key || input_seen
}

/// Avanzamento da mostrare sul pulsante nella barra delle
/// applicazioni Windows, come la copia file di Esplora file.
/// Il valore è in millesimi (0..=1000) per aggiornamenti fini senza
/// chiamate eccessive: la barra si muove regolare, non a scatti.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
enum TaskbarProgress {
    /// Nessuna barra: nessun brano, Stop, fine playlist o brano
    /// pronto ma mai partito.
    Hidden,
    /// Riproduzione: barra normale (verde Windows) che avanza.
    Normal(u32),
    /// Pausa: barra gialla ferma alla posizione.
    Paused(u32),
    /// Durata sconosciuta mentre suona: animazione indeterminata
    /// Windows, senza inventare una percentuale.
    Indeterminate,
}

/// Stato della barra applicazioni dai dati del lettore. Pura e
/// testata: seek/scratch passano da `seek_fraction` o da `played`
/// aggiornato, cambio traccia e Ripeti azzerano `played`, la
/// dissolvenza mostra il brano in entrata che già suona.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(windows), allow(dead_code))]
fn taskbar_progress(
    has_track: bool,
    stopped: bool,
    playing: bool,
    paused: bool,
    finished: bool,
    played: Duration,
    duration: Option<Duration>,
    seek_fraction: Option<f32>,
) -> TaskbarProgress {
    if !has_track || stopped || finished || (!playing && !paused) {
        return TaskbarProgress::Hidden;
    }
    let fraction = match seek_fraction {
        Some(f) if f.is_finite() => Some(f.clamp(0.0, 1.0)),
        _ => match duration {
            Some(d) if !d.is_zero() => {
                Some((played.as_secs_f64() / d.as_secs_f64()).clamp(0.0, 1.0) as f32)
            }
            _ => None,
        },
    };
    match fraction {
        Some(f) => {
            let permille = (f * 1000.0).round() as u32;
            if playing {
                TaskbarProgress::Normal(permille)
            } else {
                TaskbarProgress::Paused(permille)
            }
        }
        // Durata sconosciuta: indeterminato solo mentre suona; in
        // pausa senza posizione nota meglio nessuna barra che una
        // percentuale inventata.
        None if playing => TaskbarProgress::Indeterminate,
        None => TaskbarProgress::Hidden,
    }
}

/// Il salvaschermo automatico deve stare sopra tutte le finestre
/// aperte; fuori dal salvaschermo (finestra normale e schermo intero
/// manuale) il livello è quello abituale, mai sempre in primo piano.
fn screensaver_always_on_top(fullscreen_auto: bool) -> bool {
    fullscreen_auto
}

/// Inattività dell'intero PC su Windows: tempo dall'ultimo input
/// tastiera/mouse in qualsiasi programma (GetLastInputInfo).
#[cfg(windows)]
fn system_idle() -> Option<Duration> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let ok = unsafe { GetLastInputInfo(&mut info) }.as_bool();
    if !ok {
        return None;
    }
    let now = unsafe { GetTickCount() };
    Some(Duration::from_millis(u64::from(idle_ms_from_ticks(
        now, info.dwTime,
    ))))
}

#[cfg(not(windows))]
fn system_idle() -> Option<Duration> {
    None
}


/// Secondi di brano per giro completo di scratch. Nella 2.1.7 erano
/// 1,8 (come un 33 giri); Jos lo voleva più accentuato, quindi ora un
/// giro sposta 3,0 secondi: a parità di movimento della mano il brano
/// si sposta di due terzi in più, avanti e indietro.
const SCRATCH_SECS_PER_TURN: f32 = 3.0;

/// Differenza angolare più corta tra due angoli (attraversa ±π).
fn angle_delta(from: f32, to: f32) -> f32 {
    let mut d = (to - from) % TAU;
    if d > std::f32::consts::PI {
        d -= TAU;
    } else if d < -std::f32::consts::PI {
        d += TAU;
    }
    d
}

/// Posizione del brano dopo una rotazione totale della mano, con
/// limiti a inizio e quasi fine brano (niente salto traccia).
fn scratch_target(start: Duration, total_delta: f32, duration: Option<Duration>) -> Duration {
    let secs = start.as_secs_f32() + total_delta / TAU * SCRATCH_SECS_PER_TURN;
    let max = duration
        .map(|d| (d.as_secs_f32() - 0.3).max(0.0))
        .unwrap_or(f32::MAX);
    Duration::from_secs_f32(secs.clamp(0.0, max))
}

/// Velocità di riproduzione mentre si trascina, legata alla velocità
/// della mano con curva accentuata: un giro in 3,0 s = velocità
/// normale (1x), ma la risposta è esponenziale (esponente 1,35), così
/// anche i movimenti brevi avanti/indietro tipici da DJ piegano
/// l'altezza in modo ben udibile: mano al doppio del normale ≈ 2,55x,
/// al triplo ≈ 4,4x, a metà ≈ 0,39x. Tetto 4,5x per non strillare.
/// All'indietro il motore non può suonare in reverse (non è audio
/// inverso vero): tra uno scrub e l'altro suona un breve grano in
/// avanti la cui velocità cresce con la mano (fino a 1,8x), così lo
/// scrub indietro è fitto, ritmato e ben udibile invece che quasi
/// muto come nella 2.1.7.
fn scratch_speed(hand_rad_per_sec: f32) -> f32 {
    let normal = TAU / SCRATCH_SECS_PER_TURN;
    let ratio = hand_rad_per_sec / normal;
    if ratio >= 0.0 {
        ratio.powf(1.35).clamp(0.08, 4.5)
    } else {
        (0.35 + (-ratio).powf(1.2) * 0.55).clamp(0.35, 1.8)
    }
}

/// Guadagno mentre si trascina (fattore sul volume dell'utente, mai
/// sopra 1: niente clipping). Mano ferma sul disco = suono quasi
/// trattenuto (0,25), come un vinile tenuto fermo; appena la mano si
/// muove il volume risale in fretta fino a pieno, così lo scratch ha
/// l'attacco ritmato da crossfader senza silenzi lunghi.
fn scratch_gain(hand_rad_per_sec: f32) -> f32 {
    let energy = (hand_rad_per_sec.abs() / 6.0).clamp(0.0, 1.0);
    0.25 + 0.75 * energy.powf(0.6)
}

struct Scratch {
    last_angle: f32,
    total_delta: f32,
    start_played: Duration,
    start_angle: f32,
    was_playing: bool,
    last_move: Instant,
    last_seek: Instant,
    velocity: f32,
}

// ---------------------------------------------------------------------------
// Brani e metadati
// ---------------------------------------------------------------------------

struct Track {
    path: PathBuf,
    title: String,
    artist: Option<String>,
    duration: Option<Duration>,
    cover: Option<Vec<u8>>,
}


/// Percorso relativo a `base_dir` quando possibile (stesso disco su Windows),
/// altrimenti percorso assoluto: la playlist resta valida spostando la cartella.
fn relative_path(base_dir: &Path, path: &Path) -> PathBuf {
    use std::path::Component;
    let base: Vec<Component> = base_dir.components().collect();
    let target: Vec<Component> = path.components().collect();
    let mut common = 0;
    while common < base.len()
        && common < target.len()
        && base[common].as_os_str() == target[common].as_os_str()
    {
        common += 1;
    }
    // Prefissi diversi (es. dischi diversi): meglio l'assoluto.
    if common == 0 {
        return path.to_path_buf();
    }
    let mut out = PathBuf::new();
    for _ in common..base.len() {
        out.push("..");
    }
    for comp in &target[common..] {
        out.push(comp.as_os_str());
    }
    if out.as_os_str().is_empty() {
        path.to_path_buf()
    } else {
        out
    }
}

/// Scrive la playlist in formato M3U8 standard (UTF-8), con durata e
/// artista/titolo nelle righe EXTINF e percorsi relativi quando possibile.
fn write_playlist_file(path: &Path, tracks: &[Track]) -> std::io::Result<()> {
    let base = path.parent().unwrap_or_else(|| Path::new(""));
    let mut out = String::from("#EXTM3U\n");
    for track in tracks {
        let secs = track.duration.map(|d| d.as_secs() as i64).unwrap_or(-1);
        let label = match &track.artist {
            Some(a) if !a.trim().is_empty() => format!("{a} - {}", track.title),
            _ => track.title.clone(),
        };
        out.push_str(&format!("#EXTINF:{secs},{label}\n"));
        out.push_str(&relative_path(base, &track.path).to_string_lossy());
        out.push('\n');
    }
    std::fs::write(path, out)
}

/// Legge una playlist M3U/M3U8: salta commenti e righe vuote, risolve i
/// percorsi relativi rispetto alla cartella della playlist. Accetta anche
/// file salvati in codifica Windows-1252 (vecchi .m3u).
fn parse_playlist_file(path: &Path) -> std::io::Result<Vec<PathBuf>> {
    let bytes = std::fs::read(path)?;
    let text = match String::from_utf8(bytes.clone()) {
        Ok(t) => t,
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    let base = path.parent().unwrap_or_else(|| Path::new(""));
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let entry = PathBuf::from(line);
        out.push(if entry.is_absolute() {
            entry
        } else {
            base.join(entry)
        });
    }
    Ok(out)
}

/// Espande file e cartelle (ricorsivo, ordinato) in brani audio, playlist
/// da aprire e conteggio dei file non supportati.
fn expand_paths(
    paths: Vec<PathBuf>,
    audio: &mut Vec<PathBuf>,
    playlists: &mut Vec<PathBuf>,
    unsupported: &mut usize,
) {
    fn walk(
        path: PathBuf,
        audio: &mut Vec<PathBuf>,
        playlists: &mut Vec<PathBuf>,
        unsupported: &mut usize,
        visited: &mut std::collections::HashSet<PathBuf>,
        depth: usize,
    ) {
        if depth > 16 {
            return;
        }
        if path.is_dir() {
            let key = path.canonicalize().unwrap_or_else(|_| path.clone());
            if !visited.insert(key) {
                return;
            }
            if let Ok(entries) = std::fs::read_dir(&path) {
                let mut children: Vec<PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                children.sort();
                for child in children {
                    walk(child, audio, playlists, unsupported, visited, depth + 1);
                }
            }
        } else if path.is_file() {
            if is_playlist(&path) {
                playlists.push(path);
            } else if all_exts().contains(&ext_of(&path).as_str()) {
                audio.push(path);
            } else {
                *unsupported += 1;
            }
        } else {
            *unsupported += 1;
        }
    }
    let mut visited = std::collections::HashSet::new();
    for path in paths {
        walk(path, audio, playlists, unsupported, &mut visited, 0);
    }
}

/// Legge titolo, artista, durata e copertina dai tag. Se mancano, usa il nome file.
fn read_track(path: PathBuf) -> Track {
    let mut title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut artist = None;
    let mut duration = None;
    let mut cover = None;

    if let Ok(tagged) = lofty::read_from_path(&path) {
        let d = tagged.properties().duration();
        if !d.is_zero() {
            duration = Some(d);
        }
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                if !t.trim().is_empty() {
                    title = t.to_string();
                }
            }
            artist = tag
                .artist()
                .map(|a| a.to_string())
                .filter(|a| !a.trim().is_empty());
            cover = tag.pictures().first().map(|p| p.data().to_vec());
        }
    }

    Track {
        path,
        title,
        artist,
        duration,
        cover,
    }
}

#[derive(Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
enum PlayerError {
    NoDevice,
    MissingFile,
    Playback,
    Drm,
    CodecMissing,
    Unsupported,
}


// ---------------------------------------------------------------------------
// Formati diretti tramite Symphonia (tutti i codec/formati abilitati).
// Usiamo Symphonia direttamente invece del Decoder di rodio: con l'hint
// dell'estensione riconosce anche CAF/MKV/WebM, e gli errori di seek in
// inizializzazione (alcuni M4A) diventano errori normali, non panic.
// ---------------------------------------------------------------------------

struct SymphoniaSource {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    channels: u16,
    rate: u32,
    buffer: VecDeque<i16>,
    duration: Option<Duration>,
    finished: bool,
    decode_errors: usize,
}

impl SymphoniaSource {
    fn open(path: &Path, duration: Option<Duration>, start: Duration) -> Result<Self, PlayerError> {
        use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
        use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        let file = File::open(path).map_err(|_| PlayerError::MissingFile)?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(&ext_of(path));
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|_| PlayerError::Unsupported)?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or(PlayerError::Unsupported)?;
        let track_id = track.id;
        let channels = track
            .codec_params
            .channels
            .map(|c| c.count() as u16)
            .unwrap_or(2);
        let rate = track.codec_params.sample_rate.unwrap_or(44_100);
        let file_duration = track
            .codec_params
            .time_base
            .zip(track.codec_params.n_frames)
            .map(|(base, frames)| {
                let t = base.calc_time(frames);
                Duration::from_secs_f64(t.seconds as f64 + t.frac)
            });
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|_| PlayerError::Unsupported)?;

        let mut src = Self {
            format,
            decoder,
            track_id,
            channels,
            rate,
            buffer: VecDeque::new(),
            duration: duration.or(file_duration),
            finished: false,
            decode_errors: 0,
        };

        if !start.is_zero() {
            let seeked = src
                .format
                .seek(
                    SeekMode::Accurate,
                    SeekTo::Time {
                        time: start.as_secs_f64().into(),
                        track_id: Some(track_id),
                    },
                )
                .is_ok();
            if seeked {
                src.decoder.reset();
            } else {
                // Seek non supportato dal contenitore: scarta decodificando.
                let mut remaining =
                    (start.as_secs_f64() * rate as f64) as usize * channels as usize;
                while remaining > 0 {
                    src.fill();
                    if src.buffer.is_empty() {
                        break;
                    }
                    let drop = remaining.min(src.buffer.len());
                    src.buffer.drain(..drop);
                    remaining -= drop;
                }
            }
        }
        Ok(src)
    }

    fn fill(&mut self) {
        use symphonia::core::audio::SampleBuffer;
        use symphonia::core::errors::Error;
        while self.buffer.is_empty() && !self.finished {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(_) => {
                    self.finished = true;
                    break;
                }
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    self.decode_errors = 0;
                    let spec = *decoded.spec();
                    self.channels = spec.channels.count() as u16;
                    self.rate = spec.rate;
                    let mut buf = SampleBuffer::<i16>::new(
                        symphonia::core::units::Duration::from(decoded.capacity() as u64),
                        spec,
                    );
                    buf.copy_interleaved_ref(decoded);
                    self.buffer.extend(buf.samples().iter().copied());
                }
                Err(Error::DecodeError(_)) => {
                    self.decode_errors += 1;
                    if self.decode_errors > 10 {
                        self.finished = true;
                    }
                }
                Err(_) => {
                    self.finished = true;
                }
            }
        }
    }
}

impl Iterator for SymphoniaSource {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        self.fill();
        self.buffer.pop_front()
    }
}

impl Source for SymphoniaSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
}

// ---------------------------------------------------------------------------
// Opus nativo: demux Ogg (crate ogg) + decoder Rust puro (crate opus-decoder)
// ---------------------------------------------------------------------------

struct OpusSource {
    reader: ogg::PacketReader<BufReader<File>>,
    decoder: opus_decoder::OpusDecoder,
    channels: usize,
    pre_skip: u64,
    skipped: u64,
    buffer: VecDeque<i16>,
    duration: Option<Duration>,
    finished: bool,
}

impl OpusSource {
    fn open(path: &Path, duration: Option<Duration>, start: Duration) -> Result<Self, PlayerError> {
        let file = File::open(path).map_err(|_| PlayerError::MissingFile)?;
        let mut reader = ogg::PacketReader::new(BufReader::new(file));

        // Primo pacchetto: intestazione OpusHead (canali + pre-skip).
        let head = reader
            .read_packet()
            .map_err(|_| PlayerError::Playback)?
            .ok_or(PlayerError::Playback)?;
        if head.data.len() < 19 || &head.data[0..8] != b"OpusHead" {
            return Err(PlayerError::Unsupported);
        }
        let channels = (head.data[9] as usize).clamp(1, 2);
        let pre_skip = u16::from_le_bytes([head.data[10], head.data[11]]) as u64;
        // Secondo pacchetto: OpusTags, da saltare se presente.
        // (Se il file non lo avesse, il pacchetto audio verrebbe perso:
        //  lo standard RFC 7845 lo richiede sempre, quindi e' sicuro.)

        let decoder = opus_decoder::OpusDecoder::new(OUT_RATE, channels)
            .map_err(|_| PlayerError::Playback)?;
        let mut src = Self {
            reader,
            decoder,
            channels,
            pre_skip,
            skipped: 0,
            buffer: VecDeque::new(),
            duration,
            finished: false,
        };
        // Salta OpusTags.
        let _ = src.reader.read_packet();

        if !start.is_zero() {
            src.skip_to(start);
        }
        Ok(src)
    }

    /// Salta avanti fino alla posizione richiesta scartando i pacchetti
    /// interamente precedenti (granule position) e decodificando il resto.
    fn skip_to(&mut self, start: Duration) {
        let target = (start.as_secs_f64() * OUT_RATE as f64) as u64 + self.pre_skip;
        loop {
            match self.reader.read_packet() {
                Ok(Some(packet)) => {
                    let end = packet.absgp_page();
                    if end != u64::MAX && end <= target {
                        self.skipped = end;
                        continue;
                    }
                    // Pacchetto che contiene la posizione: decodificalo e
                    // scarta i campioni precedenti al punto richiesto.
                    self.decode_packet(&packet.data);
                    let packet_start = end.saturating_sub(
                        (self.buffer.len() / self.channels) as u64,
                    );
                    let drop_frames = target.saturating_sub(packet_start) as usize;
                    for _ in 0..drop_frames * self.channels {
                        self.buffer.pop_front();
                    }
                    self.skipped = target;
                    return;
                }
                _ => {
                    self.finished = true;
                    return;
                }
            }
        }
    }

    fn decode_packet(&mut self, data: &[u8]) {
        // Massimo 120 ms a 48 kHz = 5760 campioni per canale.
        let mut pcm = vec![0i16; 5760 * self.channels];
        if let Ok(frames) = self.decoder.decode(data, &mut pcm, false) {
            pcm.truncate(frames * self.channels);
            // Pre-skip iniziale dichiarato nell'intestazione.
            if self.skipped < self.pre_skip {
                let drop = ((self.pre_skip - self.skipped) as usize).min(frames);
                self.skipped += drop as u64;
                pcm.drain(..drop * self.channels);
            }
            self.buffer.extend(pcm);
        }
    }

    fn fill(&mut self) {
        while self.buffer.is_empty() && !self.finished {
            match self.reader.read_packet() {
                Ok(Some(packet)) => self.decode_packet(&packet.data),
                _ => self.finished = true,
            }
        }
    }
}

impl Iterator for OpusSource {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        self.fill();
        self.buffer.pop_front()
    }
}

impl Source for OpusSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels as u16
    }
    fn sample_rate(&self) -> u32 {
        OUT_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
}

// ---------------------------------------------------------------------------
// WMA tramite Media Foundation (solo Windows): codec gia presente nel sistema
// ---------------------------------------------------------------------------

#[cfg(windows)]
struct MfSource {
    reader: windows::Win32::Media::MediaFoundation::IMFSourceReader,
    buffer: VecDeque<i16>,
    duration: Option<Duration>,
    finished: bool,
}

// Il reader MF e' creato in apartment multithread (CoInitializeEx MTA) e
// usato dal thread audio di rodio, che inizializza COM a sua volta in fill().
#[cfg(windows)]
unsafe impl Send for MfSource {}

#[cfg(windows)]
impl MfSource {
    fn open(path: &Path, duration: Option<Duration>, start: Duration) -> Result<Self, PlayerError> {
        use windows::core::{GUID, HSTRING, PROPVARIANT};
        use windows::Win32::Media::MediaFoundation::*;
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

        unsafe {
            // COM + Media Foundation: inizializzazioni idempotenti sul thread audio.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);

            let url = HSTRING::from(path.as_os_str());
            let reader = MFCreateSourceReaderFromURL(&url, None).map_err(|e| {
                // 0xC00D3700 circa: contenuto protetto / licenza assente.
                if (e.code().0 as u32) == 0xC00D_3700 {
                    PlayerError::Drm
                } else {
                    PlayerError::CodecMissing
                }
            })?;

            let first_audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            reader
                .SetStreamSelection(first_audio, true)
                .map_err(|_| PlayerError::CodecMissing)?;

            // Uscita richiesta: PCM 16 bit stereo 48 kHz (MF converte da solo).
            let media_type = MFCreateMediaType().map_err(|_| PlayerError::Playback)?;
            media_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .map_err(|_| PlayerError::Playback)?;
            media_type
                .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
                .map_err(|_| PlayerError::Playback)?;
            media_type
                .SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, OUT_CHANNELS as u32)
                .map_err(|_| PlayerError::Playback)?;
            media_type
                .SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, OUT_RATE)
                .map_err(|_| PlayerError::Playback)?;
            media_type
                .SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)
                .map_err(|_| PlayerError::Playback)?;
            reader
                .SetCurrentMediaType(first_audio, None, &media_type)
                .map_err(|_| PlayerError::CodecMissing)?;

            if !start.is_zero() {
                // Posizione in unita da 100 ns, formato tempo predefinito.
                let pos = PROPVARIANT::from((start.as_secs_f64() * 10_000_000.0) as i64);
                let _ = reader.SetCurrentPosition(&GUID::zeroed(), &pos);
            }

            Ok(Self {
                reader,
                buffer: VecDeque::new(),
                duration,
                finished: false,
            })
        }
    }

    fn fill(&mut self) {
        use windows::Win32::Media::MediaFoundation::*;
        thread_local! {
            static COM_READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        COM_READY.with(|ready| {
            if !ready.get() {
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(
                        None,
                        windows::Win32::System::Com::COINIT_MULTITHREADED,
                    );
                }
                ready.set(true);
            }
        });
        while self.buffer.is_empty() && !self.finished {
            unsafe {
                let mut flags = 0u32;
                let mut sample = None;
                let first_audio = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
                let result = self.reader.ReadSample(
                    first_audio,
                    0,
                    None,
                    Some(&mut flags),
                    None,
                    Some(&mut sample),
                );
                if result.is_err()
                    || flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0
                {
                    self.finished = true;
                    break;
                }
                let Some(sample) = sample else {
                    continue;
                };
                let Ok(buffer) = sample.ConvertToContiguousBuffer() else {
                    continue;
                };
                let mut ptr: *mut u8 = std::ptr::null_mut();
                let mut len = 0u32;
                if buffer
                    .Lock(&mut ptr, None, Some(&mut len))
                    .is_ok()
                {
                    let bytes = std::slice::from_raw_parts(ptr, len as usize);
                    for pair in bytes.chunks_exact(2) {
                        self.buffer
                            .push_back(i16::from_le_bytes([pair[0], pair[1]]));
                    }
                    let _ = buffer.Unlock();
                }
            }
        }
    }
}

#[cfg(windows)]
impl Iterator for MfSource {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        self.fill();
        self.buffer.pop_front()
    }
}

#[cfg(windows)]
impl Source for MfSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        OUT_CHANNELS
    }
    fn sample_rate(&self) -> u32 {
        OUT_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
}

// ---------------------------------------------------------------------------
// Ripiego facoltativo: ffmpeg se presente (mai obbligatorio)
// ---------------------------------------------------------------------------

fn ffmpeg_exe() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("ffmpeg.exe");
            if local.exists() {
                return local;
            }
        }
    }
    PathBuf::from("ffmpeg")
}

struct FfmpegSource {
    child: Child,
    out: BufReader<ChildStdout>,
    duration: Option<Duration>,
}

impl FfmpegSource {
    fn open(path: &Path, duration: Option<Duration>, start: Duration) -> Result<Self, PlayerError> {
        let ss = format!("{:.3}", start.as_secs_f64());
        let mut cmd = Command::new(ffmpeg_exe());
        cmd.args(["-nostdin", "-loglevel", "error", "-ss", ss.as_str(), "-vn", "-i"])
            .arg(path)
            .args(["-f", "s16le", "-acodec", "pcm_s16le", "-ac", "2", "-ar", "48000", "pipe:1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // nessuna finestra di console
        }

        let mut child = cmd.spawn().map_err(|_| PlayerError::Unsupported)?;
        let stdout = child.stdout.take().ok_or(PlayerError::Playback)?;
        Ok(Self {
            child,
            out: BufReader::with_capacity(64 * 1024, stdout),
            duration,
        })
    }
}

impl Iterator for FfmpegSource {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        let mut b = [0u8; 2];
        self.out.read_exact(&mut b).ok()?;
        Some(i16::from_le_bytes(b))
    }
}

impl Source for FfmpegSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        OUT_CHANNELS
    }
    fn sample_rate(&self) -> u32 {
        OUT_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
}

impl Drop for FfmpegSource {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------------------
// Riproduzione
// ---------------------------------------------------------------------------

struct Player {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    sink: Option<Sink>,
    /// Secondo canale temporaneo solo durante la dissolvenza incrociata:
    /// il brano in uscita sfuma qui mentre il nuovo sale nel canale
    /// principale. Fuori dalla transizione è sempre vuoto.
    fade_out: Option<Sink>,
    fade_total: Duration,
    fade_elapsed: Duration,
    fade_in_pending: bool,
    duration: Option<Duration>,
    played: Duration,
    volume: f32,
}

/// Fattori di volume complementari della dissolvenza (potenza costante):
/// il brano in entrata sale con il seno, quello in uscita scende con il
/// coseno, così il volume complessivo non fa salti.
fn fade_factors(t: f32) -> (f32, f32) {
    let a = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (a.sin(), a.cos())
}

/// Durata effettiva della dissolvenza automatica: mai più di metà brano,
/// così anche i brani corti si sovrappongono senza partire già sfumati.
fn effective_crossfade(setting_secs: f32, track_duration: Duration) -> Option<Duration> {
    if track_duration.is_zero() {
        return None;
    }
    let secs = setting_secs.clamp(1.0, 10.0).min(track_duration.as_secs_f32() * 0.5);
    if secs < 0.2 {
        None
    } else {
        Some(Duration::from_secs_f32(secs))
    }
}

impl Player {
    fn new(volume: f32) -> Result<Self, PlayerError> {
        let (stream, handle) =
            OutputStream::try_default().map_err(|_| PlayerError::NoDevice)?;
        Ok(Self {
            _stream: stream,
            handle,
            sink: None,
            fade_out: None,
            fade_total: Duration::ZERO,
            fade_elapsed: Duration::ZERO,
            fade_in_pending: false,
            duration: None,
            played: Duration::ZERO,
            volume,
        })
    }

    fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        if let Some(sink) = self.fade_out.take() {
            sink.stop();
        }
        self.fade_elapsed = Duration::ZERO;
        self.duration = None;
        self.played = Duration::ZERO;
    }

    fn is_fading(&self) -> bool {
        self.fade_out.is_some()
    }

    /// Chiude subito la dissolvenza: canale in uscita fermato e volume
    /// pieno sul brano corrente. Usata da seek, cambio brano manuale
    /// durante la transizione e caricamenti normali.
    fn finish_fade(&mut self) {
        if let Some(sink) = self.fade_out.take() {
            sink.stop();
        }
        self.fade_elapsed = self.fade_total;
        if let Some(sink) = &self.sink {
            sink.set_volume(self.volume);
        }
    }

    /// Avanza la dissolvenza di `dt` (chiamata solo mentre suona, così
    /// in pausa la transizione resta congelata insieme ai due brani).
    fn update_fade(&mut self, dt: Duration) {
        if self.fade_out.is_none() {
            return;
        }
        self.fade_elapsed += dt;
        let t = if self.fade_total.is_zero() {
            1.0
        } else {
            self.fade_elapsed.as_secs_f32() / self.fade_total.as_secs_f32()
        };
        if t >= 1.0 {
            self.finish_fade();
            return;
        }
        let (fin, fout) = fade_factors(t);
        if let Some(sink) = &self.sink {
            sink.set_volume(self.volume * fin);
        }
        if let Some(sink) = &self.fade_out {
            sink.set_volume(self.volume * fout);
        }
    }

    /// Tasto Stop: ferma la riproduzione e rimette la posizione a zero,
    /// tenendo la durata del brano (la barra mostra 00:00 / durata).
    /// Il brano resta selezionato: con Play riparte dall'inizio.
    fn stop_to_start(&mut self) {
        // Stop durante la dissolvenza: si fermano entrambi i canali.
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        if let Some(sink) = self.fade_out.take() {
            sink.stop();
        }
        self.fade_elapsed = Duration::ZERO;
        self.played = Duration::ZERO;
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
        // Durante la dissolvenza il volume dell'utente scala entrambi i
        // canali secondo i fattori correnti, senza rompere la transizione.
        let t = if self.fade_out.is_some() && !self.fade_total.is_zero() {
            self.fade_elapsed.as_secs_f32() / self.fade_total.as_secs_f32()
        } else {
            1.0
        };
        let (fin, fout) = fade_factors(t);
        if let Some(sink) = &self.sink {
            sink.set_volume(volume * fin);
        }
        if let Some(sink) = &self.fade_out {
            sink.set_volume(volume * fout);
        }
    }

    /// Collega una sorgente al sink rispettando volume e pausa correnti.
    fn attach<S>(&mut self, source: S, duration: Option<Duration>, start: Duration)
    where
        S: Source<Item = i16> + Send + 'static,
    {
        let was_paused = self.sink.as_ref().map_or(false, |s| s.is_paused());
        if let Ok(sink) = Sink::try_new(&self.handle) {
            // In dissolvenza il nuovo brano parte da volume zero e sale.
            sink.set_volume(if self.fade_in_pending { 0.0 } else { self.volume });
            sink.append(source);
            if was_paused && !start.is_zero() {
                sink.pause();
            }
            self.sink = Some(sink);
        }
        self.duration = duration;
        self.played = start;
    }

    /// Avvia (o riavvia da `start`) il brano con il decoder giusto per il formato.
    fn load_at_track(&mut self, track: &Track, start: Duration) -> Result<(), PlayerError> {
        if !self.fade_in_pending {
            self.finish_fade();
        }
        if !track.path.exists() {
            return Err(PlayerError::MissingFile);
        }
        let ext = ext_of(&track.path);

        if OPUS_EXTS.contains(&ext.as_str()) {
            let src = OpusSource::open(&track.path, track.duration, start)?;
            self.attach(src, track.duration, start);
            return Ok(());
        }

        if WMA_EXTS.contains(&ext.as_str()) {
            #[cfg(windows)]
            {
                let src = MfSource::open(&track.path, track.duration, start)?;
                self.attach(src, track.duration, start);
                return Ok(());
            }
            #[cfg(not(windows))]
            {
                let src = FfmpegSource::open(&track.path, track.duration, start)
                    .map_err(|_| PlayerError::CodecMissing)?;
                self.attach(src, track.duration, start);
                return Ok(());
            }
        }

        // Formati diretti tramite Symphonia (tutti i codec abilitati).
        match SymphoniaSource::open(&track.path, track.duration, start) {
            Ok(src) => {
                let duration = src.duration;
                self.attach(src, duration, start);
                Ok(())
            }
            Err(_) => {
                #[cfg(windows)]
                {
                    if let Ok(src) = MfSource::open(&track.path, track.duration, start) {
                        self.attach(src, track.duration, start);
                        return Ok(());
                    }
                }
                // Ultimo ripiego: ffmpeg se l'utente ce l'ha, altrimenti errore chiaro.
                let src = FfmpegSource::open(&track.path, track.duration, start)?;
                self.attach(src, track.duration, start);
                Ok(())
            }
        }
    }

    fn load(&mut self, track: &Track) -> Result<(), PlayerError> {
        self.load_at_track(track, Duration::ZERO)
    }

    /// Dissolvenza incrociata vera: il brano corrente passa sul canale
    /// temporaneo e sfuma, il nuovo parte subito sul canale principale
    /// salendo da zero. Se il nuovo brano non si carica, il corrente
    /// resta dov'era e continua a suonare (nessun salto, nessun silenzio).
    fn crossfade_to(&mut self, track: &Track, fade: Duration) -> Result<(), PlayerError> {
        self.finish_fade();
        let old = self.sink.take();
        self.fade_in_pending = true;
        let result = self.load_at_track(track, Duration::ZERO);
        self.fade_in_pending = false;
        match result {
            Ok(()) => {
                self.fade_out = old;
                self.fade_total = fade;
                self.fade_elapsed = Duration::ZERO;
                if let Some(sink) = &self.sink {
                    sink.set_volume(0.0);
                }
                Ok(())
            }
            Err(e) => {
                self.sink = old;
                Err(e)
            }
        }
    }

    /// Ricerca diretta nel decoder corrente. Ritorna false se non supportata.
    fn try_seek(&mut self, target: Duration) -> bool {
        // Cercare un punto durante la dissolvenza la chiude pulita.
        self.finish_fade();
        match self.sink.as_mut() {
            Some(sink) => {
                if sink.try_seek(target).is_ok() {
                    self.played = target;
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    fn set_speed(&mut self, speed: f32) {
        if let Some(sink) = &self.sink {
            sink.set_speed(speed);
        }
    }

    /// Volume temporaneo da scratch: fattore sul volume dell'utente.
    /// Con fattore 1 ripristina il volume normale. La dissolvenza è
    /// già chiusa quando lo scratch parte, quindi tocca solo il canale
    /// principale.
    fn set_scratch_gain(&mut self, factor: f32) {
        if let Some(sink) = &self.sink {
            sink.set_volume(self.volume * factor.clamp(0.0, 1.0));
        }
    }

    fn set_paused(&mut self, paused: bool) {
        if let Some(sink) = &self.sink {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }

    fn has_sink(&self) -> bool {
        self.sink.is_some()
    }

    fn toggle(&mut self) {
        // Pausa/ripresa agiscono su entrambi i canali della dissolvenza.
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                if let Some(out) = &self.fade_out {
                    out.play();
                }
            } else {
                sink.pause();
                if let Some(out) = &self.fade_out {
                    out.pause();
                }
            }
        }
    }

    fn is_playing(&self) -> bool {
        self.sink
            .as_ref()
            .map_or(false, |s| !s.is_paused() && !s.empty())
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn is_paused(&self) -> bool {
        self.sink
            .as_ref()
            .map_or(false, |s| s.is_paused() && !s.empty())
    }

    fn is_finished(&self) -> bool {
        self.sink.as_ref().map_or(false, |s| s.empty())
    }
}

// ---------------------------------------------------------------------------
// Controllo aggiornamenti (come PDF Reader CP: curl di sistema, zero dipendenze)
// ---------------------------------------------------------------------------

enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(String),
    Failed,
}

fn parse_version(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split('.')
        .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

fn is_newer(remote: &str, local: &str) -> bool {
    let r = parse_version(remote);
    let l = parse_version(local);
    for i in 0..r.len().max(l.len()) {
        let (a, b) = (
            r.get(i).copied().unwrap_or(0),
            l.get(i).copied().unwrap_or(0),
        );
        if a != b {
            return a > b;
        }
    }
    false
}

/// Controlla l'ultima release su GitHub in un thread separato.
/// Nessuna telemetria: una sola richiesta, solo quando l'utente preme il pulsante.
fn spawn_update_check(tx: Sender<UpdateState>) {
    std::thread::spawn(move || {
        let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
        let mut cmd = Command::new(curl);
        cmd.args([
            "-s",
            "-m",
            "10",
            "-H",
            "User-Agent: LettoreMusicaleCP",
            "-H",
            "Accept: application/vnd.github+json",
            UPDATE_API,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("LD_LIBRARY_PATH");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let state = match cmd.output() {
            Ok(out) if out.status.success() => {
                let body = String::from_utf8_lossy(&out.stdout);
                match body
                    .split("\"tag_name\"")
                    .nth(1)
                    .and_then(|rest| rest.split('"').nth(1))
                {
                    Some(tag) if is_newer(tag, VERSION) => {
                        UpdateState::Available(tag.trim_start_matches('v').to_string())
                    }
                    Some(_) => UpdateState::UpToDate,
                    None => UpdateState::Failed,
                }
            }
            _ => UpdateState::Failed,
        };
        let _ = tx.send(state);
    });
}

// ---------------------------------------------------------------------------
// Anteprima nella barra delle applicazioni (solo Windows)
//
// Scelta di Jos: passando il mouse sull'icona in barra si deve vedere SOLO
// nome della traccia e artista, mai l'interfaccia del programma.
// Usiamo la miniatura "iconica" di DWM (DWMWA_FORCE_ICONIC_REPRESENTATION +
// DWMWA_HAS_ICONIC_BITMAP): Windows chiede la bitmap con
// WM_DWMSENDICONICTHUMBNAIL / WM_DWMSENDICONICLIVEPREVIEWBITMAP e noi la
// disegniamo con titolo e artista sul fondo del tema. A ogni cambio brano
// DwmInvalidateIconicBitmaps fa ridisegnare l'anteprima.
// ---------------------------------------------------------------------------

/// Sfondo della mini anteprima nella barra delle applicazioni (RGBA,
/// w*h*4 byte): con la copertina la usa attenuata, leggermente sfocata
/// e con un velo più scuro al centro, così titolo e artista restano
/// leggibili; senza copertina, colori sfumati coerenti col tema.
/// Funzione pura e multipiattaforma: la usa la bitmap DWM su Windows
/// ed è coperta da test.
#[cfg_attr(not(windows), allow(dead_code))]
fn thumbnail_background(w: u32, h: u32, dark: bool, cover: Option<&[u8]>, accent: (u8, u8, u8)) -> Vec<u8> {
    let (w, h) = (w.max(1), h.max(1));
    if let Some(bytes) = cover {
        if let Ok(img) = image::load_from_memory(bytes) {
            let img = img
                .resize_to_fill(w, h, image::imageops::FilterType::Triangle)
                .to_rgb8();
            let sigma = (w.min(h) as f32 / 48.0).max(1.0);
            let img = image::imageops::blur(&img, sigma);
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                // Velo: più scuro verso il centro, dove sta il testo.
                let veil = 0.62 - 0.22 * (std::f32::consts::PI * y as f32 / h as f32).sin();
                for x in 0..w {
                    let px = img.get_pixel(x, y).0;
                    let gray = (px[0] as f32 * 0.3 + px[1] as f32 * 0.59 + px[2] as f32 * 0.11) as u8;
                    for c in 0..3 {
                        // Desatura un poco e attenua: sfondo, non protagonista.
                        let mixed = px[c] as f32 * 0.75 + gray as f32 * 0.25;
                        out.push((mixed * veil).clamp(0.0, 255.0) as u8);
                    }
                    out.push(255);
                }
            }
            return out;
        }
    }
    // Senza copertina: gradiente diagonale a tre colori con due aloni.
    // Gradiente dal colore tema scelto.
    let (ar, ag, ab) = (accent.0 as f32, accent.1 as f32, accent.2 as f32);
    let stops: [(f32, f32, f32); 3] = if dark {
        [
            (ar * 0.16, ag * 0.16, ab * 0.22),
            (ar * 0.42, ag * 0.34, ab * 0.55),
            (ar * 0.14, ag * 0.38, ab * 0.42),
        ]
    } else {
        [
            (255.0 - (255.0 - ar) * 0.22, 255.0 - (255.0 - ag) * 0.22, 255.0 - (255.0 - ab) * 0.22),
            (255.0 - (255.0 - ar) * 0.38, 255.0 - (255.0 - ag) * 0.38, 255.0 - (255.0 - ab) * 0.38),
            (255.0 - (255.0 - ar) * 0.28, 255.0 - (255.0 - ag) * 0.28, 255.0 - (255.0 - ab) * 0.28),
        ]
    };
    let lerp = |a: (f32, f32, f32), b: (f32, f32, f32), t: f32| {
        (
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            a.2 + (b.2 - a.2) * t,
        )
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let t = (x as f32 / w as f32) * 0.62 + (y as f32 / h as f32) * 0.38;
            let (mut r, mut g, mut b) = if t < 0.5 {
                lerp(stops[0], stops[1], t * 2.0)
            } else {
                lerp(stops[1], stops[2], (t - 0.5) * 2.0)
            };
            // Aloni morbidi agli angoli, come gli effetti a schermo intero.
            for (cx, cy, strength) in [(0.12f32, 0.15f32, 26.0f32), (0.9, 0.85, 20.0)] {
                let dx = x as f32 / w as f32 - cx;
                let dy = y as f32 / h as f32 - cy;
                let glow = strength * (-(dx * dx + dy * dy) * 6.0).exp();
                if dark {
                    r += glow;
                    g += glow * 0.7;
                    b += glow * 1.2;
                } else {
                    r -= glow * 0.4;
                    g -= glow * 0.2;
                    b += glow * 0.3;
                }
            }
            out.push(r.clamp(0.0, 255.0) as u8);
            out.push(g.clamp(0.0, 255.0) as u8);
            out.push(b.clamp(0.0, 255.0) as u8);
            out.push(255);
        }
    }
    out
}

/// Misura iniziale del titolo nella mini anteprima, come frazione
/// dell'altezza richiesta da Windows. Senza traccia il nome del
/// programma va più piccolo: prima usava la misura grande dei titoli
/// senza artista, basata solo sull'altezza, e in un'anteprima stretta
/// andava a capo tre volte venendo tagliato in basso. La misura finale
/// viene poi ridotta finché il testo misurato sta nel rettangolo.
#[cfg_attr(not(windows), allow(dead_code))]
fn thumbnail_title_fraction(has_track: bool, has_artist: bool) -> f32 {
    if !has_track {
        0.19
    } else if has_artist {
        0.24
    } else {
        0.29
    }
}

#[cfg(windows)]
mod thumbnail {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use windows::core::HSTRING;
    use std::path::PathBuf;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, RECT,
        WPARAM,
    };
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::Graphics::Dwm::{
        DwmInvalidateIconicBitmaps, DwmSetIconicLivePreviewBitmap, DwmSetIconicThumbnail,
        DwmSetWindowAttribute, DWMWA_FORCE_ICONIC_REPRESENTATION, DWMWA_HAS_ICONIC_BITMAP,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC,
        DeleteObject, DrawTextW, FillRect, SelectObject, SetBkMode, SetTextColor, BITMAPINFO,
        BITMAPINFOHEADER, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER,
        DT_WORDBREAK, HBITMAP, RGBQUAD, TRANSPARENT,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, CallWindowProcW, FindWindowW, GetCursorPos, GetWindowRect,
        SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWLP_WNDPROC, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_SHOWWINDOW, SW_RESTORE, WM_COPYDATA, WNDPROC,
    };

    const WM_DWMSENDICONICTHUMBNAIL: u32 = 0x0323;
    const WM_DWMSENDICONICLIVEPREVIEWBITMAP: u32 = 0x0326;

    /// (titolo, artista, tema scuro, copertina, traccia presente).
    static INFO: OnceLock<Mutex<(String, String, bool, Option<Vec<u8>>, bool, (u8, u8, u8))>> = OnceLock::new();
    static OLD_PROC: AtomicIsize = AtomicIsize::new(0);
    static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
    /// File inoltrati da una seconda istanza (doppio clic / Apri con /
    /// Aggiungi file alla riproduzione mentre il programma è già in esecuzione), in
    /// attesa nell'interfaccia. Il bool è vero per la coda: quei brani
    /// vanno in fondo alla playlist senza domande e senza interrompere.
    static INCOMING: OnceLock<Mutex<Vec<(bool, Vec<PathBuf>)>>> = OnceLock::new();
    /// Contesto egui per svegliare l'interfaccia quando arriva una coda
    /// senza portare la finestra in primo piano.
    static CTX: OnceLock<egui::Context> = OnceLock::new();
    /// Firme dei messaggi WM_COPYDATA: apertura normale e coda.
    const COPYDATA_MAGIC: usize = 0x4C4D4350; // "LMCP"
    const COPYDATA_MAGIC_QUEUE: usize = 0x4C4D4351; // "LMCQ"

    pub fn set_ctx(ctx: egui::Context) {
        let _ = CTX.set(ctx);
    }

    fn incoming_slot() -> &'static Mutex<Vec<(bool, Vec<PathBuf>)>> {
        INCOMING.get_or_init(|| Mutex::new(Vec::new()))
    }

    /// Percorsi arrivati da altre istanze, da gestire nell'interfaccia.
    pub fn take_incoming() -> Vec<(bool, Vec<PathBuf>)> {
        incoming_slot()
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }

    /// Codifica i percorsi per WM_COPYDATA: UTF-16, separati da NUL,
    /// con NUL finale. Funzione pura, coperta da test.
    pub fn encode_paths(paths: &[PathBuf]) -> Vec<u16> {
        let mut out = Vec::new();
        for path in paths {
            out.extend(path.to_string_lossy().encode_utf16());
            out.push(0);
        }
        out.push(0);
        out
    }

    /// Decodifica i percorsi ricevuti con WM_COPYDATA.
    pub fn decode_paths(data: &[u16]) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        let mut start = 0usize;
        for (i, unit) in data.iter().enumerate() {
            if *unit == 0 {
                if i > start {
                    paths.push(PathBuf::from(String::from_utf16_lossy(&data[start..i])));
                }
                start = i + 1;
            }
        }
        paths
    }

    /// True se siamo la prima istanza (mutex nominato). L'handle resta
    /// aperto per tutta la vita del processo, di proposito.
    pub fn claim_single_instance() -> bool {
        unsafe {
            match CreateMutexW(None, false, &HSTRING::from("LettoreMusicaleCP.SingleInstance")) {
                Ok(handle) => {
                    if GetLastError() == ERROR_ALREADY_EXISTS {
                        let _ = CloseHandle(handle);
                        false
                    } else {
                        true
                    }
                }
                // Se il mutex non si crea, meglio partire che non partire.
                Err(_) => true,
            }
        }
    }

    /// Inoltra i file all'istanza già in esecuzione e la porta in primo
    /// piano. False se la finestra non si trova (istanza appena partita
    /// o già chiusa): in quel caso il chiamante parte normalmente.
    pub fn forward_to_existing(paths: &[PathBuf], queue: bool) -> bool {
        unsafe {
            let mut hwnd = None;
            for _ in 0..40 {
                for title in ["Lettore musicale CP", "Music Player CP"] {
                    if let Ok(found) = FindWindowW(None, &HSTRING::from(title)) {
                        if !found.is_invalid() {
                            hwnd = Some(found);
                            break;
                        }
                    }
                }
                if hwnd.is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let Some(hwnd) = hwnd else {
                return false;
            };
            if !paths.is_empty() {
                let mut data = encode_paths(paths);
                let cds = COPYDATASTRUCT {
                    dwData: if queue {
                        COPYDATA_MAGIC_QUEUE
                    } else {
                        COPYDATA_MAGIC
                    },
                    cbData: (data.len() * 2) as u32,
                    lpData: data.as_mut_ptr() as *mut core::ffi::c_void,
                };
                SendMessageW(
                    hwnd,
                    WM_COPYDATA,
                    WPARAM(0),
                    LPARAM(&cds as *const COPYDATASTRUCT as isize),
                );
            }
            if !queue {
                // Apertura normale: finestra in primo piano. Per la
                // coda no: i brani entrano in fondo in silenzio, anche
                // con selezione multipla niente finestre a raffica.
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
            true
        }
    }

    fn info_slot() -> &'static Mutex<(String, String, bool, Option<Vec<u8>>, bool, (u8, u8, u8))> {
        INFO.get_or_init(|| {
            Mutex::new((
                "Lettore Musicale CP".to_string(),
                String::new(),
                true,
                None,
                false,
                (58, 140, 235),
            ))
        })
    }

    /// True se il pulsante sinistro è stato rilasciato con il cursore
    /// dentro la finestra: usato come ripiego quando l'evento di rilascio
    /// dei file trascinati non arriva a egui.
    pub fn drop_released_inside() -> bool {
        let hwnd_raw = HWND_RAW.load(Ordering::SeqCst);
        if hwnd_raw == 0 {
            return false;
        }
        unsafe {
            if GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 {
                return false; // pulsante ancora premuto: trascinamento in corso
            }
            let mut cursor = windows::Win32::Foundation::POINT::default();
            let mut rect = RECT::default();
            let hwnd = HWND(hwnd_raw as *mut _);
            if GetCursorPos(&mut cursor).is_err() || GetWindowRect(hwnd, &mut rect).is_err() {
                return false;
            }
            cursor.x >= rect.left
                && cursor.x < rect.right
                && cursor.y >= rect.top
                && cursor.y < rect.bottom
        }
    }

    /// Aggiorna traccia/artista e fa ridisegnare l'anteprima da DWM.
    pub fn set_info(
        title: String,
        artist: String,
        dark: bool,
        cover: Option<Vec<u8>>,
        has_track: bool,
        accent: (u8, u8, u8),
    ) {
        if let Ok(mut slot) = info_slot().lock() {
            if *slot == (title.clone(), artist.clone(), dark, cover.clone(), has_track, accent) {
                return;
            }
            *slot = (title, artist, dark, cover, has_track, accent);
        }
        let hwnd = HWND_RAW.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                let _ = DwmInvalidateIconicBitmaps(HWND(hwnd as *mut _));
            }
        }
    }

    fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    /// Disegna la bitmap richiesta da DWM: solo titolo e artista, centrati,
    /// su sfondo copertina attenuata o colori sfumati. Niente interfaccia.
    unsafe fn make_bitmap(target_w: i32, target_h: i32) -> Option<HBITMAP> {
        let (title, artist, dark, cover, has_track, accent_rgb) =
            info_slot().lock().ok()?.clone();
        let (tw, th) = (target_w.max(80), target_h.max(50));

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: tw,
                biHeight: -th, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0, // BI_RGB
                ..Default::default()
            },
            bmiColors: [RGBQUAD::default()],
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &mut info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            let _ = DeleteObject(bitmap);
            return None;
        }
        let old_bitmap = SelectObject(dc, bitmap);

        // Sfondo: copertina attenuata/sfocata se c'è, altrimenti colori
        // sfumati. Scriviamo i pixel direttamente nella DIB (BGRA).
        let has_cover = cover.is_some();
        if !bits.is_null() {
            let bg = super::thumbnail_background(
                tw as u32,
                th as u32,
                dark,
                cover.as_deref(),
                accent_rgb,
            );
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (tw * th * 4) as usize);
            for (d, s) in dst.chunks_exact_mut(4).zip(bg.chunks_exact(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 255;
            }
        }
        // Sottile barra di accento in alto.
        let accent = CreateSolidBrush(rgb(accent_rgb.0, accent_rgb.1, accent_rgb.2));
        let bar = RECT {
            left: 0,
            top: 0,
            right: tw,
            bottom: (th / 36).max(3),
        };
        FillRect(dc, &bar, accent);
        let _ = DeleteObject(accent);

        // Testo bianco sulla copertina o sul gradiente scuro; scuro solo
        // sul gradiente chiaro senza copertina.
        let (fg, muted) = if dark || has_cover {
            (rgb(245, 247, 250), rgb(205, 212, 222))
        } else {
            (rgb(25, 28, 34), rgb(80, 88, 100))
        };

        SetBkMode(dc, TRANSPARENT);
        let pad = (tw / 14).max(8);
        let has_artist = !artist.trim().is_empty();

        // Titolo in grassetto. Senza traccia il nome del programma va
        // più piccolo e centrato; con traccia misure invariate. In
        // ogni caso la misura viene ridotta finché il testo misurato
        // (con le sue andate a capo) sta nel rettangolo: la sola
        // proporzione con l'altezza tagliava i titoli nelle anteprime
        // strette, come il nome del programma senza brano.
        let mut title_rect = RECT {
            left: pad,
            top: if has_artist {
                th / 8
            } else if has_track {
                th / 5
            } else {
                th * 7 / 25
            },
            right: tw - pad,
            bottom: if has_artist {
                th * 5 / 8
            } else if has_track {
                th * 4 / 5
            } else {
                th * 18 / 25
            },
        };
        let make_title_font = |px: i32| {
            CreateFontW(
                -px.max(10),
                0,
                0,
                0,
                700, // grassetto
                0,
                0,
                0,
                1, // DEFAULT_CHARSET
                0,
                0,
                5, // CLEARTYPE_QUALITY
                0,
                &HSTRING::from("Segoe UI"),
            )
        };
        let mut title_h =
            (th as f32 * super::thumbnail_title_fraction(has_track, has_artist)) as i32;
        if !has_track {
            // Anche un tetto legato alla larghezza: nelle anteprime
            // strette è lei a decidere quante righe servono.
            title_h = title_h.min(tw / 9);
        }
        title_h = title_h.max(10);
        let font = loop {
            let font = make_title_font(title_h);
            let previous = SelectObject(dc, font);
            let mut measure = title_rect;
            let mut probe: Vec<u16> = title.encode_utf16().collect();
            DrawTextW(
                dc,
                &mut probe,
                &mut measure,
                DT_CENTER | DT_WORDBREAK | DT_CALCRECT,
            );
            SelectObject(dc, previous);
            let fits = measure.bottom - measure.top <= title_rect.bottom - title_rect.top;
            if fits || title_h <= 10 {
                break font;
            }
            let _ = DeleteObject(font);
            title_h = (title_h * 9 / 10).max(10);
        };
        let old_font = SelectObject(dc, font);
        let mut title_w: Vec<u16> = title.encode_utf16().collect();
        if dark || has_cover {
            // Ombra leggera: il testo resta leggibile sulla copertina.
            SetTextColor(dc, rgb(0, 0, 0));
            let mut shadow = title_rect;
            shadow.left += 2;
            shadow.right += 2;
            shadow.top += 2;
            shadow.bottom += 2;
            DrawTextW(
                dc,
                &mut title_w,
                &mut shadow,
                DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS,
            );
        }
        SetTextColor(dc, fg);
        DrawTextW(
            dc,
            &mut title_w,
            &mut title_rect,
            DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old_font);
        let _ = DeleteObject(font);

        // Artista: piu piccolo e attenuato, una riga.
        if has_artist {
            let artist_h = (th as f32 * 0.16) as i32;
            let font = CreateFontW(
                -artist_h.max(10),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                &HSTRING::from("Segoe UI"),
            );
            let old_font = SelectObject(dc, font);
            let mut artist_rect = RECT {
                left: pad,
                top: th * 5 / 8,
                right: tw - pad,
                bottom: th - th / 10,
            };
            let mut artist_w: Vec<u16> = artist.encode_utf16().collect();
            if dark || has_cover {
                SetTextColor(dc, rgb(0, 0, 0));
                let mut shadow = artist_rect;
                shadow.left += 1;
                shadow.right += 1;
                shadow.top += 1;
                shadow.bottom += 1;
                DrawTextW(
                    dc,
                    &mut artist_w,
                    &mut shadow,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
            }
            SetTextColor(dc, muted);
            DrawTextW(
                dc,
                &mut artist_w,
                &mut artist_rect,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
            SelectObject(dc, old_font);
            let _ = DeleteObject(font);
        }

        SelectObject(dc, old_bitmap);
        let _ = DeleteDC(dc);
        Some(bitmap)
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_DWMSENDICONICTHUMBNAIL => {
                // Attenzione: x e y sono invertiti in questo messaggio.
                let width = ((lparam.0 >> 16) & 0xffff) as i32;
                let height = (lparam.0 & 0xffff) as i32;
                if let Some(bitmap) = make_bitmap(width, height) {
                    let _ = DwmSetIconicThumbnail(hwnd, bitmap, 0);
                    let _ = DeleteObject(bitmap);
                }
                LRESULT(0)
            }
            WM_DWMSENDICONICLIVEPREVIEWBITMAP => {
                if let Some(bitmap) = make_bitmap(560, 320) {
                    let _ = DwmSetIconicLivePreviewBitmap(hwnd, bitmap, None, 0);
                    let _ = DeleteObject(bitmap);
                }
                LRESULT(0)
            }
            WM_COPYDATA => {
                // File inoltrati da una seconda istanza: accodali per
                // l'interfaccia, che chiederà aggiungi o nuova playlist.
                let cds = &*(lparam.0 as *const COPYDATASTRUCT);
                let is_queue = cds.dwData == COPYDATA_MAGIC_QUEUE;
                if (is_queue || cds.dwData == COPYDATA_MAGIC)
                    && !cds.lpData.is_null()
                    && cds.cbData >= 2
                {
                    let units = std::slice::from_raw_parts(
                        cds.lpData as *const u16,
                        (cds.cbData / 2) as usize,
                    );
                    let paths = decode_paths(units);
                    if !paths.is_empty() {
                        if let Ok(mut incoming) = incoming_slot().lock() {
                            incoming.push((is_queue, paths));
                        }
                        if let Some(ctx) = CTX.get() {
                            ctx.request_repaint();
                        }
                    }
                }
                LRESULT(1)
            }
            _ => {
                let old = OLD_PROC.load(Ordering::SeqCst);
                let proc: WNDPROC = std::mem::transmute(old);
                CallWindowProcW(proc, hwnd, msg, wparam, lparam)
            }
        }
    }

    /// Salvaschermo in primo piano: porta la finestra sopra tutte le
    /// altre (HWND_TOPMOST) e le dà il fuoco, così copre anche le app
    /// aperte sopra Lettore Musicale CP. All'uscita ripristina il
    /// livello normale (HWND_NOTOPMOST): la finestra non resta mai
    /// sempre in primo piano. `activate` è vero all'entrata; i
    /// richiami successivi (winit applica lo schermo intero con un
    /// attimo di ritardo e potrebbe rimettere la finestra sotto)
    /// riasseriscono solo l'ordine Z senza rubare il fuoco.
    pub fn set_screensaver_foreground(on: bool, activate: bool) {
        let hwnd_raw = HWND_RAW.load(Ordering::SeqCst);
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut _);
            let insert_after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
            if !activate {
                flags |= SWP_NOACTIVATE;
            }
            let _ = SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, flags);
            if on && activate {
                let _ = BringWindowToTop(hwnd);
                // SetForegroundWindow può essere rifiutata dalle
                // regole anti-furto del fuoco di Windows: con
                // HWND_TOPMOST la finestra copre comunque lo schermo,
                // che è ciò che serve al salvaschermo.
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    /// Ancora dell'avanzamento barra applicazioni: stato, posizione e
    /// durata all'istante `since`. Un thread leggero la legge e
    /// aggiorna la barra nativa (ITaskbarList3, come la copia file
    /// di Esplora file) anche a finestra minimizzata, estrapolando
    /// la posizione mentre suona; l'interfaccia ri-ancora a ogni
    /// cambio di stato/brano/seek e circa una volta al secondo.
    struct ProgressAnchor {
        progress: super::TaskbarProgress,
        played: std::time::Duration,
        duration: Option<std::time::Duration>,
        since: std::time::Instant,
    }

    static PROGRESS: OnceLock<Mutex<ProgressAnchor>> = OnceLock::new();
    static PROGRESS_THREAD: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    fn progress_slot() -> &'static Mutex<ProgressAnchor> {
        PROGRESS.get_or_init(|| {
            Mutex::new(ProgressAnchor {
                progress: super::TaskbarProgress::Hidden,
                played: std::time::Duration::ZERO,
                duration: None,
                since: std::time::Instant::now(),
            })
        })
    }

    /// Nuova ancora di avanzamento dall'interfaccia.
    pub fn set_progress(
        progress: super::TaskbarProgress,
        played: std::time::Duration,
        duration: Option<std::time::Duration>,
    ) {
        if let Ok(mut slot) = progress_slot().lock() {
            *slot = ProgressAnchor {
                progress,
                played,
                duration,
                since: std::time::Instant::now(),
            };
        }
    }

    /// Thread barra applicazioni: crea ITaskbarList3 una volta e
    /// applica lo stato solo quando cambia davvero (stato o valore
    /// di almeno 2 millesimi), circa 4 controlli al secondo: la
    /// barra avanza regolare senza chiamate a raffica.
    fn spawn_progress_thread() {
        if PROGRESS_THREAD.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| unsafe {
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER,
                COINIT_APARTMENTTHREADED,
            };
            use windows::Win32::UI::Shell::{
                ITaskbarList3, TaskbarList, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL,
                TBPF_PAUSED,
            };
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let taskbar: Option<ITaskbarList3> =
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok();
            let Some(taskbar) = taskbar else {
                return;
            };
            let _ = taskbar.HrInit();
            let mut applied: Option<super::TaskbarProgress> = None;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let hwnd_raw = HWND_RAW.load(Ordering::SeqCst);
                if hwnd_raw == 0 {
                    continue;
                }
                let current = {
                    let Ok(slot) = progress_slot().lock() else {
                        continue;
                    };
                    match slot.progress {
                        super::TaskbarProgress::Normal(_) => {
                            // Estrapola dalla posizione ancorata: la
                            // barra avanza anche a finestra
                            // minimizzata o senza ridisegni.
                            let played = slot.played + slot.since.elapsed();
                            super::taskbar_progress(
                                true,
                                false,
                                true,
                                false,
                                false,
                                played,
                                slot.duration,
                                None,
                            )
                        }
                        other => other,
                    }
                };
                let changed = match (applied, current) {
                    (None, _) => true,
                    (Some(a), b) if std::mem::discriminant(&a) != std::mem::discriminant(&b) => {
                        true
                    }
                    (Some(super::TaskbarProgress::Normal(x)), super::TaskbarProgress::Normal(y))
                    | (Some(super::TaskbarProgress::Paused(x)), super::TaskbarProgress::Paused(y)) => {
                        x.abs_diff(y) >= 2
                    }
                    _ => false,
                };
                if !changed {
                    continue;
                }
                applied = Some(current);
                let hwnd = HWND(hwnd_raw as *mut _);
                match current {
                    super::TaskbarProgress::Hidden => {
                        let _ = taskbar.SetProgressState(hwnd, TBPF_NOPROGRESS);
                    }
                    super::TaskbarProgress::Indeterminate => {
                        let _ = taskbar.SetProgressState(hwnd, TBPF_INDETERMINATE);
                    }
                    super::TaskbarProgress::Normal(v) => {
                        let _ = taskbar.SetProgressState(hwnd, TBPF_NORMAL);
                        let _ = taskbar.SetProgressValue(hwnd, u64::from(v), 1000);
                    }
                    super::TaskbarProgress::Paused(v) => {
                        let _ = taskbar.SetProgressValue(hwnd, u64::from(v), 1000);
                        let _ = taskbar.SetProgressState(hwnd, TBPF_PAUSED);
                    }
                }
            }
        });
    }

    /// Installa l'anteprima personalizzata sulla finestra principale.
    pub fn install(hwnd_raw: isize) {
        if hwnd_raw == 0 || OLD_PROC.load(Ordering::SeqCst) != 0 {
            return;
        }
        HWND_RAW.store(hwnd_raw, Ordering::SeqCst);
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut _);
            let old = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, wnd_proc as *const () as usize as isize);
            OLD_PROC.store(old, Ordering::SeqCst);
            let yes: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_HAS_ICONIC_BITMAP,
                &yes as *const i32 as *const core::ffi::c_void,
                4,
            );
            spawn_progress_thread();
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_FORCE_ICONIC_REPRESENTATION,
                &yes as *const i32 as *const core::ffi::c_void,
                4,
            );
        }
    }
}


// ---------------------------------------------------------------------------
// Icone abbinate al tema colore (solo Windows, solo per-utente)
// ---------------------------------------------------------------------------

/// Voce tasto destro «Aggiungi file alla riproduzione Lettore
/// Musicale CP»: l'installer la registra, ma se per qualche motivo
/// manca (installazione vecchia, chiavi perse, percorso cambiato) la
/// versione installata la ripristina da sola all'avvio nel registro
/// per-utente. Solo se accanto all'eseguibile c'e la cartella icons\
/// della versione installata: la portable a singolo file non registra
/// nulla. Non cambia il programma predefinito. Su Windows 11 la voce
/// classica sta in «Mostra altre opzioni».
#[cfg(windows)]
mod context_menu {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
        REG_VALUE_TYPE,
    };
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    pub const LABEL: &str = "Aggiungi file alla riproduzione Lettore Musicale CP";
    pub const EXTENSIONS: [&str; 20] = [
        ".mp3", ".mp2", ".flac", ".wav", ".wave", ".ogg", ".oga", ".opus", ".m4a", ".aac",
        ".alac", ".wma", ".aif", ".aiff", ".caf", ".mka", ".webm", ".mp4", ".m3u8", ".m3u",
    ];

    fn read_default(subkey: &str) -> Option<String> {
        unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(subkey),
                0,
                KEY_QUERY_VALUE,
                &mut key,
            )
            .is_err()
            {
                return None;
            }
            let mut kind = REG_VALUE_TYPE::default();
            let mut len = 0u32;
            let sized = RegQueryValueExW(
                key,
                PCWSTR::null(),
                None,
                Some(&mut kind),
                None,
                Some(&mut len),
            );
            if sized.is_err() || len == 0 {
                let _ = RegCloseKey(key);
                return None;
            }
            let mut buf = vec![0u8; len as usize];
            let read = RegQueryValueExW(
                key,
                PCWSTR::null(),
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr()),
                Some(&mut len),
            );
            let _ = RegCloseKey(key);
            if read.is_err() {
                return None;
            }
            let wide: Vec<u16> = buf[..len as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&c| c != 0)
                .collect();
            Some(String::from_utf16_lossy(&wide))
        }
    }

    fn set_value(subkey: &str, name: Option<&str>, value: &str) {
        unsafe {
            let mut key = HKEY::default();
            let created = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(subkey),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            );
            if created.is_ok() {
                let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
                let bytes =
                    std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let name_wide: Vec<u16> = name
                    .map(|n| n.encode_utf16().chain([0]).collect())
                    .unwrap_or_default();
                let name_ptr = if name.is_some() {
                    PCWSTR(name_wide.as_ptr())
                } else {
                    PCWSTR::null()
                };
                let _ = RegSetValueExW(key, name_ptr, 0, REG_SZ, Some(bytes));
                let _ = RegCloseKey(key);
            }
        }
    }

    pub fn ensure() {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Some(dir) = exe.parent() else { return };
        if !dir.join("icons").is_dir() {
            return; // portable: niente registro
        }
        let command = format!("\"{}\" --coda \"%1\"", exe.display());
        let icon = format!("{},0", exe.display());
        let mut targets: Vec<String> = EXTENSIONS
            .iter()
            .map(|ext| {
                format!(
                    "Software\\Classes\\SystemFileAssociations\\{ext}\\shell\\LettoreMusicaleCPQueue"
                )
            })
            .collect();
        targets.push(
            "Software\\Classes\\Directory\\shell\\LettoreMusicaleCPQueue".to_string(),
        );
        // Se comando ed etichetta sono gia giusti non toccare nulla.
        let probe = format!("{}\\command", targets[0]);
        if read_default(&probe).as_deref() == Some(command.as_str())
            && read_default(&targets[0]).as_deref() == Some(LABEL)
        {
            return;
        }
        for verb in &targets {
            set_value(verb, None, LABEL);
            set_value(verb, Some("MUIVerb"), LABEL);
            set_value(verb, Some("Icon"), &icon);
            set_value(verb, Some("Position"), "Top");
            set_value(&format!("{verb}\\command"), None, &command);
        }
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }
}

/// Aggiorna icona dei file audio/playlist associati e dei collegamenti
/// utente (Desktop e menu Start) con la variante colore installata in
/// `icons\` accanto all'eseguibile. Solo registro per-utente (HKCU) e
/// collegamenti dell'utente: niente permessi amministratore, niente
/// cambio di programma predefinito. Se le icone non ci sono (portable
/// a singolo file) non tocca nulla. L'icona incorporata nell'eseguibile
/// resta quella azzurra: cambia solo reinstallando; quella della
/// finestra/barra applicazioni cambia subito dal programma.
#[cfg(windows)]
mod theme_icons {
    use std::path::PathBuf;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::UI::Shell::{
        SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    };

    fn icons_dir() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?.join("icons");
        dir.is_dir().then_some(dir)
    }

    fn set_default_icon(progid: &str, icon_path: &std::path::Path) {
        let subkey = format!("Software\\Classes\\{progid}\\DefaultIcon");
        let value = format!("{},0", icon_path.display());
        unsafe {
            let mut key = HKEY::default();
            let created = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(subkey.as_str()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            );
            if created.is_ok() {
                let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
                let bytes = std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * 2,
                );
                let _ = RegSetValueExW(key, PCWSTR::null(), 0, REG_SZ, Some(bytes));
                let _ = RegCloseKey(key);
            }
        }
    }

    /// Aggiorna l'icona di un collegamento .lnk dell'utente via COM.
    fn set_shortcut_icon(link: &std::path::Path, icon_path: &std::path::Path) {
        use windows::core::Interface;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile,
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        if !link.is_file() {
            return;
        }
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let result = (|| -> windows::core::Result<()> {
                let shell_link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                let persist: IPersistFile = shell_link.cast()?;
                persist.Load(&HSTRING::from(link.to_string_lossy().as_ref()), windows::Win32::System::Com::STGM(0))?;
                shell_link.SetIconLocation(
                    &HSTRING::from(icon_path.to_string_lossy().as_ref()),
                    0,
                )?;
                persist.Save(&HSTRING::from(link.to_string_lossy().as_ref()), true)?;
                Ok(())
            })();
            let _ = result;
            if init.is_ok() {
                CoUninitialize();
            }
        }
    }

    pub fn apply(accent_idx: usize) {
        let Some(dir) = icons_dir() else {
            return; // portable: niente icone installate, niente registro
        };
        let slug = super::ACCENTS[accent_idx % 6].0;
        let file_icon = dir.join(format!("file-{slug}.ico"));
        let app_icon = dir.join(format!("app-{slug}.ico"));
        if !file_icon.is_file() || !app_icon.is_file() {
            return;
        }
        set_default_icon("LettoreMusicaleCP.audio", &file_icon);
        set_default_icon("LettoreMusicaleCP.playlist", &file_icon);
        // Collegamenti dell'utente: Desktop e menu Start.
        let mut links = Vec::new();
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            links.push(
                PathBuf::from(&profile)
                    .join("Desktop")
                    .join("Lettore Musicale CP.lnk"),
            );
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let programs = PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs");
            links.push(
                programs
                    .join("Lettore Musicale CP")
                    .join("Lettore Musicale CP.lnk"),
            );
            links.push(programs.join("Lettore Musicale CP.lnk"));
        }
        for link in links {
            set_shortcut_icon(&link, &app_icon);
        }
        // Esplora file: aggiorna le icone subito.
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }
}

// ---------------------------------------------------------------------------
// Tema e stile
// ---------------------------------------------------------------------------

fn card_bg(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(28, 30, 36)
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}

fn muted(dark: bool) -> Color32 {
    if dark {
        Color32::from_gray(150)
    } else {
        Color32::from_gray(96)
    }
}

fn apply_style(ctx: &egui::Context, dark: bool, accent_idx: usize) {
    set_accent_idx(accent_idx);
    let mut style = (*ctx.style()).clone();
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    v.panel_fill = if dark {
        Color32::from_rgb(17, 19, 23)
    } else {
        Color32::from_rgb(244, 246, 250)
    };
    v.window_fill = card_bg(dark);
    v.faint_bg_color = if dark {
        Color32::from_rgb(23, 25, 30)
    } else {
        Color32::from_rgb(238, 241, 246)
    };
    v.extreme_bg_color = if dark {
        Color32::from_rgb(41, 44, 52)
    } else {
        Color32::from_rgb(224, 228, 235)
    };
    v.selection.bg_fill = accent();
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = accent();
    v.window_rounding = Rounding::same(14.0);
    v.menu_rounding = Rounding::same(10.0);
    v.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 6.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(70),
    };
    v.popup_shadow = v.window_shadow;

    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(8.0);
    }
    v.widgets.hovered.weak_bg_fill = if dark {
        Color32::from_rgb(43, 46, 55)
    } else {
        Color32::from_rgb(232, 236, 243)
    };
    if !dark {
        // Sul chiaro i pulsanti hanno comunque una linea sottile:
        // si distinguono dallo sfondo senza diventare pesanti.
        v.widgets.inactive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(168, 179, 196));
        v.widgets.hovered.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(138, 153, 175));
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent_deep());
        v.widgets.open.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(138, 153, 175));
    }

    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 4.0);
    style.spacing.slider_width = 120.0;
    style.spacing.scroll.bar_width = 8.0;

    style.text_styles = [
        (egui::TextStyle::Small, FontId::proportional(11.0)),
        (egui::TextStyle::Body, FontId::proportional(14.0)),
        (egui::TextStyle::Button, FontId::proportional(14.0)),
        (egui::TextStyle::Heading, FontId::proportional(20.0)),
        (egui::TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();

    ctx.set_style(style);
}

// ---------------------------------------------------------------------------
// Icone disegnate a codice (non dipendono da font)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Icon {
    Prev,
    Stop,
    Next,
    Solo,
    Playlist,
    Info,
    Repeat,
    Shuffle,
    Volume,
    Fullscreen,
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    active: bool,
    enabled: bool,
    size: f32,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let mut fg = ui.visuals().text_color();
    if !enabled {
        fg = fg.gamma_multiply(0.35);
    }
    if active {
        fg = Color32::WHITE;
    }
    let bg = if active {
        accent()
    } else if enabled && resp.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        Color32::TRANSPARENT
    };

    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(9.0), bg);
    if !ui.visuals().dark_mode && !matches!(icon, Icon::Volume) {
        // Linea sottile sul tema chiaro, delicata ma visibile;
        // più marcata al passaggio del mouse, attenuata se disabilitato.
        let outline = if active {
            accent_deep()
        } else if !enabled {
            Color32::from_rgba_unmultiplied(168, 179, 196, 110)
        } else if resp.hovered() {
            Color32::from_rgb(138, 153, 175)
        } else {
            Color32::from_rgb(168, 179, 196)
        };
        p.rect_stroke(
            rect.shrink(0.5),
            Rounding::same(9.0),
            Stroke::new(1.0_f32, outline),
        );
    }
    let c = rect.center();
    let s = size / 34.0;
    let v = |x: f32, y: f32| c + Vec2::new(x * s, y * s);
    let stroke = Stroke::new(1.6 * s, fg);

    match icon {
        Icon::Prev => {
            p.rect_filled(Rect::from_min_max(v(-9.0, -8.0), v(-7.0, 8.0)), 1.0, fg);
            p.add(egui::Shape::convex_polygon(
                vec![v(-5.0, 0.0), v(8.0, -8.0), v(8.0, 8.0)],
                fg,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            // Quadrato pieno: fermo, riconoscibile a colpo d'occhio.
            p.rect_filled(Rect::from_min_max(v(-7.5, -7.5), v(7.5, 7.5)), 2.0, fg);
        }
        Icon::Next => {
            p.rect_filled(Rect::from_min_max(v(7.0, -8.0), v(9.0, 8.0)), 1.0, fg);
            p.add(egui::Shape::convex_polygon(
                vec![v(5.0, 0.0), v(-8.0, -8.0), v(-8.0, 8.0)],
                fg,
                Stroke::NONE,
            ));
        }
        Icon::Solo => {
            p.circle_stroke(c, 10.0 * s, stroke);
            p.circle_filled(c, 3.0 * s, fg);
        }
        Icon::Info => {
            p.circle_stroke(c, 10.0 * s, stroke);
            p.circle_filled(v(0.0, -4.5), 1.6 * s, fg);
            p.rect_filled(Rect::from_min_max(v(-1.6, -1.5), v(1.6, 6.0)), 1.0, fg);
        }
        Icon::Playlist => {
            for dy in [-6.0, 0.0, 6.0] {
                p.line_segment([v(-9.0, dy), v(9.0, dy)], stroke);
            }
        }
        Icon::Repeat => {
            // Due frecce che si inseguono in un cerchio aperto.
            let r = 8.0 * s;
            let pts: Vec<egui::Pos2> = (0..=20)
                .map(|i| {
                    let a = -0.4 + i as f32 / 20.0 * (TAU - 1.6);
                    c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(egui::Shape::line(pts, stroke));
            let tip = c + Vec2::new((-0.4f32).cos(), (-0.4f32).sin()) * r;
            p.add(egui::Shape::convex_polygon(
                vec![tip + Vec2::new(4.0 * s, -1.0 * s), tip + Vec2::new(-2.0 * s, -4.0 * s), tip + Vec2::new(-1.0 * s, 3.0 * s)],
                fg,
                Stroke::NONE,
            ));
        }
        Icon::Shuffle => {
            // Due frecce che si incrociano: ordine casuale.
            for (y0, y1) in [(-6.0f32, 6.0f32), (6.0, -6.0)] {
                let pts: Vec<egui::Pos2> = (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0;
                        let x = -9.0 + t * 15.0;
                        let y = y0 + (y1 - y0) * (t * t * (3.0 - 2.0 * t));
                        v(x, y)
                    })
                    .collect();
                p.add(egui::Shape::line(pts, stroke));
                p.add(egui::Shape::convex_polygon(
                    vec![v(9.5, y1), v(4.5, y1 - 3.2), v(4.5, y1 + 3.2)],
                    fg,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Fullscreen => {
            // Quattro angoli che si allargano: schermo intero.
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.line_segment([v(sx * 9.0, sy * 4.0), v(sx * 9.0, sy * 9.0)], stroke);
                p.line_segment([v(sx * 4.0, sy * 9.0), v(sx * 9.0, sy * 9.0)], stroke);
            }
        }
        Icon::Volume => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    v(-9.0, -3.0),
                    v(-4.0, -3.0),
                    v(2.0, -8.0),
                    v(2.0, 8.0),
                    v(-4.0, 3.0),
                    v(-9.0, 3.0),
                ],
                fg,
                Stroke::NONE,
            ));
            for r in [5.0, 8.5] {
                let pts: Vec<egui::Pos2> = (0..=10)
                    .map(|i| {
                        let a = -0.9 + i as f32 / 10.0 * 1.8;
                        v(2.0, 0.0) + Vec2::new(a.cos(), a.sin()) * r * s
                    })
                    .collect();
                p.add(egui::Shape::line(pts, stroke));
            }
        }
    }

    let resp = resp.on_hover_text(tooltip);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    } else {
        false
    }
}

/// Pulsante principale di riproduzione: cerchio pieno con accento.
fn play_button(ui: &mut egui::Ui, playing: bool, enabled: bool, tooltip: &str) -> bool {
    play_button_sized(ui, playing, enabled, tooltip, 48.0)
}

fn play_button_sized(
    ui: &mut egui::Ui,
    playing: bool,
    enabled: bool,
    tooltip: &str,
    size: f32,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let fill = if !enabled {
        accent().gamma_multiply(0.35)
    } else if resp.hovered() {
        accent_deep()
    } else {
        accent()
    };
    let p = ui.painter();
    p.circle_filled(rect.center() + Vec2::new(0.0, 2.0), size * 0.5, Color32::from_black_alpha(50));
    p.circle_filled(rect.center(), size * 0.5, fill);
    if !ui.visuals().dark_mode {
        p.circle_stroke(
            rect.center(),
            size * 0.5 - 0.5,
            Stroke::new(1.0_f32, accent_deep().gamma_multiply(0.75)),
        );
    }
    let c = rect.center();
    let k = size / 48.0;
    let v = |x: f32, y: f32| c + Vec2::new(x * k, y * k);
    if playing {
        p.rect_filled(Rect::from_min_max(v(-7.0, -9.0), v(-2.5, 9.0)), 1.5, Color32::WHITE);
        p.rect_filled(Rect::from_min_max(v(2.5, -9.0), v(7.0, 9.0)), 1.5, Color32::WHITE);
    } else {
        p.add(egui::Shape::convex_polygon(
            vec![v(-6.0, -10.0), v(-6.0, 10.0), v(10.0, 0.0)],
            Color32::WHITE,
            Stroke::NONE,
        ));
    }
    let resp = resp.on_hover_text(tooltip);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    } else {
        false
    }
}

/// Barra di avanzamento cliccabile e trascinabile.
fn seek_bar(
    ui: &mut egui::Ui,
    shown: f32,
    drag_now: Option<f32>,
    width: f32,
    dark: bool,
) -> (Option<f32>, Option<f32>) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click_and_drag());
    let track_bg = if dark {
        Color32::from_rgb(48, 51, 60)
    } else {
        Color32::from_rgb(218, 222, 230)
    };
    let p = ui.painter();

    let hot = resp.hovered() || resp.dragged();
    let bar = Rect::from_center_size(
        rect.center(),
        Vec2::new(rect.width(), if hot { 8.0 } else { 6.0 }),
    );
    p.rect_filled(bar, Rounding::same(4.0), track_bg);
    let filled = Rect::from_min_size(bar.min, Vec2::new(bar.width() * shown, bar.height()));
    p.rect_filled(filled, Rounding::same(4.0), accent());
    let handle = egui::pos2(bar.min.x + bar.width() * shown, bar.center().y);
    p.circle_filled(handle, if hot { 7.0 } else { 5.0 }, accent());
    p.circle_filled(handle, if hot { 3.0 } else { 2.0 }, Color32::WHITE);

    let mut dragging = drag_now;
    let mut commit = None;
    if let Some(pos) = resp.interact_pointer_pos() {
        let f = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        if resp.dragged() {
            dragging = Some(f);
        }
        if resp.clicked() {
            commit = Some(f);
        }
    }
    if resp.drag_stopped() {
        commit = drag_now;
        dragging = None;
    }
    (dragging, commit)
}

// ---------------------------------------------------------------------------
// Interfaccia
// ---------------------------------------------------------------------------

/// Brani in attesa di scelta (aggiungi / nuova playlist / annulla):
/// da playlist trascinata/aperta o da file aperto mentre il programma
/// è già in esecuzione (seconda istanza inoltrata alla prima).
struct PendingOpen {
    audio: Vec<PathBuf>,
    playlist_entries: Vec<PathBuf>,
    unsupported: usize,
    external: bool,
}

struct App {
    player: Option<Player>,
    init_error: Option<PlayerError>,
    tracks: Vec<Track>,
    current: Option<usize>,
    settings: Settings,
    applied_lang: Option<Lang>,
    show_settings: bool,
    show_info: bool,
    angle: f32,
    last_frame: Instant,
    message: Option<String>,
    message_error: bool,
    hovered_prev: Vec<PathBuf>,
    pending_open: Option<PendingOpen>,
    cover_tex: Option<egui::TextureHandle>,
    cover_for: Option<usize>,
    seek_drag: Option<f32>,
    update_state: UpdateState,
    update_rx: Option<Receiver<UpdateState>>,
    /// (numero brani, playlist visibile) per cui la finestra è già stata
    /// dimensionata: l'altezza si riadatta solo quando uno dei due cambia.
    sized_for: Option<(usize, bool)>,
    /// Schermata a schermo intero con effetti (disco in alto a sinistra).
    fullscreen: bool,
    /// Vero se lo schermo intero è partito da solo (salvaschermo):
    /// muovendo il mouse si esce. Quello manuale resta come prima.
    fullscreen_auto: bool,
    /// Stile scelto all'entrata automatica: true = minimale.
    auto_minimal: bool,
    /// Istante di entrata nel salvaschermo (grazia iniziale).
    auto_since: Option<Instant>,
    /// Posizione del mouse all'entrata: soglia di movimento per uscire.
    auto_anchor: Option<egui::Pos2>,
    /// Tempo lento dell'animazione minimale: avanza sempre in
    /// salvaschermo, anche in pausa (deriva lentissima).
    saver_time: f32,
    /// Ultima attività vista nella finestra (ripiego non-Windows).
    last_window_activity: Instant,
    /// Geometria del disco disegnato (finestra o schermo intero
    /// manuale), per lo scratch con mouse/tocco.
    disc_center: Option<egui::Pos2>,
    disc_radius: f32,
    scratch: Option<Scratch>,
    /// Brani arrivati con «Aggiungi file alla riproduzione» in attesa di raggruppamento:
    /// Esplora file invoca il programma una volta per file selezionato,
    /// si aspetta una breve quiete e si aggiungono tutti in ordine.
    pending_queue: Vec<PathBuf>,
    pending_queue_since: Option<Instant>,
    /// Tempo degli effetti: avanza solo mentre la musica suona, così in
    /// pausa disco ed effetti si fermano insieme.
    fx_time: f32,
    /// Colori ricavati dalla copertina, per gli effetti a schermo intero.
    cover_palette: Vec<Color32>,
    /// Vero dopo il tasto Stop: brano fermo all'inizio, Play lo fa
    /// ripartire da zero invece di riprendere una pausa.
    stopped: bool,
    /// Brano per cui la dissolvenza automatica è già fallita una volta:
    /// non riprovare a ogni fotogramma, si passa puliti a fine brano.
    crossfade_failed_for: Option<usize>,
    /// Ultima chiave inviata alla mini anteprima barra applicazioni:
    /// si aggiorna solo quando cambiano brano, tema o lingua.
    #[cfg_attr(not(windows), allow(dead_code))]
    thumb_key: Option<(Option<usize>, String, bool, Lang, usize)>,
    /// Ultimo stato barra applicazioni ancorato e quando: si ri-ancora
    /// ai cambi di stato/brano/seek e circa una volta al secondo
    /// mentre suona, il thread Windows fa il resto.
    #[cfg_attr(not(windows), allow(dead_code))]
    taskbar_anchor: Option<(TaskbarProgress, Option<usize>, Instant)>,
    /// Ultima riasserzione del primo piano nel salvaschermo.
    auto_topmost_at: Option<Instant>,
    /// Miniature copertine del Tema Moderno: cache limitata (indice
    /// brano -> texture piccola, None = senza copertina o illeggibile),
    /// in ordine di ultimo uso. Si svuota quando la playlist si svuota
    /// (i brani si aggiungono solo in fondo, gli indici restano validi).
    thumb_cache: Vec<(usize, Option<egui::TextureHandle>)>,
    /// Seme per la riproduzione casuale, avanzato a ogni pesca.
    shuffle_seed: u64,
    /// Ultima disposizione finestra applicata (interfaccia, tendina):
    /// la finestra si ridimensiona solo ai cambi, mai a ogni frame.
    layout_state: Option<(Interface, bool)>,
    /// Larghezza scelta dall'utente nel Tema Semplice, da ripristinare
    /// tornando dal Moderno.
    simple_width: f32,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        set_accent_idx(settings.accent);
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(
                disc_icon(256, ACCENTS[settings.accent % 6].1),
            ))));
        #[cfg(windows)]
        theme_icons::apply(settings.accent);
        let (player, init_error) = match Player::new(settings.volume) {
            Ok(p) => (Some(p), None),
            Err(e) => (None, Some(e)),
        };

        #[cfg(windows)]
        {
            thumbnail::set_ctx(cc.egui_ctx.clone());
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = cc.window_handle() {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    thumbnail::install(win32.hwnd.get());
                }
            }
        }
        #[cfg(not(windows))]
        let _ = cc;

        let mut app = Self {
            player,
            init_error,
            tracks: Vec::new(),
            current: None,
            settings,
            applied_lang: None,
            show_settings: false,
            show_info: false,
            angle: 0.0,
            last_frame: Instant::now(),
            message: None,
            message_error: false,
            hovered_prev: Vec::new(),
            pending_open: None,
            cover_tex: None,
            cover_for: None,
            seek_drag: None,
            update_state: UpdateState::Idle,
            update_rx: None,
            sized_for: None,
            fullscreen: false,
            fullscreen_auto: false,
            auto_minimal: true,
            auto_since: None,
            auto_anchor: None,
            saver_time: 0.0,
            last_window_activity: Instant::now(),
            disc_center: None,
            disc_radius: 0.0,
            scratch: None,
            pending_queue: Vec::new(),
            pending_queue_since: None,
            fx_time: 0.0,
            cover_palette: Vec::new(),
            stopped: false,
            crossfade_failed_for: None,
            thumb_key: None,
            taskbar_anchor: None,
            auto_topmost_at: None,
            thumb_cache: Vec::new(),
            shuffle_seed: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64 ^ (std::process::id() as u64) << 32)
                .unwrap_or(0x9E37_79B9_7F4A_7C15),
            layout_state: None,
            simple_width: WINDOW_WIDTH,
        };
        app.open_from_args();
        app
    }

    fn tr(&self) -> &'static Tr {
        self.settings.lang.tr()
    }

    fn error_text(&self, err: PlayerError, path: Option<&Path>) -> String {
        let t = self.tr();
        match err {
            PlayerError::NoDevice => t.err_no_device.to_string(),
            PlayerError::MissingFile => match path {
                Some(p) => format!("{}: {}", t.err_missing_file, p.display()),
                None => t.err_missing_file.to_string(),
            },
            PlayerError::Playback => t.err_playback.to_string(),
            PlayerError::Drm => t.err_drm.to_string(),
            PlayerError::CodecMissing => {
                #[cfg(windows)]
                {
                    t.err_codec.to_string()
                }
                #[cfg(not(windows))]
                {
                    t.err_codec_platform.to_string()
                }
            }
            PlayerError::Unsupported => t.err_unsupported.to_string(),
        }
    }

    fn set_message(&mut self, text: String, error: bool) {
        self.message = Some(text);
        self.message_error = error;
    }

    fn open_from_args(&mut self) {
        let (queue, paths) = parse_cli_args();
        if paths.is_empty() {
            return;
        }
        if queue {
            // Programma chiuso + coda: si apre con i brani in coda,
            // primo brano selezionato e pronto in pausa (Play parte).
            self.queue_add(paths);
        } else {
            self.add_paths(paths);
        }
    }

    /// «Aggiungi file alla riproduzione»: brani in fondo alla playlist attuale,
    /// senza interrompere quello in riproduzione e senza domande.
    /// Playlist .m3u/.m3u8 e cartelle vengono espanse. Se non c'è un
    /// brano corrente, il primo aggiunto viene selezionato pronto in
    /// pausa, senza partire a sorpresa.
    fn queue_add(&mut self, paths: Vec<PathBuf>) {
        let mut audio = Vec::new();
        let mut playlists = Vec::new();
        let mut unsupported = 0usize;
        expand_paths(paths, &mut audio, &mut playlists, &mut unsupported);
        for playlist in &playlists {
            if let Ok(entries) = parse_playlist_file(playlist) {
                let mut more = Vec::new();
                let mut nested = Vec::new();
                expand_paths(entries, &mut more, &mut nested, &mut unsupported);
                audio.extend(more);
            }
        }
        if audio.is_empty() {
            if unsupported > 0 {
                let t = self.tr();
                self.set_message(
                    t.unsupported_ignored.replace("{n}", &unsupported.to_string()),
                    true,
                );
            }
            return;
        }
        let before = self.tracks.len();
        for path in audio {
            self.tracks.push(read_track(path));
        }
        if self.current.is_none() {
            self.current = Some(before);
            self.cover_for = None;
            self.stopped = true;
            if let Some(pl) = self.player.as_mut() {
                pl.played = Duration::ZERO;
                pl.duration = self.tracks[before].duration;
            }
        }
        if unsupported > 0 {
            let t = self.tr();
            self.set_message(
                t.unsupported_ignored.replace("{n}", &unsupported.to_string()),
                true,
            );
        }
    }

    /// Aggiunge file/cartelle trascinati o scelti. Le playlist .m3u/.m3u8
    /// vengono aperte (con conferma se sostituirebbero brani presenti).
    fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut audio = Vec::new();
        let mut playlists = Vec::new();
        let mut unsupported = 0usize;
        expand_paths(paths, &mut audio, &mut playlists, &mut unsupported);

        if !playlists.is_empty() {
            let mut entries = Vec::new();
            let mut failed = false;
            for playlist in &playlists {
                match parse_playlist_file(playlist) {
                    Ok(mut list) => entries.append(&mut list),
                    Err(_) => failed = true,
                }
            }
            if failed {
                let t = self.tr();
                self.set_message(t.err_playlist_open.to_string(), true);
            }
            if !entries.is_empty() {
                self.request_open(PendingOpen {
                    audio: Vec::new(),
                    playlist_entries: entries,
                    unsupported: 0,
                    external: false,
                });
            } else if !failed {
                let t = self.tr();
                self.set_message(t.playlist_empty_file.to_string(), true);
            }
        }

        let before = self.tracks.len();
        for path in audio {
            self.tracks.push(read_track(path));
        }
        if self.current.is_none() && self.tracks.len() > before {
            self.play_index(before);
        }
        if unsupported > 0 {
            let t = self.tr();
            self.set_message(
                t.unsupported_ignored.replace("{n}", &unsupported.to_string()),
                true,
            );
        }
    }

    fn add_files(&mut self) {
        let exts = all_exts();
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter(self.tr().audio_filter, &exts[..])
            .add_filter(self.tr().playlist_filter, PLAYLIST_EXTS)
            .pick_files()
        {
            self.add_paths(paths);
        }
    }

    /// Chiede aggiungi/nuova playlist se ci sono già brani, altrimenti
    /// apre subito. Vale per playlist e per file aperti da Esplora file
    /// mentre il programma è già in esecuzione.
    fn request_open(&mut self, pending: PendingOpen) {
        if self.tracks.is_empty() {
            self.apply_pending_open(pending, true);
        } else {
            self.pending_open = Some(pending);
        }
    }

    /// File arrivati dalla seconda istanza (doppio clic / Apri con mentre
    /// il programma è già aperto): stessa scelta aggiungi/nuova playlist.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn request_external_open(&mut self, paths: Vec<PathBuf>) {
        let mut audio = Vec::new();
        let mut playlists = Vec::new();
        let mut unsupported = 0usize;
        expand_paths(paths, &mut audio, &mut playlists, &mut unsupported);
        let mut entries = Vec::new();
        let mut failed = false;
        for playlist in &playlists {
            match parse_playlist_file(playlist) {
                Ok(mut list) => entries.append(&mut list),
                Err(_) => failed = true,
            }
        }
        if audio.is_empty() && entries.is_empty() {
            let t = self.tr();
            if failed {
                self.set_message(t.err_playlist_open.to_string(), true);
            } else if unsupported > 0 {
                self.set_message(
                    t.unsupported_ignored.replace("{n}", &unsupported.to_string()),
                    true,
                );
            } else if !playlists.is_empty() {
                self.set_message(t.playlist_empty_file.to_string(), true);
            }
            return;
        }
        self.request_open(PendingOpen {
            audio,
            playlist_entries: entries,
            unsupported,
            external: true,
        });
    }

    fn apply_pending_open(&mut self, pending: PendingOpen, replace: bool) {
        let mut audio = pending.audio;
        let mut unsupported = pending.unsupported;
        if !pending.playlist_entries.is_empty() {
            let mut more = Vec::new();
            let mut nested = Vec::new();
            expand_paths(
                pending.playlist_entries,
                &mut more,
                &mut nested,
                &mut unsupported,
            );
            // Playlist dentro playlist: un solo livello, senza cicli infiniti.
            for playlist in nested {
                if let Ok(list) = parse_playlist_file(&playlist) {
                    let mut inner = Vec::new();
                    let mut ignored = Vec::new();
                    expand_paths(list, &mut inner, &mut ignored, &mut unsupported);
                    more.extend(inner);
                }
            }
            audio.extend(more);
        }
        if audio.is_empty() {
            let t = self.tr();
            self.set_message(t.playlist_empty_file.to_string(), true);
            return;
        }
        if replace {
            self.clear_playlist();
        }
        let before = self.tracks.len();
        for path in audio {
            self.tracks.push(read_track(path));
        }
        if replace || self.current.is_none() {
            self.play_index(before);
        }
        if unsupported > 0 {
            let t = self.tr();
            self.set_message(
                t.unsupported_ignored.replace("{n}", &unsupported.to_string()),
                true,
            );
        }
    }

    fn open_playlist_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(self.tr().playlist_filter, PLAYLIST_EXTS)
            .pick_file()
        {
            match parse_playlist_file(&path) {
                Ok(entries) if !entries.is_empty() => self.request_open(PendingOpen {
                    audio: Vec::new(),
                    playlist_entries: entries,
                    unsupported: 0,
                    external: false,
                }),
                Ok(_) => {
                    let t = self.tr();
                    self.set_message(t.playlist_empty_file.to_string(), true);
                }
                Err(e) => {
                    let t = self.tr();
                    self.set_message(format!("{}: {e}", t.err_playlist_open), true);
                }
            }
        }
    }

    fn save_playlist_dialog(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        if let Some(mut path) = rfd::FileDialog::new()
            .add_filter(self.tr().playlist_filter, PLAYLIST_EXTS)
            .set_file_name("playlist.m3u8")
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("m3u8");
            }
            match write_playlist_file(&path, &self.tracks) {
                Ok(()) => {
                    let t = self.tr();
                    self.set_message(t.playlist_saved.to_string(), false);
                }
                Err(e) => {
                    let t = self.tr();
                    self.set_message(format!("{}: {e}", t.err_playlist_save), true);
                }
            }
        }
    }

    fn clear_playlist(&mut self) {
        self.stopped = false;
        self.tracks.clear();
        self.thumb_cache.clear();
        self.current = None;
        self.cover_for = None;
        self.cover_tex = None;
        if let Some(player) = self.player.as_mut() {
            player.stop();
        }
    }

    fn play_index(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        // Il brano selezionato resta selezionato anche se la riproduzione
        // fallisce: prima il titolo restava "Nessun brano" (difetto noto).
        self.current = Some(index);
        self.stopped = false;
        self.crossfade_failed_for = None;
        self.cover_for = None;
        let result = match self.player.as_mut() {
            Some(player) => player.load(&self.tracks[index]),
            None => return,
        };
        match result {
            Ok(()) => self.message = None,
            Err(e) => {
                let path = self.tracks[index].path.clone();
                let text = self.error_text(e, Some(&path));
                self.set_message(text, true);
            }
        }
    }

    /// Tasto Stop: ferma il brano corrente e lo rimette all'inizio,
    /// senza cambiare playlist, selezione o volume. Funziona anche se
    /// il brano era in pausa a metà; senza brano caricato non fa nulla.
    fn stop_current(&mut self) {
        if self.current.is_none() {
            return;
        }
        if let Some(player) = self.player.as_mut() {
            player.stop_to_start();
        }
        self.seek_drag = None;
        self.stopped = true;
    }

    /// Play/Pausa: dopo uno Stop, Play fa ripartire lo stesso brano
    /// dall'inizio; altrimenti alterna pausa e ripresa.
    fn play_pause(&mut self) {
        if self.stopped {
            if let Some(idx) = self.current {
                self.play_index(idx);
            }
        } else if self.current.is_some() {
            if let Some(player) = self.player.as_mut() {
                player.toggle();
            }
        } else if !self.tracks.is_empty() {
            self.play_index(0);
        }
    }

    fn seek(&mut self, target: Duration) {
        let Some(idx) = self.current else {
            return;
        };
        self.stopped = false;
        let seeked = self
            .player
            .as_mut()
            .map_or(true, |player| player.try_seek(target));
        if seeked {
            return;
        }
        let result = match self.player.as_mut() {
            Some(player) => player.load_at_track(&self.tracks[idx], target),
            None => return,
        };
        if let Err(e) = result {
            let path = self.tracks[idx].path.clone();
            let text = self.error_text(e, Some(&path));
            self.set_message(text, true);
        }
    }

    /// Scratch DJ accentuato: trascinando il disco in cerchio la
    /// posizione del brano segue la mano (un giro ≈ 3,0 s). Mentre
    /// trascini, velocità/altezza si piegano forte con la mano e il
    /// volume ha l'attacco da crossfader (mano ferma = suono
    /// trattenuto). All'indietro il motore non suona in reverse,
    /// quindi si sente uno scrub fitto e ritmato mentre la posizione
    /// torna indietro: è un'approssimazione, non audio inverso vero.
    /// Al rilascio si riprende normale, o resta in pausa se era in
    /// pausa.
    fn handle_scratch(&mut self, ctx: &egui::Context) {
        let modal_open = self.show_settings || self.show_info || self.pending_open.is_some();
        if !self.settings.scratch || self.fullscreen_auto || modal_open {
            if self.scratch.take().is_some() {
                if let Some(pl) = self.player.as_mut() {
                    pl.set_speed(1.0);
                    pl.set_scratch_gain(1.0);
                }
            }
            return;
        }
        let (pos, pressed, released, down) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
            )
        });
        let over_disc = match (self.disc_center, pos) {
            (Some(c), Some(p)) => c.distance(p) <= self.disc_radius,
            _ => false,
        };
        if self.scratch.is_none() {
            if over_disc {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
            if pressed && over_disc && self.current.is_some() {
                if let (Some(c), Some(p)) = (self.disc_center, pos) {
                    let was_playing =
                        self.player.as_ref().map_or(false, |pl| pl.is_playing());
                    if let Some(pl) = self.player.as_mut() {
                        // Dissolvenza in corso chiusa pulita.
                        pl.finish_fade();
                    }
                    let start_played = self
                        .player
                        .as_ref()
                        .map(|pl| pl.played)
                        .unwrap_or(Duration::ZERO);
                    self.scratch = Some(Scratch {
                        last_angle: (p.y - c.y).atan2(p.x - c.x),
                        total_delta: 0.0,
                        start_played,
                        start_angle: self.angle,
                        was_playing,
                        last_move: Instant::now(),
                        last_seek: Instant::now() - Duration::from_secs(1),
                        velocity: 0.0,
                    });
                }
            }
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        ctx.request_repaint();
        let now = Instant::now();
        let mut target = None;
        if let (Some(sc), Some(c), Some(p)) = (self.scratch.as_mut(), self.disc_center, pos) {
            // Vicino al centro l'angolo è instabile: ignora.
            if c.distance(p) > 14.0 {
                let ang = (p.y - c.y).atan2(p.x - c.x);
                let delta = angle_delta(sc.last_angle, ang);
                sc.last_angle = ang;
                let dt = now.duration_since(sc.last_move).as_secs_f32().max(0.001);
                sc.last_move = now;
                if delta.abs() > 0.0005 {
                    sc.total_delta += delta;
                    // Risposta reattiva ai movimenti brevi, con tetto
                    // anti-salto per i picchi di un singolo fotogramma.
                    let inst = (delta / dt).clamp(-25.0, 25.0);
                    sc.velocity = sc.velocity * 0.35 + inst * 0.65;
                }
            }
            // Mano ferma: la velocità decade, il suono rallenta.
            let idle_dt = now.duration_since(sc.last_move).as_secs_f32();
            if idle_dt > 0.03 {
                sc.velocity *= (-idle_dt * 9.0).exp();
            }
            self.angle = sc.start_angle + sc.total_delta;
            let duration = self.player.as_ref().and_then(|pl| pl.duration);
            let t = scratch_target(sc.start_played, sc.total_delta, duration);
            target = Some(t);
            if let Some(pl) = self.player.as_mut() {
                pl.played = t;
                if sc.was_playing {
                    pl.set_speed(scratch_speed(sc.velocity));
                    pl.set_scratch_gain(scratch_gain(sc.velocity));
                }
                // Scrub fitto (ogni 50 ms, prima 90): all'indietro i
                // grani si susseguono ritmati e ben udibili, senza
                // chiedere un salto al decoder a ogni fotogramma.
                if now.duration_since(sc.last_seek) >= Duration::from_millis(50)
                    && pl.has_sink()
                {
                    sc.last_seek = now;
                    let _ = pl.try_seek(t);
                    if sc.was_playing {
                        pl.set_speed(scratch_speed(sc.velocity));
                        pl.set_scratch_gain(scratch_gain(sc.velocity));
                    }
                }
            }
        }
        if released || !down {
            if let Some(sc) = self.scratch.take() {
                let duration = self.player.as_ref().and_then(|pl| pl.duration);
                let t = target
                    .unwrap_or_else(|| scratch_target(sc.start_played, sc.total_delta, duration));
                if let Some(pl) = self.player.as_mut() {
                    pl.set_speed(1.0);
                    pl.set_scratch_gain(1.0);
                }
                self.seek(t);
                if let Some(pl) = self.player.as_mut() {
                    pl.set_speed(1.0);
                    pl.set_scratch_gain(1.0);
                    // Da pausa resta in pausa alla nuova posizione.
                    pl.set_paused(!sc.was_playing);
                }
            }
        }
    }

    /// Pesca un brano casuale diverso da quello attuale (Tema
    /// Moderno, pulsante casuale acceso).
    fn shuffled_index(&mut self) -> Option<usize> {
        self.shuffle_seed = self
            .shuffle_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        random_next_index(self.tracks.len(), self.current, self.shuffle_seed)
    }

    /// Brano successivo automatico (fine brano o dissolvenza):
    /// casuale se il casuale è acceso, altrimenti in ordine,
    /// rispettando Ripeti. Con casuale acceso ma Ripeti spento,
    /// sull'ultimo brano la riproduzione finisce come sempre.
    fn advance_target(&mut self) -> Option<usize> {
        let idx = self.current?;
        if self.settings.shuffle && self.tracks.len() > 1 {
            if self.settings.repeat || idx + 1 < self.tracks.len() {
                return self.shuffled_index();
            }
            return None;
        }
        if idx + 1 < self.tracks.len() {
            Some(idx + 1)
        } else if self.settings.repeat && !self.tracks.is_empty() {
            Some(0)
        } else {
            None
        }
    }

    /// Avanzamento automatico a fine brano, rispettando Ripeti e casuale.
    fn advance(&mut self) {
        if let Some(target) = self.advance_target() {
            self.play_index(target);
        }
    }

    /// Passaggio con dissolvenza incrociata verso `index`: titolo,
    /// copertina e posizione passano subito al nuovo brano mentre il
    /// precedente sfuma sul canale temporaneo. Ritorna false se il
    /// caricamento fallisce (il brano corrente continua a suonare).
    fn crossfade_to_index(&mut self, index: usize, fade: Duration) -> bool {
        if index >= self.tracks.len() {
            return false;
        }
        let result = match self.player.as_mut() {
            Some(player) => player.crossfade_to(&self.tracks[index], fade),
            None => return false,
        };
        match result {
            Ok(()) => {
                self.current = Some(index);
                self.stopped = false;
                self.crossfade_failed_for = None;
                self.cover_for = None;
                self.message = None;
                true
            }
            Err(e) => {
                let path = self.tracks[index].path.clone();
                let text = self.error_text(e, Some(&path));
                self.set_message(text, true);
                false
            }
        }
    }

    fn can_crossfade(&self) -> bool {
        self.settings.crossfade
            && !self.stopped
            && self.current.is_some()
            && self.player.as_ref().map_or(false, |p| p.is_playing())
    }

    fn next(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        // Avanti manuale: col casuale acceso pesca un altro brano,
        // altrimenti il successivo in ordine (con giro a fine lista).
        let idx = if self.settings.shuffle && self.tracks.len() > 1 {
            self.shuffled_index().unwrap_or(0)
        } else {
            self.current.map_or(0, |i| (i + 1) % self.tracks.len())
        };
        if self.can_crossfade() {
            let fade = Duration::from_secs_f32(self.settings.crossfade_secs.clamp(1.0, 10.0));
            self.crossfade_to_index(idx, fade);
        } else {
            self.play_index(idx);
        }
    }

    fn prev(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        let idx = match self.current {
            Some(i) if i > 0 => i - 1,
            _ => self.tracks.len() - 1,
        };
        if self.can_crossfade() {
            let fade = Duration::from_secs_f32(self.settings.crossfade_secs.clamp(1.0, 10.0));
            self.crossfade_to_index(idx, fade);
        } else {
            self.play_index(idx);
        }
    }

    /// Dissolvenza automatica a fine brano: quando manca quanto la
    /// durata scelta, il successivo (o il primo, con Ripeti) parte in
    /// sovrapposizione. Ultimo brano senza Ripeti: finisce pulito.
    fn maybe_start_crossfade(&mut self) {
        if !self.can_crossfade() || self.player.as_ref().map_or(true, |p| p.is_fading()) {
            return;
        }
        let Some(idx) = self.current else { return };
        if self.crossfade_failed_for == Some(idx) {
            return;
        }
        let Some((played, Some(total))) = self
            .player
            .as_ref()
            .map(|p| (p.played, p.duration))
        else {
            return;
        };
        let Some(fade) = effective_crossfade(self.settings.crossfade_secs, total) else {
            return;
        };
        let remaining = total.saturating_sub(played);
        if remaining.is_zero() || remaining > fade {
            return;
        }
        let Some(target) = self.advance_target() else {
            return;
        };
        if !self.crossfade_to_index(target, fade) {
            self.crossfade_failed_for = Some(idx);
        }
    }

    fn track_title(&self, index: usize) -> String {
        let title = &self.tracks[index].title;
        if title.trim().is_empty() {
            self.tr().untitled.to_string()
        } else {
            title.clone()
        }
    }

    fn title(&self) -> String {
        self.current
            .map(|i| self.track_title(i))
            .unwrap_or_else(|| self.tr().no_track.to_string())
    }

    fn artist(&self) -> Option<String> {
        self.current.and_then(|i| self.tracks[i].artist.clone())
    }
}

/// Tronca un testo con i puntini se supera la larghezza disponibile
/// (per le righe della playlist, dove il testo disegnato a mano altrimenti
/// sborderebbe sopra la durata).
fn truncate_to_width(p: &egui::Painter, text: &str, font: FontId, max_w: f32) -> String {
    let width = |t: &str| p.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x;
    if width(text) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{out}{ch}…");
        if width(&candidate) > max_w {
            break;
        }
        out.push(ch);
    }
    format!("{out}…")
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

fn load_cover(ctx: &egui::Context, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let mut img = img
        .resize_to_fill(512, 512, image::imageops::FilterType::Triangle)
        .to_rgba8();
    // Maschera circolare con bordo sfumato direttamente nella texture:
    // l'alfa scende dolcemente negli ultimi pixel del cerchio, così il
    // contorno della copertina è continuo e antialiasato a ogni misura
    // e mentre gira, senza l'effetto tratteggiato di una mesh poligonale
    // con bordo duro.
    let half = 256.0f32;
    for (x, y, px) in img.enumerate_pixels_mut() {
        let dx = x as f32 + 0.5 - half;
        let dy = y as f32 + 0.5 - half;
        let d = (dx * dx + dy * dy).sqrt() / half;
        // Sfumatura su circa 4 pixel della texture (1-2 pixel a video).
        let t = ((1.0 - d) / 0.016).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        px[3] = (px[3] as f32 * smooth) as u8;
    }
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    // Mipmap attive: quando la copertina viene rimpicciolita e ruota,
    // il campionamento resta morbido invece di sfrigolare sui dettagli.
    let options = egui::TextureOptions {
        mipmap_mode: Some(egui::TextureFilter::Linear),
        ..egui::TextureOptions::LINEAR
    };
    Some(ctx.load_texture("cover", color, options))
}

fn draw_cover_disc(p: &egui::Painter, tex: egui::TextureId, c: egui::Pos2, r: f32, angle: f32) {
    use egui::epaint::Vertex;
    // La copertina è già ritagliata in cerchio con bordo sfumato nella
    // texture: basta disegnare il quadrato ruotato, il contorno morbido
    // lo fa il filtro della texture, senza segmenti poligonali visibili.
    let (sin, cos) = angle.sin_cos();
    let corner = |x: f32, y: f32| c + Vec2::new(x * cos - y * sin, x * sin + y * cos) * r;
    let mut mesh = egui::Mesh::with_texture(tex);
    for (pos, uv) in [
        (corner(-1.0, -1.0), egui::pos2(0.0, 0.0)),
        (corner(1.0, -1.0), egui::pos2(1.0, 0.0)),
        (corner(1.0, 1.0), egui::pos2(1.0, 1.0)),
        (corner(-1.0, 1.0), egui::pos2(0.0, 1.0)),
    ] {
        mesh.vertices.push(Vertex {
            pos,
            uv,
            color: Color32::WHITE,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    let _ = p.add(egui::Shape::mesh(mesh));
}

/// Riflesso morbido sul disco: tre settori con alfa a campana (zero ai
/// bordi, massima al centro), così la luce sfuma senza le bande dure e
/// tratteggiate dei vecchi segmenti spessi.
fn draw_soft_sheen(p: &egui::Painter, c: egui::Pos2, r_in: f32, r_out: f32, angle: f32, alpha: u8) {
    use egui::epaint::Vertex;
    const STEPS: usize = 24;
    const HALF_WIDTH: f32 = 0.42;
    let mut mesh = egui::Mesh::default();
    for k in 0..3 {
        let base = mesh.vertices.len() as u32;
        let center = angle + k as f32 * TAU / 3.0;
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            let a = center + (t - 0.5) * 2.0 * HALF_WIDTH;
            let dir = Vec2::new(a.cos(), a.sin());
            // Campana dolce: sin^2 vale 0 ai bordi e 1 al centro.
            let bell = (t * std::f32::consts::PI).sin().powi(2);
            let a_out = (alpha as f32 * bell) as u8;
            let a_in = (alpha as f32 * bell * 0.35) as u8;
            mesh.vertices.push(Vertex {
                pos: c + dir * r_in,
                uv: egui::pos2(0.0, 0.0),
                color: Color32::from_white_alpha(a_in),
            });
            mesh.vertices.push(Vertex {
                pos: c + dir * r_out,
                uv: egui::pos2(0.0, 0.0),
                color: Color32::from_white_alpha(a_out),
            });
        }
        for i in 0..STEPS as u32 {
            let v = base + i * 2;
            mesh.indices
                .extend_from_slice(&[v, v + 1, v + 2, v + 1, v + 3, v + 2]);
        }
    }
    let _ = p.add(egui::Shape::mesh(mesh));
}

/// Colori dominanti della copertina (media dei quattro quadranti, resi
/// un po' più vivi): servono agli effetti a schermo intero, così la
/// schermata prende i colori del disco in riproduzione.
fn cover_palette(bytes: &[u8]) -> Vec<Color32> {
    let Some(img) = image::load_from_memory(bytes).ok() else {
        return Vec::new();
    };
    let img = img
        .resize_exact(24, 24, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut colors = Vec::new();
    for qy in 0..2 {
        for qx in 0..2 {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in qy * 12..qy * 12 + 12 {
                for x in qx * 12..qx * 12 + 12 {
                    let px = img.get_pixel(x, y).0;
                    r += px[0] as u32;
                    g += px[1] as u32;
                    b += px[2] as u32;
                    n += 1;
                }
            }
            let (mut r, mut g, mut b) = (r / n, g / n, b / n);
            // Schiarisci i colori troppo scuri e scurisci quelli slavati,
            // così gli aloni restano visibili su fondo scuro e chiaro.
            let max = r.max(g).max(b).max(1);
            if max < 110 {
                let k = 150.0 / max as f32;
                r = (r as f32 * k) as u32;
                g = (g as f32 * k) as u32;
                b = (b as f32 * k) as u32;
            }
            colors.push(Color32::from_rgb(
                r.min(255) as u8,
                g.min(255) as u8,
                b.min(255) as u8,
            ));
        }
    }
    colors
}

fn draw_vinyl(
    ui: &mut egui::Ui,
    angle: f32,
    size: f32,
    dark: bool,
    cover: Option<&egui::TextureHandle>,
    style: DiscStyle,
) -> (egui::Pos2, f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    draw_vinyl_at(ui.painter(), rect.center(), size, angle, dark, cover, style);
    (rect.center(), size * 0.5)
}

/// Nota musicale vettoriale al centro del disco, come DiscView di
/// CarPlayer Android: scura sul colore tema (bianca se il colore è
/// scuro, es. Grafite), ruota col disco.
fn draw_music_note(p: &egui::Painter, c: egui::Pos2, label_r: f32, angle: f32) {
    let a = accent();
    let lum = 0.2126 * a.r() as f32 + 0.7152 * a.g() as f32 + 0.0722 * a.b() as f32;
    let color = if lum < 95.0 {
        Color32::WHITE
    } else {
        Color32::from_rgb(10, 12, 16)
    };
    let (sin, cos) = angle.sin_cos();
    // Coordinate locali in frazioni del raggio etichetta, ruotate col disco.
    let pt = |x: f32, y: f32| {
        c + Vec2::new(x * cos - y * sin, x * sin + y * cos) * label_r
    };
    let w = (label_r * 0.11).max(2.0);
    // Testa della nota: ellisse inclinata.
    let head_c = pt(-0.20, 0.34);
    let mut head = Vec::new();
    for i in 0..28 {
        let t = i as f32 / 28.0 * TAU;
        let local = Vec2::new(t.cos() * 0.30, t.sin() * 0.21);
        let tilt = -0.35f32;
        let (ts, tc) = tilt.sin_cos();
        let rotated = Vec2::new(local.x * tc - local.y * ts, local.x * ts + local.y * tc);
        head.push(pt(-0.20 + rotated.x, 0.34 + rotated.y));
    }
    let _ = head_c;
    p.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
    // Gambo verticale e bandiera curva in alto a destra.
    p.line_segment([pt(0.07, 0.34), pt(0.07, -0.52)], Stroke::new(w, color));
    let flag = [
        pt(0.07, -0.52),
        pt(0.24, -0.50),
        pt(0.40, -0.42),
        pt(0.48, -0.28),
        pt(0.46, -0.12),
        pt(0.38, 0.00),
        pt(0.28, -0.10),
        pt(0.18, -0.16),
        pt(0.07, -0.18),
    ];
    p.add(egui::Shape::convex_polygon(
        flag.to_vec(),
        color,
        Stroke::NONE,
    ));
}

fn draw_vinyl_at(
    p: &egui::Painter,
    c: egui::Pos2,
    size: f32,
    angle: f32,
    dark: bool,
    cover: Option<&egui::TextureHandle>,
    style: DiscStyle,
) {
    let r = size * 0.5;

    p.circle_filled(
        c + Vec2::new(0.0, r * 0.06),
        r,
        Color32::from_black_alpha(if dark { 90 } else { 30 }),
    );
    p.circle_filled(
        c + Vec2::new(0.0, r * 0.02),
        r,
        Color32::from_black_alpha(if dark { 60 } else { 18 }),
    );

    let body = if dark {
        Color32::from_gray(21)
    } else {
        Color32::from_gray(38)
    };
    p.circle_filled(c, r, body);

    // Cerchio centrale: un'unica misura condivisa, identica con e senza
    // copertina, così i due casi non possono più divergere.
    // Copertina grande: cerchietto centrale di sempre. Copertina
    // centrale: etichetta grande stile Android, circa 0.58 del raggio.
    let label_r = r
        * match style {
            DiscStyle::LargeCover => 0.30,
            DiscStyle::CentralCover => 0.58,
        };

    // Con la copertina il rapporto si inverte: la copertina occupa quasi
    // tutto il disco, come la copertina di un disco moderno, e resta solo
    // un sottile bordo di vinile. Niente solchi né contorni da 1 pixel
    // sopra la copertina: erano loro a vedersi tratteggiati. Senza
    // copertina resta il vinile classico con i suoi solchi.
    match (style, cover) {
        (DiscStyle::LargeCover, Some(tex)) => {
            // Raggio appena maggiorato: la sfumatura del bordo è dentro
            // la texture, così la parte piena resta circa 0.90 r.
            draw_cover_disc(p, tex.id(), c, r * 0.905, angle);
            draw_soft_sheen(p, c, label_r, r * 0.88, angle, 16);
        }
        (DiscStyle::CentralCover, _) => {
            // Vinile nero con solchi visibili attorno all'etichetta,
            // come CarPlayer Android/autoradio.
            let mut rr = r * 0.64;
            while rr < r * 0.97 {
                p.circle_stroke(
                    c,
                    rr,
                    Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
                );
                rr += (r * 0.035).max(3.0);
            }
            draw_soft_sheen(p, c, label_r, r * 0.93, angle, 22);
        }
        (DiscStyle::LargeCover, None) => {
            for k in 1..=8 {
                let rr = r * (0.36 + 0.07 * k as f32);
                p.circle_stroke(c, rr, Stroke::new(1.0_f32, Color32::from_white_alpha(14)));
            }
            draw_soft_sheen(p, c, label_r, r * 0.93, angle, 22);
        }
    }

    // Bordo esterno: una sola linea continua molto sottile, chiara
    // sullo scuro e scura sul chiaro, appena evidente in entrambi i
    // temi, con copertina chiara o scura e senza copertina. Niente
    // doppio anello né alone: era troppo spesso. Sta sul filo del
    // vinile, fuori dalla copertina smussata, che resta intatta.
    let rim = if dark {
        Color32::from_rgba_unmultiplied(178, 196, 220, 150)
    } else {
        Color32::from_rgba_unmultiplied(38, 46, 62, 165)
    };
    p.circle_stroke(c, r - 0.5, Stroke::new(1.0_f32, rim));

    if style == DiscStyle::CentralCover {
        // Etichetta grande stile Android: copertina dentro il cerchio
        // centrale che ruota col disco; senza copertina, colore tema
        // con nota musicale scura ben visibile al centro.
        match cover {
            Some(tex) => draw_cover_disc(p, tex.id(), c, label_r, angle),
            None => {
                p.circle_filled(c, label_r, accent());
                draw_music_note(p, c, label_r, angle);
            }
        }
        // Bordo interno ben visibile attorno all'etichetta.
        p.circle_stroke(
            c,
            label_r - 0.5,
            Stroke::new(
                1.5_f32,
                if dark {
                    Color32::from_white_alpha(110)
                } else {
                    Color32::from_black_alpha(90)
                },
            ),
        );
        // Foro centrale piccolo, come il perno del giradischi.
        p.circle_filled(c, r * 0.030, Color32::BLACK);
        p.circle_stroke(
            c,
            r * 0.030,
            Stroke::new(1.0_f32, Color32::from_white_alpha(80)),
        );
        return;
    }

    // Cerchio centrale ben visibile, come il centro/etichetta dei dischi
    // di una volta: stessa misura, stessi anelli, con o senza copertina.
    p.circle_filled(c, label_r, accent());
    p.circle_stroke(
        c,
        label_r,
        Stroke::new(1.5_f32, Color32::from_white_alpha(90)),
    );
    p.circle_stroke(
        c,
        label_r * 0.72,
        Stroke::new(1.0_f32, Color32::from_white_alpha(55)),
    );

    // Puntino sull'etichetta: gira col disco e rende visibile la rotazione.
    let dot = c + Vec2::new(angle.cos(), angle.sin()) * label_r * 0.62;
    p.circle_filled(dot, (r * 0.032).max(2.5), Color32::WHITE);
    // Foro centrale.
    p.circle_filled(c, r * 0.038, Color32::BLACK);
    p.circle_stroke(
        c,
        r * 0.038,
        Stroke::new(1.0_f32, Color32::from_white_alpha(70)),
    );
}

/// Bottone pieno per donazioni e link esterni.

/// Finestra modale centrata (Area in primo piano): titolo, chiusura, contenuto.
fn modal(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    width: f32,
    dark: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut open = true;
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(if dark {
                    Color32::from_rgb(30, 33, 40)
                } else {
                    Color32::WHITE
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if dark {
                        Color32::from_rgb(62, 68, 80)
                    } else {
                        Color32::from_rgb(205, 212, 222)
                    },
                ))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::same(16.0))
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).size(16.0).strong());
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button(RichText::new("×").size(16.0)).clicked() {
                                    open = false;
                                }
                            },
                        );
                    });
                    ui.add_space(8.0);
                    // Contenuti lunghi (Impostazioni): scorrono dentro
                    // la finestra invece di uscire sopra/sotto.
                    let max_h = (ctx.screen_rect().height() - 110.0).max(180.0);
                    egui::ScrollArea::vertical().id_salt("impostazioni-scroll")
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, add_contents);
                });
        });
    open
}

fn pill_link(ui: &mut egui::Ui, label: &str, url: &str, fill: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(15.0), Color32::WHITE);
    let size = galley.size() + Vec2::new(30.0, 16.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if resp.hovered() {
        fill.linear_multiply(1.15)
    } else {
        fill
    };
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(9.0), bg);
    p.galley(rect.center() - galley.size() * 0.5, galley, Color32::WHITE);
    if resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(url)
        .clicked()
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, current: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (value, label) in options {
            let selected = *current == *value;
            let text = RichText::new(*label).size(14.0);
            let text = if selected {
                text.color(Color32::WHITE).strong()
            } else {
                text.color(ui.visuals().text_color())
            };
            let button = egui::Button::new(text)
                .fill(if selected {
                    accent()
                } else {
                    ui.visuals().widgets.inactive.weak_bg_fill
                })
                .rounding(Rounding::same(9.0))
                .min_size(Vec2::new(108.0, 28.0));
            if ui.add(button).clicked() && !selected {
                *current = *value;
                changed = true;
            }
        }
    });
    changed
}


// ---------------------------------------------------------------------------
// Tema Moderno (stile CarPlayer) e pannello playlist condiviso
// ---------------------------------------------------------------------------

impl App {
    /// Colori del Tema Moderno ricavati dal colore scelto: fondo
    /// profondo, pannello, bordo e testo secondario chiaro.
    fn modern_colors(&self) -> (Color32, Color32, Color32, Color32) {
        let a = accent();
        let bg = mix_color(Color32::from_rgb(9, 13, 22), a, 0.16);
        let panel = mix_color(Color32::from_rgb(16, 24, 38), a, 0.22);
        let border = mix_color(Color32::from_rgb(52, 68, 92), a, 0.45);
        let muted_c = Color32::from_rgb(201, 210, 224);
        (bg, panel, border, muted_c)
    }

    /// Una riga della playlist (titolo, artista, durata): ritorna
    /// true se cliccata. Condivisa da colonna Semplice, tendina
    /// destra del Moderno 1 e tendina sotto del Moderno 2.
    fn playlist_row(
        &self,
        ui: &mut egui::Ui,
        i: usize,
        width: f32,
        dark: bool,
        modern: bool,
        border: Color32,
        muted_c: Color32,
    ) -> bool {
        let selected = self.current == Some(i);
        let row_h = 34.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
        let bg = if selected {
            accent().gamma_multiply(if dark || modern { 0.32 } else { 0.18 })
        } else if resp.hovered() {
            if modern {
                mix_color(border, Color32::BLACK, 0.22)
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            }
        } else if modern {
            mix_color(border, Color32::BLACK, 0.45)
        } else {
            Color32::TRANSPARENT
        };
        let p = ui.painter();
        p.rect_filled(rect, Rounding::same(8.0), bg);
        if modern {
            p.rect_stroke(
                rect.shrink(0.5),
                Rounding::same(8.0),
                Stroke::new(1.0_f32, if selected { accent() } else { border }),
            );
        }
        if selected {
            p.rect_filled(
                Rect::from_min_size(
                    rect.min + Vec2::new(0.0, 6.0),
                    Vec2::new(3.0, row_h - 12.0),
                ),
                Rounding::same(2.0),
                accent(),
            );
        }
        let title = self.track_title(i);
        let subtitle = self.tracks[i].artist.clone().unwrap_or_default();
        let text_color = if modern {
            Color32::WHITE
        } else {
            ui.visuals().text_color()
        };
        let title = truncate_to_width(p, &title, FontId::proportional(13.0), rect.width() - 52.0);
        p.text(
            rect.min + Vec2::new(10.0, 4.0),
            Align2::LEFT_TOP,
            &title,
            FontId::proportional(13.0),
            if selected {
                if modern {
                    mix_color(accent(), Color32::WHITE, 0.35)
                } else {
                    accent()
                }
            } else {
                text_color
            },
        );
        if !subtitle.is_empty() {
            let subtitle =
                truncate_to_width(p, &subtitle, FontId::proportional(11.0), rect.width() - 20.0);
            p.text(
                rect.min + Vec2::new(10.0, 19.0),
                Align2::LEFT_TOP,
                &subtitle,
                FontId::proportional(11.0),
                muted_c,
            );
        }
        if let Some(d) = self.tracks[i].duration {
            p.text(
                rect.max - Vec2::new(8.0, 9.0),
                Align2::RIGHT_TOP,
                fmt_time(d),
                FontId::proportional(11.0),
                muted_c,
            );
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }

    /// Intestazione playlist con azioni Apri/Salva/Svuota.
    fn playlist_header(
        &mut self,
        ui: &mut egui::Ui,
        modern: bool,
        muted_c: Color32,
        panel: Color32,
        border: Color32,
    ) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.tr().playlist)
                    .size(16.0)
                    .strong()
                    .color(if modern {
                        Color32::WHITE
                    } else {
                        ui.visuals().text_color()
                    }),
            );
            if !self.tracks.is_empty() {
                ui.label(
                    RichText::new(
                        self.tr()
                            .tracks_count
                            .replace("{n}", &self.tracks.len().to_string()),
                    )
                    .small()
                    .color(muted_c),
                );
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            // Nel Moderno pulsanti chiari su pannello scuro; nel
            // Semplice restano quelli di sempre.
            let make_button = |label: &str| {
                if modern {
                    egui::Button::new(
                        RichText::new(label).size(12.5).color(Color32::WHITE),
                    )
                    .fill(mix_color(panel, Color32::WHITE, 0.10))
                    .stroke(Stroke::new(1.0_f32, border))
                    .rounding(Rounding::same(8.0))
                } else {
                    egui::Button::new(label).small()
                }
            };
            if ui
                .add(make_button(self.tr().open_playlist))
                .on_hover_text(self.tr().open_playlist)
                .clicked()
            {
                self.open_playlist_dialog();
            }
            if ui
                .add_enabled(
                    !self.tracks.is_empty(),
                    make_button(self.tr().save_playlist),
                )
                .on_hover_text(self.tr().save_playlist)
                .clicked()
            {
                self.save_playlist_dialog();
            }
            if ui
                .add_enabled(
                    !self.tracks.is_empty(),
                    make_button(self.tr().clear_playlist),
                )
                .clicked()
            {
                self.clear_playlist();
            }
        });
        ui.add_space(6.0);
        if self.tracks.is_empty() {
            ui.label(RichText::new(self.tr().playlist_empty).color(muted_c));
        }
    }

    /// Pannello playlist a destra: colonna di sempre nel Tema
    /// Semplice (ridimensionabile), tendina a larghezza fissa nel
    /// Moderno 1 (allarga la finestra).
    fn playlist_panel(&mut self, ctx: &egui::Context, dark: bool, modern: bool) {
        let (_, panel, border, muted_light) = self.modern_colors();
        let frame = if modern {
            egui::Frame::none()
                .fill(panel)
                .stroke(Stroke::new(1.0_f32, border))
                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        } else {
            egui::Frame::none()
                .fill(if dark {
                    Color32::from_rgb(21, 23, 28)
                } else {
                    Color32::from_rgb(250, 251, 253)
                })
                .inner_margin(egui::Margin::symmetric(10.0, 8.0))
        };
        let panel_id = if modern { "playlist-moderno" } else { "playlist" };
        let mut side = egui::SidePanel::right(panel_id).frame(frame);
        side = if modern {
            side.resizable(false).exact_width(MODERN_DRAWER_WIDTH)
        } else {
            side.resizable(true)
                .default_width(240.0)
                .min_width(210.0)
                .max_width(340.0)
        };
        side.show(ctx, |ui| {
            let muted_c = if modern { muted_light } else { muted(dark) };
            self.playlist_header(ui, modern, muted_c, panel, border);
            let mut clicked = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    for i in 0..self.tracks.len() {
                        if self.playlist_row(
                            ui,
                            i,
                            ui.available_width(),
                            dark,
                            modern,
                            border,
                            muted_c,
                        ) {
                            clicked = Some(i);
                        }
                        ui.add_space(2.0);
                    }
                });
            if let Some(i) = clicked {
                self.play_index(i);
            }
        });
    }

    /// Tendina tracce del Moderno 2: pannello in basso sotto la
    /// striscia copertine, la finestra si allunga in altezza. Brani
    /// su due colonne, clic avvia.
    fn playlist_drawer_bottom(&mut self, ctx: &egui::Context) {
        let (_, panel, border, muted_c) = self.modern_colors();
        egui::TopBottomPanel::bottom("playlist-moderno-sotto")
            .resizable(false)
            .exact_height(MODERN_DRAWER_HEIGHT)
            .frame(
                egui::Frame::none()
                    .fill(panel)
                    .stroke(Stroke::new(1.0_f32, border))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| {
                self.playlist_header(ui, true, muted_c, panel, border);
                let mut clicked = None;
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        let col_w = (ui.available_width() - 10.0) * 0.5;
                        let mut i = 0;
                        while i < self.tracks.len() {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                for j in i..(i + 2).min(self.tracks.len()) {
                                    if self.playlist_row(
                                        ui, j, col_w, true, true, border, muted_c,
                                    ) {
                                        clicked = Some(j);
                                    }
                                }
                            });
                            ui.add_space(2.0);
                            i += 2;
                        }
                    });
                if let Some(i) = clicked {
                    self.play_index(i);
                }
            });
    }

    /// Miniatura copertina (circa 96 px) per la striscia del Tema
    /// Moderno: decodificata solo quando serve (miniatura visibile),
    /// cache con tetto di 48 e espulsione della meno recente.
    fn cover_thumbnail(
        &mut self,
        ctx: &egui::Context,
        index: usize,
    ) -> Option<egui::TextureId> {
        if let Some(pos) = self.thumb_cache.iter().position(|(i, _)| *i == index) {
            let entry = self.thumb_cache.remove(pos);
            let id = entry.1.as_ref().map(|t| t.id());
            self.thumb_cache.push(entry);
            return id;
        }
        let tex = self.tracks[index].cover.as_deref().and_then(|bytes| {
            let img = image::load_from_memory(bytes).ok()?;
            let img = img
                .resize_to_fill(96, 96, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            Some(ctx.load_texture(
                format!("miniatura-{index}"),
                color,
                egui::TextureOptions::LINEAR,
            ))
        });
        let id = tex.as_ref().map(|t| t.id());
        self.thumb_cache.push((index, tex));
        while self.thumb_cache.len() > 48 {
            self.thumb_cache.remove(0);
        }
        id
    }

    /// Riga avanzamento con tempi ai lati (Temi Moderni).
    fn modern_seek_row(&mut self, ui: &mut egui::Ui, muted_c: Color32, max_bar: f32) {
        let (played, total) = self
            .player
            .as_ref()
            .map(|pl| (pl.played, pl.duration))
            .unwrap_or((Duration::ZERO, None));
        let frac_now = match total {
            Some(t) if !t.is_zero() => (played.as_secs_f32() / t.as_secs_f32()).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let shown = self.seek_drag.unwrap_or(frac_now);
        let shown_time = match (self.seek_drag, total) {
            (Some(f), Some(t)) => Duration::from_secs_f32(t.as_secs_f32() * f),
            _ => played,
        };
        let total_str = total.map_or("--:--".to_string(), fmt_time);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(fmt_time(shown_time))
                    .size(12.5)
                    .color(muted_c),
            );
            let bar_w = (ui.available_width() - 58.0).clamp(140.0, max_bar);
            let (dragging, commit) = seek_bar(ui, shown, self.seek_drag, bar_w, true);
            self.seek_drag = dragging;
            if let (Some(f), Some(t)) = (commit, total) {
                self.seek(Duration::from_secs_f32(t.as_secs_f32() * f));
            }
            ui.label(RichText::new(total_str).size(12.5).color(muted_c));
        });
    }

    /// Comandi grandi su pastiglia, come CarPlayer: casuale,
    /// indietro, play/pausa, stop, avanti, ripeti.
    fn modern_controls(&mut self, ui: &mut egui::Ui, panel: Color32, border: Color32) {
        let has_tracks = !self.tracks.is_empty();
        egui::Frame::none()
            .fill(mix_color(panel, Color32::BLACK, 0.35))
            .stroke(Stroke::new(1.0_f32, border))
            .rounding(Rounding::same(999.0))
            .inner_margin(egui::Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if icon_button(
                        ui,
                        Icon::Shuffle,
                        self.tr().shuffle,
                        self.settings.shuffle,
                        has_tracks,
                        40.0,
                    ) {
                        self.settings.shuffle = !self.settings.shuffle;
                        self.settings.save();
                    }
                    if icon_button(ui, Icon::Prev, self.tr().prev, false, has_tracks, 40.0) {
                        self.prev();
                    }
                    let is_playing = self.player.as_ref().map_or(false, |pl| pl.is_playing());
                    let tip = if is_playing {
                        self.tr().pause
                    } else {
                        self.tr().play
                    };
                    if play_button_sized(ui, is_playing, has_tracks, tip, 56.0) {
                        self.play_pause();
                    }
                    if icon_button(
                        ui,
                        Icon::Stop,
                        self.tr().stop,
                        false,
                        self.current.is_some(),
                        40.0,
                    ) {
                        self.stop_current();
                    }
                    if icon_button(ui, Icon::Next, self.tr().next, false, has_tracks, 40.0) {
                        self.next();
                    }
                    if icon_button(
                        ui,
                        Icon::Repeat,
                        self.tr().repeat,
                        self.settings.repeat,
                        true,
                        40.0,
                    ) {
                        self.settings.repeat = !self.settings.repeat;
                        self.settings.save();
                    }
                });
            });
    }

    fn modern_volume_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let _ = icon_button(ui, Icon::Volume, self.tr().volume, false, false, 26.0);
            let mut volume = self.settings.volume;
            let slider = egui::Slider::new(&mut volume, 0.0..=1.0)
                .show_value(false)
                .trailing_fill(true);
            if ui.add(slider).changed() {
                self.settings.volume = volume;
                if let Some(pl) = self.player.as_mut() {
                    pl.set_volume(volume);
                }
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.settings.save();
            }
        });
    }

    fn modern_messages(&self, ui: &mut egui::Ui) {
        if let Some(msg) = &self.message {
            let color = if self.message_error { ERROR } else { accent() };
            ui.colored_label(color, msg);
        }
        if let Some(err) = self.init_error {
            ui.colored_label(ERROR, self.error_text(err, None));
        }
    }

    /// Striscia copertine in basso: scorrevole anche con la rotella,
    /// clic su una miniatura avvia quel brano.
    fn modern_strip(
        &mut self,
        ui: &mut egui::Ui,
        strip: Rect,
        panel: Color32,
        muted_c: Color32,
    ) {
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(strip), |ui| {
            if self.tracks.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(34.0);
                    ui.label(
                        RichText::new(self.tr().playlist_empty)
                            .size(14.0)
                            .color(muted_c),
                    );
                });
                return;
            }
            let mut clicked = None;
            egui::ScrollArea::horizontal()
                .id_salt("striscia-copertine")
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for i in 0..self.tracks.len() {
                            let selected = self.current == Some(i);
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(84.0, 112.0), Sense::click());
                            let cover_rect = Rect::from_min_size(rect.min, Vec2::splat(84.0));
                            let p = ui.painter();
                            // Solo le miniature visibili vengono
                            // decodificate e disegnate.
                            let tex = if ui.is_rect_visible(cover_rect) {
                                self.cover_thumbnail(ui.ctx(), i)
                            } else {
                                None
                            };
                            match tex {
                                Some(id) => {
                                    egui::Image::new((id, Vec2::splat(84.0)))
                                        .rounding(Rounding::same(12.0))
                                        .paint_at(ui, cover_rect);
                                }
                                None => {
                                    // Senza copertina: disco colorato con
                                    // l'iniziale del titolo.
                                    p.rect_filled(
                                        cover_rect,
                                        Rounding::same(12.0),
                                        mix_color(panel, accent(), 0.35),
                                    );
                                    let c = cover_rect.center();
                                    p.circle_filled(c, 30.0, Color32::from_gray(24));
                                    p.circle_stroke(
                                        c,
                                        30.0,
                                        Stroke::new(1.0_f32, Color32::from_white_alpha(70)),
                                    );
                                    p.circle_filled(c, 10.0, accent());
                                    let initial = self
                                        .track_title(i)
                                        .chars()
                                        .next()
                                        .unwrap_or('♪')
                                        .to_uppercase()
                                        .to_string();
                                    p.text(
                                        c,
                                        Align2::CENTER_CENTER,
                                        initial,
                                        FontId::proportional(17.0),
                                        Color32::WHITE,
                                    );
                                }
                            }
                            p.rect_stroke(
                                cover_rect.shrink(1.0),
                                Rounding::same(12.0),
                                Stroke::new(
                                    if selected { 2.5_f32 } else { 1.0_f32 },
                                    if selected {
                                        accent()
                                    } else {
                                        Color32::from_white_alpha(45)
                                    },
                                ),
                            );
                            let title = self.track_title(i);
                            let shown_title = truncate_to_width(
                                p,
                                &title,
                                FontId::proportional(11.5),
                                84.0,
                            );
                            p.text(
                                egui::pos2(rect.center().x, rect.bottom() - 20.0),
                                Align2::CENTER_TOP,
                                shown_title,
                                FontId::proportional(11.5),
                                if selected {
                                    mix_color(accent(), Color32::WHITE, 0.35)
                                } else {
                                    muted_c
                                },
                            );
                            let resp = resp.on_hover_text(title);
                            if resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                clicked = Some(i);
                            }
                        }
                    });
                });
            if let Some(i) = clicked {
                self.play_index(i);
            }
        });
    }

    /// Area centrale dei Temi Moderni. Moderno 1: disco grande in
    /// alto al centro, comandi sotto. Moderno 2: orizzontale stile
    /// CarPlayer, disco a sinistra e comandi a destra. In entrambi
    /// striscia copertine in basso.
    fn modern_central(&mut self, ctx: &egui::Context, interface: Interface) {
        let (bg, panel, border, muted_c) = self.modern_colors();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(bg)
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                // Sfumatura verticale tinta del colore scelto, come i
                // fondi di CarPlayer: leggera, disegnata una volta.
                {
                    use egui::epaint::Vertex;
                    let top = mix_color(bg, accent(), 0.20);
                    let mut mesh = egui::Mesh::default();
                    for (pos, color) in [
                        (full.left_top(), top),
                        (full.right_top(), top),
                        (full.right_bottom(), bg),
                        (full.left_bottom(), bg),
                    ] {
                        mesh.vertices.push(Vertex {
                            pos,
                            uv: egui::pos2(0.0, 0.0),
                            color,
                        });
                    }
                    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                    ui.painter().add(egui::Shape::mesh(mesh));
                }

                let strip_h = 122.0;
                let gap = 12.0;
                let stage_h = (full.height() - strip_h - gap).max(230.0);
                let stage = Rect::from_min_size(full.min, Vec2::new(full.width(), stage_h));
                let p = ui.painter();
                p.rect_filled(stage, Rounding::same(18.0), panel);
                p.rect_stroke(
                    stage.shrink(0.5),
                    Rounding::same(18.0),
                    Stroke::new(1.0_f32, border),
                );
                let inner = stage.shrink(18.0);

                if interface == Interface::Modern2 {
                    // Orizzontale: disco a sinistra, resto a destra.
                    let disc_size = inner
                        .height()
                        .min(300.0)
                        .min(inner.width() * 0.40)
                        .clamp(130.0, 300.0);
                    let disc_center =
                        egui::pos2(inner.left() + disc_size * 0.5, inner.center().y);
                    draw_vinyl_at(
                        ui.painter(),
                        disc_center,
                        disc_size,
                        self.angle,
                        true,
                        self.cover_tex.as_ref(),
                        self.settings.disc_style,
                    );
                    self.disc_center = Some(disc_center);
                    self.disc_radius = disc_size * 0.5;
                    self.modern_scratch_ring(ui, disc_center, disc_size);

                    let info = Rect::from_min_max(
                        egui::pos2(inner.left() + disc_size + 28.0, inner.top()),
                        inner.max,
                    );
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info), |ui| {
                        ui.vertical(|ui| {
                            ui.add_space(((info.height() - 236.0) * 0.5).max(0.0));
                            self.modern_title_block(ui, muted_c, 26.0);
                            ui.add_space(14.0);
                            self.modern_seek_row(ui, muted_c, 430.0);
                            ui.add_space(10.0);
                            self.modern_controls(ui, panel, border);
                            ui.add_space(10.0);
                            self.modern_volume_row(ui);
                            self.modern_messages(ui);
                        });
                    });
                } else {
                    // Moderno 1: disco sopra al centro, comandi sotto.
                    let disc_size = (inner.height() - 252.0).clamp(150.0, 262.0);
                    let disc_center = egui::pos2(
                        inner.center().x,
                        inner.top() + disc_size * 0.5,
                    );
                    draw_vinyl_at(
                        ui.painter(),
                        disc_center,
                        disc_size,
                        self.angle,
                        true,
                        self.cover_tex.as_ref(),
                        self.settings.disc_style,
                    );
                    self.disc_center = Some(disc_center);
                    self.disc_radius = disc_size * 0.5;
                    self.modern_scratch_ring(ui, disc_center, disc_size);

                    let info = Rect::from_min_max(
                        egui::pos2(inner.left(), inner.top() + disc_size + 8.0),
                        inner.max,
                    );
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info), |ui| {
                        ui.vertical_centered(|ui| {
                            self.modern_title_block(ui, muted_c, 24.0);
                            ui.add_space(8.0);
                            // Avanzamento centrato, largo al massimo 540.
                            let seek_w = info.width().min(540.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(seek_w, 26.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    self.modern_seek_row(ui, muted_c, 470.0);
                                },
                            );
                            ui.add_space(8.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(334.0, 72.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    self.modern_controls(ui, panel, border);
                                },
                            );
                            ui.add_space(8.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(220.0, 28.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    self.modern_volume_row(ui);
                                },
                            );
                            self.modern_messages(ui);
                        });
                    });
                }

                let strip = Rect::from_min_size(
                    egui::pos2(full.left(), stage.bottom() + gap),
                    Vec2::new(full.width(), strip_h),
                );
                self.modern_strip(ui, strip, panel, muted_c);
            });
    }

    fn modern_title_block(&self, ui: &mut egui::Ui, muted_c: Color32, title_size: f32) {
        let title = self.title();
        ui.add(
            egui::Label::new(
                RichText::new(&title)
                    .size(title_size)
                    .strong()
                    .color(Color32::WHITE),
            )
            .truncate(),
        )
        .on_hover_text(title);
        if let Some(a) = self.artist() {
            ui.add(
                egui::Label::new(RichText::new(&a).size(16.0).color(muted_c)).truncate(),
            )
            .on_hover_text(a);
        } else {
            ui.label(RichText::new(" ").size(16.0));
        }
    }

    fn modern_scratch_ring(&self, ui: &egui::Ui, center: egui::Pos2, disc_size: f32) {
        if let Some(sc) = &self.scratch {
            let a = accent();
            let alpha = (90.0 + (sc.velocity.abs() * 14.0).min(140.0)) as u8;
            ui.painter().circle_stroke(
                center,
                disc_size * 0.5 + 3.0,
                Stroke::new(
                    2.5_f32,
                    Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), alpha),
                ),
            );
        }
    }
}

impl App {
    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        // Schermo intero manuale (pulsante/F11) o uscita: mai in
        // modalità salvaschermo, così muovere il mouse non lo chiude.
        // Livello finestra sempre normale: il sempre-in-primo-piano
        // vale solo per il salvaschermo automatico.
        self.fullscreen = on;
        self.fullscreen_auto = false;
        self.auto_since = None;
        self.auto_anchor = None;
        self.auto_topmost_at = None;
        #[cfg(windows)]
        thumbnail::set_screensaver_foreground(false, false);
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
        ctx.request_repaint();
    }

    /// Entrata automatica del salvaschermo dopo inattività del PC.
    fn enter_screensaver(&mut self, ctx: &egui::Context) {
        self.fullscreen = true;
        self.fullscreen_auto = true;
        self.auto_minimal = self.settings.screensaver_minimal;
        self.auto_since = Some(Instant::now());
        self.auto_anchor = ctx.input(|i| i.pointer.latest_pos());
        self.auto_topmost_at = Some(Instant::now());
        // Davanti a tutte le finestre aperte, non sotto: livello
        // sempre in primo piano (egui/winit) più HWND_TOPMOST e
        // attivazione diretti su Windows. L'ordine Z viene
        // riasserito nei primi secondi, perché winit applica lo
        // schermo intero con un attimo di ritardo.
        debug_assert!(screensaver_always_on_top(self.fullscreen_auto));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        #[cfg(windows)]
        thumbnail::set_screensaver_foreground(true, true);
        ctx.request_repaint();
    }

    /// Uscita dal salvaschermo: torna la finestra di prima, musica,
    /// posizione, playlist e volume intatti. L'inattività riparte da
    /// zero perché il mouse si è mosso.
    fn exit_screensaver(&mut self, ctx: &egui::Context) {
        self.fullscreen = false;
        self.fullscreen_auto = false;
        self.auto_since = None;
        self.auto_anchor = None;
        self.auto_topmost_at = None;
        self.last_window_activity = Instant::now();
        // Ripristina il livello normale prima di uscire dallo schermo
        // intero: la finestra torna quella di prima e non resta
        // sempre in primo piano.
        debug_assert!(!screensaver_always_on_top(self.fullscreen_auto));
        #[cfg(windows)]
        thumbnail::set_screensaver_foreground(false, false);
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        ctx.request_repaint();
    }

    /// Schermata a schermo intero: in alto a sinistra il gruppo con il
    /// disco che gira (copertina grande + cerchietto centrale), il nome
    /// della traccia e l'artista; il resto dello schermo è per gli effetti
    /// colorati leggeri (aloni, anelli, onde e barre disegnati a vettore,
    /// poche decine di forme, circa 30 aggiornamenti al secondo mentre
    /// suona, fermi in pausa). Le barre sono un'animazione musicale, non
    /// un analizzatore audio reale: leggerlo richiederebbe di riscrivere
    /// il percorso audio, troppo rischioso per un effetto decorativo.
    fn fullscreen_ui(&mut self, ctx: &egui::Context, dark: bool) {
        let t = self.tr();
        let playing = self.player.as_ref().map_or(false, |p| p.is_playing());
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none().fill(if dark {
                    Color32::from_rgb(9, 11, 17)
                } else {
                    Color32::from_rgb(238, 241, 248)
                }),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                let fx = self.fx_time;
                let palette: Vec<Color32> = if self.cover_palette.is_empty() {
                    vec![
                        accent(),
                        Color32::from_rgb(45, 190, 200),
                        Color32::from_rgb(140, 95, 240),
                        Color32::from_rgb(235, 95, 160),
                    ]
                } else {
                    self.cover_palette.clone()
                };
                let col = |i: usize, alpha: u8| {
                    let c = palette[i % palette.len()];
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
                };
                let min_dim = rect.width().min(rect.height());

                // Aloni morbidi che si muovono piano (5 forme x 3 veli).
                for i in 0..5 {
                    let fi = i as f32;
                    let cx = rect.left()
                        + rect.width()
                            * (0.5 + 0.38 * (fx * 0.11 + fi * 1.7).sin());
                    let cy = rect.top()
                        + rect.height()
                            * (0.52 + 0.34 * (fx * 0.09 + fi * 2.3).cos());
                    let base_r = min_dim * (0.20 + 0.035 * fi);
                    // Più veli con poca opacità: alone morbido, niente
                    // cerchi netti uno dentro l'altro.
                    for (k, alpha) in
                        [(1.0, 7u8), (0.82, 8), (0.64, 10), (0.46, 12), (0.30, 14)]
                    {
                        p.circle_filled(
                            egui::pos2(cx, cy),
                            base_r * k,
                            col(i, if dark { alpha } else { alpha / 2 }),
                        );
                    }
                }

                // Disco in alto a sinistra.
                let margin = (min_dim * 0.055).clamp(24.0, 56.0);
                let disc = (min_dim * 0.44).clamp(170.0, 430.0);
                let disc_c = rect.min + Vec2::new(margin + disc * 0.5, margin + disc * 0.5);
                // Anelli che si allargano dal disco e svaniscono.
                for k in 0..3 {
                    let phase = (fx * 0.14 + k as f32 / 3.0) % 1.0;
                    p.circle_stroke(
                        disc_c,
                        disc * 0.5 * (1.06 + phase * 0.42),
                        Stroke::new(
                            2.0_f32,
                            col(k, ((1.0 - phase) * 80.0) as u8),
                        ),
                    );
                }
                self.disc_center = Some(disc_c);
                self.disc_radius = disc * 0.5;
                draw_vinyl_at(&p, disc_c, disc, self.angle, dark, self.cover_tex.as_ref(), self.settings.disc_style);
                // Scratch in corso: anello del tema intorno al disco.
                if let Some(sc) = &self.scratch {
                    let a = accent();
                    let alpha = (90.0 + (sc.velocity.abs() * 14.0).min(140.0)) as u8;
                    p.circle_stroke(
                        disc_c,
                        disc * 0.5 + 4.0,
                        Stroke::new(
                            3.0_f32,
                            Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), alpha),
                        ),
                    );
                }

                // Onda leggera a metà schermo.
                let wave_y = rect.top() + rect.height() * 0.66;
                let pts: Vec<egui::Pos2> = (0..=72)
                    .map(|i| {
                        let x = i as f32 / 72.0;
                        let y = wave_y
                            + (x * 9.0 + fx * 1.7).sin() * min_dim * 0.022
                            + (x * 23.0 - fx * 2.6).sin() * min_dim * 0.010;
                        egui::pos2(rect.left() + x * rect.width(), y)
                    })
                    .collect();
                p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, col(1, 110))));

                // Barre colorate in basso (animazione, non spettro reale).
                let bars = 36usize;
                let bar_area_h = rect.height() * 0.16;
                let slot = rect.width() / bars as f32;
                for i in 0..bars {
                    let fi = i as f32;
                    let h = bar_area_h
                        * (0.22
                            + 0.38 * (0.5 + 0.5 * (fx * 2.1 + fi * 0.55).sin())
                            + 0.30 * (0.5 + 0.5 * (fx * 3.4 + fi * 1.31).sin()));
                    let x = rect.left() + slot * fi + slot * 0.22;
                    let bar = Rect::from_min_max(
                        egui::pos2(x, rect.bottom() - h),
                        egui::pos2(x + slot * 0.56, rect.bottom()),
                    );
                    p.rect_filled(bar, Rounding::same(4.0), col(i, if dark { 150 } else { 110 }));
                }

                // Nome traccia e artista accanto al disco, in alto a
                // sinistra, allineati al centro del disco.
                let text_x = rect.left() + margin + disc + 34.0;
                let text_w = (rect.right() - margin - text_x).max(180.0);
                let title_size = (rect.width() * 0.030).clamp(26.0, 46.0);
                let text_rect = Rect::from_min_size(
                    egui::pos2(text_x, rect.top() + margin),
                    Vec2::new(text_w, disc),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(text_rect), |ui| {
                    ui.vertical(|ui| {
                        ui.add_space((disc * 0.5 - title_size * 1.55).max(0.0));
                        let title = self.title();
                        let title_color = if dark {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(24, 28, 38)
                        };
                        // A schermo intero il titolo lungo va a capo
                        // invece di troncare: c'è spazio.
                        ui.add(egui::Label::new(
                            RichText::new(&title)
                                .size(title_size)
                                .strong()
                                .color(title_color),
                        ))
                        .on_hover_text(title);
                        if let Some(a) = self.artist() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&a)
                                        .size(title_size * 0.55)
                                        // Colore copertina schiarito: resta
                                        // leggibile sopra gli aloni.
                                        .color({
                                            let c = col(0, 255);
                                            Color32::from_rgb(
                                                ((c.r() as u16 + 255) / 2) as u8,
                                                ((c.g() as u16 + 255) / 2) as u8,
                                                ((c.b() as u16 + 255) / 2) as u8,
                                            )
                                        }),
                                )
                                .truncate(),
                            )
                            .on_hover_text(a);
                        }
                        ui.add_space(10.0);
                        if let Some(i) = self.current {
                            ui.label(
                                RichText::new(
                                    t.track_position
                                        .replace("{i}", &(i + 1).to_string())
                                        .replace("{n}", &self.tracks.len().to_string()),
                                )
                                .size(15.0)
                                .color(muted(dark)),
                            );
                            // Col casuale acceso il prossimo non si sa
                            // prima: meglio non annunciarlo.
                            let next_idx = if self.settings.shuffle {
                                None
                            } else if i + 1 < self.tracks.len() {
                                Some(i + 1)
                            } else if self.settings.repeat && !self.tracks.is_empty() {
                                Some(0)
                            } else {
                                None
                            };
                            if let Some(n) = next_idx {
                                if n != i {
                                    let next_title = self.track_title(n);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(
                                                t.next_up.replace("{title}", &next_title),
                                            )
                                            .size(15.0)
                                            .color(muted(dark)),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(next_title);
                                }
                            }
                        }
                    });
                });

                // Uscita visibile in alto a destra (oltre a Esc).
                let exit_rect = Rect::from_min_size(
                    egui::pos2(rect.right() - margin - 190.0, rect.top() + margin * 0.6),
                    Vec2::new(190.0, 36.0),
                );
                let mut exit = false;
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(exit_rect), |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(
                                RichText::new(format!("× {}  (Esc)", t.exit_fullscreen))
                                    .size(14.0),
                            )
                            .clicked()
                        {
                            exit = true;
                        }
                    });
                });
                if exit {
                    self.set_fullscreen(ctx, false);
                    return;
                }

                // Progresso e comandi essenziali in basso al centro,
                // sopra le barre.
                let ctrl_w = (rect.width() * 0.62).clamp(340.0, 760.0);
                let ctrl_rect = Rect::from_min_size(
                    egui::pos2(
                        rect.center().x - ctrl_w * 0.5,
                        rect.bottom() - bar_area_h - 132.0,
                    ),
                    Vec2::new(ctrl_w, 126.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(ctrl_rect), |ui| {
                    ui.vertical_centered(|ui| {
                        let (played, total) = self
                            .player
                            .as_ref()
                            .map(|pl| (pl.played, pl.duration))
                            .unwrap_or((Duration::ZERO, None));
                        let frac_now = match total {
                            Some(tt) if !tt.is_zero() => {
                                (played.as_secs_f32() / tt.as_secs_f32()).clamp(0.0, 1.0)
                            }
                            _ => 0.0,
                        };
                        let shown = self.seek_drag.unwrap_or(frac_now);
                        let shown_time = match (self.seek_drag, total) {
                            (Some(f), Some(tt)) => {
                                Duration::from_secs_f32(tt.as_secs_f32() * f)
                            }
                            _ => played,
                        };
                        let total_str = total.map_or("--:--".to_string(), fmt_time);
                        ui.horizontal(|ui| {
                            let w = ui.available_width();
                            let bar_w = (w - 118.0).max(160.0);
                            ui.add_space(((w - bar_w - 96.0) / 2.0).max(0.0));
                            ui.label(
                                RichText::new(fmt_time(shown_time))
                                    .size(13.0)
                                    .color(muted(dark)),
                            );
                            let (dragging, commit) =
                                seek_bar(ui, shown, self.seek_drag, bar_w, dark);
                            self.seek_drag = dragging;
                            if let (Some(f), Some(tt)) = (commit, total) {
                                self.seek(Duration::from_secs_f32(tt.as_secs_f32() * f));
                            }
                            ui.label(
                                RichText::new(total_str).size(13.0).color(muted(dark)),
                            );
                        });
                        ui.add_space(6.0);
                        let has_tracks = !self.tracks.is_empty();
                        ui.horizontal(|ui| {
                            let w = ui.available_width();
                            ui.add_space(((w - 382.0) / 2.0).max(0.0));
                            if icon_button(ui, Icon::Prev, t.prev, false, has_tracks, 44.0) {
                                self.prev();
                            }
                            let tip = if playing { t.pause } else { t.play };
                            if play_button_sized(ui, playing, has_tracks, tip, 62.0) {
                                self.play_pause();
                            }
                            if icon_button(
                                ui,
                                Icon::Stop,
                                t.stop,
                                false,
                                self.current.is_some(),
                                44.0,
                            ) {
                                self.stop_current();
                            }
                            if icon_button(ui, Icon::Next, t.next, false, has_tracks, 44.0) {
                                self.next();
                            }
                            ui.add_space(14.0);
                            let _ = icon_button(ui, Icon::Volume, t.volume, false, false, 28.0);
                            let mut volume = self.settings.volume;
                            let slider = egui::Slider::new(&mut volume, 0.0..=1.0)
                                .show_value(false)
                                .trailing_fill(true);
                            if ui.add(slider).changed() {
                                self.settings.volume = volume;
                                if let Some(pl) = self.player.as_mut() {
                                    pl.set_volume(volume);
                                }
                            }
                            if ui.input(|i| i.pointer.any_released()) {
                                self.settings.save();
                            }
                        });
                        if let Some(msg) = &self.message {
                            let color = if self.message_error { ERROR } else { accent() };
                            ui.colored_label(color, msg);
                        }
                    });
                });
            });
    }

    /// Animazione minimale da salvaschermo: sfondo scuro e calmo,
    /// pochi aloni lentissimi dai colori della copertina, disco e
    /// titolo discreti che derivano piano (niente elementi fissi
    /// luminosi), ridisegnata a ogni fotogramma (vsync) così il disco
    /// gira fluido senza scatti. Si esce muovendo
    /// il mouse: niente comandi da premere.
    fn minimal_screensaver_ui(&mut self, ctx: &egui::Context) {
        let t = self.tr();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(5, 6, 10)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                let st = self.saver_time;
                let palette: Vec<Color32> = if self.cover_palette.is_empty() {
                    vec![
                        accent(),
                        Color32::from_rgb(45, 140, 160),
                        Color32::from_rgb(110, 80, 190),
                    ]
                } else {
                    self.cover_palette.clone()
                };
                let col = |i: usize, alpha: u8| {
                    let c = palette[i % palette.len()];
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
                };
                let min_dim = rect.width().min(rect.height());

                // Tre aloni appena visibili, lentissimi.
                for i in 0..3 {
                    let fi = i as f32;
                    let cx = rect.left()
                        + rect.width() * (0.5 + 0.30 * (st * 0.021 + fi * 2.1).sin());
                    let cy = rect.top()
                        + rect.height() * (0.5 + 0.26 * (st * 0.017 + fi * 2.9).cos());
                    let base_r = min_dim * (0.30 + 0.05 * fi);
                    for (k, alpha) in [(1.0, 5u8), (0.7, 6), (0.45, 7)] {
                        p.circle_filled(egui::pos2(cx, cy), base_r * k, col(i, alpha));
                    }
                }

                // Gruppo disco + titolo che deriva piano intorno al
                // centro (pochi pixel, in minuti): niente resta fermo
                // e luminoso nello stesso punto.
                let drift = Vec2::new(
                    (st * 0.013).sin() * min_dim * 0.022,
                    (st * 0.011).cos() * min_dim * 0.018,
                );
                let disc = (min_dim * 0.36).clamp(150.0, 360.0);
                let disc_c = rect.center() + drift + Vec2::new(0.0, -disc * 0.16);
                self.disc_center = None;
                draw_vinyl_at(&p, disc_c, disc, self.angle, true, self.cover_tex.as_ref(), self.settings.disc_style);

                let title = self.title();
                p.text(
                    disc_c + Vec2::new(0.0, disc * 0.5 + 34.0),
                    Align2::CENTER_CENTER,
                    &title,
                    FontId::proportional(24.0),
                    Color32::from_rgba_unmultiplied(235, 238, 245, 205),
                );
                if let Some(a) = self.artist() {
                    p.text(
                        disc_c + Vec2::new(0.0, disc * 0.5 + 64.0),
                        Align2::CENTER_CENTER,
                        &a,
                        FontId::proportional(16.0),
                        Color32::from_rgba_unmultiplied(190, 198, 214, 170),
                    );
                }
                p.text(
                    egui::pos2(rect.center().x, rect.bottom() - 26.0),
                    Align2::CENTER_CENTER,
                    t.screensaver_exit_hint,
                    FontId::proportional(13.0),
                    Color32::from_rgba_unmultiplied(160, 168, 184, 110),
                );
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Il Tema Moderno è sempre scuro (stile CarPlayer): chiaro/
        // scuro resta per il Tema Semplice e lo schermo intero.
        let interface = self.settings.interface;
        let modern = interface.is_modern();
        apply_style(
            ctx,
            self.settings.dark || modern,
            self.settings.accent,
        );

        // File aperti mentre il programma è già in esecuzione (seconda
        // istanza inoltrata qui): porta la finestra davanti e chiedi
        // aggiungi alla playlist attuale o nuova playlist.
        #[cfg(windows)]
        for (queue, paths) in thumbnail::take_incoming() {
            if queue {
                // Raggruppa le invocazioni ravvicinate della selezione
                // multipla: si aggiunge tutto insieme dopo una breve
                // quiete, in ordine, senza finestre a raffica.
                self.pending_queue.extend(paths);
                self.pending_queue_since = Some(Instant::now());
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.request_external_open(paths);
            }
        }
        if let Some(since) = self.pending_queue_since {
            if since.elapsed() >= Duration::from_millis(600) {
                self.pending_queue_since = None;
                let batch = dedup_queue_batch(std::mem::take(&mut self.pending_queue));
                if !batch.is_empty() {
                    self.queue_add(batch);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        let dark = self.settings.dark;

        if self.applied_lang != Some(self.settings.lang) {
            self.applied_lang = Some(self.settings.lang);
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                self.tr().window_title.to_string(),
            ));
        }

        // Anteprima barra applicazioni: titolo e artista su sfondo
        // copertina attenuata o colori sfumati, mai l'interfaccia.
        #[cfg(windows)]
        {
            let (title, artist, cover, has_track) = match self.current {
                Some(i) => (
                    self.track_title(i),
                    self.tracks[i].artist.clone().unwrap_or_default(),
                    self.tracks[i].cover.clone(),
                    true,
                ),
                None => (self.tr().app_name.to_string(), String::new(), None, false),
            };
            let key = (
                self.current,
                title.clone(),
                dark,
                self.settings.lang,
                self.settings.accent,
            );
            if self.thumb_key.as_ref() != Some(&key) {
                self.thumb_key = Some(key);
                thumbnail::set_info(title, artist, dark, cover, has_track, accent_rgb());
            }
        }

        // Avanzamento nella barra delle applicazioni, come la copia
        // file di Esplora file: verde mentre suona, giallo fermo in
        // pausa, niente barra dopo Stop/senza brano/fine playlist.
        // Sempre attivo, nessuna impostazione da cercare.
        #[cfg(windows)]
        {
            let now = Instant::now();
            let (playing_now, paused_now, finished_now, played_now, duration_now) =
                match self.player.as_ref() {
                    Some(pl) => (
                        pl.is_playing(),
                        pl.is_paused(),
                        pl.is_finished(),
                        pl.played,
                        pl.duration,
                    ),
                    None => (false, false, false, Duration::ZERO, None),
                };
            let progress = taskbar_progress(
                self.current.is_some(),
                self.stopped,
                playing_now,
                paused_now,
                finished_now,
                played_now,
                duration_now,
                self.seek_drag,
            );
            // Ri-ancora ai cambi di stato o brano subito (seek,
            // scratch, Stop, cambio traccia, dissolvenza, Ripeti) e
            // circa una volta al secondo mentre suona; il thread
            // Windows estrapola tra un'ancora e l'altra.
            let state_changed = match self.taskbar_anchor {
                Some((prev, prev_track, _)) => {
                    std::mem::discriminant(&prev) != std::mem::discriminant(&progress)
                        || prev_track != self.current
                        || matches!(
                            (prev, progress),
                            (TaskbarProgress::Paused(a), TaskbarProgress::Paused(b))
                                if a.abs_diff(b) >= 2
                        )
                }
                None => true,
            };
            let stale = self
                .taskbar_anchor
                .map_or(true, |(_, _, t)| now.duration_since(t) >= Duration::from_secs(1));
            if state_changed || (playing_now && stale) || self.scratch.is_some() {
                self.taskbar_anchor = Some((progress, self.current, now));
                thumbnail::set_progress(progress, played_now, duration_now);
            }
        }

        // Trascina e rilascia file audio, cartelle o playlist sulla finestra.
        let (dropped, hovered_paths): (Vec<PathBuf>, Vec<PathBuf>) = ctx.input(|i| {
            (
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect(),
                i.raw
                    .hovered_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect(),
            )
        });
        // Ripiego Windows: a volte l'evento di rilascio di egui/winit non
        // arriva (l'overlay compare ma i brani non vengono aggiunti). Se i
        // file in hover spariscono con il pulsante rilasciato e il cursore
        // ancora dentro la finestra, era un rilascio: usiamo quei percorsi.
        // Se invece il trascinamento esce dalla finestra, il cursore è fuori
        // o il pulsante è ancora premuto, e non aggiungiamo niente.
        #[cfg(windows)]
        let mut dropped = dropped;
        #[cfg(windows)]
        if dropped.is_empty()
            && hovered_paths.is_empty()
            && !self.hovered_prev.is_empty()
            && thumbnail::drop_released_inside()
        {
            dropped = std::mem::take(&mut self.hovered_prev);
        }
        self.hovered_prev = hovered_paths.clone();
        if !dropped.is_empty() {
            self.hovered_prev.clear();
            self.add_paths(dropped);
        }
        let hovering = !hovered_paths.is_empty();

        if self.cover_for != self.current {
            self.cover_for = self.current;
            let bytes = self
                .current
                .and_then(|i| self.tracks[i].cover.as_deref());
            let (tex, palette) = match bytes {
                Some(b) => (load_cover(ctx, b), cover_palette(b)),
                None => (None, Vec::new()),
            };
            self.cover_tex = tex;
            self.cover_palette = palette;
        }

        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        let playing = self.player.as_ref().map_or(false, |p| p.is_playing());
        if playing && self.scratch.is_none() {
            // Animazione sul tempo reale, ma con tetto per fotogramma:
            // se un fotogramma arriva tardi (carico momentaneo) il
            // disco non fa un salto in avanti, recupera in modo
            // continuo. La posizione del brano usa invece il tempo
            // reale pieno.
            let anim_dt = anim_step(dt);
            self.angle = (self.angle + anim_dt * SPIN_SPEED) % TAU;
            self.fx_time += anim_dt;
            if let Some(p) = self.player.as_mut() {
                p.played += Duration::from_secs_f32(dt);
                p.update_fade(Duration::from_secs_f32(dt));
            }
            self.maybe_start_crossfade();
            // Ridisegno a ogni fotogramma (limitato dal vsync, circa
            // 60 al secondo): prima il salvaschermo minimale chiedeva
            // un ridisegno ogni 66 ms e quello completo ogni 33 ms,
            // e il disco girava a scatti. Le forme sono vettoriali e
            // leggere, la copertina è già in texture e non viene mai
            // ricaricata per fotogramma.
            ctx.request_repaint();
        }

        // Salvaschermo automatico: entrata dopo inattività del PC,
        // uscita muovendo il mouse. Lo schermo intero manuale non
        // viene toccato da questa logica.
        let mut saver_exited = false;
        {
            let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
            let clicked_or_key = ctx.input(|i| {
                i.pointer.any_click()
                    || i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
                        )
                    })
            });
            let window_activity = ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::PointerMoved(_)
                            | egui::Event::PointerButton { .. }
                            | egui::Event::Key { pressed: true, .. }
                            | egui::Event::Text(_)
                            | egui::Event::MouseWheel { .. }
                    )
                })
            });
            if window_activity {
                self.last_window_activity = now;
            }
            // Windows: inattività di tutto il PC. Altrove: ripiego
            // sull'inattività dentro la finestra.
            let idle = system_idle()
                .unwrap_or_else(|| now.duration_since(self.last_window_activity));
            if self.fullscreen_auto {
                self.saver_time += dt.min(0.25);
                // Primo piano riasserito: spesso nei primi 2 secondi
                // (winit sta ancora applicando schermo intero e
                // livello), poi una volta al secondo senza rubare il
                // fuoco, così nessuna finestra resta sopra.
                #[cfg(windows)]
                {
                    let since_start = self
                        .auto_since
                        .map(|t| now.duration_since(t))
                        .unwrap_or(Duration::ZERO);
                    let interval = if since_start < Duration::from_secs(2) {
                        Duration::from_millis(200)
                    } else {
                        Duration::from_secs(1)
                    };
                    let due = self
                        .auto_topmost_at
                        .map_or(true, |t| now.duration_since(t) >= interval);
                    if due {
                        self.auto_topmost_at = Some(now);
                        thumbnail::set_screensaver_foreground(true, false);
                    }
                }
                if self.auto_anchor.is_none() {
                    self.auto_anchor = pointer_pos;
                }
                let moved = match (self.auto_anchor, pointer_pos) {
                    (Some(a), Some(b)) => a.distance(b),
                    _ => 0.0,
                };
                let since = self
                    .auto_since
                    .map(|t| now.duration_since(t))
                    .unwrap_or(Duration::ZERO);
                // Input visto dal sistema (mouse anche su un altro
                // schermo, tastiera): l'inattività si è azzerata.
                let input_seen = system_idle().is_some_and(|d| d < Duration::from_secs(2));
                if screensaver_should_exit(since, moved, clicked_or_key, input_seen) {
                    self.exit_screensaver(ctx);
                    saver_exited = true;
                } else if self.auto_minimal {
                    // Minimale anche in pausa: gli aloni derivano piano
                    // e devono muoversi fluidi (il disco resta fermo).
                    ctx.request_repaint_after(Duration::from_millis(33));
                } else if !playing {
                    // Completa in pausa: effetti fermi, basta il
                    // controllo leggero per l'uscita col mouse.
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            } else if self.settings.screensaver && !self.fullscreen {
                let minimized =
                    ctx.input(|i| i.viewport().minimized.unwrap_or(false));
                let modal_open =
                    self.show_settings || self.show_info || self.pending_open.is_some();
                if screensaver_due(
                    true,
                    idle,
                    self.settings.screensaver_minutes,
                    self.fullscreen,
                    minimized,
                    modal_open,
                ) {
                    self.enter_screensaver(ctx);
                } else if !playing {
                    // Controllo inattività una volta al secondo.
                    ctx.request_repaint_after(Duration::from_secs(1));
                }
            }
        }

        self.handle_scratch(ctx);

        // Schermo intero: Esc esce, F11 entra/esce.
        if !saver_exited
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && self.fullscreen
        {
            self.set_fullscreen(ctx, false);
        }
        if !saver_exited && ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            let on = !self.fullscreen;
            self.set_fullscreen(ctx, on);
        }

        if self.scratch.is_none()
            && self.current.is_some()
            && self.player.as_ref().map_or(false, |p| p.is_finished())
        {
            self.advance();
        }

        if !saver_exited
            && self.scratch.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Space))
        {
            self.play_pause();
        }

        // Esito del controllo aggiornamenti.
        if let Some(rx) = &self.update_rx {
            if let Ok(state) = rx.try_recv() {
                self.update_state = state;
                self.update_rx = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }

        if self.fullscreen {
            if self.fullscreen_auto && self.auto_minimal {
                self.minimal_screensaver_ui(ctx);
            } else {
                self.fullscreen_ui(ctx, dark);
            }
        } else {
        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::none()
                    .fill(if modern {
                        self.modern_colors().0
                    } else {
                        Color32::TRANSPARENT
                    })
                    .inner_margin(egui::Margin::symmetric(10.0, 3.0)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.label(
                        RichText::new(self.tr().app_name)
                            .strong()
                            .size(15.0)
                            .color(accent()),
                    );
                    ui.separator();
                    ui.menu_button(self.tr().menu_file, |ui| {
                        if ui.button(self.tr().add_files).clicked() {
                            self.add_files();
                            ui.close_menu();
                        }
                        if ui.button(self.tr().open_playlist).clicked() {
                            self.open_playlist_dialog();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                !self.tracks.is_empty(),
                                egui::Button::new(self.tr().save_playlist),
                            )
                            .clicked()
                        {
                            self.save_playlist_dialog();
                            ui.close_menu();
                        }
                    });
                    if ui.button(self.tr().menu_settings).clicked() {
                        self.show_settings = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if modern {
                            // Tendina playlist del Tema Moderno: il
                            // pulsante la apre e la richiude, la
                            // finestra si allarga/restringe di
                            // conseguenza (logica misure in fondo).
                            if icon_button(
                                ui,
                                Icon::Playlist,
                                self.tr().show_playlist,
                                self.settings.drawer_open,
                                true,
                                28.0,
                            ) {
                                self.settings.drawer_open = !self.settings.drawer_open;
                                self.settings.save();
                            }
                        } else {
                            let (icon, tip) = if self.settings.show_list {
                                (Icon::Solo, self.tr().show_solo)
                            } else {
                                (Icon::Playlist, self.tr().show_playlist)
                            };
                            if icon_button(ui, icon, tip, !self.settings.show_list, true, 28.0)
                            {
                                self.settings.show_list = !self.settings.show_list;
                                self.settings.save();
                            }
                        }
                        if icon_button(
                            ui,
                            Icon::Fullscreen,
                            self.tr().fullscreen,
                            false,
                            true,
                            28.0,
                        ) {
                            self.set_fullscreen(ctx, true);
                        }
                        if icon_button(ui, Icon::Info, self.tr().about, self.show_info, true, 28.0)
                        {
                            self.show_info = !self.show_info;
                        }
                    });
                });
            });

        // Playlist: colonna nel Tema Semplice, tendina a destra nel
        // Moderno 1, tendina da sotto nel Moderno 2.
        if modern {
            if self.settings.drawer_open {
                if interface == Interface::Modern1 {
                    self.playlist_panel(ctx, dark, true);
                } else {
                    self.playlist_drawer_bottom(ctx);
                }
            }
            self.modern_central(ctx, interface);
        } else {
            if self.settings.show_list {
                self.playlist_panel(ctx, dark, false);
            }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(if dark {
                        Color32::from_rgb(17, 19, 23)
                    } else {
                        Color32::from_rgb(244, 246, 250)
                    })
                    .inner_margin(egui::Margin::symmetric(6.0, 4.0)),
            )
            .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                let avail = ui.available_height();
                // Disco leggermente più piccolo della 2.1.2 (max 300 -> 258):
                // lo spazio liberato va al testo della canzone ai lati.
                let size = (avail - 188.0)
                    .min(ui.available_width() - 16.0)
                    .clamp(104.0, 258.0);
                let (c, r) =
                    draw_vinyl(ui, self.angle, size, dark, self.cover_tex.as_ref(), self.settings.disc_style);
                self.disc_center = Some(c);
                self.disc_radius = r;
                // Scratch in corso: anello del tema intorno al disco,
                // più acceso quanto più la mano si muove in fretta.
                if let Some(sc) = &self.scratch {
                    let a = accent();
                    let alpha = (90.0 + (sc.velocity.abs() * 14.0).min(140.0)) as u8;
                    ui.painter().circle_stroke(
                        c,
                        r + 3.0,
                        Stroke::new(
                            2.5_f32,
                            Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), alpha),
                        ),
                    );
                }

                ui.add_space(8.0);
                // Titolo e artista su tutta la larghezza disponibile: si
                // tronca solo se davvero non ci sta (con i puntini), e il
                // testo completo si legge passando il mouse sopra.
                let title = self.title();
                ui.add(
                    egui::Label::new(RichText::new(&title).size(18.0).strong()).truncate(),
                )
                .on_hover_text(title);
                if let Some(a) = self.artist() {
                    ui.add(
                        egui::Label::new(RichText::new(&a).size(14.0).color(muted(dark)))
                            .truncate(),
                    )
                    .on_hover_text(a);
                } else {
                    ui.label(RichText::new(" ").size(14.0));
                }
                ui.add_space(4.0);

                // Tempi ai lati della barra di avanzamento.
                let (played, total) = self
                    .player
                    .as_ref()
                    .map(|p| (p.played, p.duration))
                    .unwrap_or((Duration::ZERO, None));
                let frac_now = match total {
                    Some(t) if !t.is_zero() => {
                        (played.as_secs_f32() / t.as_secs_f32()).clamp(0.0, 1.0)
                    }
                    _ => 0.0,
                };
                let shown = self.seek_drag.unwrap_or(frac_now);
                let shown_time = match (self.seek_drag, total) {
                    (Some(f), Some(t)) => Duration::from_secs_f32(t.as_secs_f32() * f),
                    _ => played,
                };
                let total_str = total.map_or("--:--".to_string(), fmt_time);
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    let bar_w = (w - 118.0).clamp(150.0, 300.0);
                    ui.add_space(((w - bar_w - 96.0) / 2.0).max(0.0));
                    ui.label(
                        RichText::new(fmt_time(shown_time))
                            .size(12.0)
                            .color(muted(dark)),
                    );
                    let (dragging, commit) = seek_bar(ui, shown, self.seek_drag, bar_w, dark);
                    self.seek_drag = dragging;
                    if let (Some(f), Some(t)) = (commit, total) {
                        self.seek(Duration::from_secs_f32(t.as_secs_f32() * f));
                    }
                    ui.label(RichText::new(total_str).size(12.0).color(muted(dark)));
                });

                // Comandi: precedente, play/pausa, stop, successivo, ripeti.
                ui.add_space(4.0);
                let has_tracks = !self.tracks.is_empty();
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    ui.add_space(((w - 254.0) / 2.0).max(0.0));
                    if icon_button(ui, Icon::Prev, self.tr().prev, false, has_tracks, 36.0) {
                        self.prev();
                    }
                    let is_playing = self.player.as_ref().map_or(false, |p| p.is_playing());
                    let tip = if is_playing {
                        self.tr().pause
                    } else {
                        self.tr().play
                    };
                    if play_button(ui, is_playing, has_tracks, tip) {
                        self.play_pause();
                    }
                    if icon_button(
                        ui,
                        Icon::Stop,
                        self.tr().stop,
                        false,
                        self.current.is_some(),
                        36.0,
                    ) {
                        self.stop_current();
                    }
                    if icon_button(ui, Icon::Next, self.tr().next, false, has_tracks, 36.0) {
                        self.next();
                    }
                    if icon_button(
                        ui,
                        Icon::Repeat,
                        self.tr().repeat,
                        self.settings.repeat,
                        true,
                        32.0,
                    ) {
                        self.settings.repeat = !self.settings.repeat;
                        self.settings.save();
                    }
                });

                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    ui.add_space(((w - 170.0) / 2.0).max(0.0));
                    let _ = icon_button(ui, Icon::Volume, self.tr().volume, false, false, 24.0);
                    let mut volume = self.settings.volume;
                    let slider = egui::Slider::new(&mut volume, 0.0..=1.0)
                        .show_value(false)
                        .trailing_fill(true);
                    if ui.add(slider).changed() {
                        self.settings.volume = volume;
                        if let Some(p) = self.player.as_mut() {
                            p.set_volume(volume);
                        }
                    }
                    if ui.input(|i| i.pointer.any_released()) {
                        self.settings.save();
                    }
                });

                ui.add_space(4.0);
                if let Some(msg) = &self.message {
                    let color = if self.message_error { ERROR } else { accent() };
                    ui.colored_label(color, msg);
                }
                if let Some(err) = self.init_error {
                    ui.colored_label(ERROR, self.error_text(err, None));
                }
            });
        });
        } // fine Tema Semplice

        } // fine interfaccia normale (non a schermo intero)

        // Finestra Impostazioni.
        if self.show_settings {
            let t = self.tr();
            let mut changed = false;
            let open = modal(ctx, "impostazioni", t.settings, 330.0, dark || modern, |ui| {
                    ui.add_space(2.0);
                    ui.label(RichText::new(t.interface).size(15.0).strong());
                    ui.add_space(4.0);
                    // Tre interfacce, etichette chiare a tutta
                    // larghezza: Semplice, Moderno 1 disco sopra,
                    // Moderno 2 disco a sinistra.
                    for (value, label) in [
                        (Interface::Simple, t.theme_simple),
                        (Interface::Modern1, t.theme_modern1),
                        (Interface::Modern2, t.theme_modern2),
                    ] {
                        let selected = self.settings.interface == value;
                        let text = RichText::new(label).size(14.0);
                        let text = if selected {
                            text.color(Color32::WHITE).strong()
                        } else {
                            text.color(ui.visuals().text_color())
                        };
                        let button = egui::Button::new(text)
                            .fill(if selected {
                                accent()
                            } else {
                                ui.visuals().widgets.inactive.weak_bg_fill
                            })
                            .rounding(Rounding::same(9.0))
                            .min_size(Vec2::new(ui.available_width(), 30.0));
                        if ui.add(button).clicked() && !selected {
                            self.settings.interface = value;
                            changed = true;
                        }
                        ui.add_space(4.0);
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(t.interface_hint).small().weak());
                    ui.add_space(10.0);
                    ui.label(RichText::new(t.disc_style).size(15.0).strong());
                    ui.add_space(4.0);
                    for (value, label) in [
                        (DiscStyle::LargeCover, t.disc_cover_large),
                        (DiscStyle::CentralCover, t.disc_cover_central),
                    ] {
                        let selected = self.settings.disc_style == value;
                        let text = RichText::new(label).size(14.0);
                        let text = if selected {
                            text.color(Color32::WHITE).strong()
                        } else {
                            text.color(ui.visuals().text_color())
                        };
                        let button = egui::Button::new(text)
                            .fill(if selected {
                                accent()
                            } else {
                                ui.visuals().widgets.inactive.weak_bg_fill
                            })
                            .rounding(Rounding::same(9.0))
                            .min_size(Vec2::new(ui.available_width(), 30.0));
                        if ui.add(button).clicked() && !selected {
                            self.settings.disc_style = value;
                            changed = true;
                        }
                        ui.add_space(4.0);
                    }
                    ui.add_space(2.0);
                    ui.label(RichText::new(t.disc_style_hint).small().weak());
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(RichText::new(t.appearance).size(15.0).strong());
                    ui.add_space(4.0);
                    changed |= segmented(
                        ui,
                        &mut self.settings.dark,
                        &[(true, t.theme_dark), (false, t.theme_light)],
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new(t.color_theme).size(15.0).strong());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for (i, (_, (r, g, b), _)) in ACCENTS.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::splat(34.0),
                                Sense::click(),
                            );
                            let p = ui.painter();
                            p.circle_filled(
                                rect.center(),
                                12.0,
                                Color32::from_rgb(*r, *g, *b),
                            );
                            if self.settings.accent == i {
                                p.circle_stroke(
                                    rect.center(),
                                    15.0,
                                    Stroke::new(2.0_f32, ui.visuals().text_color()),
                                );
                            } else if resp.hovered() {
                                p.circle_stroke(
                                    rect.center(),
                                    15.0,
                                    Stroke::new(1.0_f32, ui.visuals().weak_text_color()),
                                );
                            }
                            if resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(t.color_names[i])
                                .clicked()
                                && self.settings.accent != i
                            {
                                self.settings.accent = i;
                                changed = true;
                                set_accent_idx(i);
                                // Icona finestra subito abbinata.
                                ctx.send_viewport_cmd(egui::ViewportCommand::Icon(
                                    Some(std::sync::Arc::new(disc_icon(
                                        256,
                                        ACCENTS[i].1,
                                    ))),
                                ));
                                // Icone file/collegamenti su Windows.
                                #[cfg(windows)]
                                theme_icons::apply(i);
                            }
                        }
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(RichText::new(t.language).size(15.0).strong());
                    ui.add_space(4.0);
                    changed |= segmented(
                        ui,
                        &mut self.settings.lang,
                        &[(Lang::It, "Italiano"), (Lang::En, "English")],
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(t.language_hint).small().weak());
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    if ui
                        .checkbox(
                            &mut self.settings.crossfade,
                            RichText::new(t.crossfade).size(15.0).strong(),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(t.crossfade_hint).small().weak());
                    ui.add_space(6.0);
                    ui.add_enabled_ui(self.settings.crossfade, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t.crossfade_duration).size(14.0));
                            let slider = egui::Slider::new(
                                &mut self.settings.crossfade_secs,
                                1.0..=10.0,
                            )
                            .step_by(1.0)
                            .fixed_decimals(0)
                            .suffix(" s");
                            if ui.add(slider).changed() {
                                changed = true;
                            }
                        });
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    if ui
                        .checkbox(
                            &mut self.settings.screensaver,
                            RichText::new(t.screensaver).size(15.0).strong(),
                        )
                        .changed()
                    {
                        changed = true;
                        // L'inattività conta da adesso: niente entrata
                        // immediata appena attivato.
                        self.last_window_activity = Instant::now();
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(t.screensaver_hint).small().weak());
                    ui.add_space(6.0);
                    ui.add_enabled_ui(self.settings.screensaver, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t.screensaver_after).size(14.0));
                            for m in SCREENSAVER_MINUTES {
                                if ui
                                    .selectable_label(
                                        self.settings.screensaver_minutes == m,
                                        format!("{m} min"),
                                    )
                                    .clicked()
                                {
                                    self.settings.screensaver_minutes = m;
                                    changed = true;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(RichText::new(t.screensaver_style).size(14.0));
                        ui.add_space(4.0);
                        changed |= segmented(
                            ui,
                            &mut self.settings.screensaver_minimal,
                            &[
                                (true, t.screensaver_minimal),
                                (false, t.screensaver_full),
                            ],
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t.screensaver_style_hint).small().weak(),
                        );
                    });
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);
                    if ui
                        .checkbox(
                            &mut self.settings.scratch,
                            RichText::new(t.scratch).size(15.0).strong(),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(t.scratch_hint).small().weak());
                    ui.add_space(4.0);
            });
            self.show_settings = open;
            if changed {
                self.settings.save();
            }
        }

        // Finestra Informazioni: aggiornamenti + donazioni.
        if self.show_info {
            let t = self.tr();
            let open = modal(ctx, "informazioni", t.about, 410.0, dark || modern, |ui| {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t.app_name).size(19.0).strong());
                        ui.label(
                            RichText::new(format!("v{VERSION}"))
                                .color(accent())
                                .strong()
                                .size(15.0),
                        );
                    });
                    ui.add_space(8.0);
                    ui.label(t.about_desc);
                    ui.add_space(8.0);
                    ui.label(RichText::new(t.about_author).weak());
                    ui.add_space(14.0);

                    let checking = matches!(self.update_state, UpdateState::Checking);
                    let button = egui::Button::new(RichText::new(t.check_updates).size(14.0))
                        .min_size(Vec2::new(220.0, 34.0))
                        .rounding(Rounding::same(9.0));
                    if ui.add_enabled(!checking, button).clicked() {
                        self.update_state = UpdateState::Checking;
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.update_rx = Some(rx);
                        spawn_update_check(tx);
                    }
                    ui.add_space(6.0);
                    match &self.update_state {
                        UpdateState::Idle => {}
                        UpdateState::Checking => {
                            ui.label(RichText::new(t.checking).weak());
                        }
                        UpdateState::UpToDate => {
                            ui.label(RichText::new(t.up_to_date).color(accent()));
                        }
                        UpdateState::Available(v) => {
                            ui.label(
                                RichText::new(t.update_available.replace("{v}", v))
                                    .color(accent())
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            pill_link(ui, t.open_release, RELEASES_URL, accent());
                        }
                        UpdateState::Failed => {
                            ui.colored_label(ERROR, t.update_failed);
                        }
                    }

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(t.donate_text);
                    ui.add_space(10.0);
                    pill_link(ui, t.donate_button, DONATE_URL, PAYPAL);

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(t.source_code).weak());
                        ui.hyperlink_to(HOMEPAGE, HOMEPAGE);
                    });
                    ui.add_space(2.0);
            });
            self.show_info = open;
        }

        // Scelta aggiungi / nuova playlist / annulla (playlist aperta o
        // file aperto mentre il programma è già in esecuzione).
        if self.pending_open.is_some() {
            let t = self.tr();
            let external = self.pending_open.as_ref().map_or(false, |p| p.external);
            let mut action: Option<Option<bool>> = None; // Some(Some(replace)) / Some(None)=annulla
            let open = modal(
                ctx,
                "apri-playlist",
                if external {
                    t.external_open_title
                } else {
                    t.replace_playlist_title
                },
                420.0,
                dark || modern,
                |ui| {
                    ui.label(if external {
                        t.external_open_body
                    } else {
                        t.replace_playlist_body
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button(t.replace_button).clicked() {
                            action = Some(Some(true));
                        }
                        if ui.button(t.append_button).clicked() {
                            action = Some(Some(false));
                        }
                        if ui.button(t.cancel_button).clicked() {
                            action = Some(None);
                        }
                    });
                },
            );
            if !open {
                action = Some(None);
            }
            if let Some(action) = action {
                if let Some(pending) = self.pending_open.take() {
                    if let Some(replace) = action {
                        self.apply_pending_open(pending, replace);
                    }
                }
            }
        }

        // Velo durante il trascinamento di file sulla finestra.
        if hovering {
            let screen = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(120));
            painter.rect_stroke(
                screen.shrink(14.0),
                Rounding::same(14.0),
                Stroke::new(2.0_f32, accent()),
            );
            painter.text(
                screen.center(),
                Align2::CENTER_CENTER,
                self.tr().drop_hint,
                FontId::proportional(18.0),
                Color32::WHITE,
            );
        }

        // Misure finestra. Tema Semplice: altezza compatta in base al
        // numero di brani, si riadatta all'avvio e quando numero di
        // brani o visibilità playlist cambiano, mai oltre il massimo
        // della 2.1.2; la larghezza scelta dall'utente resta com'è.
        // Tema Moderno: misura fissa larga, la tendina aperta allarga
        // la finestra invece di coprire il disco. I ridimensionamenti
        // avvengono solo ai cambi di disposizione, mai a ogni frame, e
        // mai se la finestra è massimizzata o a schermo intero.
        if !self.fullscreen {
            let maximized = ctx.input(|i| {
                i.viewport().maximized.unwrap_or(false)
                    || i.viewport().fullscreen.unwrap_or(false)
            });
            let screen = ctx.screen_rect();
            let layout = (interface, self.settings.drawer_open);
            if !maximized {
                // Ricorda la larghezza del Semplice solo mentre è già
                // attivo da almeno un frame (non durante il passaggio).
                if !modern && self.layout_state.map_or(false, |(m, _)| m == Interface::Simple) {
                    self.simple_width = screen.width().max(440.0);
                }
                if self.layout_state != Some(layout) {
                    let first = self.layout_state.is_none();
                    self.layout_state = Some(layout);
                    // Minimo coerente col tema: il Moderno ha bisogno
                    // di larghezza per disco e comandi.
                    let modern_size =
                        modern_window_size(interface, self.settings.drawer_open);
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(
                        modern_size
                            .map(|(_, min)| min)
                            .unwrap_or(Vec2::new(440.0, 460.0)),
                    ));
                    if let Some((want, min)) = modern_size {
                        let monitor = ctx
                            .input(|i| i.viewport().monitor_size)
                            .unwrap_or(Vec2::new(1920.0, 1080.0));
                        let target = Vec2::new(
                            want.x.min((monitor.x - 40.0).max(min.x)),
                            want.y.min((monitor.y - 60.0).max(min.y)),
                        );
                        if (screen.size() - target).length() > 1.0 {
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
                        }
                    } else if !first {
                        // Ritorno al Semplice: larghezza ricordata e
                        // altezza compatta per i brani presenti.
                        let height = compact_window_height(
                            self.tracks.len(),
                            self.settings.show_list,
                        );
                        self.sized_for =
                            Some((self.tracks.len(), self.settings.show_list));
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                            self.simple_width,
                            height,
                        )));
                    }
                }
                if !modern {
                    let size_key = (self.tracks.len(), self.settings.show_list);
                    if self.sized_for != Some(size_key) {
                        self.sized_for = Some(size_key);
                        let height = compact_window_height(size_key.0, size_key.1);
                        if (screen.height() - height).abs() > 1.0 {
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                                Vec2::new(screen.width().max(440.0), height),
                            ));
                        }
                    }
                }
            } else {
                // Massimizzata: registra la disposizione senza toccare
                // la finestra; al ripristino le misure si riadattano
                // al prossimo cambio.
                self.layout_state = Some(layout);
            }
        }
    }
}

/// Icona della finestra: disco in vinile disegnato a codice.
fn disc_icon(size: u32, label_rgb: (u8, u8, u8)) -> egui::IconData {
    let s = size as f32;
    let c = s / 2.0;
    let r = s / 2.0 - 1.0;
    let label = r * 0.38;
    let hole = r * 0.07;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            let (cr, cg, cb) = if d <= hole {
                (14, 14, 16)
            } else if d <= label {
                label_rgb
            } else {
                let g = (d * 1.6).sin() * 0.5 + 0.5;
                let v = 20 + (g * 18.0) as u8;
                (v, v, v + 4)
            };
            rgba.extend_from_slice(&[cr, cg, cb, alpha]);
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

/// Argomenti riga di comando: `--coda` (voce tasto destro) più i
/// percorsi. Ritorna (coda, percorsi esistenti).
fn parse_cli_args() -> (bool, Vec<PathBuf>) {
    let mut queue = false;
    let mut paths = Vec::new();
    for arg in std::env::args_os().skip(1) {
        if arg == "--coda" || arg == "--queue" {
            queue = true;
        } else {
            let path = PathBuf::from(arg);
            if path.is_file() || path.is_dir() {
                paths.push(path);
            }
        }
    }
    (queue, paths)
}

/// Toglie i duplicati esatti dentro un gruppo ravvicinato di coda
/// (selezione multipla), conservando l'ordine di arrivo.
fn dedup_queue_batch(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for path in paths {
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

fn main() -> eframe::Result<()> {
    // Voce tasto destro: la versione installata la ripristina se manca.
    #[cfg(windows)]
    context_menu::ensure();
    // Istanza singola su Windows: se il programma è già in esecuzione,
    // i file aperti con doppio clic / Apri con vengono inoltrati alla
    // finestra esistente, che chiede se aggiungerli alla playlist
    // attuale o aprire una nuova playlist. Niente due finestre.
    #[cfg(windows)]
    if !thumbnail::claim_single_instance() {
        let (queue, paths) = parse_cli_args();
        if thumbnail::forward_to_existing(&paths, queue) {
            return Ok(());
        }
        // Finestra non trovata (istanza in chiusura): parti normalmente
        // per non perdere il file aperto.
    }

    // Misura iniziale coerente col tema salvato: chi ha scelto il
    // Moderno riapre già largo (con tendina se era aperta).
    let saved = Settings::load();
    let (initial_size, min_size) =
        match modern_window_size(saved.interface, saved.drawer_open) {
            Some((size, min)) => ([size.x, size.y], [min.x, min.y]),
            None => ([WINDOW_WIDTH, WINDOW_MIN_HEIGHT], [440.0, 460.0]),
        };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(Lang::It.tr().window_title)
            .with_icon(disc_icon(256, ACCENTS[saved.accent % 6].1))
            .with_inner_size(initial_size)
            .with_min_inner_size(min_size)
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        Lang::It.tr().window_title,
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}


#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lettore-musicale-cp-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_track(path: PathBuf, title: &str, artist: Option<&str>) -> Track {
        Track {
            path,
            title: title.to_string(),
            artist: artist.map(str::to_string),
            duration: Some(Duration::from_secs(125)),
            cover: None,
        }
    }

    #[test]
    fn playlist_round_trip_relative_and_absolute() {
        let dir = temp_dir("roundtrip");
        let music = dir.join("musica");
        std::fs::create_dir_all(&music).unwrap();
        let a = music.join("primo brano.mp3");
        let b = dir.join("altro.flac");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        let playlist = dir.join("lista.m3u8");
        let tracks = vec![
            fake_track(a.clone(), "Primo", Some("Artista")),
            fake_track(b.clone(), "Altro", None),
        ];
        write_playlist_file(&playlist, &tracks).unwrap();
        let text = std::fs::read_to_string(&playlist).unwrap();
        assert!(text.starts_with("#EXTM3U\n"));
        assert!(text.contains("#EXTINF:125,Artista - Primo"));
        assert!(text.contains("musica"));
        let parsed = parse_playlist_file(&playlist).unwrap();
        assert_eq!(parsed, vec![a, b]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn copydata_paths_round_trip() {
        let paths = vec![
            PathBuf::from(r"C:\Musica\primo brano.mp3"),
            PathBuf::from(r"D:\altro\città.flac"),
        ];
        let encoded = thumbnail::encode_paths(&paths);
        assert_eq!(thumbnail::decode_paths(&encoded), paths);
        assert!(thumbnail::decode_paths(&[0]).is_empty());
    }

    #[test]
    fn compact_height_by_track_count() {
        // Pochi brani: minimo compatto, niente area vuota sotto la playlist.
        assert_eq!(compact_window_height(0, true), WINDOW_MIN_HEIGHT);
        assert_eq!(compact_window_height(1, true), WINDOW_MIN_HEIGHT);
        assert_eq!(compact_window_height(9, true), WINDOW_MIN_HEIGHT);
        // Cresce solo quando le righe non ci stanno più...
        assert!(compact_window_height(11, true) > WINDOW_MIN_HEIGHT);
        // ...ma con tantissimi brani non supera mai il massimo della 2.1.2:
        // oltre, la playlist scorre al suo interno.
        assert_eq!(compact_window_height(12, true), WINDOW_MAX_HEIGHT);
        assert_eq!(compact_window_height(500, true), WINDOW_MAX_HEIGHT);
        // Playlist nascosta: sempre il minimo.
        assert_eq!(compact_window_height(500, false), WINDOW_MIN_HEIGHT);
    }

    #[test]
    fn expand_folder_playlist_and_unsupported() {
        let dir = temp_dir("expand");
        std::fs::write(dir.join("a.mp3"), b"x").unwrap();
        std::fs::write(dir.join("b.txt"), b"x").unwrap();
        std::fs::write(dir.join("lista.m3u"), b"#EXTM3U\n").unwrap();
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("c.opus"), b"x").unwrap();
        let mut audio = Vec::new();
        let mut playlists = Vec::new();
        let mut unsupported = 0;
        expand_paths(vec![dir.clone()], &mut audio, &mut playlists, &mut unsupported);
        assert_eq!(audio.len(), 2);
        assert_eq!(playlists.len(), 1);
        assert_eq!(unsupported, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn crossfade_factors_and_effective_duration() {
        // Inizio: nuovo muto, vecchio pieno. Fine: il contrario.
        let (fin, fout) = fade_factors(0.0);
        assert!(fin.abs() < 0.001 && (fout - 1.0).abs() < 0.001);
        let (fin, fout) = fade_factors(1.0);
        assert!((fin - 1.0).abs() < 0.001 && fout.abs() < 0.001);
        // Metà: potenza complessiva costante, niente salto di volume.
        let (fin, fout) = fade_factors(0.5);
        assert!((fin * fin + fout * fout - 1.0).abs() < 0.001);
        // Durata: quella scelta, ma mai più di metà brano.
        assert_eq!(
            effective_crossfade(3.0, Duration::from_secs(214)),
            Some(Duration::from_secs(3))
        );
        assert_eq!(
            effective_crossfade(5.0, Duration::from_secs(4)),
            Some(Duration::from_secs(2))
        );
        assert_eq!(effective_crossfade(3.0, Duration::ZERO), None);
    }

    #[test]
    fn thumbnail_title_smaller_without_track() {
        // Senza traccia il nome programma è più piccolo che con
        // traccia, con o senza artista: non deve più tagliarsi.
        assert!(thumbnail_title_fraction(false, false) < thumbnail_title_fraction(true, true));
        assert!(thumbnail_title_fraction(false, false) < thumbnail_title_fraction(true, false));
        assert_eq!(thumbnail_title_fraction(true, true), 0.24);
    }

    #[test]
    fn thumbnail_background_cover_and_gradient() {
        // Senza copertina: gradiente non piatto, alfa piena.
        let bg = thumbnail_background(120, 70, true, None, (58, 140, 235));
        assert_eq!(bg.len(), 120 * 70 * 4);
        assert!(bg.chunks_exact(4).all(|p| p[3] == 255));
        assert_ne!(&bg[0..4], &bg[bg.len() - 4..]);
        // Con copertina chiara: attenuata dal velo, mai bianca piena.
        let mut png = Vec::new();
        let img = image::RgbImage::from_pixel(40, 40, image::Rgb([250, 240, 245]));
        image::DynamicImage::ImageRgb8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut png),
                image::ImageFormat::Png,
            )
            .unwrap();
        let bg = thumbnail_background(120, 70, true, Some(&png), (58, 140, 235));
        let center = &bg[(35 * 120 + 60) * 4..(35 * 120 + 60) * 4 + 4];
        assert!(center[0] < 170, "velo troppo leggero: {center:?}");
        // Prova visiva su richiesta: LMCP_THUMB_PROOF=/percorso scrive
        // gli sfondi generati (copertina di esempio + gradiente).
        if let Ok(dir) = std::env::var("LMCP_THUMB_PROOF") {
            let cover = std::fs::read(format!("{dir}/copertina.png")).unwrap_or_default();
            for (name, bytes) in [
                ("anteprima-sfondo-copertina.png", thumbnail_background(560, 320, true, Some(&cover), (58, 140, 235))),
                ("anteprima-sfondo-sfumato.png", thumbnail_background(560, 320, true, None, (58, 140, 235))),
            ] {
                let img = image::RgbaImage::from_raw(560, 320, bytes).unwrap();
                img.save(format!("{dir}/{name}")).unwrap();
            }
        }
    }

    #[test]
    fn screensaver_idle_due_and_exit() {
        // Wraparound del contatore tick Windows (~49 giorni).
        assert_eq!(idle_ms_from_ticks(10, u32::MAX - 4), 15);
        assert_eq!(idle_ms_from_ticks(60_000, 0), 60_000);
        // Minuti proposti e valore salvato fuori elenco.
        assert_eq!(nearest_screensaver_minutes(5), 5);
        assert_eq!(nearest_screensaver_minutes(4), 3);
        assert_eq!(nearest_screensaver_minutes(99), 15);
        let five = Duration::from_secs(300);
        // Parte solo a inattività raggiunta, attivo, non minimizzato,
        // fuori schermo intero e senza modali aperte.
        assert!(screensaver_due(true, five, 5, false, false, false));
        assert!(!screensaver_due(true, Duration::from_secs(299), 5, false, false, false));
        assert!(!screensaver_due(false, five, 5, false, false, false));
        assert!(!screensaver_due(true, five, 5, true, false, false));
        assert!(!screensaver_due(true, five, 5, false, true, false));
        assert!(!screensaver_due(true, five, 5, false, false, true));
        assert!(screensaver_due(true, Duration::from_secs(60), 1, false, false, false));
        // Uscita: grazia iniziale, poi mouse oltre soglia/clic/input.
        assert!(!screensaver_should_exit(Duration::from_millis(500), 100.0, true, true));
        assert!(!screensaver_should_exit(Duration::from_secs(3), 5.0, false, false));
        assert!(screensaver_should_exit(Duration::from_secs(3), 20.0, false, false));
        assert!(screensaver_should_exit(Duration::from_secs(3), 0.0, true, false));
        assert!(screensaver_should_exit(Duration::from_secs(3), 0.0, false, true));
    }

    #[test]
    fn scratch_angle_target_and_speed() {
        use std::f32::consts::PI;
        // Attraversamento ±π senza salti.
        assert!((angle_delta(PI - 0.1, -PI + 0.1) - 0.2).abs() < 0.001);
        assert!((angle_delta(-PI + 0.1, PI - 0.1) + 0.2).abs() < 0.001);
        let dur = Some(Duration::from_secs(100));
        // Scratch accentuato: un giro avanti = +3,0 s (prima 1,8);
        // mezzo giro indietro = -1,5 s.
        assert_eq!(
            scratch_target(Duration::from_secs(10), TAU, dur),
            Duration::from_secs_f32(13.0)
        );
        assert_eq!(
            scratch_target(Duration::from_secs(10), -PI, dur),
            Duration::from_secs_f32(8.5)
        );
        // Limiti: inizio e quasi fine, niente salto traccia.
        assert_eq!(scratch_target(Duration::from_secs(1), -TAU * 3.0, dur), Duration::ZERO);
        assert_eq!(
            scratch_target(Duration::from_secs(99), TAU * 3.0, dur),
            Duration::from_secs_f32(99.7)
        );
        // Velocità mano: giro in 3,0 s = normale; curva accentuata:
        // doppio del normale ≈ 2,55x, metà ≈ 0,39x, tetto 4,5x.
        let normal = TAU / 3.0;
        assert!((scratch_speed(normal) - 1.0).abs() < 0.001);
        assert!((scratch_speed(normal * 2.0) - 2.55).abs() < 0.02);
        assert!((scratch_speed(normal * 0.5) - 0.39).abs() < 0.02);
        assert!(scratch_speed(100.0) <= 4.5);
        assert!(scratch_speed(0.0) >= 0.08);
        // All'indietro: grano udibile che cresce con la mano, tetto
        // 1,8x (scrub ritmato, non audio inverso vero).
        assert!(scratch_speed(-normal) > 0.8);
        assert!(scratch_speed(-normal * 3.0) > scratch_speed(-normal));
        assert!(scratch_speed(-100.0) <= 1.8);
        // Guadagno crossfader: mano ferma trattenuta, mano veloce a
        // pieno, mai sopra 1 (niente clipping).
        assert!((scratch_gain(0.0) - 0.25).abs() < 0.001);
        assert!(scratch_gain(3.0) > 0.7);
        assert!((scratch_gain(20.0) - 1.0).abs() < 0.001);
        assert!(scratch_gain(-20.0) <= 1.0);
        // Fluidità salvaschermo: passo sul tempo reale, tetto 50 ms
        // anti-salto; a 60 fps il disco avanza ~1,5° per fotogramma.
        assert!((anim_step(1.0 / 60.0) - 1.0 / 60.0).abs() < 0.0001);
        assert_eq!(anim_step(0.5), 0.05);
        assert_eq!(anim_step(-1.0), 0.0);
    }

    #[test]
    fn queue_batch_dedup_keeps_order() {
        let a = PathBuf::from("a.mp3");
        let b = PathBuf::from("b.mp3");
        assert_eq!(
            dedup_queue_batch(vec![a.clone(), b.clone(), a.clone()]),
            vec![a, b]
        );
        assert!(dedup_queue_batch(Vec::new()).is_empty());
    }

    #[test]
    fn taskbar_progress_states() {
        let dur = Some(Duration::from_secs(200));
        // Riproduzione a metà: barra normale 500/1000.
        assert_eq!(
            taskbar_progress(true, false, true, false, false, Duration::from_secs(100), dur, None),
            TaskbarProgress::Normal(500)
        );
        // Pausa: gialla ferma alla posizione.
        assert_eq!(
            taskbar_progress(true, false, false, true, false, Duration::from_secs(50), dur, None),
            TaskbarProgress::Paused(250)
        );
        // Stop, nessun brano, fine playlist, pronto mai partito: niente barra.
        assert_eq!(
            taskbar_progress(true, true, false, false, false, Duration::ZERO, dur, None),
            TaskbarProgress::Hidden
        );
        assert_eq!(
            taskbar_progress(false, false, false, false, false, Duration::ZERO, None, None),
            TaskbarProgress::Hidden
        );
        assert_eq!(
            taskbar_progress(true, false, false, false, true, Duration::from_secs(200), dur, None),
            TaskbarProgress::Hidden
        );
        assert_eq!(
            taskbar_progress(true, false, false, false, false, Duration::ZERO, dur, None),
            TaskbarProgress::Hidden
        );
        // Seek/scratch: la frazione trascinata vince sulla posizione.
        assert_eq!(
            taskbar_progress(true, false, true, false, false, Duration::from_secs(10), dur, Some(0.75)),
            TaskbarProgress::Normal(750)
        );
        // Oltre la fine (dissolvenza/Ripeti in corso): mai sopra 1000.
        assert_eq!(
            taskbar_progress(true, false, true, false, false, Duration::from_secs(260), dur, None),
            TaskbarProgress::Normal(1000)
        );
        // Durata sconosciuta: indeterminato da acceso, niente in pausa.
        assert_eq!(
            taskbar_progress(true, false, true, false, false, Duration::from_secs(10), None, None),
            TaskbarProgress::Indeterminate
        );
        assert_eq!(
            taskbar_progress(true, false, false, true, false, Duration::from_secs(10), None, None),
            TaskbarProgress::Hidden
        );
        // Cambio traccia/Ripeti: posizione azzerata, barra da capo.
        assert_eq!(
            taskbar_progress(true, false, true, false, false, Duration::ZERO, dur, None),
            TaskbarProgress::Normal(0)
        );
    }

    #[test]
    fn screensaver_topmost_only_when_auto() {
        assert!(screensaver_always_on_top(true));
        assert!(!screensaver_always_on_top(false));
    }

    #[test]
    fn shuffle_pick_never_repeats_current() {
        // Nessun brano o uno solo: niente da pescare.
        assert_eq!(random_next_index(0, None, 42), None);
        assert_eq!(random_next_index(1, Some(0), 42), None);
        // Mai lo stesso brano, sempre dentro la playlist, e con semi
        // diversi si pescano brani diversi (non è un fisso +1).
        let mut seen = std::collections::HashSet::new();
        for seed in 0..500u64 {
            let pick = random_next_index(8, Some(3), seed.wrapping_mul(0x9E37_79B9)).unwrap();
            assert!(pick < 8 && pick != 3, "seed {seed} pick {pick}");
            seen.insert(pick);
        }
        assert!(seen.len() >= 5, "pesche troppo concentrate: {seen:?}");
        // Senza brano attuale pesca comunque un brano valido.
        assert!(random_next_index(4, None, 7).unwrap() < 4);
        // Miscela colori del Tema Moderno: estremi esatti.
        assert_eq!(mix_color(Color32::BLACK, Color32::WHITE, 0.0), Color32::BLACK);
        assert_eq!(mix_color(Color32::BLACK, Color32::WHITE, 1.0), Color32::WHITE);
    }

    #[test]
    fn modern_window_sizes_drawer_directions() {
        assert!(modern_window_size(Interface::Simple, false).is_none());
        // Moderno 1: tendina a destra allarga, altezza invariata.
        let (closed, _) = modern_window_size(Interface::Modern1, false).unwrap();
        let (open, _) = modern_window_size(Interface::Modern1, true).unwrap();
        assert_eq!(open.x - closed.x, MODERN_DRAWER_WIDTH);
        assert_eq!(open.y, closed.y);
        // Moderno 2: tendina sotto allunga in altezza, larghezza uguale.
        let (closed, _) = modern_window_size(Interface::Modern2, false).unwrap();
        let (open, _) = modern_window_size(Interface::Modern2, true).unwrap();
        assert_eq!(open.y - closed.y, MODERN_DRAWER_HEIGHT);
        assert_eq!(open.x, closed.x);
        assert!(closed.x > closed.y, "Moderno 2 deve essere orizzontale");
    }

    #[test]
    fn accent_themes_contrast_and_slugs() {
        fn lum((r, g, b): (u8, u8, u8)) -> f32 {
            let f = |c: u8| {
                let c = c as f32 / 255.0;
                if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
        }
        for (slug, rgb, deep) in ACCENTS {
            assert!(!slug.is_empty());
            // Testo bianco sui pulsanti principali: contrasto minimo.
            let ratio = 1.05 / (lum(rgb) + 0.05);
            assert!(ratio > 2.4, "{slug} contrasto {ratio}");
            assert!(lum(deep) < lum(rgb), "{slug} deep non più scuro");
        }
        assert_eq!(ACCENTS[0].0, "azzurro");
    }

}
