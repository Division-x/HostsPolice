<!-- The standing notice of an automatic preview release (ADR-0029, scripts/release/publish.sh):
     the English part, then GitHub's generated list of merged pull requests, then the Spanish part
     from "## Español" on. A version with its own docs/releases/v<version>.md uses that instead. -->
## English

**This is a preview.** Install it only on a machine where you can live with rough edges.

- **No upgrade promise:** the only promise is an upgrade to the next preview.
- **Unsigned:** the package has no Authenticode signature, so Windows SmartScreen may warn you
  before it runs. Check the file against the SHA-256 published with this release before you
  install it.

HostsPolice tells you when a name on your Windows machine was answered from the `hosts` file, not
from DNS, and gives you a safe editor for that file.

### Install
1. Download `HostsPolice-<version>-x64.msi`. Check its SHA-256:
   `Get-FileHash .\HostsPolice-<version>-x64.msi`.
2. Run it and approve the administrator prompt. It installs into `C:\Program Files\hostspd\` and
   adds **HostsPolice** to the Start menu.
3. Start HostsPolice from the Start menu. It does not start at sign-in unless you turn that on in
   its settings.

To uninstall it, use Settings → Apps. The uninstall leaves `hosts` and the `hosts` backups
in `C:\ProgramData\hostspd\` alone. It does not touch each user's settings either.

### Known limitations
- **Validated only on Windows 11 Home 26H2 x64, build 26300.** Other builds may work, but nobody
  has checked them.
- **Do Not Disturb turned on by hand is not detected.** HostsPolice's own popup still appears.
  Windows notifications (an option in the settings) do respect it. The popup keeps quiet during a
  focus session and while an app is full-screen.
- **A repair from Settings → Apps may ask for a restart** when another signed-in user's tray app is
  running (ADR-0027 §6).
- **Detection history and mutes are kept in memory only.** They are gone when the tray app
  closes.
- **A constant stream of `hosts` answers keeps the tray app busy.** At about 120 detections a
  second it uses about 8 % of one CPU core, measured in BEN-01. When the stream stops, it drops
  back to almost nothing.

### Changes

## Español

**Esto es una preview.** Instálala solo en un equipo donde te parezca bien encontrar algún fallo.

- **Sin promesa de actualización:** lo único que se promete es poder actualizar a la siguiente
  preview.
- **Sin firmar:** el paquete no lleva firma Authenticode, así que Windows SmartScreen puede avisarte
  antes de ejecutarlo. Antes de instalarlo, comprueba el archivo con el SHA-256 publicado en esta
  release.

HostsPolice te avisa cuando un nombre se ha resuelto en tu Windows desde el archivo `hosts` y no
desde el DNS. También te da un editor seguro para ese archivo.

### Instalación
1. Descarga `HostsPolice-<version>-x64.msi`. Comprueba su SHA-256:
   `Get-FileHash .\HostsPolice-<version>-x64.msi`.
2. Ejecútalo y aprueba el aviso de administrador. Se instala en `C:\Program Files\hostspd\` y
   añade **HostsPolice** al menú Inicio.
3. Abre HostsPolice desde el menú Inicio. No se inicia al entrar en tu sesión salvo que lo
   actives en sus ajustes.

Para desinstalarlo, usa Configuración → Aplicaciones. La desinstalación no toca `hosts` ni sus
copias de seguridad, que están en `C:\ProgramData\hostspd\`. Tampoco borra los ajustes de cada
usuario.

### Limitaciones conocidas
- **Solo está validado en Windows 11 Home 26H2 x64, compilación 26300.** Puede que funcione en
  otras compilaciones, pero nadie lo ha comprobado.
- **No detecta el No molestar activado a mano.** La ventana propia de HostsPolice sigue
  apareciendo. Las notificaciones de Windows, que son una opción de los ajustes, sí lo respetan. La
  ventana no sale durante una sesión de concentración ni mientras una aplicación está a pantalla
  completa.
- **Una reparación desde Configuración → Aplicaciones puede pedir reiniciar** si está abierta la
  app de bandeja de otro usuario con sesión iniciada (ADR-0027 §6).
- **El historial de detecciones y los silencios solo se guardan en memoria.** Se pierden al cerrar
  la app de bandeja.
- **Un flujo constante de respuestas de `hosts` mantiene ocupada la app de bandeja.** Con unas 120
  detecciones por segundo usa alrededor del 8 % de un núcleo, según lo medido en BEN-01. Cuando el
  flujo para, vuelve a casi nada.
