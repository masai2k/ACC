mod command_engine;
mod cpp_subset;
mod platform_open;

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use command_engine::CommandEngine;
use eframe::egui;
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ACC Server Rust")
            .with_inner_size([820.0, 720.0]),
        ..Default::default()
    };

    eframe::run_native(
        "ACC Server Rust",
        options,
        Box::new(|_cc| Ok(Box::new(AccServerApp::default()))),
    )
}

#[derive(Clone, Debug)]
struct ServerConfig {
    host: String,
    port: u16,
    api_key: String,
    command_engine: Arc<Mutex<CommandEngine>>,
}

struct AccServerApp {
    port_text: String,
    api_key: String,
    expose_on_lan: bool,
    status: Arc<Mutex<String>>,
    server_running: Option<Arc<AtomicBool>>,
    server_thread: Option<JoinHandle<()>>,
    command_engine: Arc<Mutex<CommandEngine>>,
    local_ip: String,
}

impl Default for AccServerApp {
    fn default() -> Self {
        Self {
            port_text: "8099".to_string(),
            api_key: "acc-local-key".to_string(),
            expose_on_lan: false,
            status: Arc::new(Mutex::new("Server fermo".to_string())),
            server_running: None,
            server_thread: None,
            command_engine: Arc::new(Mutex::new(CommandEngine::default())),
            local_ip: detect_local_ip(),
        }
    }
}

impl eframe::App for AccServerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("ACC Server 0.4 — comandi 910");
            ui.label("Server API per controllare questo computer e trasformare il testo tramite i comandi ACC.");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("localhost:");
                ui.text_edit_singleline(&mut self.port_text);
            });

            ui.horizontal(|ui| {
                ui.label("API key:");
                ui.text_edit_singleline(&mut self.api_key);
            });

            ui.checkbox(
                &mut self.expose_on_lan,
                "Permetti controllo da altri computer della rete",
            );

            ui.horizontal(|ui| {
                ui.label(format!("IP locale: {}", self.local_ip));
                if ui.button("Aggiorna IP").clicked() {
                    self.local_ip = detect_local_ip();
                }
            });
            ui.monospace(format!("Da un altro computer: http://{}:{}", self.local_ip, self.port_text));

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let is_running = self.is_running();

                if ui
                    .add_enabled(!is_running, egui::Button::new("▶ Play"))
                    .clicked()
                {
                    self.start_server();
                }

                if ui
                    .add_enabled(is_running, egui::Button::new("■ Stop"))
                    .clicked()
                {
                    self.stop_server();
                }
            });

            ui.add_space(10.0);
            let status = self.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
            ui.label(format!("Stato: {}", status));

            ui.separator();
            ui.heading("Endpoint disponibili");
            for endpoint in endpoint_catalog() {
                ui.monospace(endpoint);
            }

            ui.separator();
            ui.heading("Comandi 910 inclusi");
            ui.monospace(r#"random#"a"@"b""#);
            ui.monospace(r#"random$nome#"a"@"b""#);
            ui.monospace("text.long#testo");
            ui.monospace("text.long$nome#910$variabile");
            ui.monospace("decimal.tobin#numero");
            ui.monospace("number.add#numero@numero");
            ui.monospace("number.random#minimo@massimo");
            ui.monospace("910$nome — legge una variabile");
            ui.monospace("[}@{] — separa più comandi");
            ui.monospace("910codetoolscmds €1 ... €1 $risultato");
            ui.monospace(":acccode tool *$nome: — inserisce una variabile nel codice");

            ui.separator();
            ui.label("Il compilatore interno 0.3 supporta il sottoinsieme numerico C++: int/unsigned/long, funzioni senza parametri, variabili, if/else, while, return e operatori aritmetici.");
        });
    }

    fn on_exit(&mut self) {
        self.stop_server();
    }
}

impl AccServerApp {
    fn is_running(&self) -> bool {
        self.server_running
            .as_ref()
            .map(|r| r.load(Ordering::SeqCst))
            .unwrap_or(false)
    }

    fn start_server(&mut self) {
        let port: u16 = match self.port_text.trim().parse() {
            Ok(p) => p,
            Err(_) => {
                *self.status.lock().unwrap() = "Porta non valida".to_string();
                return;
            }
        };

        let host = if self.expose_on_lan {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        }
        .to_string();

        let cfg = ServerConfig {
            host: host.clone(),
            port,
            api_key: self.api_key.clone(),
            command_engine: self.command_engine.clone(),
        };

        let running = Arc::new(AtomicBool::new(true));
        let running_for_thread = running.clone();
        let status = self.status.clone();

        *status.lock().unwrap() = format!("Avvio su {}:{}...", host, port);

        let handle = thread::spawn(move || {
            if let Err(err) = run_http_server(cfg, running_for_thread.clone(), status.clone()) {
                *status.lock().unwrap() = format!("Errore server: {}", err);
            }
            running_for_thread.store(false, Ordering::SeqCst);
        });

        self.server_running = Some(running);
        self.server_thread = Some(handle);
    }

