//! Manual, per-process update check. Nothing is scheduled or persisted.
mod http;
mod install;
pub(crate) mod restart;
pub(crate) use install::Installer;

use eframe::egui::Context;
use serde::Deserialize;
use std::cmp::Ordering;
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LATEST: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const PROJECT: &str = "GRSdzn/velox-terminal";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Network,
    NoRelease,
    Invalid,
    Unavailable,
}

#[derive(Default)]
pub struct Updates {
    task: Option<Receiver<Result<Release, Failure>>>,
    pub latest: Option<Release>,
    pub show_published: bool,
    pub error: Option<Failure>,
}

impl Updates {
    pub fn checking(&self) -> bool {
        self.task.is_some()
    }

    pub fn available(&self) -> bool {
        self.latest
            .as_ref()
            .is_some_and(|r| r.comparison == Ordering::Greater)
    }

    pub fn check(&mut self, ctx: &Context) {
        if self.checking() {
            return;
        }
        self.error = None;
        self.latest = None;
        let (tx, rx) = mpsc::channel();
        let viewport_id = ctx.viewport_id();
        let ctx = ctx.clone();
        let worker = std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let _ = tx.send(fetch(http::get, VERSION));
                ctx.request_repaint_of(viewport_id);
            });
        if worker.is_ok() {
            self.task = Some(rx);
        } else {
            self.error = Some(Failure::Unavailable);
        }
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.task else {
            return;
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => self.error = Some(Failure::Unavailable),
            Ok(Err(err)) => self.error = Some(err),
            Ok(Ok(release)) => {
                self.show_published = release.comparison != Ordering::Less;
                self.latest = Some(release);
                self.error = None;
            }
        }
        self.task = None;
    }
}

struct Response {
    status: u32,
    text: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    state: String,
    digest: Option<String>,
    size: Option<u64>,
}

#[derive(Debug)]
pub struct Release {
    pub tag: String,
    pub comparison: Ordering,
    pub notes: String,
    pub setup: Option<String>,
    pub portable: Option<String>,
    pub(crate) package: Option<install::Package>,
}

impl Release {
    pub fn page(&self) -> String {
        format!("{REPOSITORY}/releases/tag/{}", self.tag)
    }

    fn new(tag: &str, installed: &str) -> Result<Self, Failure> {
        let comparison = version(tag)?.cmp(&version(installed)?);
        Ok(Self {
            tag: tag.to_owned(),
            comparison,
            notes: String::new(),
            setup: None,
            portable: None,
            package: None,
        })
    }

    // Only accept the two filenames produced by scripts/package.ps1. Never
    // open a URL from a release description or arbitrary API response.
    fn downloads(&mut self, exists: impl Fn(&str) -> bool) {
        if self.comparison != Ordering::Greater {
            return;
        }
        let version = self.tag.strip_prefix('v').unwrap_or(&self.tag);
        let asset = |suffix: &str| {
            let name = format!("velox-terminal-{version}-windows-x64-{suffix}");
            exists(&name).then(|| format!("{REPOSITORY}/releases/download/{}/{name}", self.tag))
        };
        self.setup = asset("setup.exe");
        self.portable = asset("portable.zip");
    }
}

// Stable releases published by this project use vMAJOR.MINOR.PATCH.
fn version(tag: &str) -> Result<[u32; 3], Failure> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut value = [0; 3];
    for n in &mut value {
        let part = parts.next().ok_or(Failure::Invalid)?;
        if !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return Err(Failure::Invalid);
        }
        *n = part.parse().map_err(|_| Failure::Invalid)?;
    }
    if parts.next().is_some() {
        return Err(Failure::Invalid);
    }
    Ok(value)
}

fn changelog<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let title = format!("# Velox Terminal v{}", tag.strip_prefix('v').unwrap_or(tag));
    let text = text.trim_start_matches('\u{feff}');
    let (heading, body) = text.split_once('\n')?;
    if heading.trim() != title {
        return None;
    }
    Some(
        body.split("\n# Velox Terminal v")
            .next()?
            .trim()
            .trim_end_matches("---")
            .trim(),
    )
}

