# Lettore musicale CP 2.2.1

🇬🇧 [English version](README.en.md)

## Anteprima

![Tema Moderno 2, disco a sinistra e tendina tracce da sotto](docs/screenshots/moderno2-tendina.svg)

![Stile disco Copertina centrale come CarPlayer: vinile con solchi e copertina nel cerchio centrale](docs/screenshots/moderno2-copertina-centrale.svg)

![Copertina centrale senza copertina: nota musicale nel cerchio centrale](docs/screenshots/moderno2-nota-senza-copertina.svg)

![Tema Moderno 1, disco sopra e tendina playlist a destra](docs/screenshots/moderno1-tendina.svg)

![Impostazioni: scelta tra Semplice, Moderno 1 e Moderno 2](docs/screenshots/impostazioni-interfacce.svg)

![Interfaccia Semplice del Lettore musicale CP](docs/screenshots/interfaccia.png)

![Schermo intero con effetti](docs/screenshots/schermo-intero.png)

![Salvaschermo minimale](docs/screenshots/salvaschermo-minimale.png)

![Impostazioni con salvaschermo automatico](docs/screenshots/impostazioni.png)

Lettore musicale multipiattaforma per Windows, Linux e Mac, moderno e senza fronzoli, con tre interfacce a scelta in **Impostazioni**: **Semplice** (quella di sempre), **Moderno 1 · disco sopra** e **Moderno 2 · disco a sinistra**, queste ultime in stile CarPlayer con copertine in basso e tendina playlist. Un disco gira mentre la musica suona: la copertina dell'album occupa quasi tutto il disco, con il cerchietto centrale come nei dischi di una volta.

## Se vuoi contribuire al mio lavoro ti lascio in basso il pulsante per contribuire anche con una piccola donazione simbolica visto che una app così utile gratis per sempre non la trovi ovunque apprezzo il gesto ;-)

## Premi il pulsante qui sotto per donare una somma a tua scelta. Ti ringrazio se lo farai! 😉

<a href="https://paypal.me/PeppeCP"><img src="https://img.shields.io/badge/Donate-PayPal-blue.svg?logo=paypal&style=for-the-badge" alt="Donate via PayPal" width="220"></a>

Repository: https://github.com/gsepp86/LettoreMusicaleCP

## Novità della versione 2.2.1

- **Stile disco a scelta** in **Impostazioni → Stile disco**, salvato: **Copertina grande** (quella di sempre, predefinita) oppure **Copertina centrale** come CarPlayer Android/autoradio, con vinile nero e solchi visibili attorno, copertina dentro il cerchio centrale che ruota col disco e **nota musicale** nel cerchio quando la copertina manca. Vale in Semplice, Moderno 1, Moderno 2, schermo intero e salvaschermo, e si cambia subito anche a musica in corso

- **Ora anche per Linux e Mac**: stessa versione e stesse interfacce **Semplice**, **Moderno 1 · disco sopra** e **Moderno 2 · disco a sinistra** su Windows, Linux e Mac. Per Linux c'è un archivio portatile x86_64 (`.tar.gz`) con eseguibile, icona, file `.desktop` e istruzioni; per Mac un'app universale (Apple Silicon e Intel) in `.zip`, per macOS 11 o successivo
- **Limiti onesti fuori da Windows**: WMA su Linux/Mac richiede `ffmpeg` installato (su Windows lo legge il sistema); voce tasto destro di Esplora file, anteprima/avanzamento nella barra delle applicazioni e icone file/collegamenti abbinate restano funzioni solo Windows. Su Linux/Mac apri i brani dal programma, trascinandoli sulla finestra o passandoli da riga di comando
- **Prima apertura su Mac**: l'app non è firmata/notarizzata Apple, quindi la prima volta fai tasto destro sull'app → **Apri** e conferma; le volte successive si apre normalmente
- Impostazioni salvate nel percorso utente del sistema: `%APPDATA%\LettoreMusicaleCP` su Windows, `~/.config/LettoreMusicaleCP` su Linux, `~/Library/Application Support/LettoreMusicaleCP` su Mac