    fn stop_server(&mut self) {
        if let Some(running) = &self.server_running {
            running.store(false, Ordering::SeqCst);
        }

        if let Some(handle) = self.server_thread.take() {
            let _ = handle.join();
        }

        self.server_running = None;
        *self.status.lock().unwrap() = "Server fermo".to_string();
    }
}

fn run_http_server(
    cfg: ServerConfig,
    running: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
) -> anyhow::Result<()> {
    let address = format!("{}:{}", cfg.host, cfg.port);
    let server = Server::http(&address).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    *status.lock().unwrap() = format!("Server attivo su http://localhost:{}", cfg.port);

    while running.load(Ordering::SeqCst) {
        match server.recv_timeout(Duration::from_millis(250)) {
            Ok(Some(request)) => handle_request(request, &cfg),
            Ok(None) => {}
            Err(err) => {
                eprintln!("Errore richiesta: {}", err);
            }
        }
    }

    Ok(())
}

fn handle_request(mut request: Request, cfg: &ServerConfig) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or(&url).to_string();

    if method == Method::Options {
        respond_json(request, StatusCode(200), &serde_json::json!({"ok": true}));
        return;
    }

    if path != "/" && !is_authorized(&request, &cfg.api_key) {
        respond_json(
            request,
            StatusCode(401),
            &serde_json::json!({
                "ok": false,
                "error": "Unauthorized. Usa header: Authorization: Bearer <API_KEY>"
            }),
        );
        return;
    }

    match (method, path.as_str()) {
        (Method::Get, "/") => {
            respond_json(
                request,
                StatusCode(200),
                &serde_json::json!({
                    "app": "ACC Server",
                    "version": env!("CARGO_PKG_VERSION"),
                    "status": "ok"
                }),
            );
        }
        (Method::Get, "/system/status") => {
            respond_json(request, StatusCode(200), &system_status(cfg));
        }
        (Method::Get, "/screen/info") | (Method::Get, "/gpu/screen/info") => {
            respond_json(request, StatusCode(200), &screen_info());
        }
        (Method::Get, "/screen/view") | (Method::Get, "/gpu/screen/view") => {
            match capture_screen_png() {
                Ok(bytes) => respond_bytes(request, StatusCode(200), bytes, "image/png"),
                Err(err) => respond_json(
                    request,
                    StatusCode(500),
                    &serde_json::json!({"ok": false, "error": err.to_string()}),
                ),
            }
        }
        (Method::Post, "/input/mouse/move") => {
            let body: Result<MouseMove, _> = read_json(&mut request);
            match body.and_then(move_mouse) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/input/mouse/click") => {
            let body: Result<MouseClick, _> = read_json(&mut request);
            match body.and_then(click_mouse) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/input/mouse/scroll") => {
            let body: Result<MouseScroll, _> = read_json(&mut request);
            match body.and_then(scroll_mouse) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/input/keyboard/type") => {
            let body: Result<TypeText, _> = read_json(&mut request);
            match body.and_then(|payload| type_text(payload, &cfg.command_engine)) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/input/keyboard/key") => {
            let body: Result<KeyPress, _> = read_json(&mut request);
            match body.and_then(press_key) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/input/keyboard/hotkey") => {
            let body: Result<HotKey, _> = read_json(&mut request);
            match body.and_then(press_hotkey) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Get, "/commands") => {
            let variables = cfg
                .command_engine
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .variable_snapshot();
            respond_json(
                request,
                StatusCode(200),
                &serde_json::json!({
                    "ok": true,
                    "endpoints": endpoint_catalog(),
                    "commands_910": command_catalog(),
                    "variables": variables
                }),
            );
        }
        (Method::Post, "/commands/preview") => {
            let body: Result<TypeText, _> = read_json(&mut request);
            match body.and_then(|payload| preview_commands(payload, &cfg.command_engine)) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/application/open") => {
            let body: Result<ApplicationOpen, _> = read_json(&mut request);
            match body.and_then(open_application_request) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/file/folder/open") => {
            let body: Result<PathOpen, _> = read_json(&mut request);
            match body.and_then(open_folder_request) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, "/file/open") => {
            let body: Result<FileOpen, _> = read_json(&mut request);
            match body.and_then(|body| open_file_request(body, None)) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        (Method::Post, dynamic_path) if dynamic_path.starts_with("/file/open/") => {
            let encoded_app = dynamic_path.trim_start_matches("/file/open/");
            let app = urlencoding::decode(encoded_app)
                .map(|value| value.into_owned())
                .map_err(|error| anyhow::anyhow!(error.to_string()));
            let body: Result<FileOpen, _> = read_json(&mut request);
            match app.and_then(|app| body.and_then(|body| open_file_request(body, Some(app)))) {
                Ok(value) => respond_json(request, StatusCode(200), &value),
                Err(err) => respond_error(request, err),
            }
        }
        _ => respond_json(
            request,
            StatusCode(404),
            &serde_json::json!({"ok": false, "error": "Endpoint non trovato"}),
        ),
    }
}

