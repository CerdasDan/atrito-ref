//! Atrito Ref: app portátil.
//! Tudo o que o app guarda fica na pasta `dados/`, ao lado do executável
//! (no Linux, ao lado do .AppImage). Nada vai para as pastas do sistema.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

struct Dados {
    raiz: PathBuf,
    portatil: bool,
    executavel: Mutex<Option<PathBuf>>,
    servidor: Servidor,
    atravessando: Mutex<bool>,
    atalho: Mutex<String>,
}

/// Servidor de arquivos só para este computador (127.0.0.1), para vídeo e áudio:
/// o navegador interno do Linux não toca mídia pelo protocolo de arquivos do Tauri.
/// Só entrega arquivos da pasta de dados ou que o app vinculou, e só com o código
/// secreto desta sessão no endereço.
#[derive(Clone)]
struct Servidor {
    porta: u16,
    segredo: String,
    raiz: PathBuf,
    permitidos: Arc<Mutex<HashSet<PathBuf>>>,
}

fn tipo_de(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("ogv") => "video/ogg",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") | Some("oga") => "audio/ogg",
        Some("opus") => "audio/opus",
        Some("flac") => "audio/flac",
        Some("m4a") | Some("aac") => "audio/mp4",
        Some("pdf") => "application/pdf",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    }
}

impl Servidor {
    fn iniciar(raiz: PathBuf) -> Option<Servidor> {
        let ouvinte = TcpListener::bind("127.0.0.1:0").ok()?;
        let porta = ouvinte.local_addr().ok()?.port();
        let segredo = {
            use std::collections::hash_map::RandomState;
            use std::hash::{BuildHasher, Hasher};
            let mut h = RandomState::new().build_hasher();
            h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
            let a = h.finish();
            let mut h2 = RandomState::new().build_hasher();
            h2.write_u64(a ^ 0x9e37_79b9_7f4a_7c15);
            format!("{:016x}{:016x}", a, h2.finish())
        };
        let srv = Servidor { porta, segredo, raiz, permitidos: Arc::new(Mutex::new(HashSet::new())) };
        let s2 = srv.clone();
        std::thread::spawn(move || {
            for con in ouvinte.incoming().flatten() {
                let s3 = s2.clone();
                std::thread::spawn(move || {
                    let _ = s3.atender(con);
                });
            }
        });
        Some(srv)
    }

    fn permitido(&self, p: &Path) -> bool {
        let c = match fs::canonicalize(p) {
            Ok(c) => c,
            Err(_) => return false,
        };
        if let Ok(r) = fs::canonicalize(&self.raiz) {
            if c.starts_with(&r) {
                return true;
            }
        }
        self.permitidos.lock().map(|g| g.contains(&c)).unwrap_or(false)
    }