## Novità della versione 2.2.0

- **Tre interfacce a scelta** in **Impostazioni → Interfaccia**, salvate e ricordate: **Semplice** (quella di sempre, resta la predefinita per chi aggiorna), **Moderno 1 · disco sopra** e **Moderno 2 · disco a sinistra**, in stile CarPlayer. Il cambio avviene subito, anche a musica in corso, senza perdere playlist, brano o posizione
- **Moderno 1**: disco grande in alto al centro, titolo, avanzamento e comandi grandi su pastiglia sotto, striscia delle copertine in basso e **tendina playlist a destra** che si apre e si chiude col pulsante in alto allargando la finestra
- **Moderno 2**: finestra larga orizzontale, **disco a sinistra**, titolo e comandi a destra del disco, striscia copertine in basso e **tendina tracce che esce da sotto**, allungando la finestra in altezza
- **Striscia copertine**: in entrambi i Moderni le miniature delle copertine della playlist scorrono in basso (anche con la rotella); cliccando una miniatura parte quel brano, quella in riproduzione è bordata nel colore scelto, e senza copertina si vede un disco colorato con l'iniziale. Le miniature sono piccole e leggere anche con playlist lunghe
- **Riproduzione casuale**: nuovo pulsante nei Temi Moderni (spento di partenza, scelta salvata): il brano successivo viene pescato a caso, diverso da quello attuale, anche a fine brano e con la dissolvenza. Con Ripeti spento, sull'ultimo brano la riproduzione finisce come sempre
- Schermo intero, salvaschermo, scratch, dissolvenza, colori, chiaro/scuro (nel Semplice), lingua, tasto destro in Esplora file e anteprima nella barra delle applicazioni restano come prima in tutte le interfacce

## Novità della versione 2.1.10

- **«Aggiungi file alla riproduzione Lettore Musicale CP» nel tasto destro** (2.1.10, solo versione installata): la voce per aggiungere file audio, playlist e cartelle alla riproduzione ora ha questo nome, sta in cima al menu classico e viene registrata sia per tutti gli utenti sia per l'utente che installa; in più, se per qualche motivo manca, il programma installato la ripristina da solo all'avvio. Installando sopra una versione precedente non si crea un doppione. Su Windows 11 si trova con tasto destro → **Mostra altre opzioni** (è il menu classico); su Windows 10 è direttamente nel menu del tasto destro. La portatile non la registra

## Novità della versione 2.1.9

- **Salvaschermo in primo piano**: quando il salvaschermo automatico parte, si apre davanti a tutte le finestre aperte e copre lo schermo anche se Lettore Musicale CP era dietro altre app; muovendo il mouse esce e la finestra torna normale, senza restare sempre in primo piano
- **Avanzamento nella barra delle applicazioni**: sul pulsante del programma vedi l'avanzamento del brano come nella copia file di Esplora file, verde mentre suona e giallo fermo in pausa; dopo Stop, senza brano o a fine playlist la barra sparisce. Sempre attivo, nessuna impostazione da cercare

## Novità della versione 2.1.8

- **Salvaschermo fluido**: animazione Minimale e Completa ridisegnate a ogni fotogramma, disco e aloni si muovono in continuo senza più scatti (prima la Minimale andava a circa 15 fotogrammi al secondo)
- **Scratch DJ molto più accentuato** (sempre facoltativo in **Impostazioni**, spento di default): un giro completo del disco sposta ora circa **3,0 secondi** di brano invece di 1,8, avanti e indietro; velocità e altezza del suono si piegano molto più forte seguendo la mano (fino a circa 4,5 volte la velocità normale) anche con movimenti brevi, e il volume ha l'attacco ritmato da crossfader: mano ferma sul disco, suono trattenuto; appena muovi, riparte pieno. All'indietro lo scrub è più fitto e udibile, ma resta scrub della posizione, non audio inverso vero. Mentre trascini, un anello del colore tema circonda il disco. Al rilascio tutto torna normale dalla nuova posizione

## Novità della versione 2.1.7

