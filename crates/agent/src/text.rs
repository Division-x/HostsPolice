//! Every visible string, in English and Spanish (P-06). The `.slint` markup takes them through
//! its `Strings` struct; the tests check that both tables are complete, that `Strings` has
//! exactly these fields, and that the markup holds no other visible string literal.
use hostspd_core::editor::{Issue, Outcome};
use hostspd_core::hosts_doc::NameFault;

macro_rules! text {
    ($($f:ident),* $(,)?) => {
        /// One language's strings. `{n}` and `{time}` are filled in by [`fill`].
        #[derive(Debug)]
        pub struct Text { $(pub $f: &'static str,)* }

        impl Text {
            /// `(field, string)` for every field, in declaration order.
            #[cfg(test)]
            pub fn fields(&self) -> Vec<(&'static str, &'static str)> {
                vec![$((stringify!($f), self.$f)),*]
            }

            /// The markup's `Strings` struct.
            #[cfg(windows)]
            pub fn to_slint(&self) -> crate::app::Strings {
                crate::app::Strings { $($f: self.$f.into(),)* }
            }
        }
    };
}

text!(
    app_name,
    badge_confirmed,
    badge_inferred,
    explain_confirmed,
    explain_inferred,
    process_unknown,
    mute_5,
    mute_15,
    mute_30,
    mute_60,
    mute,
    mute_session,
    mute_duration,
    dismiss,
    notice_down_badge,
    notice_down_body,
    notice_lost_badge,
    notice_lost_body,
    ok,
    history_title,
    filter,
    col_time,
    col_name,
    col_address,
    col_process,
    col_source,
    confirmed,
    inferred,
    history_note,
    history_empty,
    clear,
    menu_mute_all,
    on,
    off,
    menu_settings,
    settings_title,
    set_language_group,
    set_language,
    set_language_sub,
    lang_auto,
    lang_en,
    lang_es,
    set_alerts_group,
    set_popup,
    set_popup_sub,
    set_native,
    set_native_sub,
    set_dnd_note,
    set_sound_group,
    set_sound,
    set_start_group,
    set_start,
    set_start_sub,
    set_update_group,
    set_update,
    set_update_sub,
    menu_update,
    upd_now,
    upd_downloading,
    upd_approving,
    upd_installing,
    upd_fail_download,
    upd_fail_signature,
    upd_fail_start,
    upd_fail_unfinished,
    set_footer,
    close,
    set_unreadable_title,
    set_unreadable_body,
    set_save_failed,
    menu_quit,
    menu_title,
    status_monitoring,
    status_detections,
    status_detection_one,
    status_muted,
    status_muted_detail,
    status_unavailable,
    status_reconnecting,
    status_connecting,
    status_missing,
    status_missing_detail,
    more_addresses,
    ed_menu,
    ed_title,
    ed_add,
    ed_backups,
    ed_col_enabled,
    ed_col_names,
    ed_col_comment,
    ed_more,
    ed_edit,
    ed_duplicate,
    ed_delete,
    ed_kept,
    ed_ignored,
    ed_matches,
    ed_unsaved,
    ed_unsaved_one,
    ed_no_changes,
    ed_to_fix,
    ed_save_note,
    ed_discard,
    ed_save,
    ed_wait_title,
    ed_wait_body,
    ed_wait_hint,
    ed_close_title,
    ed_close_body,
    ed_dont_save,
    cancel,
    ed_conflict_title,
    ed_conflict_body,
    ed_conflict_head,
    ed_conflict_more,
    ed_conflict_mine,
    ed_keep_editing,
    ed_reload,
    ed_save_anyway,
    ed_read_failed,
    ed_too_large,
    r_saved,
    r_restored,
    r_saved_body,
    r_flush,
    r_flush_body,
    r_changed,
    r_changed_body,
    r_security,
    r_security_body,
    r_verify,
    r_verify_body,
    r_verify_action,
    r_cancelled,
    r_cancelled_body,
    r_retry,
    r_readonly,
    r_readonly_body,
    r_unsafe,
    r_unsafe_body,
    r_backup,
    r_backup_body,
    r_write,
    r_write_body,
    r_not_started,
    r_not_started_body,
    r_unknown,
    r_unknown_body,
    r_defender,
    r_defender_body,
    v_address,
    v_no_address,
    v_no_names,
    v_bad_name,
    v_empty_label,
    v_name_long,
    v_label_long,
    v_hyphen,
    v_char,
    v_too_many,
    v_comment,
    v_long,
    v_duplicate,
    bk_window,
    bk_title,
    bk_col_made,
    bk_col_size,
    bk_same,
    bk_restore,
    bk_note,
    bk_empty,
    bk_expired,
    bk_confirm_title,
    bk_confirm_body,
    bk_confirm_unsaved,
    bk_restore_btn,
    bk_today,
    bk_yesterday,
    bk_months,
    bk_bytes,
    bk_kb,
);

pub static EN: Text = Text {
    app_name: "HostsPolice",
    badge_confirmed: "Confirmed — answered from the hosts file",
    badge_inferred: "Inferred — probably from the hosts file",
    explain_confirmed: "Windows' own events show the answer came from hosts.",
    explain_inferred: "The address matches a hosts entry, but Windows did not confirm the source.",
    process_unknown: "Process unknown",
    mute_5: "Mute for 5 minutes",
    mute_15: "Mute for 15 minutes",
    mute_30: "Mute for 30 minutes",
    mute_60: "Mute for 60 minutes",
    mute: "Mute",
    mute_session: "Mute for this session",
    mute_duration: "Mute duration",
    dismiss: "Dismiss",
    notice_down_badge: "Not monitoring — the detector service is unavailable",
    notice_down_body: "Detections are not being shown. HostsPolice keeps trying to reconnect; this notice clears when the service is back.",
    notice_lost_badge: "Some detections may be missing",
    notice_lost_body: "Windows dropped events at {time}. A resolution from the hosts file may not have been shown.",
    ok: "OK",
    history_title: "Recent detections",
    filter: "Filter by name",
    col_time: "Time",
    col_name: "Name",
    col_address: "Address",
    col_process: "Process",
    col_source: "Source",
    confirmed: "Confirmed",
    inferred: "Inferred",
    history_note: "Kept in memory only · last 100 · cleared at sign-out",
    history_empty: "No detections yet",
    clear: "Clear",
    menu_mute_all: "Mute all",
    on: "On",
    off: "Off",
    menu_settings: "Settings…",
    settings_title: "Settings",
    set_language_group: "Language",
    set_language: "Show HostsPolice in",
    set_language_sub: "Applies at once to every HostsPolice window",
    lang_auto: "Same as Windows",
    lang_en: "English",
    lang_es: "Español",
    set_alerts_group: "Alerts",
    set_popup: "HostsPolice popup",
    set_popup_sub: "Stays until you close it. Quiet during a focus session, full screen or a presentation.",
    set_native: "Windows notification",
    set_native_sub: "Shown and stored by Windows. Leaves the screen after a few seconds; you find it in the notification centre.",
    set_dnd_note: "The HostsPolice popup cannot see Do Not Disturb turned on by hand, so it still appears. Windows notifications respect Do Not Disturb.",
    set_sound_group: "Sound",
    set_sound: "Play a sound with each alert",
    set_start_group: "Start",
    set_start: "Start HostsPolice when I sign in",
    set_start_sub: "For this Windows account only",
    set_update_group: "Updates",
    set_update: "Tell me when a new version is out",
    set_update_sub: "Asks GitHub once a day. Downloads only when you click Update",
    menu_update: "New version available",
    upd_now: "Update",
    upd_downloading: "Downloading…",
    upd_approving: "Waiting for your approval…",
    upd_installing: "Installing…",
    upd_fail_download: "Download failed",
    upd_fail_signature: "Not authentic: not installed",
    upd_fail_start: "Could not install",
    upd_fail_unfinished: "Update did not finish",
    set_footer: "Saved as you change it, in your AppData folder. Preferences only: no names, history or mutes.",
    close: "Close",
    set_unreadable_title: "Your settings could not be read",
    set_unreadable_body: "HostsPolice is using the defaults. The file was kept; it is set aside as settings.unreadable.ini when you change a setting.",
    set_save_failed: "The change could not be saved. It applies until HostsPolice closes.",
    menu_quit: "Quit",
    menu_title: "HostsPolice menu",
    status_monitoring: "Monitoring",
    status_detections: "{n} detections this session",
    status_detection_one: "1 detection this session",
    status_muted: "Muted",
    status_muted_detail: "No popups; history keeps recording",
    status_unavailable: "Service unavailable",
    status_reconnecting: "Reconnecting…",
    status_connecting: "Connecting…",
    status_missing: "Detections may be missing",
    status_missing_detail: "Events lost at {time}",
    more_addresses: "+{n} more",
    ed_menu: "Edit hosts file…",
    ed_title: "Hosts file",
    ed_add: "Add entry",
    ed_backups: "Backups…",
    ed_col_enabled: "Enabled",
    ed_col_names: "Names",
    ed_col_comment: "Comment",
    ed_more: "More actions",
    ed_edit: "Edit",
    ed_duplicate: "Duplicate",
    ed_delete: "Delete",
    ed_kept: "{n} comment, blank or unreadable lines, kept as they are",
    ed_ignored: "Windows ignores {n} of them (line {lines})",
    ed_matches: "{n} of {total} entries match “{text}”",
    ed_unsaved: "{n} unsaved changes",
    ed_unsaved_one: "1 unsaved change",
    ed_no_changes: "No changes",
    ed_to_fix: "{n} to fix before saving",
    ed_save_note: "Saving asks for an administrator's approval. A backup is made first.",
    ed_discard: "Discard changes",
    ed_save: "Save",
    ed_wait_title: "Waiting for approval",
    ed_wait_body: "Windows is asking for an administrator's approval to change hosts. Your changes stay here until it finishes.",
    ed_wait_hint: "If the approval prompt is not on screen, look for the flashing shield on the taskbar.",
    ed_close_title: "Save the changes?",
    ed_close_body: "Unsaved changes in the hosts file: {n}. If you close without saving, they are lost.",
    ed_dont_save: "Don't save",
    cancel: "Cancel",
    ed_conflict_title: "hosts was changed by another program",
    ed_conflict_body: "Since you opened it, the file on disk changed. Nothing was saved. This is what the other program changed:",
    ed_conflict_head: "Changes on disk, not yours",
    ed_conflict_more: "+{n} more lines",
    ed_conflict_mine: "Unsaved changes: {n}. Saving yours replaces the file, and the lines above are lost; a backup of the current file is made first.",
    ed_keep_editing: "Keep editing",
    ed_reload: "Reload, discard mine",
    ed_save_anyway: "Save mine anyway",
    ed_read_failed: "The hosts file could not be read (error {n}). Nothing can be edited.",
    ed_too_large: "This hosts file is over 4 MB: HostsPolice shows it but cannot save it.",
    r_saved: "Saved.",
    r_restored: "Backup restored.",
    r_saved_body: "A backup of the previous file was made and Windows' DNS cache was cleared. The changes are in use now.",
    r_flush: "Saved, but the DNS cache could not be cleared",
    r_flush_body: "(ipconfig exit code {n}). Names already looked up may keep their old address for a few minutes.",
    r_changed: "Saved, then changed again by another program within 5 seconds.",
    r_changed_body: "Security software may have undone it. The editor shows the file as it is now.",
    r_security: "Saved, but its permissions could not be put back exactly",
    r_security_body: "(error {n}). The file works; its owner or access list differs from before.",
    r_verify: "Saved, but the file on disk is not what was sent.",
    r_verify_body: "It may be damaged.",
    r_verify_action: "Restore the backup made just before this save",
    r_cancelled: "Not saved: approval was cancelled.",
    r_cancelled_body: "Your changes are still here.",
    r_retry: "Try again",
    r_readonly: "Not saved: the hosts file is read-only.",
    r_readonly_body: "HostsPolice does not change that. Clear “Read-only” in the file's properties and save again.",
    r_unsafe: "Not saved: hosts or its folder is not where Windows keeps it, or not as Windows sets it up.",
    r_unsafe_body: "HostsPolice writes nothing in that case. Nothing changed.",
    r_backup: "Not saved: the backup could not be written,",
    r_backup_body: "so the file was not touched.",
    r_write: "Not saved: Windows did not let HostsPolice replace the file",
    r_write_body: "(error {n}). Nothing changed.",
    r_not_started: "Not saved: the save could not start",
    r_not_started_body: "(the writer is not installed in a protected folder, or did not answer). Nothing changed.",
    r_unknown: "The save ended without a clear result.",
    r_unknown_body: "The editor re-read the file: check that your changes are there.",
    r_defender: "Microsoft Defender may report entries that block Microsoft sites.",
    r_defender_body: "It reports them; it does not remove them.",
    v_address: "“{text}” is not an IPv4 or IPv6 address.",
    v_no_address: "Type an IPv4 or IPv6 address.",
    v_no_names: "Add at least one name.",
    v_bad_name: "“{text}” is not a valid name: {reason}.",
    v_empty_label: "empty part between two dots",
    v_name_long: "longer than 253 characters",
    v_label_long: "a part is longer than 63 characters",
    v_hyphen: "a part starts or ends with “-”",
    v_char: "“{char}” is not allowed",
    v_too_many: "Windows reads at most 9 names per entry. Split the rest into another entry.",
    v_comment: "The comment cannot hold a line break, or a character this file's encoding cannot store.",
    v_long: "This entry is too long: Windows ignores lines over 992 characters.",
    v_duplicate: "“{text}” already points to {addr} in an earlier entry.",
    bk_window: "Backups",
    bk_title: "Backups of hosts",
    bk_col_made: "Made",
    bk_col_size: "Size",
    bk_same: "Same as now",
    bk_restore: "Restore…",
    bk_note: "The newest 20 are kept, in a folder only administrators can open. Made before every save and restore.",
    bk_empty: "No backups yet",
    bk_expired: "The approval to restore has ended. Open Backups again to restore.",
    bk_confirm_title: "Restore the backup from {time}?",
    bk_confirm_body: "hosts goes back to how it was then ({size}). The current file is backed up first, so you can undo this from this list.",
    bk_confirm_unsaved: "The unsaved changes in the editor ({n}) will be discarded.",
    bk_restore_btn: "Restore",
    bk_today: "Today",
    bk_yesterday: "Yesterday",
    bk_months: "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec",
    bk_bytes: "{n} bytes",
    bk_kb: "{size} KB",
};

pub static ES: Text = Text {
    app_name: "HostsPolice",
    badge_confirmed: "Confirmado — respondido desde el archivo hosts",
    badge_inferred: "Inferido — probablemente del archivo hosts",
    explain_confirmed: "Los propios eventos de Windows muestran que la respuesta vino de hosts.",
    explain_inferred: "La dirección coincide con una entrada de hosts, pero Windows no confirmó el origen.",
    process_unknown: "Proceso desconocido",
    mute_5: "Silenciar 5 minutos",
    mute_15: "Silenciar 15 minutos",
    mute_30: "Silenciar 30 minutos",
    mute_60: "Silenciar 60 minutos",
    mute: "Silenciar",
    mute_session: "Silenciar durante esta sesión",
    mute_duration: "Duración del silencio",
    dismiss: "Cerrar",
    notice_down_badge: "Sin vigilancia — el servicio de detección no está disponible",
    notice_down_body: "No se muestran detecciones. HostsPolice sigue intentando reconectar; este aviso desaparece cuando vuelve el servicio.",
    notice_lost_badge: "Puede que falten detecciones",
    notice_lost_body: "Windows perdió eventos a las {time}. Puede que no se haya mostrado alguna resolución del archivo hosts.",
    ok: "Aceptar",
    history_title: "Detecciones recientes",
    filter: "Filtrar por nombre",
    col_time: "Hora",
    col_name: "Nombre",
    col_address: "Dirección",
    col_process: "Proceso",
    col_source: "Origen",
    confirmed: "Confirmado",
    inferred: "Inferido",
    history_note: "Solo en memoria · últimas 100 · se borra al cerrar sesión",
    history_empty: "Aún no hay detecciones",
    clear: "Borrar",
    menu_mute_all: "Silenciar todo",
    on: "Sí",
    off: "No",
    menu_settings: "Ajustes…",
    settings_title: "Ajustes",
    set_language_group: "Idioma",
    set_language: "Mostrar HostsPolice en",
    set_language_sub: "Se aplica al momento en todas las ventanas de HostsPolice",
    lang_auto: "El de Windows",
    lang_en: "English",
    lang_es: "Español",
    set_alerts_group: "Avisos",
    set_popup: "Ventana de HostsPolice",
    set_popup_sub: "Se queda hasta que la cierras. No aparece durante una sesión de concentración, a pantalla completa ni en una presentación.",
    set_native: "Notificación de Windows",
    set_native_sub: "La muestra y guarda Windows. Sale de la pantalla a los pocos segundos; queda en el centro de notificaciones.",
    set_dnd_note: "La ventana de HostsPolice no detecta el No molestar activado a mano, así que sigue apareciendo. Las notificaciones de Windows sí respetan No molestar.",
    set_sound_group: "Sonido",
    set_sound: "Reproducir un sonido con cada aviso",
    set_start_group: "Inicio",
    set_start: "Iniciar HostsPolice al iniciar sesión",
    set_start_sub: "Solo para esta cuenta de Windows",
    set_update_group: "Actualizaciones",
    set_update: "Avisarme cuando haya una versión nueva",
    set_update_sub: "Consulta GitHub una vez al día. Solo descarga si pulsas Actualizar",
    menu_update: "Nueva versión disponible",
    upd_now: "Actualizar",
    upd_downloading: "Descargando…",
    upd_approving: "Esperando tu aprobación…",
    upd_installing: "Instalando…",
    upd_fail_download: "Falló la descarga",
    upd_fail_signature: "No es auténtica: no se instaló",
    upd_fail_start: "No se pudo instalar",
    upd_fail_unfinished: "La actualización no terminó",
    set_footer: "Se guarda al cambiarlo, en tu carpeta AppData. Solo preferencias: ni nombres, ni historial, ni silencios.",
    close: "Cerrar",
    set_unreadable_title: "No se pudieron leer tus ajustes",
    set_unreadable_body: "HostsPolice usa los valores por defecto. El archivo se ha conservado; se aparta como settings.unreadable.ini cuando cambies un ajuste.",
    set_save_failed: "No se pudo guardar el cambio. Se aplica hasta que se cierre HostsPolice.",
    menu_quit: "Salir",
    menu_title: "Menú de HostsPolice",
    status_monitoring: "Vigilando",
    status_detections: "{n} detecciones en esta sesión",
    status_detection_one: "1 detección en esta sesión",
    status_muted: "Silenciado",
    status_muted_detail: "Sin ventanas emergentes; el historial sigue registrando",
    status_unavailable: "Servicio no disponible",
    status_reconnecting: "Reconectando…",
    status_connecting: "Conectando…",
    status_missing: "Puede que falten detecciones",
    status_missing_detail: "Eventos perdidos a las {time}",
    more_addresses: "+{n} más",
    ed_menu: "Editar archivo hosts…",
    ed_title: "Archivo hosts",
    ed_add: "Añadir entrada",
    ed_backups: "Copias de seguridad…",
    ed_col_enabled: "Activa",
    ed_col_names: "Nombres",
    ed_col_comment: "Comentario",
    ed_more: "Más acciones",
    ed_edit: "Editar",
    ed_duplicate: "Duplicar",
    ed_delete: "Eliminar",
    ed_kept: "{n} líneas de comentario, en blanco o ilegibles, se dejan tal cual",
    ed_ignored: "Windows ignora {n} de ellas (línea {lines})",
    ed_matches: "{n} de {total} entradas coinciden con «{text}»",
    ed_unsaved: "{n} cambios sin guardar",
    ed_unsaved_one: "1 cambio sin guardar",
    ed_no_changes: "Sin cambios",
    ed_to_fix: "{n} por corregir antes de guardar",
    ed_save_note: "Guardar pide la aprobación de un administrador. Antes se hace una copia.",
    ed_discard: "Descartar cambios",
    ed_save: "Guardar",
    ed_wait_title: "Esperando la aprobación",
    ed_wait_body: "Windows está pidiendo la aprobación de un administrador para cambiar hosts. Tus cambios siguen aquí hasta que termine.",
    ed_wait_hint: "Si no ves la petición de aprobación, busca el escudo que parpadea en la barra de tareas.",
    ed_close_title: "¿Guardar los cambios?",
    ed_close_body: "Cambios sin guardar en el archivo hosts: {n}. Si cierras sin guardar, se pierden.",
    ed_dont_save: "No guardar",
    cancel: "Cancelar",
    ed_conflict_title: "Otro programa cambió el archivo hosts",
    ed_conflict_body: "Desde que lo abriste, el archivo en disco ha cambiado. No se guardó nada. Esto es lo que cambió el otro programa:",
    ed_conflict_head: "Cambios en disco, no tuyos",
    ed_conflict_more: "+{n} líneas más",
    ed_conflict_mine: "Cambios sin guardar: {n}. Si guardas los tuyos, sustituyen al archivo y se pierden las líneas de arriba; antes se hace una copia del archivo actual.",
    ed_keep_editing: "Seguir editando",
    ed_reload: "Recargar y descartar los míos",
    ed_save_anyway: "Guardar los míos",
    ed_read_failed: "No se pudo leer el archivo hosts (error {n}). No se puede editar nada.",
    ed_too_large: "Este archivo hosts pasa de 4 MB: HostsPolice lo muestra pero no puede guardarlo.",
    r_saved: "Guardado.",
    r_restored: "Copia restaurada.",
    r_saved_body: "Se hizo una copia de seguridad del archivo anterior y se vació la caché DNS de Windows. Los cambios ya están en uso.",
    r_flush: "Guardado, pero no se pudo vaciar la caché DNS",
    r_flush_body: "(ipconfig devolvió {n}). Los nombres ya consultados pueden conservar su dirección anterior unos minutos.",
    r_changed: "Guardado, y otro programa lo volvió a cambiar en menos de 5 segundos.",
    r_changed_body: "Puede que un antivirus lo haya deshecho. El editor muestra el archivo tal como está ahora.",
    r_security: "Guardado, pero sus permisos no quedaron exactamente como antes",
    r_security_body: "(error {n}). El archivo funciona; su propietario o su lista de acceso cambiaron.",
    r_verify: "Guardado, pero el archivo en disco no es el que se envió.",
    r_verify_body: "Puede estar dañado.",
    r_verify_action: "Restaurar la copia hecha justo antes",
    r_cancelled: "No se guardó: se canceló la aprobación.",
    r_cancelled_body: "Tus cambios siguen aquí.",
    r_retry: "Reintentar",
    r_readonly: "No se guardó: el archivo hosts es de solo lectura.",
    r_readonly_body: "HostsPolice no lo cambia. Quita «Solo lectura» en las propiedades del archivo y vuelve a guardar.",
    r_unsafe: "No se guardó: hosts o su carpeta no están donde Windows los tiene, o no como Windows los deja.",
    r_unsafe_body: "En ese caso HostsPolice no escribe nada. No cambió nada.",
    r_backup: "No se guardó: no se pudo escribir la copia de seguridad,",
    r_backup_body: "así que no se tocó el archivo.",
    r_write: "No se guardó: Windows no dejó a HostsPolice sustituir el archivo",
    r_write_body: "(error {n}). No cambió nada.",
    r_not_started: "No se guardó: no se pudo empezar a guardar",
    r_not_started_body: "(el escritor no está instalado en una carpeta protegida, o no respondió). No cambió nada.",
    r_unknown: "El guardado terminó sin un resultado claro.",
    r_unknown_body: "El editor volvió a leer el archivo: comprueba que tus cambios están.",
    r_defender: "Microsoft Defender puede avisar de entradas que bloquean sitios de Microsoft.",
    r_defender_body: "Solo avisa; no las quita.",
    v_address: "«{text}» no es una dirección IPv4 ni IPv6.",
    v_no_address: "Escribe una dirección IPv4 o IPv6.",
    v_no_names: "Añade al menos un nombre.",
    v_bad_name: "«{text}» no es un nombre válido: {reason}.",
    v_empty_label: "hay una parte vacía entre dos puntos",
    v_name_long: "tiene más de 253 caracteres",
    v_label_long: "una parte tiene más de 63 caracteres",
    v_hyphen: "una parte empieza o acaba por «-»",
    v_char: "«{char}» no está permitido",
    v_too_many: "Windows lee como mucho 9 nombres por entrada. Pasa el resto a otra entrada.",
    v_comment: "El comentario no puede llevar un salto de línea, ni un carácter que la codificación de este archivo no admite.",
    v_long: "Esta entrada es demasiado larga: Windows ignora las líneas de más de 992 caracteres.",
    v_duplicate: "«{text}» ya apunta a {addr} en una entrada anterior.",
    bk_window: "Copias de seguridad",
    bk_title: "Copias de seguridad de hosts",
    bk_col_made: "Hecha",
    bk_col_size: "Tamaño",
    bk_same: "Igual que ahora",
    bk_restore: "Restaurar…",
    bk_note: "Se guardan las 20 más recientes, en una carpeta que solo pueden abrir los administradores. Se hacen antes de cada guardado y restauración.",
    bk_empty: "Aún no hay copias",
    bk_expired: "La aprobación para restaurar ha terminado. Vuelve a abrir las copias para restaurar.",
    bk_confirm_title: "¿Restaurar la copia de {time}?",
    bk_confirm_body: "hosts vuelve a como estaba entonces ({size}). Antes se hace una copia del archivo actual, así que puedes deshacerlo desde esta lista.",
    bk_confirm_unsaved: "Se descartarán los cambios sin guardar del editor ({n}).",
    bk_restore_btn: "Restaurar",
    bk_today: "Hoy",
    bk_yesterday: "Ayer",
    bk_months: "ene feb mar abr may jun jul ago sep oct nov dic",
    bk_bytes: "{n} bytes",
    bk_kb: "{size} KB",
};

/// The table for a language choice: `Some(true)` Spanish, `Some(false)` English, `None` the
/// Windows display language (`spanish_ui`).
pub fn pick(forced: Option<bool>, spanish_ui: bool) -> &'static Text {
    if forced.unwrap_or(spanish_ui) {
        &ES
    } else {
        &EN
    }
}

/// A native toast (ADR-0022): classification first (security invariant 2), then the name and
/// the detail line. Every value is escaped, so a name cannot add markup, actions or launch URIs.
pub fn toast_xml(badge: &str, host: &str, detail: &str, sound: bool) -> String {
    let audio = if sound {
        ""
    } else {
        "<audio silent=\"true\"/>"
    };
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text><text>{}</text></binding></visual>{audio}</toast>",
        xml(badge),
        xml(host),
        xml(detail)
    )
}

fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if c.is_control() => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// Replaces `{n}` and `{time}`.
pub fn fill(template: &str, n: u64, minute: u16) -> String {
    template
        .replace("{n}", &n.to_string())
        .replace("{time}", &clock(minute))
}

/// `HH:MM` from minutes since midnight.
pub fn clock(minute: u16) -> String {
    format!("{:02}:{:02}", (minute / 60) % 24, minute % 60)
}

/// Replaces each `{hole}` with its value.
pub fn put(template: &str, holes: &[(&str, &str)]) -> String {
    let mut out = template.to_owned();
    for (h, v) in holes {
        out = out.replace(&format!("{{{h}}}"), v);
    }
    out
}

/// The message for a row's issue (DES-01 section 6). `addr`: the row's address, for duplicates.
pub fn issue(t: &Text, i: &Issue, addr: &str) -> String {
    match i {
        Issue::BadAddress(a) if a.is_empty() => t.v_no_address.into(),
        Issue::BadAddress(a) => put(t.v_address, &[("text", a)]),
        Issue::NoNames => t.v_no_names.into(),
        Issue::TooManyNames => t.v_too_many.into(),
        Issue::BadName(name, fault) => {
            let reason = match fault {
                NameFault::EmptyLabel => t.v_empty_label.to_owned(),
                NameFault::TooLong => t.v_name_long.to_owned(),
                NameFault::LabelTooLong => t.v_label_long.to_owned(),
                NameFault::Hyphen => t.v_hyphen.to_owned(),
                NameFault::Character(c) => put(t.v_char, &[("char", &c.to_string())]),
            };
            put(t.v_bad_name, &[("text", name), ("reason", &reason)])
        }
        Issue::BadComment => t.v_comment.into(),
        Issue::LineTooLong => t.v_long.into(),
        Issue::Duplicate(name) => put(t.v_duplicate, &[("text", name), ("addr", addr)]),
    }
}