    fn atender(&self, mut con: TcpStream) -> std::io::Result<()> {
        con.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
        let mut leitor = BufReader::new(con.try_clone()?);
        let mut linha = String::new();
        leitor.read_line(&mut linha)?;
        let mut faixa: Option<(u64, Option<u64>)> = None;
        loop {
            let mut h = String::new();
            if leitor.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
                break;
            }
            let hl = h.to_ascii_lowercase();
            if let Some(v) = hl.strip_prefix("range:") {
                if let Some(b) = v.trim().strip_prefix("bytes=") {
                    let mut it = b.split('-');
                    let ini = it.next().and_then(|x| x.trim().parse::<u64>().ok());
                    let fim = it.next().and_then(|x| x.trim().parse::<u64>().ok());
                    if let Some(i) = ini {
                        faixa = Some((i, fim));
                    }
                }
            }
        }
        let mut partes = linha.split_whitespace();
        let metodo = partes.next().unwrap_or("");
        let alvo = partes.next().unwrap_or("");
        let cors = "Access-Control-Allow-Origin: *\r\nCross-Origin-Resource-Policy: cross-origin\r\nAccess-Control-Allow-Headers: Range\r\nAccess-Control-Expose-Headers: Content-Range, Content-Length, Accept-Ranges\r\n";
        if metodo == "OPTIONS" {
            write!(con, "HTTP/1.1 204 No Content\r\n{cors}Access-Control-Allow-Methods: GET, HEAD\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
            return Ok(());
        }
        let prefixo = format!("/{}/f/", self.segredo);
        let caminho = match alvo.strip_prefix(&prefixo) {
            Some(c) => PathBuf::from(decodificar_uri(c.split('?').next().unwrap_or(""))),
            None => {
                write!(con, "HTTP/1.1 403 Forbidden\r\n{cors}Content-Length: 0\r\nConnection: close\r\n\r\n")?;
                return Ok(());
            }
        };
        if !self.permitido(&caminho) {
            write!(con, "HTTP/1.1 404 Not Found\r\n{cors}Content-Length: 0\r\nConnection: close\r\n\r\n")?;
            return Ok(());
        }
        let mut f = fs::File::open(&caminho)?;
        let total = f.metadata()?.len();
        let tipo = tipo_de(&caminho);
        let (ini, fim, status) = match faixa {
            Some((i, f2)) if i < total => (i, f2.unwrap_or(total - 1).min(total - 1), "206 Partial Content"),
            Some(_) => {
                write!(con, "HTTP/1.1 416 Range Not Satisfiable\r\n{cors}Content-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
                return Ok(());
            }
            None => (0, total.saturating_sub(1), "200 OK"),
        };
        let tam = if total == 0 { 0 } else { fim - ini + 1 };
        let mut cab = format!("HTTP/1.1 {status}\r\n{cors}Content-Type: {tipo}\r\nAccept-Ranges: bytes\r\nContent-Length: {tam}\r\nCache-Control: no-cache\r\nConnection: close\r\n");
        if status.starts_with("206") {
            cab.push_str(&format!("Content-Range: bytes {ini}-{fim}/{total}\r\n"));
        }
        cab.push_str("\r\n");
        con.write_all(cab.as_bytes())?;
        if metodo == "HEAD" || tam == 0 {
            return Ok(());
        }
        f.seek(SeekFrom::Start(ini))?;
        let mut resto = tam;
        let mut buf = vec![0u8; 256 * 1024];
        while resto > 0 {
            let lim = resto.min(buf.len() as u64) as usize;
            let n = f.read(&mut buf[..lim])?;
            if n == 0 {
                break;
            }
            con.write_all(&buf[..n])?;
            resto -= n as u64;
        }
        Ok(())
    }
}

/// Pasta onde o executável (ou o AppImage) está.
fn pasta_do_programa() -> Option<PathBuf> {
    if let Ok(img) = std::env::var("APPIMAGE") {
        let p = PathBuf::from(img);
        if let Some(d) = p.parent() {
            return Some(d.to_path_buf());
        }
    }
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

/// O arquivo que a atualização troca: o .exe no Windows, o .AppImage no Linux.
fn arquivo_do_programa() -> Option<PathBuf> {
    if let Ok(img) = std::env::var("APPIMAGE") {
        return Some(PathBuf::from(img));
    }
    std::env::current_exe().ok()
}

fn pode_gravar(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let teste = dir.join(".teste-gravacao");
    let ok = fs::write(&teste, b"ok").is_ok();
    let _ = fs::remove_file(&teste);
    ok
}

/// Junta um caminho relativo à pasta de dados, recusando ".." e caminhos absolutos.
fn dentro(raiz: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel = rel.replace('\\', "/");
    let p = Path::new(&rel);
    for c in p.components() {
        match c {
            Component::Normal(_) => {}
            Component::CurDir => {}
            _ => return Err(format!("caminho inválido: {rel}")),
        }
    }
    if rel.trim().is_empty() {
        return Err("caminho vazio".into());
    }
    Ok(raiz.join(p))
}

fn gravar_atomico(destino: &Path, conteudo: &[u8]) -> Result<(), String> {
    if let Some(pai) = destino.parent() {
        fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    let tmp = destino.with_extension("tmp-gravando");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(conteudo).map_err(|e| e.to_string())?;
        f.sync_all().ok();
    }
    fs::rename(&tmp, destino).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
struct InfoDados {
    pasta: String,
    portatil: bool,
    sistema: String,
    midia: String,
    atalho: String,
}

#[tauri::command]
fn info_dados(d: State<Dados>) -> InfoDados {
    InfoDados {
        pasta: d.raiz.to_string_lossy().into_owned(),
        portatil: d.portatil,
        sistema: std::env::consts::OS.to_string(),
        atalho: d.atalho.lock().map(|g| g.clone()).unwrap_or_default(),
        midia: if d.servidor.porta > 0 {
            format!("http://127.0.0.1:{}/{}/f/", d.servidor.porta, d.servidor.segredo)
        } else {
            String::new()
        },
    }
}

#[tauri::command]
fn ler_texto(d: State<Dados>, rel: String) -> Result<Option<String>, String> {
    let p = dentro(&d.raiz, &rel)?;
    match fs::read_to_string(&p) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn gravar_texto(d: State<Dados>, rel: String, conteudo: String) -> Result<(), String> {
    let p = dentro(&d.raiz, &rel)?;
    gravar_atomico(&p, conteudo.as_bytes())
}

/// Grava bytes enviados direto no corpo da chamada (sem converter para texto).
/// O caminho relativo vem no cabeçalho `caminho`, codificado como URI.
#[tauri::command]
fn gravar_bytes(d: State<Dados>, request: Request<'_>) -> Result<(), String> {
    let rel = request
        .headers()
        .get("caminho")
        .and_then(|v| v.to_str().ok())
        .ok_or("falta o cabeçalho caminho")?;
    let rel = decodificar_uri(rel);
    let p = dentro(&d.raiz, &rel)?;
    match request.body() {
        InvokeBody::Raw(bytes) => gravar_atomico(&p, bytes),
        _ => Err("esperava bytes".into()),
    }
}

fn decodificar_uri(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Grava um arquivo grande em partes: a primeira parte (cabeçalho `novo: 1`) cria o arquivo,
/// as outras acrescentam no fim. Serve para vídeos arrastados para o app.
#[tauri::command]
fn anexar_bytes(d: State<Dados>, request: Request<'_>) -> Result<(), String> {
    let cab = request.headers();
    let rel = cab.get("caminho").and_then(|v| v.to_str().ok()).ok_or("falta o cabeçalho caminho")?;
    let novo = cab.get("novo").and_then(|v| v.to_str().ok()) == Some("1");
    let p = dentro(&d.raiz, &decodificar_uri(rel))?;
    if let Some(pai) = p.parent() {
        fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!novo)
        .truncate(novo)
        .open(&p)
        .map_err(|e| e.to_string())?;
    match request.body() {
        InvokeBody::Raw(bytes) => f.write_all(bytes).map_err(|e| e.to_string()),
        _ => Err("esperava bytes".into()),
    }
}

/// Tamanho de um arquivo em bytes (para decidir entre copiar e vincular).
#[tauri::command]
fn tamanho(caminho: String) -> Result<u64, String> {
    fs::metadata(&caminho).map(|m| m.len()).map_err(|e| e.to_string())
}

/// Abre um arquivo no programa padrão do computador.
#[tauri::command]
fn abrir_no_sistema(d: State<Dados>, caminho: Option<String>, rel: Option<String>) -> Result<(), String> {
    let p = match (caminho, rel) {
        (Some(c), _) => PathBuf::from(c),
        (None, Some(r)) => dentro(&d.raiz, &r)?,
        _ => return Err("nada para abrir".into()),
    };
    if !p.exists() {
        return Err("o arquivo não foi encontrado".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&p).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&p).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Lê um arquivo em qualquer lugar do computador (para imagens vinculadas).
#[tauri::command]
fn ler_bytes(caminho: String) -> Result<Response, String> {
    fs::read(&caminho).map(Response::new).map_err(|e| e.to_string())
}

/// Lê um arquivo de dentro da pasta de dados.
#[tauri::command]
fn ler_bytes_dados(d: State<Dados>, rel: String) -> Result<Response, String> {
    let p = dentro(&d.raiz, &rel)?;
    fs::read(&p).map(Response::new).map_err(|e| e.to_string())
}

#[tauri::command]
fn existe(caminho: String) -> bool {
    Path::new(&caminho).is_file()
}

#[tauri::command]
fn existe_dados(d: State<Dados>, rel: String) -> Result<bool, String> {
    Ok(dentro(&d.raiz, &rel)?.exists())
}

/// Copia um arquivo de fora para dentro da pasta de dados (embutir).
#[tauri::command]
fn copiar_para_dados(d: State<Dados>, origem: String, rel: String) -> Result<(), String> {
    let destino = dentro(&d.raiz, &rel)?;
    if let Some(pai) = destino.parent() {
        fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    fs::copy(&origem, &destino).map(|_| ()).map_err(|e| e.to_string())
}

/// Copia um arquivo da pasta de dados para fora (vincular, empacotar).
#[tauri::command]
fn copiar_de_dados(d: State<Dados>, rel: String, destino: String) -> Result<(), String> {
    let origem = dentro(&d.raiz, &rel)?;
    if let Some(pai) = Path::new(&destino).parent() {
        fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    fs::copy(&origem, &destino).map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn remover_dados(d: State<Dados>, rel: String) -> Result<(), String> {
    let p = dentro(&d.raiz, &rel)?;
    match fs::remove_file(&p) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn listar_dados(d: State<Dados>, rel: String) -> Result<Vec<String>, String> {
    let p = dentro(&d.raiz, &rel)?;
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir(&p) {
        for e in rd.flatten() {
            if e.path().is_file() {
                v.push(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    Ok(v)
}

/// Grava bytes num arquivo fora da pasta de dados (exportar PNG, empacotar).
#[tauri::command]
fn gravar_fora(request: Request<'_>) -> Result<(), String> {
    let caminho = request
        .headers()
        .get("caminho")
        .and_then(|v| v.to_str().ok())
        .ok_or("falta o cabeçalho caminho")?;
    let caminho = decodificar_uri(caminho);
    match request.body() {
        InvokeBody::Raw(bytes) => gravar_atomico(Path::new(&caminho), bytes),
        _ => Err("esperava bytes".into()),
    }
}

/// Deixa a página mostrar um arquivo que está fora da pasta de dados (imagem vinculada).
#[tauri::command]
fn permitir_arquivo(app: tauri::AppHandle, d: State<Dados>, caminho: String) -> Result<(), String> {
    if let Ok(c) = fs::canonicalize(&caminho) {
        if let Ok(mut g) = d.servidor.permitidos.lock() {
            g.insert(c);
        }
    }
    app.asset_protocol_scope()
        .allow_file(&caminho)
        .map_err(|e| e.to_string())
}

/// Troca o programa pela versão nova já baixada em dados/atualizacao/novo e reabre.
#[tauri::command]
fn aplicar_atualizacao(app: tauri::AppHandle, d: State<Dados>) -> Result<(), String> {
    let novo = d.raiz.join("atualizacao").join("novo");
    if !novo.is_file() {
        return Err("a versão nova não foi baixada".into());
    }
    let alvo = d
        .executavel
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .ok_or("não achei o arquivo do programa")?;

    #[cfg(windows)]
    {
        // O Windows não deixa sobrescrever um .exe aberto, mas deixa renomear.
        let velho = alvo.with_extension("old");
        let _ = fs::remove_file(&velho);
        fs::rename(&alvo, &velho).map_err(|e| format!("não consegui renomear: {e}"))?;
        if let Err(e) = fs::copy(&novo, &alvo) {
            let _ = fs::rename(&velho, &alvo);
            return Err(format!("não consegui copiar a versão nova: {e}"));
        }
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let tmp = alvo.with_extension("novo");
        fs::copy(&novo, &tmp).map_err(|e| e.to_string())?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &alvo).map_err(|e| e.to_string())?;
    }
    let _ = fs::remove_file(&novo);
    std::process::Command::new(&alvo)
        .spawn()
        .map_err(|e| format!("não consegui reabrir: {e}"))?;
    app.exit(0);
    Ok(())
}

/// Nomes das famílias de fontes instaladas no computador.
#[tauri::command]
async fn listar_fontes() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut nomes: Vec<String> = db
            .faces()
            .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
            .filter(|n| !n.starts_with('.') && !n.is_empty())
            .collect();
        nomes.sort_by_key(|n| n.to_lowercase());
        nomes.dedup();
        nomes
    })
    .await
    .unwrap_or_default()
}

/// Opacidade de verdade, da janela inteira, pelo próprio sistema (vê o que está atrás).
#[tauri::command]
fn definir_opacidade(app: tauri::AppHandle, valor: f64) -> Result<(), String> {
    let v = valor.clamp(0.1, 1.0);
    let janela = app.get_webview_window("main").ok_or("janela não encontrada")?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetLayeredWindowAttributes, SetWindowLongPtrW, GWL_EXSTYLE, LWA_ALPHA, WS_EX_LAYERED,
        };
        let hwnd = janela.hwnd().map_err(|e| e.to_string())?.0 as windows_sys::Win32::Foundation::HWND;
        unsafe {
            let estilo = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if v >= 0.999 {
                // 100%: volta a ser uma janela comum
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, estilo & !(WS_EX_LAYERED as isize));
            } else {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, estilo | WS_EX_LAYERED as isize);
                SetLayeredWindowAttributes(hwnd, 0, (v * 255.0).round() as u8, LWA_ALPHA);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;
        let w = janela.gtk_window().map_err(|e| e.to_string())?;
        w.set_opacity(v);
    }
    let _ = &janela;
    Ok(())
}

/// Liga ou desliga o modo de clicar através da janela (para traçar por cima de outro programa).
fn alternar_atravessar_app(app: &tauri::AppHandle) -> Result<bool, String> {
    let d = app.state::<Dados>();
    let mut g = d.atravessando.lock().map_err(|e| e.to_string())?;
    *g = !*g;
    let v = *g;
    drop(g);
    if let Some(janela) = app.get_webview_window("main") {
        janela.set_ignore_cursor_events(v).map_err(|e| e.to_string())?;
        if v {
            let _ = janela.set_always_on_top(true);
        }
    }
    let _ = app.emit("atravessar", v);
    Ok(v)
}

#[tauri::command]
fn alternar_atravessar(app: tauri::AppHandle) -> Result<bool, String> {
    alternar_atravessar_app(&app)
}

#[tauri::command]
fn abrir_pasta_dados(d: State<Dados>) -> Result<(), String> {
    let p = d.raiz.clone();
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&p).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&p).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_http::init())
        .plugin(
            // o atalho é registrado depois, no setup: se outro programa já usa a
            // combinação, o app abre do mesmo jeito e tenta a próxima
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _atalho, evento| {
                    if evento.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        let _ = alternar_atravessar_app(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            // Pasta de dados: ao lado do programa; se não der para gravar lá
            // (por exemplo em "Arquivos de Programas"), usa a pasta do sistema e avisa.
            let (raiz, portatil) = match pasta_do_programa().map(|p| p.join("dados")) {
                Some(p) if pode_gravar(&p) => (p, true),
                _ => {
                    let p = app.path().app_data_dir()?.join("dados");
                    fs::create_dir_all(&p)?;
                    (p, false)
                }
            };
            // Sobras de uma atualização anterior
            if let Some(exe) = arquivo_do_programa() {
                let _ = fs::remove_file(exe.with_extension("old"));
            }
            let _ = fs::remove_dir_all(raiz.join("atualizacao"));

            app.asset_protocol_scope()
                .allow_directory(&raiz, true)
                .map_err(|e| e.to_string())?;

            let janela = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Atrito Ref")
                .inner_size(1440.0, 900.0)
                .min_inner_size(640.0, 420.0)
                .center()
                // Deixa a página receber imagens arrastadas do navegador
                .disable_drag_drop_handler()
                // Cache e dados do navegador interno também ficam na pasta portátil
                .data_directory(raiz.join("navegador"));
            janela.build()?;

            let servidor = Servidor::iniciar(raiz.clone()).unwrap_or(Servidor {
                porta: 0,
                segredo: String::new(),
                raiz: raiz.clone(),
                permitidos: Arc::new(Mutex::new(HashSet::new())),
            });
            app.manage(Dados {
                raiz,
                portatil,
                executavel: Mutex::new(arquivo_do_programa()),
                servidor,
                atravessando: Mutex::new(false),
                atalho: Mutex::new(String::new()),
            });
            {
                use tauri_plugin_global_shortcut::GlobalShortcutExt;
                for (codigo, nome) in [
                    ("ctrl+shift+l", "Ctrl+Shift+L"),
                    ("ctrl+alt+shift+l", "Ctrl+Alt+Shift+L"),
                    ("ctrl+shift+f12", "Ctrl+Shift+F12"),
                ] {
                    if app.global_shortcut().register(codigo).is_ok() {
                        if let Ok(mut g) = app.state::<Dados>().atalho.lock() {
                            *g = nome.to_string();
                        }
                        break;
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            info_dados,
            ler_texto,
            gravar_texto,
            gravar_bytes,
            ler_bytes,
            ler_bytes_dados,
            existe,
            existe_dados,
            copiar_para_dados,
            copiar_de_dados,
            remover_dados,
            listar_dados,
            gravar_fora,
            permitir_arquivo,
            aplicar_atualizacao,
            abrir_pasta_dados,
            listar_fontes,
            anexar_bytes,
            tamanho,
            abrir_no_sistema,
            definir_opacidade,
            alternar_atravessar
        ])
        .run(tauri::generate_context!())
        .expect("erro ao abrir o Atrito Ref");
}