fn is_authorized(request: &Request, api_key: &str) -> bool {
    if api_key.trim().is_empty() {
        return true;
    }

    let expected = format!("Bearer {}", api_key.trim());
    request
        .headers()
        .iter()
        .any(|h| h.field.equiv("Authorization") && h.value.as_str() == expected)
}

fn read_json<T: for<'de> Deserialize<'de>>(request: &mut Request) -> anyhow::Result<T> {
    let mut body = String::new();
    request.as_reader().read_to_string(&mut body)?;
    if body.trim().is_empty() {
        anyhow::bail!("Body JSON vuoto");
    }
    Ok(serde_json::from_str::<T>(&body)?)
}

fn respond_error(request: Request, err: anyhow::Error) {
    respond_json(
        request,
        StatusCode(400),
        &serde_json::json!({"ok": false, "error": err.to_string()}),
    );
}

fn respond_json(request: Request, status: StatusCode, value: &serde_json::Value) {
    let body = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(
            Header::from_bytes(
                &b"Content-Type"[..],
                &b"application/json; charset=utf-8"[..],
            )
            .unwrap(),
        )
        .with_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap())
        .with_header(
            Header::from_bytes(
                &b"Access-Control-Allow-Headers"[..],
                &b"Authorization, Content-Type"[..],
            )
            .unwrap(),
        )
        .with_header(
            Header::from_bytes(
                &b"Access-Control-Allow-Methods"[..],
                &b"GET, POST, OPTIONS"[..],
            )
            .unwrap(),
        );
    let _ = request.respond(response);
}

fn respond_bytes(request: Request, status: StatusCode, bytes: Vec<u8>, content_type: &str) {
    let response = Response::from_data(bytes)
        .with_status_code(status)
        .with_header(Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()).unwrap())
        .with_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap())
        .with_header(
            Header::from_bytes(
                &b"Access-Control-Allow-Headers"[..],
                &b"Authorization, Content-Type"[..],
            )
            .unwrap(),
        )
        .with_header(
            Header::from_bytes(
                &b"Access-Control-Allow-Methods"[..],
                &b"GET, POST, OPTIONS"[..],
            )
            .unwrap(),
        );
    let _ = request.respond(response);
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn system_status(cfg: &ServerConfig) -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "app": "ACC Server",
        "version": env!("CARGO_PKG_VERSION"),
        "host": cfg.host,
        "port": cfg.port,
        "time": now_unix(),
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "local_ip": detect_local_ip(),
        "endpoints": endpoint_catalog()
    })
}

fn screen_info() -> serde_json::Value {
    match screenshots::Screen::all() {
        Ok(screens) if !screens.is_empty() => {
            let s = &screens[0];
            let info = s.display_info;
            serde_json::json!({
                "ok": true,
                "width": info.width,
                "height": info.height,
                "x": info.x,
                "y": info.y,
                "scale_factor": info.scale_factor,
                "format": "png",
                "screens": screens.len()
            })
        }
        Ok(_) => serde_json::json!({"ok": false, "error": "Nessuno schermo trovato"}),
        Err(err) => serde_json::json!({"ok": false, "error": err.to_string()}),
    }
}

fn capture_screen_png() -> anyhow::Result<Vec<u8>> {
    let screens = screenshots::Screen::all()?;
    let screen = screens
        .first()
        .ok_or_else(|| anyhow::anyhow!("Nessuno schermo trovato"))?;
    let image = screen.capture()?;

    let width = image.width();
    let height = image.height();
    let rgba = image.into_raw();

    let mut png_bytes: Vec<u8> = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
    image::ImageEncoder::write_image(encoder, &rgba, width, height, image::ColorType::Rgba8)?;
    Ok(png_bytes)
}