pub fn current_notes() -> &'static str {
    // Only show a translation written for this version. New builds fall back
    // to the entry packaged from CHANGELOG.md until translations are ready.
    match (VERSION, crate::i18n::language()) {
        ("0.5.1", 0) => concat!(
            "## Ссылки и ввод\n",
            "- Зажмите Ctrl и наведите курсор на ссылку. Левый клик открывает адрес, правый копирует его. Ctrl+Shift+O показывает метки для навигации с клавиатуры.\n",
            "- Ctrl+Shift+←/→ выделяет слова в пределах одной строки ввода CMD, Windows PowerShell и Codex.\n",
            "- В поддерживаемых чатах Codex колесо прокручивает по три строки. Запросы, действия и время работы выделены цветом.\n",
            "## Диагностика и история\n",
            "- Ctrl+Alt+B открывает ошибки сборки. F8 и Shift+F8 переходят между ними.\n",
            "- Ctrl+Alt+L открывает локальную историю файлов. Снимки не шифруются и не учитывают правила .gitignore. Не создавайте их в папках с конфиденциальными данными."
        ),
        ("0.5.1", 2) => concat!(
            "## Enlaces y edición\n",
            "- Mantén Ctrl sobre un enlace. El clic izquierdo lo abre y el derecho lo copia. Ctrl+Mayús+O muestra etiquetas para navegar con el teclado.\n",
            "- Ctrl+Mayús+←/→ selecciona palabras dentro de una línea de CMD, Windows PowerShell y Codex.\n",
            "- En chats compatibles de Codex, la rueda desplaza tres líneas. Las solicitudes, acciones y tiempos se distinguen por color.\n",
            "## Diagnóstico e historial\n",
            "- Ctrl+Alt+B muestra los errores de compilación. F8 y Mayús+F8 permiten recorrerlos.\n",
            "- Ctrl+Alt+L abre el historial local. Las copias no se cifran ni respetan las reglas de .gitignore. Evita las carpetas con datos privados."
        ),
        ("0.5.0", 0) => concat!(
            "## Окна и вкладки\n",
            "- При привязке окна к краю экрана углы становятся прямыми. После открепления возвращается выбранное скругление.\n",
            "- Ctrl+Shift+N открывает новое окно. Перетаскивайте вкладки и группы между окнами без остановки команд.\n",
            "- Изменения прозрачности и размытия применяются сразу во всех окнах.\n",
            "## Файлы и Git\n",
            "- Редактор входит в терминал. Включите Git в установщике или в разделе «Общие».\n",
            "- Ctrl+Alt+E открывает файлы и редактор UTF-8. Ctrl+S сохраняет правки, Esc возвращает ввод в терминал.\n",
            "- Ctrl+Alt+G открывает граф коммитов, ветки и изменения. Требуется Git для Windows в PATH."
        ),
        ("0.5.0", 2) => concat!(
            "## Ventanas y pestañas\n",
            "- Al acoplar la ventana, las esquinas se vuelven rectas. Al desacoplarla, se recupera el redondeo elegido.\n",
            "- Ctrl+Mayús+N abre otra ventana. Arrastra pestañas y grupos entre ventanas sin interrumpir los comandos.\n",
            "- La transparencia y el desenfoque se aplican al instante en todas las ventanas.\n",
            "## Archivos y Git\n",
            "- El terminal incluye el editor. Activa Git en el instalador o en General.\n",
            "- Ctrl+Alt+E abre archivos y el editor UTF-8. Ctrl+S guarda los cambios y Esc devuelve el foco al terminal.\n",
            "- Ctrl+Alt+G muestra el grafo de commits, las ramas y los cambios. Requiere Git para Windows en PATH."
        ),
        ("0.4.1", 0) => concat!(
            "## Обновление и перезапуск\n",
            "- В настройках проверьте обновления и нажмите «Обновить и перезапустить». Velox проверит SHA-256 архива и заменит только velox.exe.\n",
            "- Загрузку можно отменить. Исходное окно останется открытым, пока новая версия не откроет вкладки и папки.\n",
            "- Сохраните работу заранее. Оболочки запустятся заново, выполняемые команды остановятся. Установщик и ZIP доступны для ручной установки."
        ),
        ("0.4.1", 2) => concat!(
            "## Actualizar y reiniciar\n",
            "- Busca actualizaciones en Ajustes y pulsa «Actualizar y reiniciar». Velox verifica el SHA-256 del archivo y reemplaza solo velox.exe.\n",
            "- Puedes cancelar la descarga. La ventana original permanece abierta hasta que la nueva versión vuelva a abrir las pestañas y carpetas.\n",
            "- Guarda tu trabajo antes de actualizar. Las sesiones se reinician y los comandos en ejecución se detienen. También puedes usar el instalador o el ZIP."
        ),
        _ => changelog(include_str!("../CHANGELOG.md"), VERSION).unwrap_or_default(),
    }
}

