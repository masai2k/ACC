# Gestione GitHub

## Branch consigliati

- `main`: versione stabile.
- `develop`: sviluppo della prossima versione.
- branch brevi: `feature/...`, `fix/...`, `docs/...`.

## CI

`ci.yml` esegue formattazione, test, Clippy e build su:

- `macos-15-intel`;
- `windows-latest`.

## Build manuale

Da GitHub:

1. apri **Actions**;
2. seleziona **Manual build**;
3. premi **Run workflow**;
4. scegli Mac Intel, Windows o entrambi;
5. scarica gli artifact generati.

## Release

Per pubblicare una release:

```bash
git tag v0.4.0
git push origin v0.4.0
```

Il workflow crea:

- `ACCServer-macos-intel.zip`;
- `ACCServer-windows-x64.zip`;
- una GitHub Release con note generate automaticamente.

## Dependabot

`dependabot.yml` controlla ogni settimana:

- dipendenze Cargo;
- versioni delle GitHub Actions.

## Label automatiche

Le pull request ricevono etichette in base ai file modificati, ad esempio:

- `rust`;
- `commands-910`;
- `github-actions`;
- `documentation`;
- `macos`;
- `windows`.