- **Salvaschermo automatico** (facoltativo, in **Impostazioni**, spento di default): se non usi il PC per i minuti scelti (1, 2, 3, 5, 10 o 15; di default 5) l'animazione a schermo intero parte da sola e si disattiva muovendo il mouse, senza fermare la musica. Non parte se la finestra è minimizzata
- **Animazione minimale da salvaschermo**: nuova versione calma e scura dello sfondo, con pochi aloni lentissimi dai colori della copertina, disco e titolo discreti che derivano piano; è lo stile proposto per l'attivazione automatica, ma in Impostazioni puoi scegliere anche l'animazione **Completa** con gli effetti di sempre, rimasti identici
- Lo schermo intero manuale (pulsante in alto a destra o F11) resta come prima: non si chiude muovendo il mouse, si esce con il pulsante o Esc
- **Temi colore**: in **Impostazioni** scegli il colore dell'app (Azzurro CP, Viola, Verde, Arancio, Rosa o Grafite) oltre a chiaro/scuro; si applica a pulsanti, selezioni, disco, effetti e mini anteprima, e su Windows abbina anche icona dei file audio associati e collegamenti dell'utente (Desktop/menu Start). L'icona incorporata nell'eseguibile resta azzurra; la portable cambia colore nell'app ma non registra icone di sistema
- **«Aggiungi file alla riproduzione Lettore Musicale CP» nel tasto destro** di Esplora file (solo versione installata): su file audio, playlist e cartelle supportati aggiunge i brani in fondo alla playlist senza interrompere quello in riproduzione e senza domande; con selezione multipla li aggiunge tutti in ordine. Se il programma è chiuso si apre con i brani aggiunti, primo brano pronto in pausa. Su Windows 11 la voce sta in tasto destro → «Mostra altre opzioni»; su Windows 10 è direttamente nel menu
- **Scratch sul disco (DJ)** facoltativo (in **Impostazioni**, spento di default): trascinando il disco in cerchio, in finestra o a schermo intero manuale, il brano si sposta avanti e indietro come un vinile (circa un giro = 1,8 secondi nella 2.1.7, 3,0 dalla 2.1.8) e il suono si piega seguendo la mano; al rilascio la riproduzione riprende dalla nuova posizione, o resta in pausa se era in pausa. All'indietro si sente lo scrub della posizione: non è audio inverso vero

## Novità della versione 2.1.6

- **Mini anteprima senza brano corretta**: quando nessuna traccia è in esecuzione, il nome del programma nella mini anteprima della barra delle applicazioni è più piccolo e si vede per intero, senza più tagli
- **Pulsanti con linea sottile sul tema chiaro**: controlli, pulsanti playlist e icone in alto si distinguono bene dallo sfondo chiaro
- **Bordo del disco sottile in entrambi i temi**: una sola linea continua molto sottile, chiara sul tema scuro e scura sul tema chiaro, così il disco si stacca appena dallo sfondo senza un bordo doppio o spesso, con o senza copertina, in finestra e a schermo intero

## Novità della versione 2.1.5

- **Mini anteprima nella barra delle applicazioni più bella**: passando il mouse sull'icona, titolo e artista (con caratteri leggermente più piccoli) stanno su uno sfondo con la copertina del brano attenuata e sfocata, oppure con colori sfumati se la copertina manca. Mai l'interfaccia del programma, come sempre

## Novità della versione 2.1.4

- **Copertina più morbida**: il bordo della copertina sul disco è ora ben smussato e continuo, senza l'effetto tratteggiato che si vedeva sul contorno e sui riflessi, sia in finestra sia a schermo intero
- **Cerchio centrale sempre uguale**: il cerchio al centro del disco ha la stessa misura con la copertina e senza, come il centro dei dischi di una volta
- **Tasto Stop**: nuovo pulsante quadrato accanto a Play, in finestra e a schermo intero: ferma la canzone e la rimette all'inizio, pronta a ripartire da zero con Play
- **Dissolvenza incrociata** (facoltativa, in **Impostazioni**, spenta di default): a fine brano il successivo parte in sovrapposizione mentre il corrente sfuma, con durata a scelta da 1 a 10 secondi; funziona anche con Successiva/Precedente e con Ripeti, mentre Stop e Pausa fermano tutto pulito
- **Nuovi screenshot** qui sopra, con la copertina smussata, il tasto Stop e lo schermo intero