fn fetch(
    get: impl Fn(&str, &str) -> Result<Response, Failure>,
    installed: &str,
) -> Result<Release, Failure> {
    let response = get(
        "api.github.com",
        &format!("/repos/{PROJECT}/releases/latest"),
    )?;
    let mut release = match response.status {
        200 => {
            let data: GitHubRelease =
                serde_json::from_str(&response.text).map_err(|_| Failure::Invalid)?;
            if data.draft || data.prerelease {
                return Err(Failure::NoRelease);
            }
            let mut r = Release::new(&data.tag_name, installed)?;
            r.downloads(|name| {
                data.assets
                    .iter()
                    .any(|a| a.name == name && a.state == "uploaded")
            });
            r.package = r
                .portable
                .as_deref()
                .and_then(|url| install::Package::from_assets(url, &data.assets));
            r.notes = data.body.unwrap_or_default();
            r
        }
        403 | 429 => {
            // Public API quota may be shared by a whole network. The public
            // latest-release redirect identifies the stable tag without credentials.
            let page = get("github.com", &format!("/{PROJECT}/releases/latest"))?;
            if !matches!(page.status, 301 | 302 | 303 | 307 | 308) {
                return Err(Failure::Unavailable);
            }
            let tag = page
                .text
                .strip_prefix(&format!("{REPOSITORY}/releases/tag/"))
                .ok_or(Failure::Invalid)?;
            let mut r = Release::new(tag, installed)?;
            if r.comparison == Ordering::Greater {
                if let Ok(assets) = get(
                    "github.com",
                    &format!("/{PROJECT}/releases/expanded_assets/{tag}"),
                ) {
                    r.downloads(|name| {
                        assets.status == 200
                            && assets.text.contains(&format!(
                                "href=\"/{PROJECT}/releases/download/{tag}/{name}\""
                            ))
                    });
                }
            }
            r
        }
        404 => return Err(Failure::NoRelease),
        _ => return Err(Failure::Unavailable),
    };
    if release.notes.trim().is_empty() {
        if release.comparison == Ordering::Equal {
            release.notes = current_notes().to_owned();
        } else if let Ok(file) = get(
            "raw.githubusercontent.com",
            &format!("/{PROJECT}/{}/CHANGELOG.md", release.tag),
        ) {
            if file.status == 200 {
                release.notes = changelog(&file.text, &release.tag)
                    .unwrap_or_default()
                    .into();
            }
        }
    }
    Ok(release)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn response(status: u32, body: &str) -> Result<Response, Failure> {
        Ok(Response {
            status,
            text: body.to_owned(),
        })
    }

    #[test]
    fn stable_tags_are_numeric_and_safe_in_paths() {
        assert!(version("v1.10.0").unwrap() > version("1.9.9").unwrap());
        assert_eq!(version("v0.3.1"), version("0.3.1"));
        for bad in [
            "v0.3",
            "v01.0.0",
            "0..0",
            "v-2.0.2",
            "v+1.0.1",
            "v1.2.3-beta",
            "v1.2.3/../other",
            "v1.2.3?x",
            "v2.0.0.1",
        ] {
            assert_eq!(version(bad), Err(Failure::Invalid));
        }
        let notes = changelog(include_str!("../CHANGELOG.md"), VERSION).unwrap();
        assert!(!notes.is_empty());
        assert!(!notes.contains("# Velox Terminal v"));
    }

    #[test]
    fn release_only_links_to_uploaded_velox_packages() {
        let meta = r#"{
            "tag_name":"v1.10.0","draft":false,"prerelease":false,
            "body":"New colors","assets":[
                {"state":"uploaded","name":"velox-terminal-1.10.0-windows-x64-setup.exe","browser_download_url":"https://example.invalid/fake.exe"},
                {"state":"new","name":"velox-terminal-1.10.0-windows-x64-portable.zip"},
                {"state":"uploaded","name":"other.exe"}
            ]}"#;
        let release = fetch(
            |host, path| {
                assert_eq!(host, "api.github.com");
                assert_eq!(path, "/repos/GRSdzn/velox-terminal/releases/latest");
                response(200, meta)
            },
            "1.9.5",
        )
        .unwrap();
        assert_eq!(release.comparison, Ordering::Greater);
        assert_eq!(release.notes, "New colors");
        let setup = format!(
            "{REPOSITORY}/releases/download/v1.10.0/velox-terminal-1.10.0-windows-x64-setup.exe"
        );
        assert_eq!(release.setup.as_ref(), Some(&setup));
        assert!(release.portable.is_none());
        let older = fetch(|_, _| response(200, meta), "2.0.0").unwrap();
        assert_eq!(older.comparison, Ordering::Less);
        assert!(older.setup.is_none() && older.portable.is_none());
        for flag in ["draft", "prerelease"] {
            let bad = meta.replace(&format!("\"{flag}\":false"), &format!("\"{flag}\":true"));
            assert_eq!(
                fetch(|_, _| response(200, &bad), "1.0.0").unwrap_err(),
                Failure::NoRelease
            );
        }
    }

    #[test]
    fn quota_fallback_checks_the_tag_and_limits_notes_to_one_release() {
        let assets = concat!(
            "<a href=\"/GRSdzn/velox-terminal/releases/download/v2.0.0/",
            "velox-terminal-2.0.0-windows-x64-portable.zip\"></a>"
        );
        let log = concat!(
            "# Velox Terminal v2.0.0\r\n\r\nНовые вкладки\r\n\r\n---\r\n",
            "# Velox Terminal v1.0.0\r\nold"
        );
        let release = fetch(
            |host, path| match (host, path) {
                ("api.github.com", _) => response(403, ""),
                ("github.com", "/GRSdzn/velox-terminal/releases/latest") => {
                    response(302, &format!("{REPOSITORY}/releases/tag/v2.0.0"))
                }
                ("github.com", "/GRSdzn/velox-terminal/releases/expanded_assets/v2.0.0") => {
                    response(200, assets)
                }
                ("raw.githubusercontent.com", "/GRSdzn/velox-terminal/v2.0.0/CHANGELOG.md") => {
                    response(200, log)
                }
                _ => panic!("Unexpected lookup {host} {path}"),
            },
            "1.9.1",
        )
        .unwrap();
        assert_eq!(release.notes, "Новые вкладки");
        assert!(release.setup.is_none() && release.portable.is_some());
        assert_eq!(
            fetch(
                |host, _| if host == "api.github.com" {
                    response(429, "")
                } else {
                    response(302, "https://other.invalid/releases/tag/v2.0.0")
                },
                "1.0.0"
            )
            .unwrap_err(),
            Failure::Invalid
        );
    }

    #[test]
    fn current_version_reuses_local_notes_without_requesting_assets() {
        let current = fetch(
            |host, path| match (host, path) {
                ("api.github.com", _) => response(429, ""),
                ("github.com", "/GRSdzn/velox-terminal/releases/latest") => {
                    response(302, &format!("{REPOSITORY}/releases/tag/v{VERSION}"))
                }
                _ => panic!("Unexpected lookup {host} {path}"),
            },
            VERSION,
        )
        .unwrap();
        assert_eq!(current.comparison, Ordering::Equal);
        assert!(current.setup.is_none() && current.portable.is_none());
        assert_eq!(current.notes, current_notes());
        assert!(!current.notes.is_empty());
    }

    #[test]
    fn failed_check_never_claims_an_up_to_date_installation() {
        for (code, failure) in [
            (200, Failure::Invalid),
            (404, Failure::NoRelease),
            (502, Failure::Unavailable),
        ] {
            assert_eq!(
                fetch(|_, _| response(code, ""), VERSION).unwrap_err(),
                failure
            );
        }
        let mut state = Updates::default();
        assert!(!state.available() && !state.checking() && state.latest.is_none());
        let (tx, rx) = mpsc::channel();
        state.task = Some(rx);
        state.check(&Context::default());
        tx.send(Ok(Release::new("12.0.0", "1.0.0").unwrap()))
            .unwrap();
        state.poll();
        assert!(state.available() && state.show_published && !state.checking());
        let (tx, rx) = mpsc::channel();
        state.task = Some(rx);
        tx.send(Ok(Release::new("12.0.0", "12.0.0").unwrap()))
            .unwrap();
        state.poll();
        assert!(!state.available());
    }
}