/// How a banner looks: mint in use, amber needs a look, red not written or maybe wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Warn,
    Err,
}

/// A save or restore result as the editor shows it (DES-01 section 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub tone: Tone,
    pub title: String,
    pub body: String,
    /// "Try again" (approval cancelled).
    pub retry: bool,
    /// "Restore the backup made just before this save" (verify failed).
    pub restore: bool,
}

/// The banner for an outcome; `None` for [`Outcome::Conflict`], which opens the dialog.
pub fn outcome(t: &Text, o: Outcome) -> Option<Banner> {
    let b = |tone, title: &str, body: String| Banner {
        tone,
        title: title.into(),
        body,
        retry: false,
        restore: false,
    };
    let n = |template: &str, d: u32| put(template, &[("n", &d.to_string())]);
    Some(match o {
        Outcome::Saved => b(Tone::Ok, t.r_saved, t.r_saved_body.into()),
        Outcome::FlushFailed(d) => b(Tone::Ok, t.r_flush, n(t.r_flush_body, d)),
        Outcome::ChangedAfterSave => b(Tone::Warn, t.r_changed, t.r_changed_body.into()),
        Outcome::SecurityNotRestored(d) => b(Tone::Warn, t.r_security, n(t.r_security_body, d)),
        Outcome::VerifyFailed => Banner {
            restore: true,
            ..b(Tone::Err, t.r_verify, t.r_verify_body.into())
        },
        Outcome::Conflict => return None,
        Outcome::Cancelled => Banner {
            retry: true,
            ..b(Tone::Err, t.r_cancelled, t.r_cancelled_body.into())
        },
        Outcome::ReadOnly => b(Tone::Err, t.r_readonly, t.r_readonly_body.into()),
        Outcome::Unsafe => b(Tone::Err, t.r_unsafe, t.r_unsafe_body.into()),
        Outcome::BackupFailed => b(Tone::Err, t.r_backup, t.r_backup_body.into()),
        Outcome::WriteFailed(d) => b(Tone::Err, t.r_write, n(t.r_write_body, d)),
        Outcome::NotStarted => b(Tone::Err, t.r_not_started, t.r_not_started_body.into()),
        Outcome::Unknown => b(Tone::Err, t.r_unknown, t.r_unknown_body.into()),
    })
}

