# Specifica comandi 910 — versione 0.4

## Blocco

```text
910cmds{COMANDI}
```

## Separatore

```text
[}@{]
```

## Salvataggio

```text
comando$variabile#parametri
```

## Lettura

```text
910$variabile
```

## Comandi attivi

```text
random
text.long
decimal.tobin
number.add
number.random
```

Non sono considerati approvati altri comandi finché non vengono aggiunti esplicitamente alla specifica.

## Codice interno

```text
910codetoolscmds €ID
CODICE C++ SUPPORTATO
€ID $variabile
```

Inserimento di una variabile ACC nel codice:

```text
:acccode tool *$variabile:
```
