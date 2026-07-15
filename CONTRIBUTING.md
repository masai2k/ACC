# Contribuire ad ACC

## Preparazione

1. Installa Rust stabile tramite `rustup`.
2. Clona il repository.
3. Esegui `cargo test`.
4. Esegui `cargo fmt` prima di aprire una pull request.

## Regole per i comandi 910

- Non aggiungere nuovi comandi senza documentazione e test.
- Il salvataggio usa `comando$variabile#parametri`.
- La lettura usa `910$variabile`.
- Il separatore tra comandi è `[}@{]`.
- Mantieni la compatibilità con gli esempi già documentati.

## Pull request

Descrivi:

- cosa cambia;
- quali piattaforme hai provato;
- quali endpoint o comandi sono coinvolti;
- eventuali rischi per sicurezza e compatibilità.