#[derive(Debug, Deserialize)]
struct MouseMove {
    x: i32,
    y: i32,
}

#[derive(Debug, Deserialize)]
struct MouseClick {
    x: i32,
    y: i32,
    #[serde(default = "default_left")]
    button: String,
}

fn default_left() -> String {
    "left".to_string()
}

#[derive(Debug, Deserialize)]
struct MouseScroll {
    amount: i32,
}

#[derive(Debug, Deserialize)]
struct TypeText {
    text: String,
}

#[derive(Debug, Deserialize)]
struct KeyPress {
    key: String,
}

#[derive(Debug, Deserialize)]
struct HotKey {
    keys: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ActionOk {
    ok: bool,
    action: String,
}

fn new_enigo() -> anyhow::Result<enigo::Enigo> {
    use enigo::Settings;
    enigo::Enigo::new(&Settings::default())
        .map_err(|e| anyhow::anyhow!(format!("Errore Enigo: {:?}", e)))
}

fn move_mouse(payload: MouseMove) -> anyhow::Result<serde_json::Value> {
    use enigo::{Coordinate, Mouse};
    let mut enigo = new_enigo()?;
    enigo
        .move_mouse(payload.x, payload.y, Coordinate::Abs)
        .map_err(|e| anyhow::anyhow!(format!("Errore mouse move: {:?}", e)))?;
    Ok(serde_json::json!({"ok": true, "action": "mouse.move", "x": payload.x, "y": payload.y}))
}

fn click_mouse(payload: MouseClick) -> anyhow::Result<serde_json::Value> {
    use enigo::{Button, Coordinate, Direction, Mouse};
    let mut enigo = new_enigo()?;
    enigo
        .move_mouse(payload.x, payload.y, Coordinate::Abs)
        .map_err(|e| anyhow::anyhow!(format!("Errore mouse move: {:?}", e)))?;

    let button = match payload.button.to_lowercase().as_str() {
        "left" => Button::Left,
        "right" => Button::Right,
        "middle" => Button::Middle,
        other => anyhow::bail!("Button non valido: {}", other),
    };

    enigo
        .button(button, Direction::Click)
        .map_err(|e| anyhow::anyhow!(format!("Errore mouse click: {:?}", e)))?;

    Ok(
        serde_json::json!({"ok": true, "action": "mouse.click", "x": payload.x, "y": payload.y, "button": payload.button}),
    )
}

fn scroll_mouse(payload: MouseScroll) -> anyhow::Result<serde_json::Value> {
    use enigo::{Axis, Mouse};
    let mut enigo = new_enigo()?;
    enigo
        .scroll(payload.amount, Axis::Vertical)
        .map_err(|e| anyhow::anyhow!(format!("Errore scroll: {:?}", e)))?;
    Ok(serde_json::json!({"ok": true, "action": "mouse.scroll", "amount": payload.amount}))
}

fn preview_commands(
    payload: TypeText,
    engine: &Arc<Mutex<CommandEngine>>,
) -> anyhow::Result<serde_json::Value> {
    let processed = engine
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .process_text(&payload.text)?;
    Ok(serde_json::json!({
        "ok": true,
        "action": "commands.preview",
        "source_text": payload.text,
        "result": processed.output,
        "variables": processed.variables
    }))
}

fn type_text(
    payload: TypeText,
    engine: &Arc<Mutex<CommandEngine>>,
) -> anyhow::Result<serde_json::Value> {
    use enigo::Keyboard;
    let processed = engine
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .process_text(&payload.text)?;
    let mut enigo = new_enigo()?;
    enigo
        .text(&processed.output)
        .map_err(|e| anyhow::anyhow!(format!("Errore keyboard type: {:?}", e)))?;
    Ok(serde_json::json!({
        "ok": true,
        "action": "keyboard.type",
        "source_chars": payload.text.chars().count(),
        "typed_chars": processed.output.chars().count(),
        "typed_text": processed.output,
        "variables": processed.variables
    }))
}

fn press_key(payload: KeyPress) -> anyhow::Result<serde_json::Value> {
    use enigo::{Direction, Keyboard};
    let mut enigo = new_enigo()?;
    let key = parse_key(&payload.key)?;
    enigo
        .key(key, Direction::Click)
        .map_err(|e| anyhow::anyhow!(format!("Errore keyboard key: {:?}", e)))?;
    Ok(serde_json::json!({"ok": true, "action": "keyboard.key", "key": payload.key}))
}

fn press_hotkey(payload: HotKey) -> anyhow::Result<serde_json::Value> {
    use enigo::{Direction, Keyboard};
    if payload.keys.is_empty() {
        anyhow::bail!("Lista keys vuota");
    }

    let mut enigo = new_enigo()?;
    let keys: Vec<enigo::Key> = payload
        .keys
        .iter()
        .map(|k| parse_key(k))
        .collect::<Result<Vec<_>, _>>()?;

    for key in &keys {
        enigo
            .key(key.clone(), Direction::Press)
            .map_err(|e| anyhow::anyhow!(format!("Errore hotkey press: {:?}", e)))?;
    }
    for key in keys.iter().rev() {
        enigo
            .key(key.clone(), Direction::Release)
            .map_err(|e| anyhow::anyhow!(format!("Errore hotkey release: {:?}", e)))?;
    }

    Ok(serde_json::json!({"ok": true, "action": "keyboard.hotkey", "keys": payload.keys}))
}

#[derive(Debug, Deserialize)]
struct ApplicationOpen {
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
}

#[derive(Debug, Deserialize)]
struct PathOpen {
    path: String,
}

#[derive(Debug, Deserialize)]
struct FileOpen {
    path: String,
    #[serde(default)]
    app: String,
}

fn open_application_request(payload: ApplicationOpen) -> anyhow::Result<serde_json::Value> {
    let target = if !payload.path.trim().is_empty() {
        payload.path.trim()
    } else {
        payload.name.trim()
    };
    platform_open::open_application(target)?;
    Ok(serde_json::json!({"ok": true, "action": "application.open", "target": target}))
}

fn open_folder_request(payload: PathOpen) -> anyhow::Result<serde_json::Value> {
    platform_open::open_folder(&payload.path)?;
    Ok(serde_json::json!({"ok": true, "action": "file.folder.open", "path": payload.path}))
}

fn open_file_request(
    payload: FileOpen,
    route_app: Option<String>,
) -> anyhow::Result<serde_json::Value> {
    let app = route_app
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            let value = payload.app.trim();
            (!value.is_empty()).then(|| value.to_string())
        });
    platform_open::open_file(&payload.path, app.as_deref())?;
    Ok(serde_json::json!({
        "ok": true,
        "action": "file.open",
        "path": payload.path,
        "app": app
    }))
}

