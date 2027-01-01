# MMO 7

[English](README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · **Español** · [简体中文](README.zh.md) · [日本語](README.ja.md)

> ⚠️ **Solo para ratones que ya no funcionan.** Esto es para quienes tienen un MMO7 que dejó de funcionar (sobre todo en Windows 11). **Si el software y el controlador originales de Mad Catz te siguen funcionando, no lo instales.** Sustituye el controlador del ratón; lo usas **bajo tu propia responsabilidad** y sin garantía.

Gestor de teclas, instalación del controlador y addon de WoW para el ratón **Mad Catz M.M.O.7**. No hace falta el antiguo software ni el controlador de Mad Catz, y funciona en Windows 11 con la integridad de memoria activada.

![Ventana principal: todos los botones del ratón sobre el dibujo](docs/main.png)

![Ajustes: perfiles y perfil automático](docs/settings.png)

## Funciones

- **Usa el controlador WinUSB propio de Windows.** El programa lo instala para el ratón (una petición de administrador) y puede quitarlo de nuevo, con lo que el ratón vuelve a ser un ratón normal.
- **Todos los botones se pueden asignar**, por separado en cada uno de los 3 modos: atajos de teclado, F13–F24, rueda arriba/abajo y el botón lateral derecho.
- **Macros:** teclas con duración, clics, esperas en segundos y texto. Grábalas desde el teclado o créalas paso a paso; un número fijo de veces, repetir mientras se mantiene o pulsar para iniciar y parar.
- **Puntería precisa (sniper):** mantén pulsado el botón 13 para ralentizar el puntero, con un valor propio en cada perfil.
- **Perfiles:** se cambian desde el icono de la bandeja, desde la ventana de ajustes, con un atajo o con el botón lateral derecho (una pequeña ventana de selección o recorriendo los favoritos).
- **Perfil automático:** el perfil (y, si se quiere, el modo) cambia solo cuando un programa concreto pasa a primer plano.
- **Perfiles listos** para juegos y programas populares, como World of Warcraft, Final Fantasy XIV, Guild Wars 2, Diablo IV y Path of Exile 2.
- **Nivel de DPI por perfil.** El nivel actual se lee directamente del ratón.
- **6 idiomas:** inglés, turco, alemán, español, chino simplificado y japonés. El instalador usa los mismos idiomas.

**Límite conocido:** el puntero lo mueve el programa, y Windows bloquea las entradas de programas en la pantalla de bloqueo y en los avisos de permiso de administrador. Usa ahí el teclado (u otro ratón).

## Descarga

Descarga `MMO7-Setup.exe` desde la página [Releases](https://github.com/fevka/mmo7/releases), conecta el ratón y ejecútalo. El addon de WoW va adjunto a la misma versión como zip.

## Carpetas

| Carpeta | Contenido |
|---|---|
| `mmo7-rs/` | El programa principal (`mmo7.exe`): lee el ratón mediante WinUSB, convierte los botones en atajos de teclado, ventana de ajustes e icono de la bandeja. |
| `mmo7-setup/` | El instalador (`MMO7-Setup.exe`): instala en Program Files, opciones de acceso directo en el escritorio e inicio con Windows, desinstalación. |
| `addon/Cyborg-MMO7-Reborn/` | Addon de WoW: asigna hechizos, macros y objetos a los botones del ratón. |

## Compilación

Primero el programa y luego el instalador (el programa va incrustado en el instalador):

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

Resultado: `mmo7-setup\target\release\MMO7-Setup.exe`

Pruebas:

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST` permite que el ejecutable de pruebas funcione sin pedir permisos de administrador.

## Addon

Copia la carpeta `addon/Cyborg-MMO7-Reborn` en `World of Warcraft\_forever_\Interface\AddOns\`.

## Licencia

El programa y el instalador tienen licencia [GNU GPL v3](LICENSE) o posterior; el addon, [GNU GPL v2](addon/Cyborg-MMO7-Reborn/LICENSE) o posterior.