/// The editor's footer: unsaved changes and rows to fix.
pub fn footer(t: &Text, changes: usize, blocking: usize) -> String {
    let c = match changes {
        0 => t.ed_no_changes.to_owned(),
        1 => t.ed_unsaved_one.to_owned(),
        n => put(t.ed_unsaved, &[("n", &n.to_string())]),
    };
    if blocking == 0 {
        c
    } else {
        format!(
            "{c} · {}",
            put(t.ed_to_fix, &[("n", &blocking.to_string())])
        )
    }
}

/// Lines that are not rows, and the ones Windows ignores (at most five numbers listed).
pub fn kept(t: &Text, kept: usize, ignored: &[usize]) -> String {
    if kept == 0 {
        return String::new();
    }
    let mut s = put(t.ed_kept, &[("n", &kept.to_string())]);
    if !ignored.is_empty() {
        let mut lines: Vec<String> = ignored.iter().take(5).map(ToString::to_string).collect();
        if ignored.len() > 5 {
            lines.push("…".into());
        }
        let n = ignored.len().to_string();
        s = format!(
            "{s} · {}",
            put(t.ed_ignored, &[("n", &n), ("lines", &lines.join(", "))])
        );
    }
    s
}

fn spanish(t: &Text) -> bool {
    std::ptr::eq(t, &ES)
}

