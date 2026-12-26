# Velox Terminal

[English](../README.md) · [Русский](guide.ru.md) · [Descargas](https://github.com/GRSdzn/velox-terminal/releases/latest)

## Instalación

Descarga el instalador para Windows x64. Elige el idioma, indica una carpeta donde puedas escribir y marca **Abrir con Velox** si quieres iniciar el terminal desde el Explorador de archivos. Haz clic derecho en una carpeta, una unidad o el fondo de una carpeta. En Windows 11 puede ser necesario elegir **Mostrar más opciones**.

También puedes descomprimir el ZIP portátil y ejecutar `velox.exe`. No necesitas instalar Rust. Los ajustes se guardan en `velox.ini` y `velox.lang` junto al ejecutable.

![Ajustes de ventana](ventana.png)

## Pestañas y paneles

Arrastra una pestaña al borde de la ventana para dividirla o suéltala sobre otra pestaña para crear un grupo. Pulsa **Ctrl+Mayús+G** para elegir columnas, filas, pila o cuadrícula. La cruz del panel cierra una sesión. La cruz del grupo pide confirmación antes de cerrar todas sus sesiones.

| Acción | Atajo |
| --- | --- |
| Paleta de comandos | Ctrl+Mayús+K |
| Nueva pestaña | Ctrl+Mayús+T |
| Perfiles | Ctrl+Mayús+P |
| Panel a la derecha | Ctrl+Mayús+D |
| Panel debajo | Alt+Mayús+D |
| Separar panel | Ctrl+Mayús+U |
| Cambiar de panel | Alt+Flechas |
| Buscar en el historial | Ctrl+Mayús+F |
| Ajustes | Ctrl+, |

## Sugerencias y apariencia

Activa las sugerencias con **Ctrl+Alt+H**. Escribe `git st` y pulsa **→** para completar `git status`. Pulsa **Enter** para ejecutarlo o **Esc** para ocultar la sugerencia. Con el indicador estándar de PowerShell y CMD, Velox detecta el proyecto, la rama Git y las rutas locales. Git Bash y WSL utilizan el diccionario de comandos.

Cambia el idioma en **Ajustes → Apariencia**. En **Ventana** puedes elegir el idioma de las sugerencias y ajustar la transparencia. En **Colores** puedes importar [Aurora](../themes/aurora.json). En **Atajos** puedes reasignar teclas.

Los grupos no se restauran al cerrar la aplicación. El desenfoque depende de la configuración de Windows.
