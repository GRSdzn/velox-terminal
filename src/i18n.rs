//! UI strings and completion descriptions. English is the fallback locale.
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

pub const LANGUAGES: [&str; 3] = ["Русский", "English", "Español"];
const CODES: [&str; 3] = ["ru", "en", "es"];
static LANGUAGE: AtomicUsize = AtomicUsize::new(0);

pub fn language() -> usize {
    LANGUAGE.load(Ordering::Relaxed)
}
fn path() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("velox.lang"))
}
pub fn init() {
    let code = path().and_then(fs::read_to_string).unwrap_or_default();
    LANGUAGE.store(
        CODES.iter().position(|s| *s == code.trim()).unwrap_or(0),
        Ordering::Relaxed,
    );
}
pub fn save(index: usize) -> io::Result<()> {
    fs::write(path()?, CODES[index])?;
    LANGUAGE.store(index, Ordering::Relaxed);
    Ok(())
}
macro_rules! localized_format {
    ($en:literal,$ru:literal,$es:literal $(,$arg:expr)* $(,)?)=>{
        match crate::i18n::language(){
            0=>format!($ru $(,$arg)*),
            2=>format!($es $(,$arg)*),
            _=>format!($en $(,$arg)*),
        }
    };
}

pub fn tr(key: &'static str) -> &'static str {
    translate(language(), key)
}
pub fn translate(locale: usize, key: &'static str) -> &'static str {
    if locale == 1 {
        return key;
    }
    let (ru, es) = match key {
        "Invalid startup directory" => (
            "Недоступна начальная папка",
            "La carpeta inicial no está disponible",
        ),
        "Font unavailable. Choose the file again" => (
            "Шрифт недоступен. Выберите файл заново",
            "Fuente no disponible. Elige otro archivo",
        ),
        "No Windows shells found" => (
            "Не найдены оболочки Windows",
            "No se encontró ningún intérprete",
        ),
        "Choose a font file up to 32 MB" => (
            "Выберите файл шрифта до 32 МБ",
            "Elige una fuente de hasta 32 MB",
        ),
        "Could not read the file" => ("Не удалось прочитать файл", "No se pudo leer el archivo"),
        "Unsupported font" => ("Неподдерживаемый шрифт", "Fuente no compatible"),
        "Choose a monospace font with Latin letters" => (
            "Нужен моноширинный шрифт с латиницей",
            "Elige una fuente monoespaciada con letras latinas",
        ),
        "Close group…" => ("Закрыть группу…", "Cerrar grupo…"),
        "Close tab" => ("Закрыть вкладку", "Cerrar pestaña"),
        "Exited" => ("Завершено", "Finalizado"),
        "Keyboard shortcuts" => ("Сочетания клавиш", "Atajos de teclado"),
        "Terminal background" => ("Фон терминала", "Fondo del terminal"),
        "Transparency" => ("Прозрачность", "Transparencia"),
        "Windows could not enable transparency" => (
            "Windows не смогла включить прозрачность",
            "Windows no pudo activar la transparencia",
        ),
        "Ctrl + Shift + mouse wheel   ·   5% steps" => (
            "Ctrl + Shift + колесо мыши   ·   шаг 5%",
            "Ctrl + Mayús + rueda   ·   pasos del 5%",
        ),
        "Solid" => ("Сплошной", "Sólido"),
        "Light" => ("Лёгкий", "Suave"),
        "Glass" => ("Стекло", "Cristal"),
        "Clear" => ("Сквозной", "Transparente"),
        "Separate transparency when inactive" => {
            ("Другой фон без фокуса", "Otra transparencia sin foco")
        }
        "Inactive" => ("Без фокуса", "Sin foco"),
        "Blur transparent background" => {
            ("Размытие прозрачного фона", "Desenfocar fondo transparente")
        }
        "Blur is unavailable on this system" => (
            "Размытие недоступно в этой системе",
            "Desenfoque no disponible en este sistema",
        ),
        "Window" => ("Окно", "Ventana"),
        "Rounded corners" => ("Скруглённые углы", "Esquinas redondeadas"),
        "Always on top" => ("Поверх других окон", "Siempre visible"),
        "Exit full screen" => (
            "Выйти из полноэкранного режима",
            "Salir de pantalla completa",
        ),
        "Enter full screen" => ("Развернуть на весь экран", "Activar pantalla completa"),
        "Workspace" => ("Рабочая область", "Área de trabajo"),
        "Text padding" => ("Отступ текста", "Margen del texto"),
        "Copy on selection" => ("Копировать при выделении", "Copiar al seleccionar"),
        "Command line" => ("Командная строка", "Línea de comandos"),
        "Local suggestions" => ("Локальные подсказки", "Sugerencias locales"),
        "→  Complete    ·    Esc  Dismiss" => (
            "→  Дополнить    ·    Esc  Скрыть",
            "→  Completar    ·    Esc  Ocultar",
        ),
        "PowerShell and CMD show project info, Git branches and local path suggestions." => (
            "PowerShell и CMD показывают проект, ветку Git и подсказки для локальных путей.",
            "PowerShell y CMD muestran el proyecto, la rama Git y sugerencias de rutas locales.",
        ),
        "Press keys · Esc cancels · Backspace clears" => (
            "Нажмите сочетание · Esc отменяет · Backspace очищает",
            "Pulsa las teclas · Esc cancela · Retroceso borra",
        ),
        "Select an action, then press a shortcut" => (
            "Выберите действие и нажмите новое сочетание",
            "Elige una acción y pulsa un atajo",
        ),
        "Restore default shortcuts" => ("Восстановить стандартные сочетания", "Restablecer atajos"),
        "Press keys…" => ("Нажмите…", "Pulsa teclas…"),
        "Replace custom palette from JSON…" => (
            "Заменить палитру «Своя» из JSON…",
            "Reemplazar paleta propia desde JSON…",
        ),
        "Import palette from JSON…" => (
            "Импортировать палитру из JSON…",
            "Importar paleta desde JSON…",
        ),
        "selection" => ("выделение", "selección"),
        "Terminal and interface" => ("Терминал и интерфейс", "Terminal e interfaz"),
        "ANSI · regular and bright colors" => (
            "ANSI · обычные и яркие цвета",
            "ANSI · colores normales e intensos",
        ),
        "Reset" => ("Сброс", "Restaurar"),
        "Highlight prompt path in PowerShell and CMD" => (
            "Цветной путь в PowerShell и CMD",
            "Resaltar ruta en PowerShell y CMD",
        ),
        "Reset current palette" => ("Сбросить текущую палитру", "Restablecer paleta actual"),
        "Tabs and panes" => ("Вкладки и панели", "Pestañas y paneles"),
        "Close" => ("Закрыть", "Cerrar"),
        "Group name" => ("Имя группы", "Nombre del grupo"),
        "Tab name" => ("Имя вкладки", "Nombre de pestaña"),
        "Done" => ("Готово", "Listo"),
        "Add pane on the right" => ("Добавить панель справа", "Añadir panel a la derecha"),
        "Add pane below" => ("Добавить панель снизу", "Añadir panel debajo"),
        "Group with next tab" => (
            "Собрать со следующей вкладкой",
            "Agrupar con la siguiente pestaña",
        ),
        "Tile all tabs" => ("Все вкладки в сетку", "Todas las pestañas en cuadrícula"),
        "Detach active pane" => ("Вынести активную панель", "Separar panel activo"),
        "Ungroup into tabs" => ("Разобрать группу на вкладки", "Separar en pestañas"),
        "Close active pane" => ("Закрыть активную панель", "Cerrar panel activo"),
        "Drag a tab to a window edge to split, or onto another tab to group them." => (
            "Перетащите вкладку к краю окна для разделения или на другую вкладку для группировки.",
            "Arrastra una pestaña al borde para dividir o sobre otra para agruparlas.",
        ),
        "Close the entire group?" => ("Закрыть всю группу?", "¿Cerrar todo el grupo?"),
        "Cancel" => ("Отмена", "Cancelar"),
        "Close group" => ("Закрыть группу", "Cerrar grupo"),
        "New tab" => ("Новая вкладка", "Nueva pestaña"),
        "Close pane or tab" => ("Закрыть панель или вкладку", "Cerrar panel o pestaña"),
        "Next tab" => ("Следующая вкладка", "Pestaña siguiente"),
        "Previous tab" => ("Предыдущая вкладка", "Pestaña anterior"),
        "Profiles and tabs" => ("Профили и вкладки", "Perfiles y pestañas"),
        "Groups and layouts" => ("Группы и раскладки", "Grupos y diseños"),
        "New pane on the right" => ("Новая панель справа", "Nuevo panel a la derecha"),
        "New pane below" => ("Новая панель снизу", "Nuevo panel debajo"),
        "Move to new tab" => ("В отдельную вкладку", "Mover a otra pestaña"),
        "Next in group" => ("Следующая в группе", "Siguiente del grupo"),
        "Focus left" => ("Фокус влево", "Ir a la izquierda"),
        "Focus right" => ("Фокус вправо", "Ir a la derecha"),
        "Focus up" => ("Фокус вверх", "Ir arriba"),
        "Focus down" => ("Фокус вниз", "Ir abajo"),
        "Search history" => ("Найти в истории", "Buscar en el historial"),
        "Settings" => ("Настройки", "Ajustes"),
        "Command palette" => ("Палитра команд", "Paleta de comandos"),
        "Window and transparency" => ("Окно и прозрачность", "Ventana y transparencia"),
        "Full screen" => ("На весь экран", "Pantalla completa"),
        "Increase transparency" => ("Сделать фон прозрачнее", "Aumentar transparencia"),
        "Decrease transparency" => ("Сделать фон плотнее", "Reducir transparencia"),
        "Copy" => ("Копировать", "Copiar"),
        "Paste" => ("Вставить", "Pegar"),
        "Increase font size" => ("Увеличить шрифт", "Aumentar fuente"),
        "Decrease font size" => ("Уменьшить шрифт", "Reducir fuente"),
        "Reset zoom" => ("Сбросить масштаб", "Restablecer zoom"),
        "Page up" => ("Страница вверх", "Página anterior"),
        "Page down" => ("Страница вниз", "Página siguiente"),
        "Use Ctrl, Alt or an F-key. Avoid system shortcuts" => (
            "Выберите Ctrl, Alt или F-клавишу без системных сочетаний",
            "Usa Ctrl, Alt o una tecla F. Evita atajos del sistema",
        ),
        "Terminal" => ("Терминал", "Terminal"),
        "Mint" => ("Мята", "Menta"),
        "Iris" => ("Ирис", "Iris"),
        "Lagoon" => ("Лагуна", "Laguna"),
        "Amber" => ("Янтарь", "Ámbar"),
        "Custom" => ("Своя", "Propia"),
        "Black" => ("Чёрный", "Negro"),
        "Red" => ("Красный", "Rojo"),
        "Green" => ("Зелёный", "Verde"),
        "Yellow" => ("Жёлтый", "Amarillo"),
        "Blue" => ("Синий", "Azul"),
        "Purple" => ("Пурпурный", "Púrpura"),
        "Cyan" => ("Голубой", "Cian"),
        "White" => ("Белый", "Blanco"),
        "Gray" => ("Серый", "Gris"),
        "Bright red" => ("Ярко-красный", "Rojo intenso"),
        "Bright green" => ("Ярко-зелёный", "Verde intenso"),
        "Bright yellow" => ("Ярко-жёлтый", "Amarillo intenso"),
        "Bright blue" => ("Ярко-синий", "Azul intenso"),
        "Bright purple" => ("Ярко-пурпурный", "Púrpura intenso"),
        "Bright cyan" => ("Ярко-голубой", "Cian intenso"),
        "Bright white" => ("Ярко-белый", "Blanco intenso"),
        "Default text" => ("Основной текст", "Texto principal"),
        "Cursor" => ("Курсор", "Cursor"),
        "Selection" => ("Выделение", "Selección"),
        "Interface accent" => ("Акцент интерфейса", "Acento de interfaz"),
        "Prompt path" => ("Путь в приглашении", "Ruta del indicador"),
        "Cannot read UTF-8 file" => (
            "Не удалось прочитать файл UTF-8",
            "No se pudo leer el archivo UTF-8",
        ),
        "Scheme exceeds 64 KB" => ("Размер схемы превышает 64 КБ", "La paleta supera los 64 KB"),
        "Choose one JSON scheme with string values" => (
            "Нужна одна JSON-схема со строковыми полями",
            "Usa una paleta JSON con valores de texto",
        ),
        "Unknown color scheme field" => (
            "Неизвестное поле цветовой схемы",
            "Campo de paleta desconocido",
        ),
        "Duplicate color in scheme" => {
            ("Повторяющийся цвет в схеме", "Color duplicado en la paleta")
        }
        "Expected #RRGGBB color" => ("Ожидается цвет #RRGGBB", "Se esperaba un color #RRGGBB"),
        "Check the #RRGGBB colors" => (
            "Проверьте значения цветов #RRGGBB",
            "Comprueba los colores #RRGGBB",
        ),
        "Both foreground and background are required" => (
            "Нужны поля foreground и background",
            "Se requieren foreground y background",
        ),
        "Open tabs" => ("Открытые вкладки", "Pestañas abiertas"),
        "Close   Esc" => ("Закрыть   Esc", "Cerrar   Esc"),
        "Appearance" => ("Оформление", "Apariencia"),
        "Colors" => ("Цвета", "Colores"),
        "Shortcuts" => ("Клавиши", "Atajos"),
        "Color scheme" => ("Цветовая схема", "Esquema de colores"),
        "Graphite" => ("Графит", "Grafito"),
        "Dusk" => ("Сумерки", "Ocaso"),
        "Ocean" => ("Океан", "Océano"),
        "Tab layout" => ("Отображение вкладок", "Diseño de pestañas"),
        "Two levels" => ("Два уровня", "Dos niveles"),
        "Compact" => ("Компактно", "Compacto"),
        "Left" => ("Слева", "Izquierda"),
        "Font" => ("Шрифт", "Fuente"),
        "Custom font" => ("Свой", "Personal"),
        "Choose a TTF or OTF font…" => {
            ("Выбрать шрифт TTF или OTF…", "Elegir una fuente TTF u OTF…")
        }
        "Font size" => ("Размер шрифта", "Tamaño de fuente"),
        "Decrease" => ("Уменьшить", "Reducir"),
        "Increase" => ("Увеличить", "Aumentar"),
        "Bar" => ("Черта", "Barra"),
        "Underline" => ("Подчёркивание", "Subrayado"),
        "Block" => ("Блок", "Bloque"),
        "Line spacing" => ("Межстрочный интервал", "Interlineado"),
        "Smooth transitions" => ("Плавные переходы", "Transiciones suaves"),
        "Default profile" => ("Профиль по умолчанию", "Perfil predeterminado"),
        "Find an action or shortcut" => ("Найти действие или сочетание", "Buscar acción o atajo"),
        "No results" => ("Ничего не найдено", "Sin resultados"),
        "Find previous   Enter" => ("Искать выше   Enter", "Buscar anterior   Enter"),
        "No earlier matches" => ("Совпадений выше нет", "No hay coincidencias anteriores"),
        "Paste multiple lines?" => ("Вставить несколько строк?", "¿Pegar varias líneas?"),
        "The shell may run pasted commands immediately." => (
            "Оболочка может выполнить команды сразу после вставки.",
            "Los comandos podrían ejecutarse al pegarlos.",
        ),
        "Stack" => ("Стопка", "Pila"),
        "Columns" => ("Столбцы", "Columnas"),
        "Rows" => ("Строки", "Filas"),
        "Grid" => ("Сетка", "Cuadrícula"),
        "Detach to a new tab" => ("Вынести в отдельную вкладку", "Separar en otra pestaña"),
        "Close this pane" => ("Закрыть эту панель", "Cerrar este panel"),
        "Close pane" => ("Закрыть панель", "Cerrar panel"),
        "Group tabs" => ("Собрать в группу", "Agrupar pestañas"),
        "Move tab" => ("Переместить вкладку", "Mover pestaña"),
        "Move to end" => ("В конец вкладок", "Mover al final"),
        "New pane" => ("Новая панель", "Nuevo panel"),
        "Right" => ("Справа", "Derecha"),
        "Top" => ("Сверху", "Arriba"),
        "Bottom" => ("Снизу", "Abajo"),
        "Language" => ("Язык", "Idioma"),
        "Interface" => ("Интерфейс", "Interfaz"),
        "Could not save language" => ("Не удалось сохранить язык", "No se pudo guardar el idioma"),
        "Working tree status" => ("Изменения в репозитории", "Estado del repositorio"),
        "Show changes" => ("Показать изменения", "Mostrar cambios"),
        "Compact commit history" => ("Краткая история коммитов", "Historial resumido"),
        "List branches" => ("Список веток", "Listar ramas"),
        "List remotes" => ("Удалённые репозитории", "Repositorios remotos"),
        "Fetch updates" => ("Получить обновления", "Obtener cambios"),
        "Switch branch" => ("Переключить ветку", "Cambiar de rama"),
        "Build project" => ("Собрать проект", "Compilar proyecto"),
        "Check Rust code" => ("Проверить код Rust", "Comprobar código Rust"),
        "Run project" => ("Запустить проект", "Ejecutar proyecto"),
        "Run tests" => ("Запустить тесты", "Ejecutar pruebas"),
        "Lint Rust code" => ("Проверить качество кода", "Analizar código Rust"),
        "Format Rust code" => ("Форматировать код", "Formatear código Rust"),
        "Rust version" => ("Версия Rust", "Versión de Rust"),
        "Development server" => ("Сервер разработки", "Servidor de desarrollo"),
        "Build application" => ("Собрать приложение", "Compilar aplicación"),
        "Node.js version" => ("Версия Node.js", "Versión de Node.js"),
        "Python version" => ("Версия Python", "Versión de Python"),
        "List Python packages" => ("Пакеты Python", "Paquetes de Python"),
        "Run Go tests" => ("Тесты Go", "Pruebas de Go"),
        "Running containers" => ("Активные контейнеры", "Contenedores activos"),
        "Start services" => ("Запустить сервисы", "Iniciar servicios"),
        "Change directory" => ("Сменить каталог", "Cambiar directorio"),
        "List directory" => ("Содержимое каталога", "Listar directorio"),
        "List processes" => ("Список процессов", "Listar procesos"),
        "Find commands" => ("Найти команду", "Buscar comandos"),
        "Show help" => ("Справка", "Mostrar ayuda"),
        "Network configuration" => ("Настройки сети", "Configuración de red"),
        "List all files" => ("Все файлы", "Listar todos los archivos"),
        "Working directory" => ("Текущий каталог", "Directorio actual"),
        "Search lines" => ("Найти строки", "Buscar líneas"),
        "Local Git branch" => ("Локальная ветка Git", "Rama Git local"),
        "Project command" => ("Команда проекта", "Comando del proyecto"),
        "Directory" => ("Каталог", "Directorio"),
        "File" => ("Файл", "Archivo"),
        _ => return key,
    };
    if locale == 2 {
        es
    } else {
        ru
    }
}
#[test]
fn three_languages() {
    for (lang, expected) in ["Настройки", "Settings", "Ajustes"].iter().enumerate() {
        assert_eq!(translate(lang, "Settings"), *expected);
    }
    assert_eq!(translate(2, "Run tests"), "Ejecutar pruebas");
}
