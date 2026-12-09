//! Every visible string, in English and Spanish (P-06). The `.slint` markup takes them through
//! its `Strings` struct; the tests check that both tables are complete, that `Strings` has
//! exactly these fields, and that the markup holds no other visible string literal.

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
);

pub const EN: Text = Text {
    app_name: "hostspd",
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
    notice_down_body: "Detections are not being shown. hostspd keeps trying to reconnect; this notice clears when the service is back.",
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
    set_language: "Show hostspd in",
    set_language_sub: "Applies at once to every hostspd window",
    lang_auto: "Same as Windows",
    lang_en: "English",
    lang_es: "Español",
    set_alerts_group: "Alerts",
    set_popup: "hostspd popup",
    set_popup_sub: "Stays until you close it. Quiet during a focus session, full screen or a presentation.",
    set_native: "Windows notification",
    set_native_sub: "Shown and stored by Windows. Leaves the screen after a few seconds; you find it in the notification centre.",
    set_dnd_note: "The hostspd popup cannot see Do Not Disturb turned on by hand, so it still appears. Windows notifications respect Do Not Disturb.",
    set_sound_group: "Sound",
    set_sound: "Play a sound with each alert",
    set_start_group: "Start",
    set_start: "Start hostspd when I sign in",
    set_start_sub: "For this Windows account only",
    set_footer: "Saved as you change it, in your AppData folder. Preferences only: no names, history or mutes.",
    close: "Close",
    set_unreadable_title: "Your settings could not be read",
    set_unreadable_body: "hostspd is using the defaults. The file was kept; it is set aside as settings.unreadable.ini when you change a setting.",
    set_save_failed: "The change could not be saved. It applies until hostspd closes.",
    menu_quit: "Quit",
    menu_title: "hostspd menu",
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
};

pub const ES: Text = Text {
    app_name: "hostspd",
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
    notice_down_body: "No se muestran detecciones. hostspd sigue intentando reconectar; este aviso desaparece cuando vuelve el servicio.",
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
    set_language: "Mostrar hostspd en",
    set_language_sub: "Se aplica al momento en todas las ventanas de hostspd",
    lang_auto: "El de Windows",
    lang_en: "English",
    lang_es: "Español",
    set_alerts_group: "Avisos",
    set_popup: "Ventana de hostspd",
    set_popup_sub: "Se queda hasta que la cierras. No aparece durante una sesión de concentración, a pantalla completa ni en una presentación.",
    set_native: "Notificación de Windows",
    set_native_sub: "La muestra y guarda Windows. Sale de la pantalla a los pocos segundos; queda en el centro de notificaciones.",
    set_dnd_note: "La ventana de hostspd no detecta el No molestar activado a mano, así que sigue apareciendo. Las notificaciones de Windows sí respetan No molestar.",
    set_sound_group: "Sonido",
    set_sound: "Reproducir un sonido con cada aviso",
    set_start_group: "Inicio",
    set_start: "Iniciar hostspd al iniciar sesión",
    set_start_sub: "Solo para esta cuenta de Windows",
    set_footer: "Se guarda al cambiarlo, en tu carpeta AppData. Solo preferencias: ni nombres, ni historial, ni silencios.",
    close: "Cerrar",
    set_unreadable_title: "No se pudieron leer tus ajustes",
    set_unreadable_body: "hostspd usa los valores por defecto. El archivo se ha conservado; se aparta como settings.unreadable.ini cuando cambies un ajuste.",
    set_save_failed: "No se pudo guardar el cambio. Se aplica hasta que se cierre hostspd.",
    menu_quit: "Salir",
    menu_title: "Menú de hostspd",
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
        "Segoe UI Variable Text",
        "Cascadia Mono",
        "Segoe Fluent Icons",
        "Segoe UI Symbol",
    ];
    /// Identical in both languages on purpose.
    const SAME: &[&str] = &["app_name", "lang_en", "lang_es"];

    #[test]
    fn both_languages_are_complete() {
        let (en, es) = (EN.fields(), ES.fields());
        assert_eq!(en.len(), es.len());
        for ((f, e), (_, s)) in en.iter().zip(&es) {
            assert!(!e.trim().is_empty() && !s.trim().is_empty(), "{f} empty");
            if !SAME.contains(f) {
                assert_ne!(e, s, "{f} not translated");
            }
            for p in ["{n}", "{time}"] {
                assert_eq!(e.contains(p), s.contains(p), "{f}: placeholder {p}");
            }
        }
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
}
