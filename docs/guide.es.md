# Velox Terminal

[English](guide.en.md) · [Русский](guide.ru.md) · [Descargas](https://github.com/GRSdzn/velox-terminal/releases/latest)

## Instalación

Descarga el instalador para Windows x64. Elige el idioma, indica una carpeta donde puedas escribir y marca **Abrir con Velox** si quieres iniciar el terminal desde el Explorador de archivos. Haz clic derecho en una carpeta, una unidad o el fondo de una carpeta. En Windows 11 puede ser necesario elegir **Mostrar más opciones**.

También puedes descomprimir el ZIP portátil y ejecutar `velox.exe`. No necesitas instalar Rust. Los ajustes se guardan en `velox.ini` y `velox.lang` junto al ejecutable.

![Ajustes de ventana](ventana.png)

## Actualizaciones

En **Ajustes → Actualizaciones**, pulsa **Buscar actualizaciones**. Velox solo consulta GitHub al pulsar el botón. Si hay una versión estable más reciente, verás un punto junto a la sección y podrás consultar las novedades. El navegador descargará el instalador o el ZIP portátil.

Guarda tu trabajo y cierra Velox. Instala la actualización en la carpeta existente. Si usas la edición portátil, reemplaza `velox.exe` y conserva los archivos de configuración, idioma y espacios de trabajo.

## Pestañas y paneles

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

Arrastra archivos a un panel para insertar sus rutas. Usa Ctrl y clic para abrir un enlace web, o Ctrl y clic derecho para copiarlo. En aplicaciones de consola que usan el ratón, mantén pulsada Mayús para seleccionar texto. En la búsqueda puedes distinguir mayúsculas y usar expresiones regulares. Enter y Mayús+Enter recorren los resultados en ambas direcciones.

## Sugerencias y apariencia

En **General** puedes importar o exportar los ajustes, los colores y los atajos en un archivo JSON. Velox pide confirmación antes de reemplazarlos. El idioma, la ruta de la fuente, la activación del atajo global y la restauración de sesiones se configuran localmente. El menú de [apariencia rápida](quick.png) permite ajustar el tamaño y la transparencia con el terminal a la vista.

Activa las sugerencias con **Ctrl+Alt+H**. Escribe `git st` y pulsa **→** para completar `git status`. Pulsa **Enter** para ejecutarlo o **Esc** para ocultar la sugerencia. Con el indicador estándar de PowerShell y CMD, Velox detecta el proyecto, la rama Git y las rutas locales. Git Bash y WSL utilizan el diccionario de comandos.

Cambia el idioma en **Ajustes → General**. En **Terminal** puedes elegir el idioma de las sugerencias. En la versión 0.4.0, pulsa **Ctrl+→** para aceptar una palabra o **Ctrl+Espacio** para [filtrar las sugerencias](completions.png). Elige una con las flechas y pulsa **Tab** o **Intro** para insertarla sin ejecutarla. Fuera del menú, **Tab** conserva su función habitual.

Prueba `cargo test --rel`, `git status --sh` o `git add README.md sr`. En PowerShell y CMD, `npm run `, `pnpm run `, `yarn run ` y `bun run ` muestran los nombres de los scripts del archivo local `package.json` sin ejecutarlos.

En **Ventana** se ajusta la transparencia. En **Colores → Área del terminal** puedes importar [Aurora](../themes/aurora.json). En **Atajos** puedes reasignar teclas.

El desenfoque depende de la configuración de Windows.

## Colores del terminal y de Velox

Al compilar desde el código fuente, Velox se inicia por primera vez con [Mono](mono.png). Las rutas y las órdenes se distinguen por tonos de gris. Los avisos y errores conservan colores suaves. Para cambiar un perfil existente, elige **Área del terminal → Mono** y pulsa **Mono también en interfaz**. Se conservan los cambios de las demás paletas.

En **Ajustes → Colores**, elige **Área del terminal** para las órdenes y su salida o **Interfaz de Velox** para las pestañas, los menús y los controles. Haz clic en una orden, el cursor o el fondo de la vista previa. El editor indica qué elemento has seleccionado y dónde se usa su color. Elige una muestra, pega un valor hexadecimal como `#201A31` o ajusta los valores RGB. **Restaurar** solo afecta a la muestra seleccionada.

**Enlaces y resaltado** cambia el color de los enlaces, las coincidencias de búsqueda y la línea actual. **Acento de interfaz** resalta los controles y los elementos seleccionados. Cada tema de Velox conserva sus colores al cambiar, importar o restablecer la paleta del terminal.

<img src="colors-es.png" width="520" alt="Interfaz clara de Velox con una paleta oscura para el terminal">
