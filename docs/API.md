# API ACC 0.4

Base URL locale:

```text
http://localhost:8099
```

Autenticazione:

```http
Authorization: Bearer acc-local-key
```

## Input tastiera

### Scrittura

```http
POST /input/keyboard/type
Content-Type: application/json

{"text":"Ciao"}
```

### Tasto singolo

```http
POST /input/keyboard/key
Content-Type: application/json

{"key":"ENTER"}
```

### Combinazione

```http
POST /input/keyboard/hotkey
Content-Type: application/json

{"keys":["CMD","L"]}
```

## Input mouse

```http
POST /input/mouse/move
{"x":500,"y":300}
```

```http
POST /input/mouse/click
{"x":500,"y":300,"button":"left"}
```

```http
POST /input/mouse/scroll
{"amount":-5}
```

## Schermo

```http
GET /gpu/screen/info
GET /gpu/screen/view
```

`/gpu/screen/view` restituisce `image/png`.