fn detect_local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("8.8.8.8:80")?;
            socket.local_addr()
        })
        .map(|address| address.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

fn endpoint_catalog() -> Vec<&'static str> {
    vec![
        "GET  /system/status",
        "GET  /commands",
        "POST /commands/preview",
        "GET  /screen/info",
        "GET  /screen/view",
        "GET  /gpu/screen/info",
        "GET  /gpu/screen/view",
        "POST /input/mouse/move",
        "POST /input/mouse/click",
        "POST /input/mouse/scroll",
        "POST /input/keyboard/type",
        "POST /input/keyboard/key",
        "POST /input/keyboard/hotkey",
        "POST /application/open",
        "POST /file/folder/open",
        "POST /file/open",
        "POST /file/open/{app}",
    ]
}

fn command_catalog() -> Vec<&'static str> {
    vec![
        "random#valore@valore",
        "random$variabile#valore@valore",
        "text.long#testo",
        "text.long$variabile#testo",
        "decimal.tobin#numero",
        "decimal.tobin$variabile#numero",
        "number.add#numero@numero",
        "number.add$variabile#numero@numero",
        "number.random#minimo@massimo",
        "number.random$variabile#minimo@massimo",
        "910$variabile",
        "[}@{] separatore",
        "910codetoolscmds €1 ... €1 $variabile",
        ":acccode tool *$variabile:",
    ]
}

fn parse_key(key: &str) -> anyhow::Result<enigo::Key> {
    use enigo::Key;
    let k = key.trim().to_uppercase();
    let parsed = match k.as_str() {
        "ENTER" | "RETURN" => Key::Return,
        "ESC" | "ESCAPE" => Key::Escape,
        "TAB" => Key::Tab,
        "SPACE" => Key::Space,
        "BACKSPACE" => Key::Backspace,
        "DELETE" | "DEL" => Key::Delete,
        "UP" => Key::UpArrow,
        "DOWN" => Key::DownArrow,
        "LEFT" => Key::LeftArrow,
        "RIGHT" => Key::RightArrow,
        "CMD" | "COMMAND" | "META" | "SUPER" => Key::Meta,
        "CTRL" | "CONTROL" => Key::Control,
        "ALT" | "OPTION" => Key::Alt,
        "SHIFT" => Key::Shift,
        s if s.len() == 1 => Key::Unicode(s.chars().next().unwrap()),
        _ => anyhow::bail!("Tasto non supportato: {}", key),
    };
    Ok(parsed)
}