/// A backup's size: bytes under 1 KB, else KB with one decimal in the language's style.
pub fn size(t: &Text, bytes: u32) -> String {
    if bytes < 1024 {
        return put(t.bk_bytes, &[("n", &bytes.to_string())]);
    }
    let kb = format!("{:.1}", f64::from(bytes) / 1024.0);
    let kb = if spanish(t) { kb.replace('.', ",") } else { kb };
    put(t.bk_kb, &[("size", &kb)])
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `(year, month, day)` of days since 1970-01-01.
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        },
        m,
        d,
    )
}

fn ms_of(t: [u16; 6]) -> i64 {
    let [y, mo, d, h, mi, s] = t.map(i64::from);
    ((days(y, mo, d) * 24 + h) * 60 + mi) * 60_000 + s * 1000
}

/// When a backup was made (its identifier: UTC ms since 1970), in local time: "Today,
/// 21:04:12", "Yesterday, …" or "8 Dec 2026, 17:40:21". `local` and `utc` are now; their
/// difference is the offset applied.
/// ponytail: today's UTC offset for every backup, so one made across a DST change is an hour off.
pub fn backup_time(t: &Text, id: u64, local: [u16; 6], utc: [u16; 6]) -> String {
    let offset = ms_of(local) - ms_of(utc);
    let at = i64::try_from(id).unwrap_or(i64::MAX).saturating_add(offset);
    let day = at.div_euclid(86_400_000);
    let secs = at.rem_euclid(86_400_000) / 1000;
    let clock = format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
    let today = ms_of(local).div_euclid(86_400_000);
    let date = match today - day {
        0 => t.bk_today.to_owned(),
        1 => t.bk_yesterday.to_owned(),
        _ => {
            let (y, m, d) = civil(day);
            let month = t
                .bk_months
                .split(' ')
                .nth(usize::try_from(m - 1).unwrap_or(0))
                .unwrap_or_default();
            format!("{d} {month} {y}")
        }
    };
    format!("{date}, {clock}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKUP: &str = include_str!("../ui/app.slint");

    /// Strings in the markup that are not words: glyphs, separators, font names.
    const NOT_WORDS: &[&str] = &[
        "",
        " ",
        ": ",
        ". ",
        "●",
        "◐",
        "!",
        "i",
        "↳",
        "×",
        " · PID ",
        "\\u{E8BB}",
        // AGT-04: check mark, error and more glyphs, the add sign, diff signs, Ctrl+S.
        "\\u{E73E}",
        "\\u{E711}",
        "\\u{E712}",
        "\\u{FF0B} ",
        "−",
        "+",
        "− ",
        "+ ",
        "! ",
        "s",
        "S",
        "Segoe UI Variable Text",
        "Cascadia Mono",
        "Segoe Fluent Icons",
        "Segoe UI Symbol",
    ];
    /// Identical in both languages on purpose.
    const SAME: &[&str] = &["app_name", "lang_en", "lang_es", "bk_bytes", "bk_kb"];

    #[test]
    fn both_languages_are_complete() {
        let (en, es) = (EN.fields(), ES.fields());
        assert_eq!(en.len(), es.len());
        for ((f, e), (_, s)) in en.iter().zip(&es) {
            assert!(!e.trim().is_empty() && !s.trim().is_empty(), "{f} empty");
            if !SAME.contains(f) {
                assert_ne!(e, s, "{f} not translated");
            }
            assert_eq!(holes(e), holes(s), "{f}: placeholders");
        }
    }

    fn holes(s: &str) -> Vec<&str> {
        let mut v: Vec<&str> = s
            .split('{')
            .skip(1)
            .filter_map(|p| p.split_once('}').map(|(h, _)| h))
            .collect();
        v.sort_unstable();
        v
    }

    #[test]
    fn markup_struct_has_exactly_these_fields() {
        let body = MARKUP
            .split("export struct Strings {")
            .nth(1)
            .and_then(|s| s.split('}').next())
            .unwrap();
        let markup: Vec<String> = body
            .split(',')
            .filter_map(|l| l.split(':').next())
            .map(|f| f.trim().replace('-', "_"))
            .filter(|f| !f.is_empty())
            .collect();
        let ours: Vec<String> = EN.fields().iter().map(|(f, _)| f.to_string()).collect();
        assert_eq!(markup, ours);
    }

    #[test]
    fn markup_has_no_other_visible_string() {
        let code: String = MARKUP
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut rest = code.as_str();
        let mut found = Vec::new();
        while let Some(i) = rest.find('"') {
            let after = &rest[i + 1..];
            let Some(j) = after.find('"') else { break };
            let lit = &after[..j];
            // `@image-url("...")` paths and `import ... from "..."` are not text.
            let before = &rest[..i];
            if !before.ends_with("@image-url(")
                && !before.ends_with("from ")
                && !NOT_WORDS.contains(&lit)
            {
                found.push(lit.to_string());
            }
            rest = &after[j + 1..];
        }
        assert!(
            found.is_empty(),
            "untranslated literals in app.slint: {found:?}"
        );
    }

    #[test]
    fn language_follows_windows_unless_set() {
        assert_eq!(pick(None, true).ok, ES.ok);
        assert_eq!(pick(None, false).ok, EN.ok);
        assert_eq!(pick(Some(false), true).ok, EN.ok);
        assert_eq!(pick(Some(true), false).ok, ES.ok);
    }

    #[test]
    fn toast_escapes_every_value() {
        let x = toast_xml(
            EN.badge_inferred,
            "a<b>&\"'.test</text><action activationType=\"protocol\" arguments=\"x:\"/>",
            "192.0.2.1\u{0}",
            false,
        );
        assert!(x.starts_with("<toast><visual><binding template=\"ToastGeneric\"><text>Inferred"));
        assert!(!x.contains("<action") && !x.contains("<b>") && !x.contains('\u{0}'));
        assert!(x.contains("a&lt;b&gt;&amp;&quot;&apos;.test&lt;/text&gt;"));
        assert_eq!(x.matches("<text>").count(), 3);
        assert!(x.ends_with("<audio silent=\"true\"/></toast>"));
        assert!(!toast_xml("a", "b", "c", true).contains("audio"));
    }

    #[test]
    fn fill_and_clock() {
        assert_eq!(
            fill(EN.status_detections, 4, 0),
            "4 detections this session"
        );
        assert_eq!(
            fill(ES.status_missing_detail, 0, 20 * 60 + 31),
            "Eventos perdidos a las 20:31"
        );
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(1439), "23:59");
    }

    #[test]
    fn editor_messages_name_the_value() {
        assert_eq!(
            issue(
                &EN,
                &Issue::BadName("intranet..example.lan".into(), NameFault::EmptyLabel),
                ""
            ),
            "“intranet..example.lan” is not a valid name: empty part between two dots."
        );
        assert_eq!(
            issue(
                &ES,
                &Issue::BadName("a/b".into(), NameFault::Character('/')),
                ""
            ),
            "«a/b» no es un nombre válido: «/» no está permitido."
        );
        assert_eq!(
            issue(
                &EN,
                &Issue::Duplicate("api.example.com".into()),
                "192.168.1.50"
            ),
            "“api.example.com” already points to 192.168.1.50 in an earlier entry."
        );
        assert_eq!(
            issue(&EN, &Issue::BadAddress("10.0.0.300".into()), ""),
            "“10.0.0.300” is not an IPv4 or IPv6 address."
        );
    }

    #[test]
    fn every_outcome_has_a_banner_and_unknown_is_never_success() {
        use Outcome::*;
        let all = [
            Saved,
            FlushFailed(1),
            ChangedAfterSave,
            SecurityNotRestored(1307),
            VerifyFailed,
            Cancelled,
            ReadOnly,
            Unsafe,
            BackupFailed,
            WriteFailed(5),
            NotStarted,
            Unknown,
        ];
        for t in [&EN, &ES] {
            for o in all {
                let b = outcome(t, o).unwrap();
                assert!(!b.title.is_empty() && !b.body.contains('{'), "{o:?}");
                assert_eq!(
                    b.tone == Tone::Ok,
                    o.in_use() && o != SecurityNotRestored(1307),
                    "{o:?}"
                );
            }
            assert_eq!(outcome(t, Conflict), None);
            assert_eq!(outcome(t, Unknown).unwrap().tone, Tone::Err);
            assert!(outcome(t, Cancelled).unwrap().retry);
            assert!(outcome(t, VerifyFailed).unwrap().restore);
        }
        assert!(
            outcome(&EN, WriteFailed(5))
                .unwrap()
                .body
                .contains("error 5")
        );
    }

    #[test]
    fn footer_and_kept_lines() {
        assert_eq!(footer(&EN, 0, 0), "No changes");
        assert_eq!(footer(&EN, 1, 0), "1 unsaved change");
        assert_eq!(
            footer(&EN, 3, 1),
            "3 unsaved changes · 1 to fix before saving"
        );
        assert_eq!(kept(&EN, 0, &[]), "");
        assert_eq!(
            kept(&EN, 12, &[31]),
            "12 comment, blank or unreadable lines, kept as they are · Windows ignores 1 of them (line 31)"
        );
        assert!(kept(&ES, 9, &[1, 2, 3, 4, 5, 6]).ends_with("(línea 1, 2, 3, 4, 5, …)"));
    }

    #[test]
    fn sizes_and_backup_times() {
        assert_eq!(size(&EN, 824), "824 bytes");
        assert_eq!(size(&EN, 1229), "1.2 KB");
        assert_eq!(size(&ES, 1229), "1,2 KB");
        // 2026-12-11 08:00:00 UTC; local is UTC+1.
        let utc = [2026, 12, 11, 8, 0, 0];
        let local = [2026, 12, 11, 9, 0, 0];
        let id = |d: i64, h: i64, m: i64, s: i64| {
            u64::try_from(((days(2026, 12, d) * 24 + h) * 60 + m) * 60_000 + s * 1000).unwrap()
        };
        assert_eq!(
            backup_time(&EN, id(11, 20, 4, 12), local, utc),
            "Today, 21:04:12"
        );
        assert_eq!(
            backup_time(&ES, id(10, 8, 12, 3), local, utc),
            "Ayer, 09:12:03"
        );
        assert_eq!(
            backup_time(&EN, id(8, 16, 40, 21), local, utc),
            "8 Dec 2026, 17:40:21"
        );
        assert_eq!(
            backup_time(&ES, id(8, 16, 40, 21), local, utc),
            "8 dic 2026, 17:40:21"
        );
        // Just before local midnight is still yesterday.
        assert_eq!(
            backup_time(&EN, id(10, 22, 59, 59), local, utc),
            "Yesterday, 23:59:59"
        );
        assert_eq!(civil(days(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(days(1970, 1, 1), 0);
    }
}
