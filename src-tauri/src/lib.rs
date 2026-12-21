//! Atrito Ref: app portátil.
//! Tudo o que o app guarda fica na pasta `dados/`, ao lado do executável
//! (no Linux, ao lado do .AppImage). Nada vai para as pastas do sistema.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

struct Dados {
    raiz: PathBuf,
    portatil: bool,
    executavel: Mutex<Option<PathBuf>>,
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
}

#[tauri::command]
fn info_dados(d: State<Dados>) -> InfoDados {
    InfoDados {
        pasta: d.raiz.to_string_lossy().into_owned(),
        portatil: d.portatil,
        sistema: std::env::consts::OS.to_string(),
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
fn permitir_arquivo(app: tauri::AppHandle, caminho: String) -> Result<(), String> {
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

            let mut janela = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Atrito Ref")
                .inner_size(1440.0, 900.0)
                .min_inner_size(640.0, 420.0)
                .center()
                // Deixa a página receber imagens arrastadas do navegador
                .disable_drag_drop_handler()
                // Cache e dados do navegador interno também ficam na pasta portátil
                .data_directory(raiz.join("navegador"));
            #[cfg(not(target_os = "macos"))]
            {
                janela = janela.transparent(true);
            }
            janela.build()?;

            app.manage(Dados {
                raiz,
                portatil,
                executavel: Mutex::new(arquivo_do_programa()),
            });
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
            listar_fontes
        ])
        .run(tauri::generate_context!())
        .expect("erro ao abrir o Atrito Ref");
}
