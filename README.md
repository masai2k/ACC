# ACC — Api Computer Control

ACC è un server desktop scritto in Rust che permette di controllare un computer tramite API HTTP.

La finestra del server mostra:

- porta del server;
- API key;
- IP locale;
- pulsanti **Play** e **Stop**;
- tutti gli endpoint disponibili;
- tutti i comandi 910 supportati.

## Piattaforme della versione 0.4

- macOS Intel: build e pacchetto `.app`.
- Windows x64: build e file `.exe`.

## Avvio rapido su Mac Intel

```bash
cargo build --release
./target/release/acc_server_rust_ui
```

Creazione dell'app:

```bash
chmod +x build_macos_app.sh
./build_macos_app.sh
open dist/ACCServer.app
```

Su macOS abilita per ACC:

- Privacy e Sicurezza → Registrazione schermo;
- Privacy e Sicurezza → Accessibilità.

## Avvio rapido su Windows

PowerShell:

```powershell
cargo build --release
.\target\release\acc_server_rust_ui.exe
```

Creazione del file distribuibile:

```powershell
.\build_windows.ps1
```

## Connessione dalla rete locale

Nella UI:

1. imposta la porta, normalmente `8099`;
2. cambia la API key predefinita;
3. attiva **Permetti controllo da altri computer della rete**;
4. premi **Play**;
5. usa l'indirizzo mostrato, per esempio `http://192.168.1.50:8099`.

Header richiesto:

```http
Authorization: Bearer acc-local-key
```

## Endpoint

```text
GET  /system/status
GET  /commands
POST /commands/preview

GET  /screen/info
GET  /screen/view
GET  /gpu/screen/info
GET  /gpu/screen/view

POST /input/mouse/move
POST /input/mouse/click
POST /input/mouse/scroll
POST /input/keyboard/type
POST /input/keyboard/key
POST /input/keyboard/hotkey

POST /application/open
POST /file/folder/open
POST /file/open
POST /file/open/{app}
```

## Esempi API

Scrivere testo:

```bash
curl -X POST http://localhost:8099/input/keyboard/type \
  -H "Authorization: Bearer acc-local-key" \
  -H "Content-Type: application/json" \
  -d '{"text":"Ciao da ACC"}'
```

Screenshot:

```bash
curl http://localhost:8099/gpu/screen/view \
  -H "Authorization: Bearer acc-local-key" \
  --output screen.png
```

Aprire un'applicazione:

```bash
curl -X POST http://localhost:8099/application/open \
  -H "Authorization: Bearer acc-local-key" \
  -H "Content-Type: application/json" \
  -d '{"name":"Safari"}'
```

Aprire una cartella:

```bash
curl -X POST http://localhost:8099/file/folder/open \
  -H "Authorization: Bearer acc-local-key" \
  -H "Content-Type: application/json" \
  -d '{"path":"/Users/massimosarzi/Documents"}'
```

Aprire un file con l'app predefinita:

```bash
curl -X POST http://localhost:8099/file/open \
  -H "Authorization: Bearer acc-local-key" \
  -H "Content-Type: application/json" \
  -d '{"path":"/Users/massimosarzi/Documents/prova.pdf"}'
```

Aprire un file con un'app specifica:

```bash
curl -X POST http://localhost:8099/file/open \
  -H "Authorization: Bearer acc-local-key" \
  -H "Content-Type: application/json" \
  -d '{"path":"/Users/massimosarzi/Documents/prova.pdf","app":"Preview"}'
```

Su macOS ACC usa `open`; su Windows usa `start`.

# Comandi 910 supportati

Questa versione usa soltanto i comandi concordati finora.

## Variabili

Salvataggio:

```text
comando$nomevariabile#parametri
```

Lettura:

```text
910$nomevariabile
```

Separatore:

```text
[}@{]
```

## `random`

```text
910cmds{random#"ciao"@"ciao come stai"}
```

Con salvataggio:

```text
910cmds{random$ciaooo#"ciao"@"ciao come stai"}
```

## `text.long`

```text
910cmds{text.long#"ciao"}
```

Restituisce `4`.

## `decimal.tobin`

```text
910cmds{decimal.tobin#14}
```

Restituisce `1110`.

## `number.add`

```text
910cmds{number.add#5@7}
```

Restituisce `12`.

## `number.random`

```text
910cmds{number.random#1@10}
```

Restituisce un intero tra 1 e 10, estremi inclusi.

## Esempio completo

```text
910cmds{random$ciaooo#"ciao"@"ciao come stai"[}@{]text.long$booo#910$ciaooo[}@{]decimal.tobin#910$booo}a comestai
```

Risultato:

```text
100a comestai
```

oppure:

```text
1110a comestai
```

## `910codetoolscmds`

ACC contiene un interprete interno di un sottoinsieme numerico del C++. Non chiama `g++` o `clang++`.

Sintassi:

```text
910codetoolscmds €1
CODICE
€1 $variabile
```

Per leggere una variabile ACC dentro il codice:

```text
:acccode tool *$nomevariabile:
```

Il sottoinsieme attuale supporta:

- interi signed e unsigned;
- variabili globali e locali;
- funzioni senza parametri;
- `if`, `else`, `while`, `return`;
- cast interi;
- operatori aritmetici, logici e di confronto.

## Anteprima senza digitazione

```bash
curl -X POST http://localhost:8099/commands/preview \
  -H "Authorization: Bearer acc-local-key" \
  -H "Content-Type: application/json" \
  -d @examples/random_length.json
```

## GitHub Actions

Il repository include:

- CI su Mac Intel e Windows;
- build manuale scaricabile dagli Artifacts;
- release automatica quando crei un tag `v*`;
- Dependabot;
- CodeQL;
- label automatiche;
- gestione delle issue inattive.

I dettagli sono in [docs/GITHUB.md](docs/GITHUB.md). Per la prima pubblicazione usa [docs/PUBLISH.md](docs/PUBLISH.md).

## Sicurezza

ACC consente il controllo del computer. Non esporlo su Internet. Leggi [SECURITY.md](SECURITY.md).

## Licenza

Non è stata ancora scelta una licenza. Prima di rendere pubblico il repository, aggiungi la licenza desiderata dalle impostazioni GitHub.
