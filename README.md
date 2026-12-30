# Lettore musicale CP 2.0.1

🇬🇧 [English version](README.en.md)

## Anteprima

![Interfaccia del Lettore musicale CP](docs/screenshots/interfaccia.png)

Lettore musicale moderno e senza fronzoli per Windows. Un disco in vinile gira mentre la musica suona, la copertina dell'album diventa l'etichetta del disco, e la playlist resta a portata di mano sulla destra.

## Se vuoi contribuire al mio lavoro ti lascio in basso il pulsante per contribuire anche con una piccola donazione simbolica visto che una app così utile gratis per sempre non la trovi ovunque apprezzo il gesto ;-)

Se vuoi sostenere il mio lavoro, premi il pulsante qui sotto per donare una somma a tua scelta. Ti ringrazio se lo farai! 😉

<a href="https://paypal.me/PeppeCP"><img src="https://img.shields.io/badge/Donate-PayPal-blue.svg?logo=paypal&style=for-the-badge" alt="Donate via PayPal" width="220"></a>

Repository: https://github.com/gsepp86/LettoreMusicaleCP

## Novità della versione 2.0.1

- **Installer Windows**: `LettoreMusicaleCP_Setup_2.0.1.exe` nella pagina delle release, con icona nel menu Start, icona sul Desktop facoltativa e voce "Apri con" per i file audio facoltativa (senza cambiare il programma predefinito)
- **Niente più errore `VCRUNTIME140.dll` mancante** sui PC puliti: il runtime Microsoft è incluso nell'eseguibile
- Resta disponibile la versione portatile a singolo file

## Novità della versione 2.0

- **Lingua italiana e inglese**, scelta dalla nuova finestra **Impostazioni** e applicata subito a tutta l'interfaccia
- **Nuova sezione Impostazioni** con controlli segmentati per tema e lingua
- **Interfaccia più moderna**: angoli arrotondati, tipografia più ariosa, colori di accento, ombre e pulsante di riproduzione principale evidenziato
- **Finestra Informazioni rinnovata**, con il testo per sostenere il progetto e il pulsante per la donazione PayPal
- Messaggi di errore tradotti nella lingua scelta

## Caratteristiche

- Disco in vinile animato, che gira durante la riproduzione e si ferma in pausa
- Copertina dell'album letta dai tag, mostrata al centro del disco
- Titolo, artista e durata letti dai tag del file
- Playlist laterale ridimensionabile, con il brano in riproduzione evidenziato
- Pulsante per nascondere la playlist e lasciare solo il disco
- Barra di avanzamento cliccabile e trascinabile per saltare in un punto del brano
- Brano successivo e precedente, con avanzamento automatico alla fine di ogni brano
- Tema scuro e tema chiaro
- Lingua italiana o inglese
- Apertura dei file con doppio clic, se il lettore è associato ai file audio

## Formati audio

Legge la maggior parte dei formati più diffusi:

- **Diretti**: MP3, FLAC, WAV, OGG, M4A/AAC, AIFF
- **Tramite ffmpeg**: Opus e WMA

Per Opus e WMA serve `ffmpeg.exe` accanto al programma installato (o accanto all'eseguibile portatile), oppure nel PATH di Windows.

## Uso

- **File → Aggiungi file…** per scegliere uno o più brani
- **Barra spaziatrice** per riproduzione e pausa
- Clic su un brano nella playlist per riprodurlo
- Clic sulla barra di avanzamento per saltare in un punto del brano
- **Impostazioni** dal menu in alto per cambiare tema e lingua
- Icona del disco in alto a destra per nascondere o mostrare la playlist
- Icona **i** in alto a destra per le informazioni sul programma

## Installazione

Scarica `LettoreMusicaleCP_Setup_2.0.1.exe` dalla pagina delle release e avvialo: installa il programma (anche sopra una versione precedente) con icona nel menu Start. In alternativa, `LettoreMusicaleCP-2.0.1.exe` è la versione portatile a singolo file: basta scaricarla e avviarla, non serve installare altro.

## Compilazione dal sorgente

Serve Rust con la toolchain MSVC, disponibile su [rustup.rs](https://rustup.rs).

```
cargo build --release
```

L'eseguibile si trova in `target\release\lettore-musicale.exe`. L'installer si crea con Inno Setup 6 compilando `installer\installer.iss` dopo la build per `x86_64-pc-windows-msvc`.

## Tecnologia

Scritto in Rust con [egui](https://github.com/emilk/egui) per l'interfaccia, [rodio](https://github.com/RustAudio/rodio) per la riproduzione, [lofty](https://github.com/Serial-ATA/lofty-rs) per i tag e [rfd](https://github.com/PolyMeilex/rfd) per la finestra di apertura file.

## Licenza

Da definire.
