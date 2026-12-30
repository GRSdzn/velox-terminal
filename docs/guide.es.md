# Velox Terminal

[English](guide.en.md) · [Русский](guide.ru.md) · [Descargas](https://github.com/GRSdzn/velox-terminal/releases/latest)

## Instalación

Descarga el instalador para Windows x64. Elige el idioma, indica una carpeta donde puedas escribir y marca **Abrir con Velox** si quieres iniciar el terminal desde el Explorador de archivos. Haz clic derecho en una carpeta, una unidad o el fondo de una carpeta. En Windows 11 puede ser necesario elegir **Mostrar más opciones**.

También puedes descomprimir el ZIP portátil y ejecutar `velox.exe`. No necesitas instalar Rust. Los ajustes se guardan en `velox.ini` y `velox.lang` junto al ejecutable.

![Ajustes de ventana](ventana.png)

## Archivos y Git

Desde la versión 0.5.0 Velox Terminal incluye el explorador y el editor de archivos. Marca **Grafo y ramas de Git** en el instalador para integrar Git. **Velox Max** selecciona todos los componentes opcionales, incluido el acceso desde el Explorador de archivos. Activa o desactiva Git en **Ajustes → General → Funciones opcionales**, también en la versión portátil. La selección se guarda en `velox.tools` junto al ejecutable.

- **Ctrl+Alt+E** abre el árbol de archivos. Usa las flechas o **h j k l** para moverte y desplegar carpetas, **Enter** para abrir, **Retroceso** para subir y **~/** para volver a la carpeta del terminal. **Ctrl+C** copia la ruta y **Ctrl+N** crea un archivo en la carpeta seleccionada.
- **/** filtra los nombres visibles. **Ctrl+P** busca rutas en subcarpetas. Puedes omitir letras manteniendo el orden. La búsqueda se limita a 5000 archivos y omite carpetas como `.git`, `target` y `node_modules`.
- **Ctrl+B** alterna el foco entre el árbol y el editor. **F11** amplía el panel. Si hay espacio, se ven ambos a la vez. **Ctrl+Tab** y **Ctrl+Shift+Tab** cambian de archivo. **Ctrl+W** cierra el archivo actual. **Esc** cierra la búsqueda o devuelve el foco al terminal.
- En el editor, **Ctrl+←/→** mueve el cursor por palabras. Añade **Shift** para seleccionar. **Ctrl+Retroceso** y **Ctrl+Supr** borran palabras a la izquierda y a la derecha. **Tab** y **Shift+Tab** cambian la sangría del bloque. **Ctrl+F** busca texto, **F3** y **Shift+F3** recorren coincidencias y **Ctrl+G** va a una línea.
- **Ctrl+S** guarda el archivo actual. Puedes abrir hasta 24 archivos UTF-8 locales de hasta 512 KiB cada uno. Se conservan el BOM y los finales LF o CRLF. No se admiten finales mixtos. Si el archivo cambió en disco, copia tus cambios antes de volver a abrirlo.
- **Ctrl+V** da prioridad al texto. Al pegar una imagen en la consola aparece una tarjeta con una miniatura. Puedes añadir hasta ocho imágenes. **Tab** o **Enter** inserta las rutas sin ejecutar comandos, **Retroceso** quita la última imagen y **Esc** cancela. Pulsa una tarjeta para copiar la ruta. Los PNG insertados o copiados se guardan en `pastes` junto a `velox.exe`. Al cancelar se eliminan las copias temporales sin usar.
- En versiones compatibles de Codex CLI para Windows en PowerShell o CMD, la imagen se adjunta como `[Image #1]`. Pasa el ratón por la etiqueta para ver la imagen, el tamaño y la ruta. Pulsa para copiar la ruta. La vista previa requiere una coincidencia inequívoca con una imagen pegada en Velox en la sesión actual.
- En los chats compatibles de Codex, cada paso de la rueda desplaza tres líneas. Mantén **Shift** para desplazar el historial del terminal. El resaltado de comandos usa la paleta ANSI actual para las solicitudes, el tiempo transcurrido y las acciones de Codex.
- En las líneas de entrada habituales de CMD, Windows PowerShell y Codex, **Ctrl+←/→** mueve el cursor por palabras y **Ctrl+Shift+←/→** selecciona dentro de una línea. Usa **Ctrl+C** para copiar, borra la selección o escribe para reemplazarla.
- En el editor, los PNG se guardan en `assets` junto al documento. Se inserta un enlace de imagen en Markdown o una ruta relativa en otros formatos. Al deshacer, el PNG se conserva en disco.
- **Ctrl+Alt+G** abre Git. Requiere Git para Windows en PATH. Pulsa uno de los últimos 250 commits para ver sus cambios o haz clic derecho para copiar el hash. En **Ramas** elige una rama local o escribe un nombre y pulsa **+**. Confirma el cambio de rama. Pulsa una rama remota para copiar su nombre.
- **Cambios** muestra el estado de los archivos y las diferencias del árbol de trabajo y del índice por separado. Pulsa un archivo de texto modificado para abrirlo en el editor. Los archivos sin seguimiento solo se muestran en la lista. Actualiza el panel después de ejecutar comandos y pulsa **Abrir repositorio** al cambiar de carpeta.

Arrastra el borde izquierdo para ajustar el ancho. Repite el atajo para ocultar el panel. PowerShell y CMD con el indicador estándar siguen la carpeta local. Otros intérpretes usan la última carpeta conocida de Windows. Abre repositorios de confianza porque Git puede ejecutar filtros y hooks configurados.

## Problemas de compilación, historial local y enlaces de teclado

- **Ctrl+Alt+B** o el contador inferior abre los diagnósticos del último comando reconocido del panel activo. Haz clic en un mensaje o pulsa **F8** o **Shift+F8** para editar el archivo. Guarda, pulsa **Esc** y repite el comando en la consola. Velox compara los resultados completos consecutivos del mismo comando en la misma carpeta por ubicación y mensaje. Admite formatos comunes de Rust, GCC/Clang, TypeScript y MSVC, hasta 200 ubicaciones en las últimas 1500 filas. Los diagnósticos permanecen en memoria.
- **Ctrl+Shift+O** marca las URL, rutas locales y hashes visibles. Escribe las letras para abrir, mantén **Ctrl** para copiar o **Shift** para insertar sin Enter. **Esc** cancela. Los hashes se copian si el repositorio Git actual aún no está cargado.
- **Ctrl+Alt+L** abre el historial de la carpeta actual. Guarda los archivos, escribe un nombre y pulsa **Crear**. Pulsa el nombre para comparar con el disco. Selecciona un archivo modificado o eliminado, revisa la primera diferencia y pulsa **Restaurar en el editor**. Solo **Ctrl+S** escribe en disco. La carpeta principal debe existir. Los archivos nuevos permanecen intactos.

Cada punto manual incluye hasta 3000 archivos de texto UTF-8 guardados de hasta 512 KiB cada uno y 24 MiB en total. Se omiten entradas ocultas, enlaces, carpetas de compilación comunes y algunos archivos sensibles como `.env`. Los datos se comprimen **sin cifrado**. No se aplican reglas de Git. Evita carpetas con datos privados.

**Historial → Almacenamiento** muestra el uso de todos los proyectos. Por defecto se usa `%LOCALAPPDATA%\Velox-History-v1`, 256 MiB y hasta 500 puntos. Elige una carpeta local existente y un límite de 16–4096 MiB. Al cambiar de carpeta, los puntos anteriores permanecen en su sitio. Vuelve a la ruta anterior para abrirlos o eliminarlos. Al alcanzar el límite se detiene la creación. Confirma la eliminación individual con **×** o borra el historial de todos los proyectos de la ubicación actual.

## Actualizaciones

En **Ajustes → Actualizaciones**, pulsa **Buscar actualizaciones**. Velox solo consulta GitHub al pulsar el botón. Si hay una versión estable más reciente, verás un punto junto a la sección y podrás consultar las novedades.

A partir de la versión 0.5.0, guarda tu trabajo y pulsa **Actualizar y reiniciar**. Los comandos en ejecución se detendrán. Velox compara el SHA-256 del archivo con el de GitHub, reemplaza solo `velox.exe` y vuelve a abrir tus pestañas y carpetas en sesiones nuevas antes de cerrar la ventana original. Para cancelar la descarga, pulsa **Cancelar descarga** o sal de la sección.

En la versión 0.4.0 y anteriores, o si falta el SHA-256, descarga el instalador o el ZIP en el navegador. Guarda tu trabajo y cierra Velox. Instala la actualización en la carpeta existente o, si usas la edición portátil, reemplaza solo `velox.exe`.

## Pestañas y paneles

Pulsa **Ctrl+Mayús+N** para abrir otra ventana. Arrastra una pestaña o un grupo a la barra de la otra ventana y suéltalo en la línea de inserción. Si lo sueltas sobre el terminal, se añade al final. También puedes hacer clic derecho en una pestaña y elegir **Mover a una ventana nueva**. Se conservan el historial y los comandos en ejecución. Al mover la última pestaña, la ventana vacía se cierra.

Abre ambas ventanas desde la misma copia de Velox con los mismos permisos de Windows. Cierra las ventanas adicionales antes de actualizar.

En **Ajustes → General**, elige **Acordeón** para desplegar el grupo activo en la barra de pestañas. Pulsa el número del grupo para mantenerlo abierto. En **Vertical**, elige el lado de la barra y arrastra el borde interior para ajustar el ancho. Haz doble clic en el borde para restablecerlo.

- Usa **Ctrl + clic** para seleccionar pestañas sueltas o **Mayús + clic** para un intervalo. Arrastra la selección o haz clic derecho para agrupar, colocar en mosaico, fijar o cerrar las pestañas. Esc cancela la selección. Pulsa **Ctrl+Mayús+G** para dar nombre y color al grupo.
- **Ctrl+Tab** recorre también las sesiones de los grupos. **Mayús + rueda** desplaza la barra horizontal sin cambiar de sesión. En General puedes activar el orden de uso reciente, abrir junto a la pestaña activa, volver a la anterior al cerrar, retrasar la agrupación y mostrar una vista previa del terminal. La vista previa está desactivada de forma predeterminada.
- Mantén pulsada la tecla **Ctrl** al arrastrar una pestaña hasta la línea de inserción para crear una copia en ese lugar. **Ctrl+Alt+D** crea la copia junto a la original.
- El menú contextual permite cerrar pestañas a la izquierda, a la derecha o todas las demás. El cierre múltiple pide confirmación y conserva las pestañas fijadas. **Cerradas recientemente** guarda hasta diez entradas por ventana. Al duplicar o restaurar, Velox abre nuevas sesiones con los perfiles y carpetas guardados, sin reproducir comandos.

Arrastra una pestaña al borde de la ventana para dividirla o suéltala sobre otra pestaña para crear un grupo. Pulsa **Ctrl+Mayús+G** para elegir columnas, filas, pila o cuadrícula. La cruz del panel cierra una sesión. La cruz del grupo pide confirmación antes de cerrar todas sus sesiones.

![Cómo separar un panel y volver a colocar su pestaña a la derecha](split-panes.gif)

| Acción | Atajo |
| --- | --- |
| Paleta de comandos | Ctrl+Mayús+K |
| Nueva pestaña | Ctrl+Mayús+T |
| Nueva pestaña en el grupo | Ctrl+Alt+N |
| Duplicar pestaña o grupo | Ctrl+Alt+D |
| Mover a la izquierda o derecha | Ctrl+Mayús+Re Pág o Ctrl+Mayús+Av Pág |
| Ir a una pestaña | Ctrl+1…9 |
| Buscar una pestaña por nombre, número o carpeta | Ctrl+Mayús+A |
| Espacios de trabajo | Ctrl+Mayús+S |
| Reabrir pestaña o panel en una nueva sesión | Ctrl+Mayús+R |
| Ampliar el panel o volver a la distribución | Ctrl+Mayús+Enter |
| Lista de sugerencias | Ctrl+Espacio |
| Perfiles | Ctrl+Mayús+P |
| Panel a la derecha | Ctrl+Mayús+D |
| Panel debajo | Alt+Mayús+D |
| Separar panel | Ctrl+Mayús+U |
| Cambiar de panel | Alt+Flechas |
| Buscar en el historial | Ctrl+Mayús+F |
| Ajustes | Ctrl+, |
| Apariencia rápida | Ctrl+Mayús+, |
| Fijar o soltar pestaña | Ctrl+Alt+P |
| Modo de enfoque | Ctrl+Mayús+F11 |
| Terminal desplegable | Ctrl+Alt+Espacio |
| Copiar la salida de la última orden | Ctrl+Alt+C |

Pulsa el contador de pestañas o **Ctrl+Mayús+A** para buscar por nombre, número o carpeta. Elige un resultado con las flechas y pulsa **Enter**. También puedes usar la rueda del ratón sobre las pestañas. El menú **…** incluye la búsqueda, la división de paneles y el modo de enfoque. Cuando hay tres o más pestañas de terminal, Velox usa nombres de carpeta para distinguir perfiles iguales en directorios distintos. Los nombres personalizados se conservan.

La pestaña de ajustes se abre al final. Puedes arrastrarla a otra posición, incluso en la barra lateral. **Ctrl+1…9** sigue el orden de la lista de **Ctrl+Mayús+A**. Al cerrar la pestaña se restablece su posición.

Pulsa **Ctrl+Tab** para pasar de los ajustes al terminal sin perder la búsqueda. Usa **Esc** para cerrar los ajustes o salir del modo de enfoque. En la vista compacta, pulsa el contador de un grupo para elegir un panel. La barra lateral permite contraer grupos. Haz clic derecho en el título para ver las acciones de la pestaña.

En **Ventana** puedes activar el atajo global para mostrar Velox sobre otras aplicaciones mientras se está ejecutando. Pulsa de nuevo el atajo en Velox para restaurar el tamaño y la posición anteriores.

Pulsa la duración en la barra inferior para copiar la última salida. Velox reconoce los indicadores habituales de PowerShell, CMD y Bash con la terminación `$ `. Solo se muestra el código de salida si el intérprete lo comunica por OSC 133 o 633. Las entradas largas, los indicadores personalizados, el cambio de tamaño o la pérdida de líneas antiguas pueden impedir la copia. Los avisos opcionales para tareas de al menos diez segundos permiten volver al panel correspondiente.

## Espacios de trabajo y búsqueda

Pulsa **Ctrl+Mayús+S** para guardar hasta 32 paneles con sus perfiles, carpetas locales, nombres, distribución y foco. Al abrir un espacio se añaden pestañas con procesos nuevos. Las órdenes y el historial de salida no se guardan. Puedes restaurar la última distribución al iniciar Velox. Al abrir una carpeta desde el Explorador se respeta esa carpeta y se conserva la sesión guardada.

Los archivos `velox.workspaces.json` y `velox.session.json` se guardan junto al ejecutable y pueden contener rutas privadas. El seguimiento de carpetas funciona con el indicador estándar de PowerShell y CMD. En otras consolas se usa la última carpeta de Windows reconocida.

Arrastra archivos a un panel para insertar sus rutas. Mantén **Ctrl** sobre una ruta, dirección web o etiqueta con destino entre paréntesis para subrayarla. **Ctrl + clic** abre los archivos de texto en Velox, las carpetas en el Explorador y las páginas web en el navegador predeterminado. Usa `D:/proyecto/main.rs:42:7` o `file:///D:/proyecto/README.md#L42` para ir a una línea. Encierra las rutas con espacios entre comillas o paréntesis. **Ctrl + clic derecho** copia el destino. **Ctrl+Mayús + clic** muestra el archivo en el Explorador. En aplicaciones de consola que usan el ratón, mantén pulsada Mayús para seleccionar texto. En la búsqueda puedes distinguir mayúsculas y usar expresiones regulares. Enter y Mayús+Enter recorren los resultados en ambas direcciones.

## Sugerencias y apariencia

En **General** puedes importar o exportar los ajustes, los colores y los atajos en un archivo JSON. Velox pide confirmación antes de reemplazarlos. El idioma, la ruta de la fuente, la activación del atajo global y la restauración de sesiones se configuran localmente. El menú de [apariencia rápida](quick.png) permite ajustar el tamaño y la transparencia con el terminal a la vista.

Activa las sugerencias con **Ctrl+Alt+H**. Escribe `git st` y pulsa **→** para completar `git status`. Pulsa **Enter** para ejecutarlo o **Esc** para ocultar la sugerencia. Con el indicador estándar de PowerShell y CMD, Velox detecta el proyecto, la rama Git y las rutas locales. Git Bash y WSL utilizan el diccionario de comandos.

Cambia el idioma en **Ajustes → General**. En **Terminal** puedes elegir el idioma de las sugerencias. En la versión 0.4.0, pulsa **Ctrl+→** para aceptar una palabra o **Ctrl+Espacio** para [filtrar las sugerencias](completions.png). Elige una con las flechas y pulsa **Tab** o **Intro** para insertarla sin ejecutarla. Fuera del menú, **Tab** conserva su función habitual.

Prueba `cargo test --rel`, `git status --sh` o `git add README.md sr`. En PowerShell y CMD, `npm run `, `pnpm run `, `yarn run ` y `bun run ` muestran los nombres de los scripts del archivo local `package.json` sin ejecutarlos.

En **Ventana** se ajusta la transparencia. En **Colores → Área del terminal** puedes importar [Aurora](../themes/aurora.json). En **Atajos** puedes reasignar teclas.

El desenfoque depende de la configuración de Windows.

Las esquinas se vuelven rectas al maximizar la ventana, usar la pantalla completa o acoplarla con **Win+←** o **Win+→**. Desde Windows 10 versión 1903, al desacoplarla se recupera la opción **Ventana → Esquinas redondeadas**.

## Colores del terminal y de Velox

Al compilar desde el código fuente, Velox se inicia por primera vez con [Mono](mono.png). Las rutas y las órdenes se distinguen por tonos de gris. Los avisos y errores conservan colores suaves. Para cambiar un perfil existente, elige **Área del terminal → Mono** y pulsa **Mono también en interfaz**. Se conservan los cambios de las demás paletas.

En **Ajustes → Colores**, elige **Área del terminal** para las órdenes y su salida o **Interfaz de Velox** para las pestañas, los menús y los controles. Haz clic en una orden, el cursor o el fondo de la vista previa. El editor indica qué elemento has seleccionado y dónde se usa su color. Elige una muestra, pega un valor hexadecimal como `#201A31` o ajusta los valores RGB. **Restaurar** solo afecta a la muestra seleccionada.

**Enlaces y resaltado** cambia el color de los enlaces, las coincidencias de búsqueda y la línea actual. **Acento de interfaz** resalta los controles y los elementos seleccionados. Cada tema de Velox conserva sus colores al cambiar, importar o restablecer la paleta del terminal.

<img src="colors-es.png" width="520" alt="Interfaz clara de Velox con una paleta oscura para el terminal">
