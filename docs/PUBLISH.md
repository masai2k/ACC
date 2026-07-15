# Pubblicare ACC su GitHub

## 1. Crea il repository

Su GitHub crea un repository vuoto, senza aggiungere automaticamente README, `.gitignore` o licenza.

## 2. Carica il progetto

Dal Terminale, dentro la cartella ACC:

```bash
git init
git branch -M main
git add .
git commit -m "ACC Server 0.4.0"
git remote add origin URL_DEL_REPOSITORY
git push -u origin main
```

## 3. Crea le label

Apri:

```text
Actions → Sync repository labels → Run workflow
```

## 4. Prova la build

Apri:

```text
Actions → Manual build → Run workflow
```

Scegli `both` per ottenere Mac Intel e Windows.

## 5. Pubblica la prima release

```bash
git tag v0.4.0
git push origin v0.4.0
```

Il workflow `Release` creerà automaticamente gli ZIP della `.app` e dell `.exe`.

## 6. Protezione branch consigliata

Nelle impostazioni GitHub proteggi `main` e richiedi i controlli:

- `Rust format`;
- `Test and build (macOS Intel)`;
- `Test and build (Windows x64)`.
