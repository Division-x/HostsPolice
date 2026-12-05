Windows Hosts Resolution Monitor — Investigación independiente v0.3
3 dic 2026 · @Álvaro
A. Resumen ejecutivo
Veredicto global: INDETERMINATE. No hemos encontrado ningún mecanismo documentado por Microsoft que indique, para una resolución concreta, que el resultado procede del fichero hosts. Hay un candidato experimental verosímil (la secuencia de eventos ETW de Microsoft-Windows-DNS-Client atribuida por proceso y usuario), pero hoy no está demostrado que distinga una entrada de caché cargada desde hosts de otra obtenida por DNS con el mismo nombre e IP.
Dimensión
Dictamen
Motivo principal
1. Viabilidad del producto
INDETERMINATE
GATE-001 sin mecanismo de confirmación verificado; los demás gates son alcanzables por diseño
2. Arquitectura candidata
CONDITIONAL GO
Servicio LocalService consumidor de ETW + cliente de bandeja por sesión; depende de GATE-001
3. Madurez de las prácticas de ingeniería propuestas
Diseño completo, no ejecutado
Gobernanza adaptada de [external-reference] con revisión humana en componentes críticos
4. Autorización para desarrollar la PoC
GO (solo Fase 0, acotada en tiempo)
Los experimentos E1–E8 pueden decidir GATE-001 sin construir producto
5. Autorización para implementar el producto
NO-GO
Prohibido hasta que la PoC cierre GATE-001 con resultado GO
Qué sabemos con evidencia documentada. El DNS Client service precarga las entradas de hosts en su caché (Microsoft). Por tanto, casi toda resolución vía hosts es, mecánicamente, un acierto de caché. La API DnsQuery admite DNS_QUERY_NO_HOSTS_FILE (Microsoft): el resolver conoce internamente el origen, pero ninguna estructura pública lo expone. DNS_QUERY_RESULT no tiene campo de origen (Microsoft).
Qué sabemos con evidencia experimental de terceros. El evento 3008 del proveedor DNS-Client llega con el PID del proceso que pregunta (msedge, smartscreen) y con QueryOptions cuyos bits altos no están documentados (gist, etw-dns). ETW puede añadir el SID del usuario, el ID de sesión y un Process Start Key único por arranque a cada evento (Microsoft). Eso hace GATE-002 alcanzable con buena probabilidad.
Qué no cubrirá nunca este enfoque. Resolutores internos de aplicaciones (el resolver integrado de Chromium lee hosts por su cuenta), DoH implementado por el navegador, WSL y contenedores. Esos casos serán Unknown y no generarán alerta.
Recomendación. Ejecutar la Fase 0 (sección S) durante un máximo de 3 semanas de trabajo. Si E1–E3 no encuentran una señal discriminante estable entre builds, aplicar GATE-001 y cancelar. La gobernanza, el instalador y la interfaz no deben empezar antes.
B–C. Interpretación de requisitos y requisitos eliminatorios
Solo GATE-001 está hoy sin resolver; GATE-002 a GATE-005 son alcanzables por diseño, pero ninguno se ha verificado en Windows real.
B. Interpretaciones adoptadas (sin preguntar, por ser las más conservadoras)
• "Resolución" = una petición de nombre a dirección que atraviesa el resolver del sistema (DnsQuery*, GetAddrInfo*, getaddrinfo, que en Windows usan el DNS Client). Lo que un programa resuelve por sí mismo queda fuera de cobertura y se clasifica Unknown.
• "Procede del fichero hosts" = la respuesta entregada al proceso se construyó a partir de una entrada de hosts, directa o ya cacheada. Una entrada cacheada desde hosts cuenta como hosts (caso 2 del modelo).
• "Consulta DNS adicional" (GATE-003) incluye también consultas solo de caché (DNS_QUERY_NO_WIRE_QUERY) hechas por el producto. Interpretación estricta: el monitor no llama a ninguna API de resolución.
• "Usuario actual" = el SID interactivo que inició la sesión de Windows donde corre el cliente de bandeja, en ese session ID. Un proceso elevado del mismo usuario (token enlazado, mismo SID) cuenta; un servicio que resuelve en nombre del usuario no cuenta.
• "Sesión de monitorización" = intervalo entre un arranque del cliente y el primero de: cierre de sesión, bloqueo, suspensión o hibernación, reinicio de la app o del servicio, apagado.
• Win + L: Windows notifica "sesión bloqueada", no la tecla. Se reinicia en cualquier bloqueo (también por tiempo de espera o Dynamic Lock). Es más amplio que lo pedido, nunca más estrecho.
• "Notificar localhost, loopback y null addresses": 127.0.0.0/8, ::1, 0.0.0.0 y :: generan alerta como cualquier otra; se marcan visualmente porque suelen indicar bloqueo por hosts.
• Instalación por usuario: incompatible con un servicio de Windows. Si la PoC confirma que hace falta servicio, el MSI será per-machine.
C. Estado de los requisitos eliminatorios
Gate
Estado
Evidencia
Qué lo cerraría
GATE-001 Procedencia verificable
INDETERMINATE
Documentado: hosts precargado en la caché; no hay campo público de origen. Experimental: eventos 3006–3020 de DNS-Client con QueryOptions de bits no documentados
E1–E3: encontrar una señal que separe hosts de DNS con coincidencias deliberadas, estable en las 4 builds
GATE-002 Atribución al usuario
Probable, no verificado
EVENT_ENABLE_PROPERTY_SID, _TS_ID y _PROCESS_START_KEY documentados; el PID de 3008 es el del solicitante según observaciones de terceros
E4: verificar SID/sesión en procesos elevados, servicios, RDP, FUS y runas
GATE-003 Monitorización pasiva
Alcanzable
Consumir ETW no altera al proveedor salvo coste de buffers; no hay consultas
E7: medir que activar la sesión no cambia latencia ni resultados de resolución
GATE-004 Seguridad
Alcanzable
Habilitar proveedores en sesión cross-process exige admin, Performance Log Users o un servicio LocalSystem/LocalService/NetworkService (Microsoft)
Servicio LocalService con SID de servicio restringido; caída del servicio no toca la resolución (E7)
GATE-005 Plataforma
Por validar
Proveedor visto en Windows 10 1511–20H2 y Windows 11 21H2 (winevt-kb); sin datos públicos para 22H2/24H2/25H2
E1 en cada build de la matriz; manifiesto volcado y comparado
La precisión, la cobertura y la atribución se miden por separado (definiciones en S). Una precisión perfecta con cobertura baja es aceptable para GATE-001; una cobertura alta con algún falso Confirmed no lo es.
D. Investigación Windows Internals
ETW del proveedor DNS-Client es la única fuente pasiva, documentada en lo esencial y con atribución por proceso; todas las demás fuentes o no ven el origen o violan GATE-003/004. Leyenda de la columna «Tipo»: Doc = documentado por Microsoft; Exp = observado por terceros o por inferencia de diseño, a verificar; Hip = hipótesis.
Área
Qué se sabe
Tipo
Relevancia
DNS Client service (Dnscache)
Mantiene la caché de resolución del sistema; las apps llegan a él a través de dnsapi.dll
Doc
Punto común por el que pasa casi toda resolución de apps nativas
Procesamiento de hosts
Las entradas de hosts se precargan en la caché y aparecen en ipconfig /displaydns (Microsoft). La ruta se resuelve desde Tcpip\Parameters\DataBasePath
Doc (ruta: Exp)
Hosts directo y hosts cacheado son, internamente, el mismo camino
Caché del resolver
Visible con ipconfig /displaydns y Get-DnsClientCache; enumeración programática solo vía DnsGetCacheDataTable, no documentada
Doc / no doc
Una instantánea de caché no prueba qué consultó un proceso concreto
Opciones de consulta
DNS_QUERY_NO_HOSTS_FILE (0x40), DNS_QUERY_NO_WIRE_QUERY (0x10), DNS_QUERY_WIRE_ONLY (0x100); 0xf0000000 reservado (Microsoft)
Doc
El resolver distingue el origen internamente; no lo devuelve
DnsQueryEx / DNS_QUERY_RESULT
Devuelve estado, opciones usadas y registros; sin campo de origen (Microsoft)
Doc
Inútil para un monitor pasivo; solo sirve a quien pregunta
Microsoft-Windows-DNS-Client
GUID {1C95126E-7EEA-49A9-A3FE-A378B03DDB4D}, mensajes en dnsapi.dll (winevt-kb). Evento 3008 «query completed» con QueryName, QueryOptions, QueryStatus, QueryResults
GUID: Exp (sin página Microsoft); 3008: Exp
Candidato principal. IDs y campos se verificarán volcando el manifiesto en cada build (E1)
Fallos conocidos del proveedor
QueryResults incluye registros de la sección ADDITIONAL en algunos casos (gist)
Exp
La IP mostrada no siempre es la respuesta; comparar sin presuponer
Event Tracing for Windows
EnableTraceEx2 + ENABLE_TRACE_PARAMETERS v2 con EVENT_ENABLE_PROPERTY_SID, _TS_ID, _PROCESS_START_KEY (Microsoft). El Process Start Key es único durante el arranque
Doc
Resuelve atribución de usuario, sesión y PID reutilizado
Límites de ETW
Hasta 8 sesiones por proveedor manifest (Microsoft); sesiones del sistema limitadas en número
Doc
Otro software (Sysmon, EDR) compite por las 8 sesiones: puede fallar el arranque
Permisos ETW
Solo administradores, Performance Log Users o servicios LocalSystem/LocalService/NetworkService pueden habilitar proveedores en una sesión cross-process (Microsoft)
Doc
Descarta el proceso único sin privilegios
Trace Data Helper (TDH)
TdhGetEventInformation decodifica eventos manifest; filtros de payload TdhCreatePayloadFilter
Doc
Decodificación robusta frente a cambios de versión del evento
Windows Event Log
Canal Microsoft-Windows-DNS-Client/Operational, desactivado por defecto
Exp
Persistiría en disco las consultas de todos los usuarios: problema de privacidad
Winsock / GetAddrInfoEx
Usa el NSP del DNS Client; sin metadatos de origen
Doc
Se observa a través de DNS-Client, no por sí mismo
Windows Filtering Platform y captura
Ven paquetes, no resoluciones locales; la ausencia de tráfico no prueba hosts (GATE-001)
Doc
Solo como ground truth de laboratorio
DNS over HTTPS
En Windows 11 y Server 2022 lo hace el propio DNS Client (Microsoft)
Doc
DoH del sistema sigue siendo observable; el DoH del navegador no
Resolutores internos
Chromium tiene un resolver integrado con parser propio de hosts (net/dns/dns_hosts.cc) y las consultas seguras no pueden ir por el resolver del sistema (Chromium)
Doc (Chromium)
Brecha de cobertura estructural; no rellenar con inferencias
LLMNR, mDNS, NetBIOS
Fuentes alternativas del resolver; desactivables con DNS_QUERY_NO_MULTICAST y DNS_QUERY_NO_NETBT
Doc
Caso 7 del modelo: otra fuente local, nunca «hosts»
Sesiones
WTSRegisterSessionNotification entrega WM_WTSSESSION_CHANGE con LOCK, UNLOCK, LOGON, LOGOFF y conexiones remotas (Microsoft); un servicio lo recibe en HandlerEx
Doc
Reinicio de silenciamientos y del ciclo de vida
Energía
WM_POWERBROADCAST (PBT_APMSUSPEND, PBT_APMRESUMEAUTOMATIC); en Modern Standby la entrega puede variar
Doc / Hip
Detectar también por salto entre QueryInterruptTime y QueryUnbiasedInterruptTime
Notificaciones del shell
SHQueryUserNotificationState devuelve QUNS_* (pantalla completa, presentación, bloqueo, quiet time) (Microsoft)
Doc
No refleja «No molestar» de Windows 11; el estado de Focus solo se lee por WNF no documentado
Detección de cambios
ReadDirectoryChangesW sobre etc\ con filtro por nombre; reconciliar con hash al despertar
Doc
Requisito de notificar modificaciones de hosts
Windows Installer
Un servicio exige instalación per-machine; los atajos con AppUserModelID permiten toasts nativos sin empaquetado MSIX
Doc / Exp
Sección Q
Hooking, inyección, drivers
Inyectar en procesos rompe GATE-003/004, choca con procesos protegidos y EDR, y no ve la resolución que ocurre dentro del servicio
Análisis
Rechazados; un driver WFP no ve hosts
Conclusión técnica. El dato «procede de hosts» existe dentro de dnsrslvr/dnsapi, pero no hay API pública que lo exponga. Queda por ver si el proveedor ETW lo filtra de forma indirecta (un evento propio del camino de hosts, un bit en QueryOptions, o un patrón de eventos distinto). Esa es la pregunta que decide el proyecto.
E–G. Mecanismos de detección, evidencia, atribución y cobertura
Ninguno de los mecanismos estudiados alcanza hoy Confirmed; solo M1 tiene una vía plausible hacia ello, y depende del experimento E2.
E. Matriz de mecanismos de detección
ID
Mecanismo
¿Puede confirmar hosts?
Atribución
Pasivo
Privilegio
Decisión
M1
ETW Microsoft-Windows-DNS-Client, sesión en tiempo real, con SID, TS_ID y Process Start Key
Indeterminado: depende de que exista una señal propia del camino de hosts (E2)
Alta (cabecera + datos extendidos)
Sí
Servicio LocalService
Candidato principal
M2
M1 + instantánea de hosts y de la caché correlacionadas en el tiempo
No: solo infiere coincidencia
Hereda de M1
Sí
Igual
Válido solo para Inferred
M3
Canal Event Log DNS-Client/Operational + EvtSubscribe
Igual que M1, menos campos
Media (SID del evento si se rellena)
Sí, pero persiste en disco
Admin para activarlo
Rechazado por privacidad y disco
M4
DnsGetCacheDataTable (no documentada)
No por sí misma; quizá aporta un flag de origen
Ninguna
Sí
Ninguno
Solo como experimento auxiliar E3
M5
Captura de red / WFP
No (la ausencia de tráfico no es prueba)
Débil
Sí
Admin / driver
Solo ground truth de laboratorio
M6
Lectura de hosts observada (ETW File I/O, minifiltro)
No: lectura ≠ resolución (GATE-001)
Ninguna útil
Sí
Admin / driver
Rechazado
M7
Hooking de dnsapi/ws2_32 por inyección
No: la decisión ocurre en el servicio
Alta
No (modifica procesos)
Alto
Rechazado (GATE-003/004)
M8
Consulta de contraste con DNS_QUERY_NO_HOSTS_FILE
Sí en teoría
—
No (consulta adicional)
Ninguno
Prohibido por GATE-003
F. Evidencia y atribución
Regla para Confirmed. Un evento es Confirmed solo si se cumplen las cinco condiciones a la vez:
1.  Existe una señal emitida por el resolver que identifica el camino de hosts para esa consulta concreta (evento, campo o bit), validada en E2 para la build exacta en ejecución.
2.  La señal está ligada a la consulta por un identificador del propio proveedor o por la secuencia del mismo hilo y del mismo Process Start Key, sin correlación por tiempo entre procesos.
3.  El usuario es conocido: SID del dato extendido igual al SID del cliente y TS_ID igual a su sesión.
4.  La build está en la lista blanca validada; en otra build el máximo es Inferred.
5.  No hubo pérdida de eventos en el buffer durante la ventana de la consulta (EventsLost sin cambios).
Inferred. Nombre e IP coinciden con la instantánea de hosts vigente, la consulta no lleva DNS_QUERY_NO_HOSTS_FILE, no hubo envío por red registrado y el usuario es conocido. Se muestra con otra etiqueta y nunca dice «se ha usado hosts».
Unknown. Todo lo demás. No genera popup. Un evento sin SID, con SID ajeno o con TS_ID ajeno se descarta antes de clasificar (GATE-002).
Proceso solicitante frente a emisor. El PID de la cabecera ETW es el del proceso que ejecutó el código de dnsapi.dll que escribió el evento. Para 3008 los terceros observan el proceso solicitante. Los eventos escritos dentro de svchost (Dnscache) llevarán el PID del servicio y su SID: nunca se usan para atribuir. Casos que E4 debe cubrir:
Caso
Qué esperar
Tratamiento propuesto
Proceso elevado del mismo usuario
Mismo SID, mismo TS_ID
Atribuible
runas como otro usuario en la misma sesión
Otro SID, mismo TS_ID
Descartar
Servicio que resuelve para el usuario (WinHTTP Auto-Proxy, BITS)
SID de servicio
Descartar
RDP y Fast User Switching
Distinto TS_ID por sesión
Entregar solo a la sesión dueña
Reutilización de PID
Mismo PID, distinto Start Key
Clave = (Start Key, PID)
Proceso que suplanta a otro usuario (impersonation)
Por verificar: el SID puede ser el del token del hilo
Descartar si difiere del SID de proceso; hipótesis a probar
G. Limitaciones de cobertura
Clase de resolución
Cobertura esperada
Clasificación máxima
Apps Win32/.NET/Node/Python que usan el resolver del sistema
Observable
Según E2
Chromium/Edge con resolver integrado activo
No observable (lee hosts por su cuenta)
Unknown
Navegador con DoH propio
No observable
Unknown
DoH del sistema (Windows 11)
Observable vía DNS-Client
Según E2
WSL2, contenedores, VMs
Otro sistema operativo, otro hosts
Fuera de alcance
Cachés internas de aplicaciones
Sin consulta nueva, sin evento
No detectable
Conexión directa por IP
Sin resolución
No aplica
LLMNR, mDNS, NetBIOS
Observable si pasa por el resolver
Nunca «hosts»
Resoluciones fallidas
Observable con QueryStatus ≠ 0
Sin alerta
El producto debe decirlo en la interfaz: «Este monitor ve las resoluciones hechas a través del resolver de Windows; algunos navegadores resuelven por su cuenta».
H–J. Arquitectura, matriz ponderada y stack
La candidata es A3: un servicio LocalService que consume ETW y un cliente de bandeja sin privilegios por sesión, con un helper elevado bajo demanda solo para escribir hosts. Gana porque es la única que cumple GATE-002 y GATE-004 a la vez; su precisión sigue condicionada a GATE-001.
H. Alternativas
ID
Alternativa
Gates
Comentario
A1
Proceso único no privilegiado
Incumple GATE-001
No puede habilitar DNS-Client en una sesión cross-process. Añadir al usuario a Performance Log Users le permitiría trazar a otros usuarios: incumple GATE-004
A2
Proceso único elevado en cada inicio (tarea programada "highest privileges") o helper elevado residente
Incumple GATE-004
Proceso con UI y token de administrador vivo toda la sesión; un helper "bajo demanda" tendría que estar siempre activo para monitorizar
A3
Servicio LocalService (SID de servicio restringido) + bandeja por sesión + helper elevado de escritura bajo UAC
Condicionada a GATE-001
Privilegio mínimo que la documentación ETW permite; aislamiento por SID y sesión en el servicio
A3'
Igual que A3 con el servicio como LocalSystem
Condicionada
Más privilegio sin beneficio demostrado; solo si E5 prueba que LocalService no basta
A4
Activar el canal DNS-Client/Operational y leerlo con EvtSubscribe
Condicionada, riesgo en GATE-004
Deja en disco las consultas de todos los usuarios; leer el canal exige permisos de lector de eventos
A5
Inyección, hooking o driver
Incumple GATE-003/004
Ver M7; ni siquiera ve la decisión de hosts
El helper elevado no es el servicio: el servicio nunca escribe hosts ni instala nada. Así una vulnerabilidad en el parser de eventos no se convierte en escritura de hosts.
El único componente con privilegio de escritura sobre hosts vive solo mientras el usuario guarda; el servicio nunca escribe ni instala.
IPC. Named pipe por sesión, \\.\pipe\<app>-s<sessionId>, con DACL que permite solo el SID del servicio y el SID del usuario dueño de esa sesión, PIPE_REJECT_REMOTE_CLIENTS y FILE_FLAG_FIRST_PIPE_INSTANCE. El cliente comprueba que el PID servidor (GetNamedPipeServerProcessId) es el del servicio según el SCM, para evitar pipe squatting. El servicio comprueba el cliente con GetNamedPipeClientSessionId y el SID de su token. Mensajes binarios con longitud, versión y tope de 64 KiB; el servicio solo envía, el cliente solo pide estado y confirma lectura.
Eventos y presión. Hilo ProcessTrace → cola acotada (1.024 eventos por sesión, descarte del más antiguo con contador) → clasificador puro → router por sesión. Si el cliente no lee, se descarta en el servicio, nunca se bloquea el hilo ETW. Las pérdidas de ETW (EventsLost, buffers perdidos) y de cola se muestran como estado "degradado", y degradan a Inferred cualquier clasificación de esa ventana.
Recuperación. El servicio se reinicia por política del SCM; el cliente reconecta con backoff y trata la reconexión como nueva sesión de monitorización (reinicia silenciamientos, requisito explícito). Una caída de cualquier componente no altera la resolución: el consumidor ETW no está en el camino de la consulta (E7 lo mide).
I. Matriz ponderada (0–10)
Puntuaciones de juicio a partir de la evidencia de D; la precisión de todas las opciones basadas en ETW queda limitada a 6 hasta cerrar GATE-001.
Criterio (peso)
A2
A3
A3'
A4
A5
Precisión (30 %)
6
6
6
5
4
Consumo (25 %)
8
7
7
6
5
Seguridad y mínimo privilegio (15 %)
3
8
6
5
1
Fiabilidad y compatibilidad (10 %)
6
8
8
7
2
Mantenibilidad (10 %)
6
7
7
8
2
Experiencia de usuario (5 %)
5
8
8
7
6
Distribución (5 %)
6
6
6
6
2
Total ponderado
6,00
6,95
6,65
5,90
3,40
Estado frente a gates
Excluida
Condicionada
Condicionada
Condicionada
Excluida
Justificación breve: A3 pierde en consumo frente a A2 por tener dos procesos residentes (se mide en R); A4 pierde en precisión porque el canal lleva menos datos extendidos y en seguridad por persistencia; A5 se puntúa solo para dejar constancia.
J. Stack tecnológico
Decisión
Propuesta
Alternativas descartadas y motivo
Lenguaje
Rust estable, toolchain fijada en rust-toolchain.toml
Requisito confirmado; C++/C# solo para experimentos auxiliares
Bindings Win32
windows-sys para ETW, servicio, pipes, tokens, ficheros y Win32 UI
windows añade wrappers y COM/WinRT que no hacen falta en el núcleo
Toasts nativos
windows (WinRT ToastNotificationManager) solo en el binario de bandeja y detrás de feature
Windows App SDK: runtime adicional
Consumidor ETW
FFI propia mínima sobre StartTraceW, EnableTraceEx2, OpenTraceW, ProcessTrace, TDH
ferrisetw: útil como referencia, pero arrastra superficie que no auditamos
UI
Win32 puro + Common Controls v6 (ListView, dialogs)
Tauri/WebView2, egui, Slint: runtime o GPU innecesarios para un tray
Async
Ninguno; hilos con canales acotados de std
Tokio no aporta nada a un consumidor bloqueante y una cola de mensajes
Errores
Enums de error escritos a mano en el núcleo; thiserror admisible (solo compile-time)
anyhow: oculta tipos en límites que queremos auditar
i18n
Catálogo en código: un enum Msg y un match exhaustivo por idioma, de modo que el compilador detecta traducciones ausentes
Fluent: más dependencias para dos idiomas
Configuración
TOML con serde + toml o formato clave=valor propio
Decisión pendiente (ADR-0011)
Instalador
WiX (MSI). Desde v6 sus binarios exigen la Open Source Maintenance Fee a quien genere ingresos (FireGiant)
Revisar licencia de uso antes de fijar versión
Crates. Un workspace con cinco miembros, cada uno con razón propia: core (clasificación, estados, parser de hosts, políticas; #![forbid(unsafe_code)]), win (toda la FFI y el único lugar con unsafe), y tres binarios: service, tray, hosts-writer. Sin más divisiones hasta que una de estas supere un tamaño que lo justifique.
K–M. Modelo de eventos, sesiones, notificaciones y editor de hosts
Todo estado vive en enums del núcleo con transiciones en una sola función por máquina; la interfaz solo representa estados que recibe.
K. Modelo de eventos
RawEtwEvent { provider, id, version, ts_qpc, pid, tid, start_key, sid?, ts_id?, payload }
  → Attributed { query_key, user: UserKey{sid, session_id}, process: ProcessKey{start_key, pid}, name, qtype, options, status, results }
  → Classified { evidence: Confirmed{signal} | Inferred{reasons} | Unknown{reason}, addrs: Vec<IpAddr> }
  → Notification { hostname_norm, addrs, process_name?, evidence, first_seen, count }
Caso del modelo (sección 7 del encargo)
Clasificación esperada
1 Hosts directo / 2 Hosts cacheado
Confirmed solo con señal E2; si no, Inferred
3 DNS directo / 4 DNS cacheado
Nunca alerta; descartado tras clasificar
5 Coincidencia DNS y hosts
Prueba crítica: sin señal E2 debe quedar Inferred, jamás Confirmed
6 Resolver interno de la app
Sin evento: no detectado
7 Otras fuentes locales (LLMNR, mDNS, NetBIOS)
Unknown o descarte; nunca hosts
8 Conexión directa por IP
No aplica
9 Varias IPv4/IPv6
Se notifica el conjunto; si solo una parte coincide con hosts, Inferred como máximo
10 Concurrentes
Correlación por hilo y Start Key, nunca por ventana de tiempo entre procesos
11 Fallidas
Sin alerta
12 Parcialmente observables (eventos perdidos, fuera de orden)
Degradar a Unknown
Normalización del hostname: minúsculas, sin punto final, forma A-label para IDN (punycode) y la U-label solo para mostrar. La agrupación de la cola usa la forma normalizada.
L. Sesiones y notificaciones
Máquina de la sesión de monitorización (en el cliente): Starting → Active → Suspended(reason) → Ended(reason). Cualquier Ended destruye mutes, cola, contadores e historial, y crea una sesión nueva al volver a Active.
Evento de Windows
Fuente
Transición
Bloqueo (Win+L, tiempo, Dynamic Lock)
WTS_SESSION_LOCK
Ended(Lock); nueva sesión al desbloquear
Cierre de sesión, apagado
WTS_SESSION_LOGOFF, WM_QUERYENDSESSION
Ended
Suspensión, hibernación
PBT_APMSUSPEND; respaldo: salto entre tiempo de interrupción sesgado y no sesgado
Ended(Sleep)
Reinicio de la app o del servicio
Arranque / pipe roto
Ended + nueva
Desconexión y reconexión RDP
WTS_REMOTE_DISCONNECT/CONNECT
Propuesta: Ended, por coherencia con el bloqueo (decisión pendiente)
Reinicio de Explorer
Mensaje registrado TaskbarCreated
Recrear el icono; la sesión sigue
Máquina del popup: Idle → Showing(hostname) → Idle. Un único popup visible. Cerrar sin silenciar devuelve a Idle y el hostname puede volver a aparecer en su siguiente resolución. Silenciar crea Mute{hostname, until} con 5, 15, 30 o 60 min, o UntilSessionEnd. Silencio global: GlobalMute{until} desde el tray.
Cola: agrupada por hostname normalizado, con contador saturado en u32::MAX. Resoluciones repetidas de un hostname ya en cola solo suben su contador y actualizan IPs y proceso. Un cambio de IP para el mismo hostname se marca como cambio dentro del mismo elemento.
No molestar. Para el popup propio, consultar SHQueryUserNotificationState y no mostrar si no devuelve QUNS_ACCEPTS_NOTIFICATIONS; en QUNS_QUIET_TIME, retener. Esa API no ve el "No molestar" de Windows 11, cuyo estado solo es legible vía WNF no documentado: se documenta como limitación y se ofrece, como alternativa, el modo de toasts nativos, que el propio Windows silencia. Los toasts requieren un acceso directo con AppUserModelID creado por el MSI.
Límites independientes (preliminares):
Estructura
Límite
Al saturar
Historial
100 eventos (requisito)
Descarta el más antiguo
Cola de hostnames pendientes
50 hostnames
Descarta el más antiguo y muestra "+N omitidos"
Agregación por hostname
1 entrada, contador u32 saturado
—
Mutes por hostname
256
Rechaza el nuevo con aviso
Cola por sesión en el servicio
1.024 eventos
Descarta el más antiguo, estado degradado
M. Editor de hosts
Modelo sin pérdida. El fichero se lee como bytes, se detecta codificación (UTF-8 con o sin BOM, UTF-16 con BOM, ANSI de la página de códigos del sistema) y fin de línea. Cada línea es Entry{ip, names, comment, original}, Comment, Blank o Unparsed{original}. Solo se reescriben las líneas tocadas; todo lo demás, incluidos alias, tabulaciones y líneas no representables, sale byte a byte igual. La tabla hostname/IP muestra las entradas; las no representables se ven como bloque de solo lectura.
Protocolo de guardado (helper elevado, nunca el servicio):
1.  El tray envía al helper el contenido nuevo, el hash SHA-256 del fichero base y su File ID.
2.  El helper resuelve la ruta desde DataBasePath, abre etc\ y hosts sin seguir reparse points y rechaza si cualquiera es reparse point o si hosts tiene más de un enlace duro.
3.  Recalcula el hash bajo el mismo handle. Si difiere, devuelve Conflict con el diff y el tray pregunta antes de sobrescribir.
4.  Copia el original a %ProgramData%\<app>\backups\ (DACL solo Administradores y SYSTEM, rotación de 20), con FlushFileBuffers.
5.  Escribe un temporal en el mismo directorio, FlushFileBuffers, y lo sustituye con ReplaceFileW (conserva atributos y ACL del original; a verificar en E8).
6.  Relee y compara el hash con lo escrito. Si Defender ha revertido o puesto en cuarentena el fichero (SettingsModifier:Win32/HostsFileHijack se dispara con ciertos dominios de Microsoft, Microsoft), informar sin reintentar.
7.  Solo tras éxito, vaciar la caché con ipconfig.exe /flushdns por ruta absoluta de System32 (DnsFlushResolverCache no está documentada).
Cambios externos. El servicio vigila con ReadDirectoryChangesW y reconcilia por hash al despertar o al reconectar; emite HostsChanged{diff} a todas las sesiones con notificación independiente. Recuperación: "Restaurar copia" usa el mismo protocolo. El editor advierte siempre que hosts es global y afecta a todos los usuarios del equipo.
N–Q. Threat model, privilegios, privacidad, MSI y actualizaciones
El mayor riesgo no es el monitor sino el helper elevado y el actualizador: son las dos piezas que convierten un fallo en escalada de privilegios o en ejecución de código ajeno.
N. Threat model (STRIDE)
Amenaza
STRIDE
Vector
Control propuesto
Escalada local vía helper
E
Un proceso del usuario llama al helper con contenido o ruta arbitrarios
El helper no acepta rutas: solo resuelve hosts él mismo; arranca por UAC con consentimiento por operación; sin modo residente
Manipulación de hosts
T
Malware con admin, o el propio editor
Notificación independiente de cambios; el producto no impide cambios de admin (no es su modelo)
Manipulación de backups
T, E
Backups en carpeta escribible por el usuario restaurados por un proceso elevado
Backups solo en ProgramData con DACL Admin/SYSTEM; restaurar verifica hash del índice firmado localmente con HMAC de clave en el mismo directorio protegido
Abuso del servicio
E, I
Pipe abierto por otro usuario o proceso
DACL por SID, PIPE_REJECT_REMOTE_CLIENTS, comprobación de sesión; el servicio no acepta comandos que cambien estado global
Suplantación de IPC
S
Proceso que crea el pipe antes que el servicio
FILE_FLAG_FIRST_PIPE_INSTANCE en el servidor; el cliente verifica PID del servidor contra el SCM
DLL hijacking
E
DLL plantada junto al binario o en el PATH
Instalación en Program Files (solo admin escribe); SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) al inicio de cada binario; enlace solo con DLL de sistema
Path traversal y reparse points
T, E
etc\hosts sustituido por enlace a otro fichero del sistema
Apertura sin seguir reparse, rechazo de enlaces duros múltiples (M)
Carreras TOCTOU
T
Cambio entre comprobación y escritura
Operaciones por handle, hash bajo el mismo handle, ReplaceFileW
PID reuse
S, I
Notificación atribuida a otro proceso
Clave (Process Start Key, PID)
Exposición entre usuarios
I
Eventos de una sesión enviados a otra
Router por (SID, TS_ID); tests negativos multiusuario obligatorios
Saturación
D
Bucle de resoluciones para inundar la cola
Colas acotadas, descarte con contador; el popup agrupa por hostname
Compromiso de dependencias
T
Crate malicioso o comprometido
Política de dependencias (AD); lista corta, cargo-deny, revisión humana de cada alta
Compromiso de CI, Actions o Releases
T
Action comprometida, token con escritura, release reemplazada
Actions fijadas por SHA, permisos mínimos, entorno de release protegido, attestations, firma fuera de CI en v1.0
Manipulación de actualizaciones y downgrade
T
Manifiesto o paquete alterado; versión antigua vulnerable
Manifiesto firmado con versión monotónica y caducidad (Q)
Filtración de diagnósticos y telemetría
I
Hostnames, IPs, rutas o SIDs en un export
Redacción verificable (P)
Configuración manipulada
T
Otro proceso del usuario cambia la configuración
Configuración en AppData sin poder sobre seguridad: ningún valor de configuración relaja una barrera
Cambios maliciosos por contribuyentes o agentes
T
PR que debilita clasificación, tests o CI
CODEOWNERS en rutas críticas, revisión humana obligatoria, tests negativos que fallan si se relaja la regla (W)
O. Modelo de privilegios
Componente
Identidad
Privilegios
Nunca hace
Servicio
NT SERVICE\<app> como LocalService, SERVICE_SID_TYPE_RESTRICTED, privilegios requeridos explícitos (SeChangeNotifyPrivilege)
Habilitar DNS-Client en su sesión ETW, leer hosts
Escribir ficheros fuera de su estado, abrir red, instalar
Tray
Usuario, nivel de integridad medio
Ninguno
Elevar por sí mismo
Helper de escritura
Admin tras UAC, por operación
Escribir hosts y backups, ipconfig /flushdns, instalar actualización verificada
Quedarse residente, aceptar rutas del llamante
MSI
SYSTEM durante instalación
Registrar servicio, ACLs de ProgramData
Custom actions que ejecuten código descargado
E5 debe confirmar que LocalService con SID restringido puede iniciar la sesión ETW en tiempo real; si no, A3' con justificación en ADR.
P. Privacidad y telemetría
• Por defecto no sale nada del equipo salvo la comprobación de actualizaciones, que es desactivable y no envía identificadores.
• Telemetría desde v1.0, opt-in, solo contadores agregados: versión, build de Windows, horas activas, número de eventos por clase de evidencia, errores por código. Nunca hostnames, IPs, rutas de ejecutables ni contenido de hosts.
• Exportación de diagnóstico manual con vista previa byte a byte antes de guardar. Redacción: hostnames sustituidos por HMAC-SHA-256 con clave aleatoria por exportación que no se guarda (correlación dentro del export, imposible entre exports); IPs reducidas a clase (loopback, privada, pública, v4/v6); rutas a nombre de fichero con hash; SIDs y nombres de usuario eliminados.
• Verificable: tests de oro con un corpus de entradas sensibles que comprueban que ninguna aparece en la salida, y fuzzing del redactor.
Q. Instalación MSI y actualizaciones
• MSI per-machine si hay servicio (A3). Registra el servicio con reinicio por fallo, crea ProgramData\<app> con DACL, el acceso directo con AppUserModelID y el arranque del tray en el inicio de sesión (clave Run de HKLM). Desinstalación: detiene el servicio y conserva los backups salvo petición expresa.
• Antes de v1.0: sin instalación automática. El tray solo comprueba si hay versión nueva y abre la página de la release. El usuario verifica con gh attestation verify y con la firma minisign publicada. Así nunca se ejecuta con privilegios un paquete no autenticado.
• Desde v1.0: manifiesto update.json firmado con Ed25519 (minisign), clave privada fuera de CI y clave pública embebida. Contiene versión, SHA-256 del MSI, versión mínima soportada y fecha de caducidad. Se rechaza si la versión no es estrictamente mayor que la instalada (anti-downgrade) o si caducó (anti-freeze). El tray descarga; el helper, tras UAC, copia el MSI a ProgramData\<app>\updates (solo admin), verifica la firma sobre esa copia y solo entonces ejecuta msiexec. Un hash publicado junto al paquete no basta: quien reemplaza el paquete reemplaza el hash.
• Authenticode cuando haya presupuesto o vía OSS: reduce avisos de SmartScreen, pero no sustituye a la firma del manifiesto.
R–T. Benchmarking, PoC y criterios GO/NO-GO
La PoC es un arnés de medición, no un producto: un consumidor ETW de línea de comandos que vuelca eventos en JSON, un generador de escenarios y un comparador contra ground truth. Todo lo descrito aquí es diseñado, no ejecutado.
R. Metodología de benchmarking
• Entorno: VM dedicada por build, 4 vCPU, 8 GB, snapshot limpio, Defender activo, sin otras sesiones ETW de terceros. Cinco repeticiones; se compara la mediana.
• Medida de proceso: typeperf con \Process(<bin>)\Private Bytes, Working Set, Working Set - Private, % Processor Time, Thread Count, Handle Count, IO Data Bytes/sec cada segundo, para servicio y tray sumados. Context switches y wakeups con WPR (wpr -start CPU -start GeneralProfile) analizado en WPA.
• Carga: generador que resuelve nombres de hosts y de DNS a 1, 10, 100 y 1.000 resoluciones/s con mezcla 50/50, durante 10 min por nivel.
• Latencia: desde la marca de tiempo QPC del evento ETW hasta que el popup se pinta (marca QPC en el tray). Se publican P50, P95 y P99.
• Pérdida y saturación: contadores EventsLost y RealTimeBuffersLost de la sesión + contador de descarte de cola; se busca el nivel de carga donde aparece la primera pérdida.
• Hosts de 10, 1.000, 10.000 y 100.000 líneas: tiempo de parseo del editor y coste del reloj de cambios.
• Soak: 72 h con carga de 1 resolución/s, con bloqueo, suspensión y reinicio de Explorer programados; se buscan fugas de memoria y handles.
• Tamaños: .exe y .msi en release, con perfil de compilación decidido por estas medidas (opt-level, lto, codegen-units, panic).
• Coste de compilación se registra aparte y nunca se mezcla con el de ejecución.
• Regresiones: job nocturno en la VM de laboratorio (los runners de GitHub son demasiado ruidosos); falla si la mediana empeora más de un 10 % y más de un mínimo absoluto por métrica (p. ej. 1 MB, 0,1 % CPU).
Presupuestos preliminares (hipótesis para la primera medición, no datos): servicio en reposo ≤ 8 MB Private Bytes; tray ≤ 12 MB; CPU media en reposo indistinguible de 0 con ≤ 1 despertar/min por proceso; P95 evento→popup ≤ 250 ms a 10 res/s; cero pérdidas a 100 res/s; MSI ≤ 5 MB.
S. Diseño de la PoC (Fase 0)
Matriz de máquinas. Windows 10 22H2 (build 19045), Windows 11 23H2 (22631), 24H2 (26100) y 25H2 (26200), x64, todas con la última actualización acumulativa anotada con winver y Get-ComputerInfo. Windows Server 2025 solo como referencia de CI, nunca como sustituto.
Red de laboratorio. VM Linux con Unbound autoritativo para hosttrace.test (dominio reservado por RFC 6761) y log-queries: yes. Captura en el puente del hipervisor: tshark -i <puente> -f "port 53 or port 443" -w truth.pcapng. El log de Unbound y la captura son el ground truth de lo que salió por la red; el script de escenario es el ground truth de la intención.
Datos de prueba.
Nombre
En hosts
En DNS
Propósito
h-only.hosttrace.test
10.9.0.1
NXDOMAIN
Positivo puro
d-only.hosttrace.test
—
10.9.1.1
Negativo puro
same.hosttrace.test
10.9.2.2
10.9.2.2
Coincidencia deliberada (caso 5)
diff.hosttrace.test
10.9.3.3
10.9.3.4
Discrepancia
v6.hosttrace.test
fd00::33
fd00::34
IPv6
multi.hosttrace.test
10.9.5.1 y 10.9.5.2
10.9.5.1
Múltiples direcciones
block.hosttrace.test
0.0.0.0 y ::
10.9.6.1
Null address
Experimentos.
ID
Pregunta
Procedimiento
E1
¿Qué eventos y campos tiene el proveedor en cada build?
wevtutil gp Microsoft-Windows-DNS-Client /ge /gm:true /f:xml > dnsclient-<build>.xml; logman query providers Microsoft-Windows-DNS-Client; diff entre builds
E2
¿Hay una señal que separe hosts de DNS para la misma consulta?
Por cada nombre, caché fría y caliente: ipconfig /flushdns; logman create trace poc -ets -p Microsoft-Windows-DNS-Client 0xffffffffffffffff 0xff -o e2.etl; Resolve-DnsName <n>, Resolve-DnsName <n> -NoHostsFile, Resolve-DnsName <n> -DnsOnly; logman stop poc -ets; Get-WinEvent -Path e2.etl -Oldest. Comparar la secuencia completa de IDs y todos los campos, en especial bits altos de QueryOptions
E3
¿La caché marca el origen?
Get-DnsClientCache y, como experimento aislado, DnsGetCacheDataTable antes y después de cada escenario; ver si existe un campo o flag estable para las entradas de hosts
E4
¿Es fiable la atribución?
Arnés propio con EnableTraceEx2 y las propiedades EVENT_ENABLE_PROPERTY_SID, _TS_ID y _PROCESS_START_KEY. Escenarios: proceso normal, elevado, runas /user:labuser2, servicio (BITS, tarea programada como SYSTEM), dos sesiones con Fast User Switching, RDP, suplantación de usuario, 10.000 procesos cortos para forzar reutilización de PID
E5
¿Basta LocalService con SID restringido?
Servicio mínimo de prueba que abre la sesión en tiempo real; registrar el error exacto si falla
E6
¿Qué clientes son observables?
ping, curl.exe, PowerShell, .NET Dns.GetHostAddresses, Python socket.getaddrinfo, Node dns.lookup, Edge y Chrome con la política BuiltInDnsClientEnabled activada y desactivada, Firefox con network.trr.mode 0 y 3, DoH de Windows 11 activado
E7
¿El monitor es pasivo?
Latencia de 10.000 resoluciones con y sin sesión ETW; matar el consumidor a mitad de carga; verificar que no cambia ningún resultado ni aparece tráfico extra en truth.pcapng
E8
¿El editor conserva todo?
Escritura con ReplaceFileW sobre hosts con ACL, atributos, BOM y finales de línea variados; comparar icacls, atributos y bytes; prueba con Defender usando un dominio de la lista que dispara HostsFileHijack
Casos adicionales en todos los experimentos: modificación de hosts durante la carga, carga concurrente desde 8 procesos, suspensión y reanudación (psshutdown -d), hibernación (shutdown /h).
Métricas. Sobre eventos del alcance observable (usuario correcto y resolver del sistema):
• Precisión de Confirmed = Confirmed correctos / Confirmed emitidos.
• Recall = resoluciones por hosts clasificadas Confirmed / resoluciones por hosts reales observables.
• Cobertura = resoluciones observables / resoluciones totales del ground truth, por clase de cliente (E6).
• Atribución = eventos entregados a la sesión correcta / eventos entregados; y fugas = eventos entregados a otra sesión (debe ser 0).
T. Criterios GO / NO-GO / INDETERMINATE
Resultado
Condición (todas para GO; cualquiera para NO-GO)
GO
E2 encuentra una señal que da precisión de Confirmed = 100 % con al menos 2.000 pruebas negativas por build, incluidas 500 coincidencias deliberadas; recall ≥ 95 % en clientes observables; atribución sin fugas en E4; E5 positivo o A3' justificado; E7 sin efecto medible; las 4 builds validadas
NO-GO
En las 4 builds, hosts y DNS con coincidencia producen secuencias y campos indistinguibles y E3 no aporta flag estable: solo es posible Inferred. GATE-001 exige recomendar cancelar
INDETERMINATE
Hay señal pero solo en parte de las builds, solo con API no documentada o con varianza no explicada; o la atribución tiene fugas no resueltas. Se repite con más datos o se escala la decisión al propietario
Ausencia de evidencia no es imposibilidad: si E2 no encuentra señal, se documenta qué se probó antes de declarar NO-GO.
U–V. Auditoría de [external-reference] y matriz Adopt/Adapt/Reject
[external-reference] tiene una disciplina de CI y de decisiones por encima de la media, pero su premisa central («CI es el único revisor») no es trasladable a un producto cuyo fallo típico es un falso Confirmed o una fuga entre usuarios, que ningún test verde garantiza ausentes.
U. Auditoría
Referencia examinada. Rama main, commit [commit] (merge de la PR #642, 2026-12-02 21:15 +0100), workspace en versión 0.20.0, 903 commits. Clon anónimo consultado el 2026-12-03 a las 20:12 UTC. No se pudo usar la API de GitHub para este repositorio desde esta sesión: ningún ajuste del servidor (branch protection, rulesets, merge queue, private vulnerability reporting, secret scanning) está verificado.
Política declarada frente a control observado.
Política (fuente)
Control en el repositorio
Estado
dev y main protegidas, merge solo con los 4 jobs de ci.yml y por merge queue (AGENTS.md)
ci.yml define merge_group y documenta que los nombres de job son los checks requeridos
Declarado; configuración del servidor no verificable
Ficheros de seguridad requieren aprobación humana (AGENTS.md)
.github/CODEOWNERS cubre barreras del core, secretos, SSH, plugins, actualizaciones, deny.toml, workflows y el propio CODEOWNERS, con dos propietarios
Fichero presente; obligatoriedad depende de una regla del servidor no verificable. No cubre AGENTS.md, CONTRIBUTING.md, SECURITY.md, docs/adr/ ni Cargo.toml/Cargo.lock
«No unsafe salvo FFI justificada» (AGENTS.md)
[workspace.lints.rust] unsafe_code = "forbid", [lints] en los 19 manifiestos; 0 apariciones de unsafe  en .rs
Control técnico más estricto que la política
«Un test omitido no cuenta» (AGENTS.md, CONTRIBUTING.md)
Los tests sin servidor hacen eprintln!("... skipped") y return (p. ej. crates/[external-reference]-core/tests/agents_engines.rs:112): cargo los informa como passed
Política sin control; el job de Windows es requerido y omite casi todas las integraciones
Versiones fijadas (comentario en ci.yml)
Actions por SHA con versión en comentario; Rust 1.99.1 en ci.yml, release.yml, smoke-windows.yml; --locked en todos los cargo
Controlado en CI; no hay rust-toolchain.toml, así que local y CI pueden divergir
Permisos mínimos
ci.yml: contents: read; release.yml: permissions: {} y contents: write solo en jobs de tag
Controlado
Ensayo de release sin secretos (release.yml)
Jobs rehearsal-* solo en release-test/**, contents: read, sin secretos, config sin artefactos de actualización
Controlado
Tag = versión de app = versión de crates
Paso de release.yml que compara los tres y exige docs/releases/vX.Y.Z.md
Controlado
Actualizaciones firmadas (ADR-021)
Clave minisign en el secreto TAURI_SIGNING_PRIVATE_KEY, sin contraseña y sin entorno protegido en el workflow; comprobación de latest.json antes de publicar
Controlado, con clave de firma accesible a cualquier workflow con secretos
Cachés seguras
rust-cache con save-if solo en push
Controlado (evita envenenamiento de caché desde PRs)
Scripts de CI probados
needs-rust.test.sh, system-packages.test.sh, check-updater-manifest.test.mjs se ejecutan en el job Linux
Controlado
DCO (CONTRIBUTING.md)
196 de los últimos 200 commits sin merge llevan Signed-off-by; ningún workflow lo comprueba
Práctica mayoritaria, sin control visible
Commits firmados
0 de 200 con firma criptográfica (%G? = N)
No se practica
ADR aceptados no se editan (docs/adr/README.md)
ADR-021 contiene enmiendas fechadas dentro del texto; ADR-012 sigue diciendo que los push a dev no ejecutan CI y que el repositorio es privado, lo que ci.yml contradice
Divergencia entre política y práctica
Estados honestos de ADR
ADR-001, 003, 007, 010 siguen «Conditional (phase 0)» en v0.20
Buena práctica, pero condiciones sin cierre
SBOM, attestations, escaneo de secretos, Dependabot
No hay workflows ni ficheros para ninguno
Ausentes en el repositorio
Agent map
11 ficheros, 2.427 líneas; core.md 698
Muy completo, alto riesgo de quedarse desactualizado; no vi comprobación automática de referencias
CLAUDE.md
Contiene solo @AGENTS.md
Una única fuente de verdad: correcto
Feature e2e nunca en producción
Solo smoke-windows.yml la activa; ningún job de release la pasa
Por convención; no observé un bloqueo técnico en compilación
V. Matriz Adopt / Adapt / Reject
Práctica (fuente)
Beneficio
Riesgo / coste
Aplicabilidad y adaptación
Decisión
Contrato para agentes en AGENTS.md + CLAUDE.md que lo importa
Una sola fuente de reglas
Crece sin límite
Mantener por debajo de ~250 líneas; detalle en agent map
Adopt
«CI es el único revisor» (ADR-012)
Velocidad
Ningún humano ve la lógica de clasificación
CI obligatorio + revisión humana en rutas críticas
Reject
ADR con estado, alternativas y «revisit if» (docs/adr/)
Trazabilidad
Ediciones in situ
Supersede formal, sin enmiendas dentro del texto; check que impide editar ADR Accepted
Adapt
Estado Conditional hasta validar (ADR README)
Honestidad
Condiciones abiertas indefinidamente
Condición con experimento, fecha y responsable
Adapt
Agent map por componente
Localización rápida
Desactualización
Ficheros cortos con plantilla fija y check de enlaces
Adapt
CODEOWNERS sobre barreras, deps, workflows
Revisión humana dirigida
Lagunas
Añadir AGENTS.md, ADR, Cargo.lock, deny.toml, SECURITY.md
Adapt
Actions por SHA + versión en comentario
Supply chain
Actualizaciones manuales
Dependabot para Actions
Adopt
Permisos {} por defecto y por job
Mínimo privilegio
Ninguno
Igual
Adopt
Ensayo de release sin secretos
Release probada sin riesgo
Duplicación de pasos
Reusable workflow compartido para no duplicar
Adapt
Validación tag = versiones
Coherencia
Ninguno
Añadir versión del MSI
Adopt
Tests de scripts de CI en CI
Evita CI roto en silencio
Bajo
Igual
Adopt
Tests omitidos por variable con return
Simplicidad
Omitido = verde
Prohibido: #[ignore] con razón o fallo si falta el entorno en CI
Reject
Property tests con semilla fija en CI y largas fuera
Reproducible
Ninguno
Igual, con proptest
Adopt
Merge queue y dos ramas dev/main
Escala a muchos agentes
Coste para un mantenedor
Trunk con main única; queue solo si hay concurrencia real
Reject (por ahora)
Plane + MCP para tareas
Integración con agentes
Otro sistema y credenciales
GitHub Issues + Projects
Reject
cargo-deny con fuentes cerradas y licencias
Supply chain
Excepciones eternas
Excepciones con fecha de caducidad y revisión mensual
Adapt
Clave de firma de updates como secreto sin contraseña
Automatización
Robo de la clave = updates maliciosos
Firma fuera de CI o en entorno protegido
Reject
Stack Tauri, React, Tokio, SQLite, MCP, plugins
—
Peso
No aplica a un tray
Reject
W–AG. Engineering governance
CI decide si algo puede entrar; una persona decide si algo crítico debe entrar. Con un único mantenedor humano, eso solo funciona si los agentes trabajan con una identidad de GitHub distinta: así el mantenedor puede ser revisor obligatorio de sus PR.
W. Modelo de gobernanza
Capa
Quién o qué
Alcance
Autor
Agente (cuenta bot o GitHub App) o humano
Cualquier cambio en su rama
Puertas automáticas
ci.yml (fmt, clippy, tests, deny, enlaces de docs, tests de scripts)
Todo PR; checks requeridos por Ruleset
Revisión humana
Mantenedor, vía CODEOWNERS
Componentes críticos (AC) y cualquier PR de agente que toque core/classify, core/attribution, IPC, helper, updater, workflows, dependencias, AGENTS.md, ADR
Controles compensatorios
Tests negativos que fallan si se relaja una regla; «tripwire tests» que fijan los criterios de Confirmed; diff de deny.toml y Cargo.lock comentado por un bot
Reducen lo que el humano debe leer, no lo sustituyen
CI no demuestra ausencia de vulnerabilidades: demuestra que lo probado sigue pasando.
X. Contrato AGENTS.md (estructura propuesta)
1.  Lectura obligatoria: docs/architecture.md, docs/adr/README.md, el fichero del agent map del componente. Si un cambio contradice un ADR Accepted, no se hace: se propone un ADR nuevo.
2.  Límites del trabajo: solo el alcance del issue asignado; el trabajo descubierto se abre como issue nuevo. Prohibido tocar sin issue propio: workflows, deny.toml, AGENTS.md, CODEOWNERS, ADR aceptados.
3.  Invariantes de seguridad (no negociables): el monitor no llama a APIs de resolución; nada sin SID y sesión verificados llega a una sesión; Confirmed solo con las cinco condiciones de F; el servicio no escribe hosts ni instala; ningún valor de configuración relaja una barrera; hostnames, IPs, rutas y contenido de hosts nunca en logs ni telemetría.
4.  Reglas de Rust: unsafe solo en el crate win, cada bloque con comentario // SAFETY:; sin unwrap/expect/panic! en rutas operativas (lint de clippy); match exhaustivo sin _ => sobre enums propios; estados como enums con transiciones en una función; colas acotadas; handles con RAII.
5.  Dependencias: ninguna nueva sin issue propio, justificación y aprobación humana.
6.  Errores: tipos propios por crate; nada de anyhow; todos los errores de Win32 conservan el código.
7.  Pruebas obligatorias por tipo de cambio (tabla en AE) e informe explícito en la PR: ejecutadas, omitidas y no ejecutadas, con motivo.
8.  Prohibiciones: debilitar o borrar tests, rebajar umbrales, añadir #[ignore] sin issue, cambiar CI para ponerlo en verde, declarar como hecha una prueba omitida.
9.  Definition of Done (AF) y plantilla de PR.
10.  Ramas y PR: una tarea, una rama agent/<issue>-<slug> desde main; PR pequeña; Conventional Commits; Signed-off-by.
11.  Limitaciones: todo lo que no se pudo probar (p. ej. una build de Windows no disponible) se escribe en la PR y en docs/ si persiste.
12.  Cambios arquitectónicos: solo vía ADR nuevo en estado Proposed.
Idioma. Código, comentarios, commits, ADR y documentación del repositorio en inglés (contribución internacional, mejor rendimiento de herramientas). La interfaz se entrega en inglés y español desde v0.1, y el catálogo español lo revisa un humano.
Y. Metodología ADR
Plantilla docs/adr/NNNN-title.md con: Context, Decision, Status (Proposed, Conditional, Accepted, Rejected, Superseded), Alternatives, Evidence (Doc/Exp/Hip con enlaces), Consequences, Security implications, Validation (experimento o test que la prueba), Conditions for reconsideration, Supersedes, Superseded by, Date.
Reglas: un ADR Accepted solo cambia en Status y Superseded by; un check de CI compara el resto del fichero con su versión en main. Nada pasa a Accepted sin cumplir su Validation. Conditional lleva experimento, responsable y fecha límite.
ADR inicial
Decisión
Estado propuesto
0001
Rust como lenguaje
Accepted (requisito)
0002
Modelo de evidencia Confirmed/Inferred/Unknown y sus condiciones
Proposed
0003
Fuente de detección: ETW DNS-Client
Conditional (E1–E3)
0004
Arquitectura A3: servicio + tray + helper
Conditional (E4, E5, E7)
0005
Modelo de privilegios y SID de servicio restringido
Conditional (E5)
0006
IPC por named pipe por sesión
Proposed
0007
Protocolo de escritura de hosts y backups
Conditional (E8)
0008
Modelo de notificaciones y sesión de monitorización
Proposed
0009
Actualizaciones: manual antes de v1.0, manifiesto firmado después
Proposed
0010
Telemetría y redacción de diagnósticos
Proposed
0011
Configuración e i18n
Proposed
0012
windows-sys y FFI propia de ETW
Proposed
0013
Instalador MSI per-machine y herramienta
Proposed (pendiente licencia WiX)
0014
Gobernanza: puertas de CI + revisión humana crítica
Proposed
0015
Licencia del proyecto
Pendiente del propietario
Z. Agent map y fuentes de verdad
docs/agent-map/<componente>.md, uno por crate o binario (5 ficheros), cada uno con secciones fijas: Responsibilities, Invariants (enlazan a tests por nombre), Contracts, Dependencies, Security boundaries, Tests, ADRs, Files, Common mistakes, Validation. Máximo ~150 líneas; si crece, el componente es demasiado grande. Un script de CI comprueba que cada ruta, test y ADR citado existe.
Información
Fuente de verdad
Nunca en
Decisiones
docs/adr/
Issues, chats
Reglas de trabajo
AGENTS.md
CLAUDE.md (solo importa)
Estado del trabajo
GitHub Issues/Projects
Ficheros del repo
Versión
Cargo.toml del workspace
Docs
Qué trae cada release
docs/releases/vX.Y.Z.md
AGENTS.md
Comportamiento
Tests
Agent map (solo los enlaza)
Amenazas
docs/threat-model.md
—
AA. Git workflow
Opción
Valoración con un mantenedor
Trunk-based con ramas cortas sobre main
Elegida: menos ceremonia, cada PR verde es publicable
dev + main permanentes
Duplica merges y sincronizaciones sin beneficio a esta escala
Release branches
Solo cuando haya que parchear una versión anterior
• Ruleset sobre main: PR obligatoria, checks requeridos, 1 aprobación de CODEOWNER en rutas críticas, historial lineal, sin force push ni borrado, commits firmados.
• Merge: squash (un commit por tarea, legible en las notas de versión). GitHub firma los squash hechos desde la web, lo que satisface la regla de commits firmados.
• Ramas temporales: borrado automático al fusionar (aquí sí: no hay dev que proteger).
• Merge queue: no, hasta que haya varias PR concurrentes por día.
• Commits: Conventional Commits (feat:, fix:, docs:...) porque alimentan el changelog automáticamente.
• DCO frente a firma: Signed-off-by es una declaración legal de origen, no prueba quién hizo el commit; la firma criptográfica (SSH o GPG) prueba la identidad de la clave y no dice nada sobre derechos. Se usan las dos; el DCO se comprueba con un check.
• Tags firmados (git tag -s) y Ruleset de tags v* restringido al mantenedor.
• Un solo mantenedor: una aprobación propia no cuenta en GitHub. Si los agentes usan identidad propia, el mantenedor aprueba sus PR; las PR del propio mantenedor en rutas críticas requieren un periodo de enfriamiento de 24 h y una checklist de autorrevisión, y el riesgo residual se documenta.
AB. Gestión del trabajo
GitHub Issues + un GitHub Project; Plane se rechaza porque añade otro sistema, otras credenciales y otro servidor MCP sin resolver nada que Issues no resuelva para un mantenedor. Flujo: requisito → issue epic → issues de tarea con formulario → rama → PR que cierra el issue.
Formulario de tarea (campos obligatorios): Identificador (número del issue), Objetivo, Contexto, Alcance, Fuera de alcance, Restricciones, Criterios de aceptación, Pruebas requeridas, ADR relacionados, Definition of Done. Etiquetas: tipo, componente, critical, adr-needed, tamaño. El trabajo descubierto se abre como issue nuevo enlazado; nunca se añade a la PR en curso.
AC. CI/CD y quality gates
Workflow
Disparo
Jobs
Permisos
ci.yml
PR y push a main
fmt · clippy (target x86_64-pc-windows-msvc, --all-targets --locked -D warnings) · test en windows-2025 · test-core en Linux (núcleo sin Win32) · deny · docs (enlaces, agent map, ADR inmutables) · scripts (tests de scripts de CI)
contents: read
nightly.yml
Programado
Property tests y fuzzing largos con semilla registrada, cargo audit, benchmarks en VM de laboratorio (runner self-hosted aislado, solo schedule)
contents: read, issues: write para abrir incidencias
release-rehearsal.yml
Push a release-test/** y manual
Mismo reusable workflow de build que la release; MSI, SBOM y checks; artefactos 14 días
contents: read, sin secretos
release.yml
Tag v* firmado
Reusable build → attestations → draft → verificación → publicación
contents: write, id-token: write, attestations: write solo en jobs de tag; entorno release
Controles comunes: Actions por SHA con comentario de versión y Dependabot para actualizarlas; rust-toolchain.toml leído por CI (una sola fuente); --locked siempre; cachés guardadas solo en push a main; timeout-minutes en cada job; concurrency que cancela ejecuciones obsoletas salvo en main y tags; nunca pull_request_target; secretos solo en el entorno release; logs, dumps y ETL subidos como artefactos al fallar; secret scanning y push protection de GitHub activados; análisis estático de workflows (p. ej. zizmor).
Targets y features con check propio: x86_64-pc-windows-msvc en todos los crates; Linux solo para core (demuestra que no depende de Win32); el binario de bandeja con y sin la feature de toasts WinRT; el perfil release completo en el ensayo. Una feature de pruebas (test-hooks) nunca puede compilarse en release: compile_error! si coincide con not(debug_assertions) y el ensayo verifica el binario con un símbolo centinela.
Release: el job compara tag, Cargo.toml y ProductVersion del MSI; exige docs/releases/vX.Y.Z.md; genera SBOM CycloneDX; atesta .exe y .msi con actions/attest-build-provenance (nivel SLSA Build L2 por sí solo; L3 con reusable workflow, GitHub); publica como draft; un job independiente descarga, verifica attestations y sumas, y solo entonces publica.
AD. Software supply chain
• Política de dependencias: lista blanca pequeña (windows-sys, opcional windows, serde/toml si ADR-0011 lo decide, proptest y cargo-fuzz solo dev). Cada alta: issue, motivo, alternativas, licencia, mantenimiento, unsafe contado, aprobación humana.
• deny.toml: advisories con yanked = "deny"; licencias permitidas compatibles con la licencia elegida; unknown-registry y unknown-git en deny; wildcards = "deny"; multiple-versions = "warn". Cada excepción con reason, issue y fecha de caducidad; un script falla si alguna caducó.
• RustSec: cargo-deny en cada PR y cargo audit nocturno sobre main.
• Reproducibilidad: fijar dependencias no es reproducir. Se aplica --remap-path-prefix, /Brepro del linker de MSVC y SOURCE_DATE_EPOCH donde se use; el ensayo compila dos veces y compara hashes. Hasta que coincidan, se declara «build con dependencias fijadas, no reproducible demostrada».
• Firma: antes de v1.0, firma minisign de los artefactos hecha fuera de CI por el mantenedor sobre artefactos atestados; desde v1.0, la misma clave firma el manifiesto de actualizaciones.
AE. Estrategia de testing
Nivel
Qué
Dónde
Unit
Clasificador, normalización, parser de hosts, máquinas de estado, redactor
core, Linux y Windows
Property
Hosts arbitrarios, Unicode/IDN, IPv4/IPv6, comentarios, alias, duplicados; secuencias de eventos incompletas, fuera de orden y con PID reutilizado; transiciones de estado y timeouts
proptest, semilla fija en PR, larga en nightly
Fuzz
Parser de hosts, decodificador de eventos, mensajes IPC malformados
cargo-fuzz nightly; corpus versionado
Regression
Un test por defecto corregido
Obligatorio en la PR del fix
Integration
Sesión ETW real, pipe con ACL, helper con fichero de prueba
Runner Windows; algunos requieren admin
E2E y smoke
Ejecutable real: arranca servicio, tray conecta, resolución de h-only.hosttrace.test, popup, silencio, cierre
VM de laboratorio Windows 10/11
Security
Casos negativos: otro usuario no recibe eventos, pipe rechaza cliente ajeno, helper rechaza reparse y enlaces, coincidencia DNS = hosts nunca Confirmed
Integration + VM
Performance y soak
Sección R
VM nocturna
Installer
Instalar, actualizar, reparar, desinstalar; ACL de ProgramData; servicio registrado
VM
Compatibility
Matriz de 4 builds
VM, antes de cada release
Reglas: los runners de GitHub son Windows Server y solo cuentan como «Server»; WSL no valida Win32. El informe de tests distingue passed, failed, skipped y not executed: los tests que requieren entorno usan #[ignore = "needs:<recurso>"] y el job correspondiente los ejecuta con --ignored; si el recurso falta, el job falla en lugar de pasar.
AF. Definition of Done
[ ] Criterios de aceptación del issue cumplidos y enlazados en la PR.
[ ] cargo fmt --all --check, cargo clippy --workspace --all-targets --locked -- -D warnings, cargo test --workspace --locked, cargo deny check en verde.
[ ] Tests nuevos, incluidos negativos, que fallarían sin el cambio.
[ ] Informe de pruebas: ejecutadas, omitidas, no ejecutadas y por qué.
[ ] Agent map y ADR actualizados si cambió un contrato.
[ ] Sin dependencias nuevas, o con aprobación registrada.
[ ] Revisión humana si toca una ruta crítica.
[ ] Textos de interfaz en inglés y español.
AG. Estructura del repositorio
Cargo.toml  Cargo.lock  rust-toolchain.toml  deny.toml
AGENTS.md  CLAUDE.md (solo "@AGENTS.md")  README.md  CONTRIBUTING.md
SECURITY.md  CODE_OF_CONDUCT.md  LICENSE  CHANGELOG.md
crates/core/          clasificación, estados, hosts, políticas (sin unsafe)
crates/win/           FFI: ETW, servicio, pipes, tokens, ficheros, UI
apps/service/  apps/tray/  apps/hosts-writer/
installer/            fuentes WiX y scripts de empaquetado
testing/              escenarios PoC, VM, Unbound, datos hosttrace.test
benchmarks/           arnés y baselines
scripts/              utilidades de CI (con sus tests)
docs/architecture.md  docs/threat-model.md  docs/privacy.md  docs/test-plan.md
docs/performance.md  docs/release-process.md  docs/adr/  docs/agent-map/
docs/releases/  docs/research/ (esta investigación y resultados de la PoC)
.github/CODEOWNERS  .github/ISSUE_TEMPLATE/  .github/pull_request_template.md
.github/workflows/  .github/dependabot.yml
CLAUDE.md aporta valor solo como puntero para que haya una fuente. No se crea docs/research/ hasta que haya resultados que guardar, ni benchmarks/ hasta que exista el arnés.
AH–AL. Roadmap, nombre y licencia, riesgos, decisiones y matriz de gobernanza
Nada después de la Fase 0 empieza sin que G0 dé GO; las duraciones son estimaciones de planificación para un mantenedor con apoyo de agentes, no compromisos.
AH. Roadmap condicionado
Cada rombo es una puerta con criterio de salida; la de la Fase 0 es la única que puede cancelar el proyecto.
AI. Nombre y licencia
Ninguno de estos nombres se ha comprobado frente a marcas registradas ni dominios. Antes de elegir: búsqueda en GitHub, crates.io, Microsoft Store, EUIPO y USPTO, y dominio .dev/.app.
Nombre
Claridad y relación
Pronunciación internacional
Observación
HostTrace
Alta
Fácil
Provisional; término genérico, probable colisión con herramientas de trazas
Hostlight
Alta («ilumina hosts»)
Fácil
Sin comprobar
HostLens
Alta
Fácil
«Lens» es muy común en nombres de producto
Hostmark
Media
Fácil
Sin comprobar
Hostward
Media
Media
Sin comprobar
Hostbeacon
Alta
Fácil
Largo
HostNotice
Alta y literal
Fácil
Poco distintivo para marca
Etcsight
Media (alude a etc\hosts)
Media
Original; poco evidente para usuarios domésticos
Nameglass
Media
Fácil
Original
Resolvescope
Media
Media
Largo
Lookaside
Baja
Fácil
Término técnico existente (lookaside list)
Hostora
Baja
Fácil
Distintivo, poco descriptivo
Licencia
Patentes
Uso comercial
Obligaciones
Encaje
MIT
Sin concesión expresa
Libre
Conservar aviso
Simple; norma en Rust junto con Apache
Apache-2.0
Concesión expresa y terminación por litigio
Libre
Aviso, NOTICE, indicar cambios
Mejor protección para contribuyentes y usuarios
MIT o Apache-2.0 (dual)
Elección del usuario
Libre
Las de la elegida
Convención del ecosistema; máxima compatibilidad (incluida GPLv2)
GPLv3
Concesión expresa
Permitido con copyleft
Distribuir fuente de derivados
Impide forks cerrados; reduce adopción corporativa
Todas las dependencias previstas (windows-sys, serde, toml, proptest) son MIT o Apache-2.0, compatibles con cualquiera de las cuatro. DCO funciona con todas. Recomendación técnica: dual MIT/Apache-2.0; la decisión es del propietario.
AJ. Registro de riesgos
ID
Riesgo
Probabilidad
Impacto
Mitigación
R1
No existe señal que distinga hosts de DNS
Media-alta
Cancelación (GATE-001)
Fase 0 acotada; decidir pronto
R2
La señal existe pero no está documentada y cambia con una actualización
Media
Confirmed falsos o ausentes
Lista blanca de builds; degradar a Inferred fuera de ella; test de canario por build
R3
Las 8 sesiones del proveedor ocupadas por EDR/Sysmon
Baja-media
Monitor no arranca
Estado visible y diagnóstico claro
R4
Usuario espera ver tráfico de Chrome/Edge
Alta
Percepción de fallo
Mensaje explícito de cobertura (G)
R5
Defender revierte o bloquea escrituras en hosts
Media
Editor parece fallar
Verificación posterior y mensaje específico
R6
Licencia de uso de WiX (OSMF)
Media
Coste o cambio de herramienta
Decisión antes de Fase 3
R7
Un solo mantenedor: revisión y continuidad
Alta
Defectos críticos sin revisar
Identidad separada para agentes, enfriamiento, CODEOWNERS
R8
Errores lógicos sutiles introducidos por agentes
Media
Falso Confirmed, fuga entre usuarios
Tests negativos e invariantes con revisión humana
R9
Robo de clave de firma
Baja
Actualizaciones maliciosas
Clave fuera de CI, offline, plan de rotación
R10
«No molestar» de Windows 11 no detectable
Alta
Popup inoportuno
Modo toast nativo; documentar
R11
Modern Standby no entrega PBT_APMSUSPEND
Media
Mutes no se reinician
Detección por salto de tiempo sesgado/no sesgado
R12
LocalService insuficiente para ETW
Baja-media
Más privilegio
E5; A3' con ADR
R13
Datos sensibles en diagnósticos
Baja
Privacidad
Redacción con tests de oro y vista previa
AK. Decisiones pendientes realmente bloqueantes
1.  ¿Se acepta una señal no documentada pero observada y validada por build como base de Confirmed? Bloquea la lectura del resultado de E2. Si la respuesta es no y no aparece una señal documentada, el resultado será NO-GO.
2.  Identidad separada de GitHub para agentes (bot o GitHub App). Bloquea el modelo de revisión de W.
3.  Licencia del proyecto. Bloquea la publicación del repositorio, no la PoC.
4.  Herramienta MSI tras revisar la OSMF de WiX. Bloquea la Fase 3.
No bloqueantes, con propuesta por defecto: reconexión RDP reinicia la sesión de monitorización; configuración en TOML; nombre definitivo.
AL. Matriz ponderada de engineering governance (0–10)
Criterio (peso)
G1 [external-reference] tal cual
G2 Propuesta adaptada
G3 Mínima (solo fmt, clippy, test)
Supply chain (25 %)
6
8
4
Testing (25 %)
7
8
4
Gobernanza del código (20 %)
5
8
3
Mantenibilidad y documentación (15 %)
7
7
5
Adecuación a agentes (10 %)
9
8
4
Complejidad operativa (5 %, más = más simple)
3
6
9
Total
6,35
7,75
4,20
G1 pierde en supply chain (sin SBOM ni attestations, clave de firma sin contraseña en CI) y en gobernanza (CI como único revisor, tests omitidos contados como superados). G2 conserva sus aciertos y cierra esas lagunas. Esta matriz no compensa GATE-001: con R1 materializado, G2 no tiene producto que gobernar.
Veredicto final
INDETERMINATE. La información disponible no permite afirmar ni negar que se pueda confirmar el origen hosts de una resolución concreta con las restricciones del proyecto.
1.  Viabilidad del producto: INDETERMINATE. GATE-002 a 005 tienen solución de diseño con API documentadas. GATE-001 no: Microsoft no documenta ningún campo de origen, y la única vía pasiva (eventos de DNS-Client) no ha demostrado distinguir una entrada de hosts de una respuesta DNS cacheada con el mismo nombre e IP. Tampoco hay evidencia de que sea imposible: no se ha examinado el manifiesto completo ni los bits altos de QueryOptions.
2.  Arquitectura candidata: CONDITIONAL GO. A3 (servicio LocalService, bandeja por sesión, helper elevado bajo demanda) es la única alternativa que no incumple GATE-002 ni GATE-004, con 6,95 sobre 10 en la matriz. Queda condicionada a E4, E5 y E7.
3.  Madurez de las prácticas de ingeniería propuestas: diseño completo (G2, 7,75 sobre 10), no ejecutado. Adopta de [external-reference] la disciplina de CI, permisos y ensayo de release; rechaza CI como único revisor y los tests omitidos contados como superados.
4.  Autorización para desarrollar la PoC: GO, limitada a la Fase 0 (E1–E8), un máximo de 3 semanas de trabajo y sin interfaz, instalador ni repositorio público.
5.  Autorización para implementar el producto: NO-GO hasta que G0 dé GO con los criterios de T. Si E2 y E3 solo permiten Inferred, GATE-001 obliga a recomendar la cancelación.
Una metodología excelente no convierte en viable un detector que no cumple su requisito eliminatorio; por eso la única inversión recomendada hoy es la que puede resolver GATE-001.
AM. Referencias
Consultadas el 2026-12-03. Documentación primaria de Microsoft y GitHub salvo donde se indica.
• Microsoft, DNS constants (opciones de consulta)
• Microsoft, DNS_QUERY_RESULT
• Microsoft, View the DNS Client Resolver Cache (hosts precargado)
• Microsoft, ENABLE_TRACE_PARAMETERS
• Microsoft, EnableTraceEx (permisos para habilitar proveedores)
• Microsoft, EVENT_EXTENDED_ITEM_PROCESS_START_KEY
• Microsoft, Configuring and Starting an Event Tracing Session (límite de 8 sesiones)
• Microsoft, WTSRegisterSessionNotification
• Microsoft, QUERY_USER_NOTIFICATION_STATE
• Microsoft, Secure DNS Client over HTTPS (DoH)
• Microsoft, Hosts file is detected as malware in Windows Defender
• GitHub, Artifact attestations
• Chromium, net/dns README (resolver integrado)
• FireGiant, WiX Open Source Maintenance Fee
• Terceros (evidencia experimental): winevt-kb, proveedor DNS-Client; gist sobre QueryResults del evento 3008; etw-dns
• [external-reference], commit [commit]: AGENTS.md, CONTRIBUTING.md, SECURITY.md, CODE_OF_CONDUCT.md, CLAUDE.md, Cargo.toml, Cargo.lock, deny.toml, .github/CODEOWNERS, .github/pull_request_template.md, .github/ISSUE_TEMPLATE/, .github/workflows/ci.yml, release.yml, smoke-windows.yml, needs-rust.sh, docs/architecture.md, docs/adr/ (README, 0012, 0021, 0060), docs/agent-map/, docs/releases/, scripts/, testing/