## Novità della versione 2.1.3

- **Copertina grande sul disco**: quando la copertina è disponibile occupa quasi tutto il disco, più grande e moderna, con solo un sottile bordo di vinile; resta comunque il **cerchietto centrale** ben visibile, come il centro dei dischi di una volta, così si capisce che è un disco che gira. Senza copertina resta il vinile classico
- **Interfaccia più compatta**: disco e finestra leggermente più piccoli, più spazio ai lati per il titolo della canzone, che si tronca molto meno
- **Schermo intero con effetti**: pulsante in alto a destra (o F11) per una schermata dedicata con disco che gira, nome della traccia e artista in alto a sinistra ed effetti colorati leggeri che prendono i colori della copertina; si esce con il pulsante o con Esc, senza perdere brano e posizione
- **Altezza in base ai brani**: con pochi brani la finestra si riduce e non resta la grande area vuota sotto la playlist; con tanti brani cresce solo fino alla misura massima di prima, poi la playlist scorre al suo interno

## Novità della versione 2.1.2

- **Compare in App predefinite di Windows 11**: l'installer registra il programma per tutte le estensioni audio e playlist supportate, così si può scegliere in **Impostazioni → App → App predefinite → Lettore Musicale CP** (il predefinito non viene cambiato da solo: lo decidi tu)
- **File aperto mentre il programma è già in esecuzione**: niente seconda finestra; il programma viene in primo piano e chiede se **aggiungere il file alla playlist attuale** o **aprire una nuova playlist**

## Novità della versione 2.1.1

- **Trascina-e-rilascia corretto**: rilasciando file audio sulla finestra i brani vengono aggiunti davvero; funzionano anche cartelle intere e più file insieme, i file non supportati vengono segnalati
- **Salva e apri playlist**: dal menu **File** o dai pulsanti sopra la playlist, in formato standard **M3U8** (leggibile anche da altri lettori); si aprono anche i vecchi `.m3u` e si può trascinare una playlist sulla finestra
- **Icona dei file distinta**: i file audio e le playlist associati mostrano un foglio con un disco, diversa dall'icona del programma

## Novità della versione 2.1.0

- **Opus e WMA senza ffmpeg**: Opus è decodificato dal programma stesso, WMA dal sistema multimediale già presente in Windows 10/11. Non serve più scaricare niente
- **Più formati**: aggiunti MP2, CAF e l'audio di MKA, WebM e MP4; ALAC (in M4A) era già supportato
- **Interfaccia più moderna**: playlist con durata e conteggio brani, tempi ai lati della barra, volume, pulsante Ripeti, trascina-e-rilascia dei file audio
- **Impostazioni ricordate**: tema, lingua, playlist, volume e Ripeti restano salvati alla riapertura
- **Informazioni**: nuovo pulsante **Cerca aggiornamenti** e pulsante donazioni con la dicitura corretta; corretto anche il link al codice sorgente
- **Anteprima nella barra delle applicazioni**: passando il mouse sull'icona si vedono solo nome della traccia e artista, senza mostrare l'interfaccia
- Corretto il titolo che restava "Nessun brano" se la riproduzione non partiva

## Novità della versione 2.0.1

- **Installer Windows**: nella pagina delle release, con icona nel menu Start e icona sul Desktop facoltativa (senza cambiare il programma predefinito)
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
- Copertina dell'album letta dai tag, mostrata grande su quasi tutto il disco, con il cerchietto centrale come nei dischi di una volta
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

- MP3, MP2, FLAC, WAV, OGG Vorbis, **Opus**, M4A/AAC/**ALAC**, AIFF, CAF, audio di MKA/WebM/MP4
- **WMA** tramite il sistema multimediale di Windows (già presente in Windows 10/11; nelle edizioni N serve il Media Feature Pack gratuito di Microsoft). I file WMA protetti da DRM non possono essere riprodotti

Non serve installare codec o programmi aggiuntivi. Se `ffmpeg.exe` è presente accanto al programma o nel PATH, viene usato solo come ripiego per file particolari che gli altri decoder non riescono a leggere.

## Uso

- **File → Aggiungi file…** per scegliere uno o più brani, oppure trascina file audio, cartelle o playlist sulla finestra
- **File → Salva playlist…** per salvare la playlist in un file `.m3u8`; **File → Apri playlist…** per riaprirla (anche `.m3u`)
- **Barra spaziatrice** per riproduzione e pausa
- Clic su un brano nella playlist per riprodurlo
- Clic sulla barra di avanzamento per saltare in un punto del brano
- **Impostazioni** dal menu in alto per cambiare tema e lingua
- Icona del disco in alto a destra per nascondere o mostrare la playlist
- Icona a quattro angoli in alto a destra (o **F11**) per lo schermo intero con effetti; **Esc** per uscire
- Icona **i** in alto a destra per le informazioni sul programma

## Installazione

Dalla pagina delle release scarica il file per il tuo sistema:

- **Windows**: `LettoreMusicaleCP_Setup_2.2.1.exe` installa il programma (anche sopra una versione precedente) con icona nel menu Start e lo registra per i file audio e le playlist, senza cambiare il programma predefinito. In alternativa, `LettoreMusicaleCP-2.2.1.exe` è la versione portatile a singolo file: basta scaricarla e avviarla, non serve installare altro (la portatile non si registra in Windows)
- **Linux x86_64**: `LettoreMusicaleCP-2.2.1-linux-x86_64.tar.gz` — estrai l'archivio e avvia `./LettoreMusicaleCP`; dentro trovi anche icona, file `.desktop` e `LEGGIMI.txt` con dipendenze di sistema (ALSA/libasound2, libxkbcommon, Wayland/X11 e OpenGL, presenti in quasi tutte le distribuzioni desktop) e istruzioni facoltative per il menu applicazioni
- **Mac (Apple Silicon e Intel, macOS 11+)**: `LettoreMusicaleCP-2.2.1-macos-universal.zip` — estrai **Lettore Musicale CP.app** e mettila dove vuoi, per esempio in Applicazioni. L'app non è firmata/notarizzata Apple: la prima volta fai tasto destro sull'app → **Apri** e conferma; poi si apre normalmente

### Impostarlo come programma predefinito su Windows 11

1. Installa il programma con l'installer qui sopra
2. Apri **Impostazioni → App → App predefinite**
3. Cerca **Lettore Musicale CP** e aprilo
4. Per ogni estensione che vuoi (per esempio `.mp3`, `.flac`, `.opus`, `.wma`, `.m3u8`) scegli Lettore Musicale CP

Da quel momento il doppio clic su quei file li apre con Lettore Musicale CP. Se il programma è già aperto, ti chiede se aggiungere il file alla playlist attuale o aprire una nuova playlist.

## Compilazione dal sorgente

Serve Rust, disponibile su [rustup.rs](https://rustup.rs). Su Windows usa la toolchain MSVC:

```
cargo build --release
```

L'eseguibile si trova in `target\release\lettore-musicale.exe`. L'installer Windows si crea con Inno Setup 6 compilando `installer\installer.iss` dopo la build per `x86_64-pc-windows-msvc`. Su Linux (con le librerie di sviluppo ALSA, xkbcommon, Wayland/X11 e OpenGL) e su Mac i pacchetti si creano con `./build-unix.sh linux` oppure `./build-unix.sh macos`.

## Tecnologia

Scritto in Rust con [egui](https://github.com/emilk/egui) per l'interfaccia, [rodio](https://github.com/RustAudio/rodio) per la riproduzione, [lofty](https://github.com/Serial-ATA/lofty-rs) per i tag e [rfd](https://github.com/PolyMeilex/rfd) per la finestra di apertura file.

## Licenza

MIT © Peppe CP. Creato da Peppe CP in collaborazione con IA.
