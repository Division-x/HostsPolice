# Windows Hosts Resolution Monitor
## Independent Architecture, Feasibility & Engineering Governance Research v0.3

## A. Resumen ejecutivo

El presente informe evalúa la viabilidad técnica, arquitectura, seguridad, rendimiento y gobernanza de ingeniería para un monitor nativo en Rust de resoluciones del fichero `hosts` en Windows 10 22H2 y Windows 11 x64.

**Conclusión principal:** El proyecto obtiene un veredicto de **CONDITIONAL GO** exclusivamente para la ejecución de una Prueba de Concepto técnica (PoC) y **NO AUTORIZADO** para el desarrollo del producto hasta superar `GATE-001`.

1. **Cuello de botella crítico (`GATE-001`):** Windows carga el fichero `hosts` en la caché del servicio `Dnscache`. La documentación pública de Microsoft no garantiza un campo explícito e inmutable en el proveedor ETW `Microsoft-Windows-DNS-Client` que distinga de forma determinista una resolución servida desde una entrada de `hosts` en caché frente a una entrada DNS cacheada con idéntica IP. Sin validación experimental en la PoC, el mecanismo pasivo solo garantizaría inferencias, lo que activaría la cancelación obligatoria del proyecto.
2. **Arquitectura candidata:** Servicio de Windows de privilegios restringidos (consumidor ETW + monitor de `hosts` + broker de atribución de SID/sesión) desacoplado de un cliente ligero en el *system tray* por sesión de usuario mediante *Named Pipes* con ACL estrictas, más un helper elevado bajo demanda para el editor de `hosts`.
3. **Auditoría de [external-reference]:** En este entorno no existe acceso a red ni a GitHub para inspeccionar el commit actual de `[external-reference]`. En consecuencia, la auditoría distingue estrictamente entre prácticas de ingeniería evaluadas por su diseño estándar y controles específicos del repositorio que permanecen **no verificables** hasta su inspección directa mediante Git/GitHub CLI.

---

## B. Interpretación de requisitos

| Área | Requisitos obligatorios | Implicaciones técnicas clave |
|---|---|---|
| **Plataforma y Stack** | Windows 10 22H2 y Windows 11 x64; Rust; IPv4 e IPv6; APIs nativas; mínimas dependencias; MSI. | Excluye Electron, Tauri/WebView2, .NET y runtimes pesados. Uso directo de `windows` / `windows-sys` y Win32/COM nativo. |
| **Detección** | Procedencia verificable (`Confirmed` vs `Inferred`); pasividad absoluta; sin consultas DNS adicionales; notificar `localhost`/loopback/null. | Prohíbe sondas activas, servidores DNS locales proxy y *hooking* invasivo que altere el resolver. |
| **Atribución** | Exclusivamente usuario actual; descartar eventos sin atribución fiable; PID/proceso deseable pero opcional en UI. | Exige resolución de SID y Session ID resistente a reutilización de PID y aislamiento estricto entre sesiones (RDP, Fast User Switching). |
| **Notificaciones y Sesiones** | Popup propio (default) + Toast opcional; 1 popup visible; cola agrupada; historial 100 eventos en memoria; reinicio de silenciamientos por sesión de monitorización (incluyendo Win+L, suspensión, hibernación). | Requiere suscripción a `WTSRegisterSessionNotification` y eventos de energía (`RegisterPowerSettingNotification` / `WM_POWERBROADCAST`), además de detección de estado DND/pantalla completa. |
| **Editor de `hosts`** | Separado del monitor; tabla hostname/IP; backup automático; flush DNS tras guardar; detección de cambios externos; elevación UAC bajo demanda. | Escritura segura resistente a TOCTOU, *reparse points* y corrupción, preservando comentarios y codificación. |
| **Seguridad y Mantenimiento** | Mínimos privilegios; AppData; actualizaciones autenticadas (firma criptográfica en v1.0, manuales antes de v1.0); telemetría opt-in desde v1.0; diagnósticos anonimizados. | Prohíbe auto-actualizadores privilegiados no autenticados en pre-v1.0. |

---

## C. Requisitos eliminatorios

| Gate | Estado actual | Análisis de cumplimiento | Condición de paso |
|---|---|---|---|
| **GATE-001 — Procedencia verificable** | **INDETERMINATE** | La documentación oficial de Microsoft no define un contrato público estable para distinguir `hosts` vs caché DNS en ETW. | La PoC debe demostrar un marcador/secuencia verificable que diferencie `hosts` de DNS incluso cuando ambos devuelven la misma IP. Si solo hay inferencia → **Cancelar proyecto**. |
| **GATE-002 — Atribución al usuario** | **VIABLE (Condicionado)** | Viable mediante correlación de `ProcessId` + `CreateTime` + `OpenProcessToken` (`TokenUser` SID) desde un servicio con privilegios adecuados, filtrando por Session ID y SID del cliente conectado. | Validar en PoC con procesos elevados, no elevados, RDP, Fast User Switching y PID reuse. |
| **GATE-003 — Monitorización pasiva** | **VIABLE** | El consumo ETW y `ReadDirectoryChangesW` son estrictamente pasivos (solo lectura, sin inyección ni modificación de paquetes). | Verificar impacto cero en conectividad y cero consultas DNS emitidas por el monitor. |
| **GATE-004 — Seguridad** | **VIABLE** | Separación de privilegios: servicio con cuenta dedicada o mínimos privilegios, IPC autenticado por SID, editor elevado bajo demanda. | Superar threat model y pruebas negativas de seguridad (ACL, reparse points, IPC spoofing). |
| **GATE-005 — Plataforma** | **VIABLE (Condicionado)** | APIs Win32/ETW/WTS disponibles en Windows 10 22H2 y Windows 11 x64 con soporte IPv4/IPv6. | Validar en matriz real de builds (Win10 22H2, Win11 22H2/23H2/24H2) sin asumir equivalencia. |

---

## D. Investigación Windows Internals

> **Nota de rigor:** Se distinguen estrictamente las **APIs documentadas por Microsoft** de los **comportamientos internos observados experimentalmente** (no garantizados como contrato estable entre builds).

### 1. Resolución de nombres, `Dnscache` y fichero `hosts`
* **API pública (Documentada):** Las aplicaciones estándar invocan `GetAddrInfoW` / `GetAddrInfoExW` (`ws2_32.dll`) o `DnsQuery_W` / `DnsQueryEx` (`dnsapi.dll`).
* **Servicio DNS Client (`Dnscache`) (Documentado/Observado):** `dnsapi.dll` envía la consulta mediante RPC/ALPC al servicio `Dnscache` (`svchost.exe`). `Dnscache` mantiene la caché de resolución y lee `%SystemRoot%\System32\drivers\etc\hosts` al iniciar y cuando detecta modificaciones en el archivo.
* **Implicación crítica:** Cuando `Dnscache` está activo, las entradas de `hosts` residen en la caché del resolver. Una consulta a un nombre presente en `hosts` no provoca una lectura en disco del fichero `hosts` en ese instante. Si `Dnscache` está deshabilitado (escenario no estándar), `dnsapi.dll` lee `hosts` directamente en el proceso cliente.

### 2. Event Tracing for Windows (ETW) y `Microsoft-Windows-DNS-Client`
* **APIs documentadas:** `StartTraceW`, `EnableTraceEx2`, `OpenTraceW`, `ProcessTrace`, `ControlTraceW` y **Trace Data Helper (TDH)** (`TdhGetEventInformation`, `TdhGetProperty`) para decodificar esquemas dinámicamente sin hardcodear offsets.
* **Proveedor `Microsoft-Windows-DNS-Client`:** Existe en Windows 10/11 y emite eventos de ciclo de vida de consultas DNS desde `dnsapi.dll` (en el contexto del proceso solicitante) y desde `Dnscache`.
* **Limitación crítica:** Los Event IDs específicos, banderas internas de `QueryOptions` y la distinción exacta entre "hit de caché originado en `hosts`" frente a "hit de caché originado en DNS" **no constituyen una API pública documentada con garantía de estabilidad**. Deben inspeccionarse con TDH en la PoC en cada build objetivo.
* **Privilegios ETW:** Crear y consumir sesiones ETW en tiempo real para proveedores de sistema requiere pertenecer al grupo `Performance Log Users`, ser Administrador o ejecutarse como `SYSTEM`. Un proceso de usuario estándar no puede hacerlo sin elevación previa o servicio.

### 3. Windows Filtering Platform (WFP) y captura de red
* **Documentado:** WFP permite inspeccionar tráfico de red en capas ALE/Transport (UDP/TCP 53, DoT 853).
* **Evaluación:** WFP solo observa tráfico que sale a la red. Una resolución desde `hosts` **no genera tráfico de red**; por tanto, WFP solo puede demostrar ausencia de tráfico DNS (insuficiente según `GATE-001`) y requiere un driver en modo kernel (inaceptable por complejidad, riesgo de estabilidad y firma WHQL/EV).

### 4. Hooking e inyección de procesos
* **Evaluación:** Interceptar `ws2_32!GetAddrInfoW` o `dnsapi!DnsQuery_W` mediante DLL injection o detours permitiría ver llamadas y argumentos, pero:
  1. Viola el principio de monitorización pasiva y seguridad (`GATE-003`, `GATE-004`).
  2. Dispara falsos positivos masivos en EDR/antivirus.
  3. No resuelve por sí solo `GATE-001` (saber qué devolvió `GetAddrInfoW` no demuestra si `Dnscache` lo sacó de `hosts` o de caché DNS).
  4. Compromete la estabilidad de todos los procesos del sistema. **Rechazado.**

### 5. Monitorización del fichero `hosts`
* **API documentada:** `ReadDirectoryChangesW` (o `ReadDirectoryChangesExW`) sobre el directorio `%SystemRoot%\System32\drivers\etc\` filtrando por `FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_SECURITY`.
* **Comportamiento:** Permite detectar modificaciones externas de forma pasiva y con consumo casi nulo. No identifica de forma nativa el proceso escritor (aceptable por requisito de producto).

### 6. Resolutores alternativos y puntos ciegos
* **DoH (DNS over HTTPS):** Soportado nativamente en Windows 11 por `Dnscache` (observable vía ETW del cliente DNS) y de forma interna en navegadores (Chrome/Edge/Firefox). Los navegadores con DoH interno suelen consultar `hosts` por su cuenta o delegar según configuración, pudiendo eludir `dnsapi.dll`.
* **Cachés internas de aplicaciones:** Navegadores, JVM, Node.js y runtimes con caché propia resuelven una vez vía OS y luego sirven desde memoria propia (invisible para el OS).
* **Resolutores puros de lenguaje:** Ej. el resolver puro de Go o herramientas como `nslookup` (que consulta UDP 53 directamente sin usar `hosts`).
* **LLMNR, mDNS y NetBIOS:** Resueltos por proveedores distintos (`dnscache`/mDNS, `NetBT`), fuera del fichero `hosts`.

### 7. Sesiones, Energía y Notificaciones
* **Terminal Services (WTS):** `WTSRegisterSessionNotification` (`WM_WTSSESSION_CHANGE` con `WTS_SESSION_LOCK`, `WTS_SESSION_UNLOCK`, `WTS_SESSION_LOGON`, `WTS_SESSION_LOGOFF`, `WTS_REMOTE_CONNECT`, `WTS_REMOTE_DISCONNECT`).
* **Power Management:** `RegisterPowerSettingNotification` / `WM_POWERBROADCAST` (`PBT_APMSUSPEND`, `PBT_APMRESUMEAUTOMATIC`).
* **Notificaciones y DND:** `SHQueryUserNotificationState` (`QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE`, `QUNS_QUIET_TIME`). **Advertencia:** `SHQueryUserNotificationState` no refleja de forma consistente todos los modos modernos de *Focus Assist / Do Not Disturb* en Windows 10/11; requiere evaluación complementaria mediante WinRT (`UserNotificationListener` o consulta de estado WNF no documentada — esta última descartada por fragilidad).

---

## E. Matriz de mecanismos de detección

| Mecanismo | Evidencia de `hosts` (`GATE-001`) | Pasivo (`GATE-003`) | Atribución de usuario (`GATE-002`) | Seguridad/Estabilidad (`GATE-004`) | Veredicto |
|---|---|---|---|---|---|
| **ETW `Microsoft-Windows-DNS-Client` + TDH** | **Indeterminada** (requiere PoC para verificar distinción caché `hosts` vs caché DNS) | Sí | Alta (PID en eventos `dnsapi.dll` + correlación) | Alta (sin drivers, sin hooking) | **Candidato principal para PoC** |
| **Polling de caché DNS (`DnsGetCacheDataTable`)** | Insuficiente (no vincula resolución concreta ni proceso) | Sí (pero polling) | Nula | Alta | **Rechazado** |
| **WFP / Captura de red (PCAP)** | Insuficiente (solo observa ausencia de DNS) | Sí | Media (ALE) | Baja (requiere driver kernel) | **Rechazado** |
| **Hooking / DLL Injection en `ws2_32`/`dnsapi`** | Insuficiente por sí solo | **No** | Alta | **Muy baja** (EDR, crashes) | **Rechazado** |
| **Sysmon / Event Log DNS** | Insuficiente (Sysmon Event 22 no distingue `hosts` de DNS de forma garantizada) | Sí | Alta | Media (dependencia externa) | **Rechazado como motor** |
| **Monitorización de lectura de `hosts` (ETW FileIO / Minifilter)** | Insuficiente (`Dnscache` cachea `hosts`; no lee en cada consulta) | Sí | Nula (lee `Dnscache`, no la app) | Media/Baja | **Solo auxiliar** |

---

## F. Evidencia y atribución al usuario

### Modelo de clasificación de evidencia (sin porcentajes inventados)

1. **`Confirmed`:** Existe evidencia verificable emitida por el subsistema de resolución de Windows que vincula de forma directa la operación de resolución concreta con el origen `hosts` (ej. un evento/campo determinista validado en PoC que descarta origen DNS incluso ante colisión de IP) **y** el usuario originador está verificado.
2. **`Inferred`:** Se observa una resolución completada para un hostname presente en `hosts` con IP coincidente y ausencia de consulta de red observable, **pero** sin marcador determinista de origen `hosts` (ej. hit de caché ambiguo). Se etiqueta explícitamente como *Inferida* en UI/historial.
3. **`Unknown`:** Falta atribución de usuario, el evento está incompleto/truncado, o existe ambigüedad irresoluble. **Regla estricta:** `Unknown` se descarta y nunca genera alerta afirmando uso de `hosts`.

### Matriz de escenarios de resolución

| # | Escenario | Clasificación esperada | Notas de observabilidad |
|---|---|---|---|
| 1 | Resolución directa mediante `hosts` | `Confirmed` (si PoC valida marcador) / `Inferred` | Caso objetivo principal. |
| 2 | Resolución desde caché procedente de `hosts` | `Confirmed` (si PoC valida marcador) / `Inferred` | Caso más frecuente con `Dnscache` activo. |
| 3 | Resolución directa mediante DNS | Descartar (No `hosts`) | Presencia de transacción DNS en red/ETW. |
| 4 | Resolución desde caché procedente de DNS | Descartar (No `hosts`) | **Riesgo principal de falso positivo** si ETW no distingue origen de caché. |
| 5 | Coincidencia de hostname e IP entre DNS y `hosts` | `Confirmed` solo si hay marcador de origen; si no, `Unknown`/descartar | Prueba de fuego obligatoria en la PoC. |
| 6 | Resolución interna de aplicación (DoH propio, Go, caché app) | No observable (Falso negativo conocido) | Documentado como limitación de cobertura. |
| 7 | Otras fuentes locales (LLMNR, mDNS, NetBIOS) | Descartar | Deben distinguirse por proveedor/tipo de consulta. |
| 8 | Conexión directa por IP | Descartar | No involucra resolución de hostname. |
| 9 | Múltiples direcciones IPv4/IPv6 | `Confirmed` / `Inferred` (agrupando lista de IPs) | Parsear todos los registros A y AAAA devueltos. |
| 10 | Resoluciones concurrentes | Correlacionar por `ActivityId` + PID + TID + Hostname | Evitar cruce de resultados entre hilos. |
| 11 | Resoluciones fallidas (`NXDOMAIN`, error) | Descartar | Solo alertar resoluciones con resultado efectivo (incluyendo `0.0.0.0` / `::` si están en `hosts`). |
| 12 | Resoluciones parcialmente observables (pérdida de eventos ETW) | `Unknown` (Descartar) | Incrementar contador interno de eventos perdidos. |

### Mecanismo de atribución al usuario (`GATE-002`)
1. **Distinción solicitante vs emisor:** Priorizar eventos emitidos en el contexto del proceso solicitante (`dnsapi.dll`). Para eventos emitidos por `Dnscache`, exigir correlación explícita de `ActivityId` hacia el evento del solicitante; si no existe, clasificar como `Unknown` y descartar.
2. **Resolución de identidad (SID y Session ID):**
   * Obtener `HANDLE` con `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)`.
   * Verificar `GetProcessTimes` (`CreationTime <= EventTimeStamp`) para mitigar **PID reuse**. Si el proceso ya terminó antes de inspeccionarlo y no está en la caché de procesos vivos (mantenida opcionalmente mediante eventos de creación/terminación de procesos ETW `Microsoft-Windows-Kernel-Process` o tabla interna), descartar el evento.
   * Obtener `TokenUser` (SID) y `TokenSessionId` mediante `OpenProcessToken` + `GetTokenInformation`.
3. **Procesos elevados, servicios y multiusuario:**
   * Un proceso elevado del mismo usuario comparte el mismo `TokenUser` SID y `SessionId` → **Incluido** (el servicio tiene privilegios para leer su token; el cliente tray no elevado no podría hacerlo por sí solo).
   * Servicios del sistema (`SYSTEM`, `LOCAL SERVICE`, `NETWORK SERVICE`) tienen SIDs distintos al del usuario interactivo → **Descartados**.
   * RDP y Fast User Switching: El servicio enruta cada evento **exclusivamente** al cliente tray cuya conexión *Named Pipe* autentique el mismo `(User SID, Session ID)`.

---

## G. Limitaciones de cobertura

El producto debe documentar transparentemente las siguientes limitaciones estructurales:
* **Cachés internas de aplicaciones:** Navegadores (Chrome, Edge, Firefox) cachean resoluciones internamente; solo la primera resolución (o tras expirar su caché interna) atraviesa Windows.
* **DoH / DoT interno de aplicaciones:** Si un navegador resuelve nombres directamente contra un servidor DoH sin pasar por `dnsapi.dll`, el monitor no lo observará (y normalmente tampoco usará `hosts`, salvo implementación propia del navegador).
* **Resolutores personalizados:** Herramientas como `nslookup`, `dig`, o binarios Go con resolver puro que abren sockets UDP/TCP 53 directamente.
* **Procesos efímeros:** Procesos que nacen, resuelven y terminan en microsegundos antes de que el servicio pueda consultar su token (mitigable parcialmente manteniendo una tabla de procesos activos mediante eventos de ciclo de vida de proceso).
* **Eventos perdidos bajo saturación:** Bajo tormentas DNS extremas, los buffers ETW pueden descartar eventos; el sistema debe reportar degradación sin inventar alertas.

---

## H. Alternativas de arquitectura con diagramas

### Alternativa 1: Proceso único no privilegiado
* **Descripción:** Un único binario Rust en el *system tray* del usuario.
* **Fallo crítico:** Un usuario estándar no puede iniciar sesiones ETW de `Microsoft-Windows-DNS-Client` ni inspeccionar tokens de sus propios procesos elevados. Requiere ejecutar la UI como Administrador (viola `GATE-004`). **Descartada.**

### Alternativa 2: Proceso único + Helper privilegiado bajo demanda
* **Descripción:** El tray corre sin privilegios y lanza un helper UAC solo para editar `hosts`.
* **Fallo crítico:** Sigue sin poder consumir ETW de forma pasiva y continua sin privilegios elevados permanentes en el proceso de UI. **Descartada.**

### Alternativa 3: Servicio Windows + Cliente System Tray + Helper Editor (Candidata)
* **Descripción:**
  * **Servicio (`monitor-svc`):** Corre como servicio de Windows con mínimos privilegios posibles (evaluar cuenta de servicio dedicada en `Performance Log Users` vs `LocalService`/`SYSTEM` según requisitos reales de `OpenProcessToken` en PoC). Consume ETW, vigila `hosts`, realiza atribución de SID/Session ID y enruta eventos filtrados por usuario.
  * **Cliente Tray (`tray-ui`):** Corre sin privilegios en la sesión interactiva de cada usuario. Gestiona popup propio, notificaciones Toast, cola, silenciamientos, estado de sesión (Win+L, suspensión) y configuración en `%APPDATA%`.
  * **Editor elevado (`hosts-editor`):** Proceso independiente o modo elevado bajo demanda (UAC) que valida, crea backup, escribe `hosts` de forma atómica y ejecuta `DnsFlushResolverCache`.

```text
+-----------------------------------------------------------------------+
|                       SESIÓN DE USUARIO (No elevado)                  |
|                                                                       |
|  +-----------------------+          +------------------------------+  |
|  |   tray-ui (Rust)      |   UAC    |  hosts-editor (Elevado)      |  |
|  | - Popup / Toast       | -------> | - Validación & Diff          |  |
|  | - Cola & Silencios    |          | - Backup & Escritura segura  |  |
|  | - WTS / Power Events  |          | - Flush DNS Cache            |  |
|  +-----------+-----------+          +--------------+---------------+  |
|              | Named Pipe (ACL por SID)            |                  |
+--------------|-------------------------------------|------------------+
               v                                     v
+--------------------------------------+   +----------------------------+
|    monitor-svc (Windows Service)     |   | C:\Windows\System32\       |
| - ETW Consumer (DNS-Client + TDH)    |   | drivers\etc\hosts          |
| - ReadDirectoryChangesW (hosts)      |   +----------------------------+
| - Atribución PID -> SID + SessionID  |                 ^
| - Clasificador (Confirmed/Inferred)  |-----------------+ (Solo lectura)
+--------------------------------------+
```

---

## I. Matriz ponderada de arquitectura

*Criterio eliminatorio previo:* Alternativas 1 y 2 incumplen `GATE-002` / `GATE-004` (requieren UI elevada o no pueden leer ETW/tokens elevados). Solo la Alternativa 3 pasa a evaluación ponderada, **condicionada a la validación de `GATE-001` en la PoC**.

| Criterio | Peso | Alt 3: Servicio + Tray + Editor (0-10) | Ponderado | Evidencia / Justificación |
|---|---:|---:|---:|---|
| Precisión de detección | 30% | 6.0 *(Condicionado)* | 1.80 | *Incertidumbre:* Depende de si ETW supera `GATE-001` en PoC. |
| Consumo de recursos | 25% | 8.5 | 2.13 | *Hipótesis:* Rust nativo sin runtime; servicio + tray ligeros. |
| Seguridad y mínimos privilegios | 15% | 9.0 | 1.35 | *Documentado:* Aislamiento UI/Servicio, IPC con ACL por SID, editor aislado. |
| Fiabilidad y compatibilidad | 10% | 7.5 | 0.75 | *Documentado:* APIs Win32 estables; riesgo en cambios de esquema ETW entre builds. |
| Mantenibilidad | 10% | 8.0 | 0.80 | *Propuesta:* Núcleo puro desacoplado de Win32/UI. |
| Experiencia de usuario | 5% | 8.5 | 0.43 | *Propuesta:* Popup nativo ligero, sin UAC al iniciar sesión. |
| Distribución y despliegue | 5% | 7.5 | 0.38 | *Documentado:* MSI estándar instala servicio + registro de inicio de tray. |
| **Total** | **100%** | | **7.64 / 10** | **Condicionado a PoC (`GATE-001`)** |

---

## J. Stack tecnológico

* **Lenguaje:** Rust (edición 2021 o 2024 estable, toolchain fijada en `rust-toolchain.toml`).
* **Bindings de Windows:** `windows-sys` para FFI minimalista y compilación rápida en el motor de bajo nivel (ETW, TDH, tokens, Named Pipes, Win32) y/o `windows` únicamente donde las proyecciones COM/WinRT (ej. Toast notifications) aporten seguridad de memoria real sin inflar el binario.
* **UI nativa:** Win32 API directa (ventana personalizada para el popup y tabla `ListView` nativa para el editor y configuración) para evitar frameworks pesados.
* **Concurrencia:** Hilos OS nativos (`std::thread`) + canales acotados (`std::sync::mpsc::sync_channel` o `crossbeam-channel` si se justifica) + I/O overlapped de Windows. **No adoptar `tokio`** salvo que la PoC demuestre necesidad real; un servicio de eventos ETW + Named Pipe con pocos clientes no justifica el peso ni la complejidad de un runtime async completo.
* **Errores:** `thiserror` para errores tipados en librerías del núcleo; sin `anyhow` en lógica crítica para forzar manejo exhaustivo.
* **Serialización IPC / Config:** Protocolo binario simple o JSON acotado (`serde` + `serde_json` solo si el coste en tamaño/dependencias es aceptable; para IPC interno puede usarse un formato binario trivial con longitud prefijada y límites estrictos).
* **Internacionalización:** Catálogos estáticos compilados o archivos simples clave-valor (EN/ES desde v0.1), evitando frameworks pesados.

---

## K. Modelo de eventos

El núcleo (`core`) opera exclusivamente con tipos puros independientes de Windows:

* `ResolutionEvidence`: `Confirmed { source_proof }`, `Inferred { reason }`, `Unknown`.
* `ResolutionEvent`: `timestamp_utc`, `hostname`, `ips: Vec<IpAddr>`, `classification: ResolutionEvidence`, `process: Option<ProcessInfo>`, `user_sid_hash` (interno para enrutamiento).
* `HostsFileEvent`: `timestamp_utc`, `change_type` (`Modified`, `Replaced`, `Deleted`, `PermissionsChanged`), `diff_summary`.
* **Gestión de backpressure:** Canal acotado entre el hilo `ProcessTrace` de ETW y el procesador de eventos (ej. capacidad 1024). Si el canal se llena, descartar nuevos eventos sin bloquear el hilo ETW e incrementar un contador atómico `dropped_events`.

---

## L. Sesiones y notificaciones

### Máquina de estados de Sesión de Monitorización
* **Estados:** `Active`, `PausedByLock`, `PausedBySleep`, `GlobalMuted`, `ServiceDisconnected`.
* **Eventos que reinician TODOS los silenciamientos (por hostname y globales):**
  * `WTS_SESSION_LOGON`, `WTS_SESSION_LOGOFF`, `WTS_SESSION_LOCK` (Win+L).
  * `PBT_APMSUSPEND` (suspensión e hibernación).
  * Reinicio de `tray-ui` o reconexión tras reinicio de `monitor-svc`.
* **Eventos analizados adicionalmente:**
  * `WTS_SESSION_UNLOCK` / `PBT_APMRESUMEAUTOMATIC`: Reanudan monitorización con tabla de silenciamientos limpia.
  * `WTS_REMOTE_CONNECT` / `WTS_REMOTE_DISCONNECT` (RDP): Reinician silenciamientos al desconectar/reconectar para evitar ocultar alertas en una nueva sesión visual.
  * **Reinicio de `explorer.exe`:** Escuchar el mensaje registrado `TaskbarCreated` para recrear el icono del *system tray* sin reiniciar la sesión de monitorización ni perder el historial en memoria.

### Máquina de estados de Notificaciones y Colas
* **Límites independientes (en memoria, sin persistencia):**
  * Historial: máximo **100 eventos** (buffer circular FIFO).
  * Cola de notificaciones pendientes: máximo **50 hostnames únicos** agrupados (si se satura, agrupar en contador de desbordamiento).
  * Silenciamientos activos: máximo **200 entradas** (evitar crecimiento ilimitado en memoria).
* **Flujo del Popup propio (predeterminado):**
  * Un único popup visible simultáneamente; permanece visible hasta cierre manual.
  * Si llegan resoluciones repetidas del mismo hostname mientras el popup está visible o en cola, incrementa el contador (`xN`) sin duplicar entradas.
  * **Cerrar sin silenciar:** Muestra el siguiente hostname de la cola; una nueva resolución del hostname cerrado volverá a alertar.
  * **Silenciar (5, 15, 30, 60 min o sesión):** Registra expiración en memoria, descarta pendientes de ese hostname y avanza la cola.
  * **Modo No Molestar / Pantalla completa:** Consultar `SHQueryUserNotificationState` antes de mostrar popup; si está ocupado, encolar sin interrumpir y mostrar al volver a estado normal (o indicar en el icono del tray).

---

## M. Editor de hosts

1. **Separación estricta:** El editor no forma parte del proceso de monitorización. Se lanza sin privilegios para lectura/edición en borrador y solicita elevación UAC únicamente al confirmar **Guardar**.
2. **Preservación de formato:** Parser lossless (AST basado en líneas) que conserva comentarios (`#`), líneas en blanco, alias múltiples en una línea, codificación (UTF-8 / UTF-8 con BOM / ANSI) y saltos de línea (`CRLF`/`LF`). Las líneas no representables en tabla simple (ej. sintaxis corrupta) se preservan intactas y se marcan como solo lectura en la UI.
3. **Escritura segura y atomicidad:**
   * Verificar que `%SystemRoot%\System32\drivers\etc\hosts` y su directorio padre no son *reparse points* ni enlaces simbólicos (`FILE_FLAG_OPEN_REPARSE_POINT` + comprobación de atributos).
   * Calcular hash SHA-256 al abrir. Antes de escribir, re-leer y comparar hash; si cambió externamente, mostrar diff y pedir confirmación explícita (mitigación de escritura concurrente).
   * Crear backup automático con timestamp en una ruta protegida con ACL de Administrador antes de sobrescribir.
   * Escribir preservando ACLs y atributos originales del fichero `hosts` (evitar `MoveFileEx` si altera permisos heredados o dispara bloqueos con `Dnscache`/antivirus; validar estrategia de reemplazo seguro con handle bloqueado y rollback ante fallo).
   * Tras guardar con éxito, invocar `DnsFlushResolverCache` (o `ipconfig /flushdns` si se prefiere API documentada, dado que `DnsFlushResolverCache` es una API no documentada de `dnsapi.dll`).

---

## N. Threat Model (STRIDE)

| Amenaza | Categoría STRIDE | Vector de ataque | Mitigación obligatoria |
|---|---|---|---|
| **Escalada local de privilegios vía IPC** | Elevation of Privilege | Usuario A envía mensajes manipulados al servicio para leer eventos de Usuario B o ejecutar acciones. | Named Pipe con `DACL` estricta; el servicio llama a `GetNamedPipeClientProcessId` / `ImpersonateNamedPipeClient` para extraer el SID y Session ID reales del cliente y solo envía eventos coincidentes. |
| **Abuso del editor elevado / Reparse points** | Tampering / EoP | Atacante sin privilegios coloca un symlink en `hosts` o en la carpeta de backup para sobrescribir archivos arbitrarios del sistema. | Abrir handles con `FILE_FLAG_OPEN_REPARSE_POINT`, verificar `FILE_ATTRIBUTE_REPARSE_POINT == 0`, validar ruta canónica (`GetFinalPathNameByHandleW`) y ubicar backups en directorio con ACL solo-Admin. |
| **DLL Hijacking** | Elevation of Privilege | Colocar una DLL maliciosa en el directorio de trabajo o PATH. | `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` al inicio de `main`, compilación estática de CRT cuando proceda, instalación en `Program Files` (protegido por ACL). |
| **PID Reuse** | Spoofing / Info Disclosure | Un proceso de Usuario A termina y su PID es reutilizado por Usuario B antes de consultar el token. | Comparar `GetProcessTimes().CreationTime` contra el timestamp del evento ETW; ante cualquier duda, descartar (`Unknown`). |
| **Compromiso de actualizaciones / Downgrade** | Tampering / EoP | MITM o compromiso de GitHub Releases sirve un MSI malicioso o una versión vulnerable. | Antes de v1.0: solo aviso de actualización manual (sin descarga ni ejecución automática). Desde v1.0: verificación de firma criptográfica (ej. Ed25519 con clave pública embebida + validación de versión monotónica creciente) antes de invocar `msiexec`. |
| **Filtración de datos en diagnósticos** | Information Disclosure | Usuario adjunta logs con hostnames internos, IPs corporativas o rutas con su nombre de usuario. | Exportación manual con anonimización verificable (hashing con salt efímero por exportación para hostnames/IPs, eliminación de usernames en rutas) y vista previa antes de guardar. |
| **Compromiso de Supply Chain / Agentes IA** | Tampering | Dependencia maliciosa en `crates.io` o PR generado por IA que introduce puertas traseras o debilita checks. | `Cargo.lock` obligatorio, `cargo-deny`, Actions fijadas por SHA, revisión humana obligatoria en componentes críticos (`CODEOWNERS`). |

---

## O. Modelo de privilegios

| Componente | Contexto de ejecución | Privilegios mínimos | Justificación |
|---|---|---|---|
| `monitor-svc` | Servicio Windows | Cuenta de servicio dedicada con `Performance Log Users` (o `SYSTEM` si PoC demuestra que `OpenProcessToken` sobre procesos elevados lo exige) | Consumir ETW y consultar SID de procesos del usuario. |
| `tray-ui` | Sesión interactiva del usuario | Usuario estándar (Medium IL, sin elevación) | Reducir superficie de ataque en la UI y parsing de configuración. |
| `hosts-editor` | Bajo demanda | Elevado (High IL vía UAC `requireAdministrator`) solo al guardar | Escribir en `System32\drivers\etc\hosts` y crear backups protegidos. |
| Instalador MSI | Instalación | Administrador (per-machine si instala servicio) | Registrar servicio Windows y binario en `Program Files`. |

---

## P. Privacidad y telemetría

* **Telemetría:** Desactivada por defecto (`opt-in` explícito) y pospuesta hasta v1.0.
* **Datos estrictamente prohibidos en telemetría:** Hostnames, direcciones IP, nombres o rutas de ejecutables, contenido de `hosts`, nombres de usuario o SIDs.
* **Datos permitidos (solo con opt-in):** Versión de la app, versión/build de Windows, arquitectura, contadores agregados de salud (ej. errores de inicialización ETW, eventos descartados por backpressure).
* **Diagnósticos anonimizados:** Exportación manual bajo petición del usuario. Reemplaza hostnames/IPs por tokens deterministas de sesión (`host_01`, `ip_01`) y redacta `%USERPROFILE%`. Incluye pruebas unitarias que verifican que ningún dato real sobrevive al exportador.

---

## Q. Instalación MSI y actualizaciones

* **Instalador MSI:** Construido con WiX Toolset v4/v5 (integrable en CI de Windows). Instala binarios en `Program Files`, registra el servicio Windows con recuperación automática y configura el inicio automático del `tray-ui` (clave `Run` o tarea programada al inicio de sesión).
* **Estrategia de actualizaciones:**
  * **Pre-v1.0:** Comprobación pasiva de versión (HTTPS contra endpoint de releases) que muestra un enlace al usuario para descarga e instalación manual. **Prohibida la auto-instalación privilegiada sin firma criptográfica.**
  * **v1.0+:** Manifiesto de actualización firmado criptográficamente (ej. Ed25519 / Minisign) verificado por la aplicación antes de descargar/ejecutar el MSI, independientemente de si se adquiere certificado Authenticode. Un simple hash SHA-256 publicado junto al MSI en el mismo repositorio **no** se considera autenticación suficiente.

---

## R. Metodología de benchmarking

No se establecen mediciones inventadas. Los siguientes son **presupuestos preliminares objetivo** sujetos a validación experimental en Windows 10 22H2 y Windows 11 x64 midiendo el conjunto (`monitor-svc` + `tray-ui`):

| Métrica | Presupuesto preliminar objetivo | Herramienta de medición |
|---|---|---|
| **Private Working Set (conjunto)** | Menos de 15 MB en idle | Performance Monitor / `GetProcessMemoryInfo` |
| **CPU en idle** | Menos de 0.1% promedio | WPR / PerfMon |
| **CPU bajo carga (100 res/s)** | Menos de 2% en 1 core | WPR / ETW benchmark harness |
| **Latencia de notificación (P95)** | Menos de 100 ms | Timestamps QPC end-to-end |
| **Handles / Threads** | Menos de 150 handles / Menos de 10 threads | Process Explorer / PerfMon |
| **Tamaño binario / MSI** | Menos de 5 MB (binarios) / Menos de 10 MB (MSI) | Build artifacts |
| **Soak test (24h)** | 0 fugas de memoria o handles; 0% pérdida en carga normal | Harness automatizado |

---

## S. Diseño detallado de la PoC

**Objetivo único:** Validar `GATE-001` (procedencia verificable) y `GATE-002` (atribución de usuario) antes de escribir UI, editor o instalador.

### Entorno de laboratorio reproducible
* **VMs:** 2 máquinas virtuales reales (no WSL, no Windows Server): Windows 10 22H2 x64 y Windows 11 23H2/24H2 x64.
* **DNS controlado:** Servidor DNS local de laboratorio (ej. CoreDNS o dnsmasq en otra VM/contenedor) con zonas de prueba (`poc.test`) y logging completo de consultas (ground truth independiente).
* **Entradas `hosts` de prueba:**
  * `127.0.0.1 only-hosts.poc.test`
  * `::1 only-hosts-v6.poc.test`
  * `0.0.0.0 null-hosts.poc.test`
  * `192.0.2.10 collision.poc.test` (también configurada en el DNS de laboratorio con la **misma IP** `192.0.2.10`).
  * `192.0.2.20 override.poc.test` (en DNS devuelve `192.0.2.99`, en `hosts` devuelve `192.0.2.20`).
* **Herramienta PoC:** Binario CLI mínimo en Rust que inicia una sesión ETW sobre `Microsoft-Windows-DNS-Client`, decodifica todos los campos mediante TDH (`TdhGetEventInformation`) y vuelca JSONL con `EventId`, `ProcessId`, `ActivityId`, `RelatedActivityId`, `TimeStamp` y todas las propiedades del payload.

### Matriz de experimentos
1. **Caché fría y caliente:** `ipconfig /flushdns`, resolver `only-hosts.poc.test`, `only-hosts-v6.poc.test`, `null-hosts.poc.test` y `dns-only.poc.test` vía `GetAddrInfoW` y `DnsQuery_W`. Repetir inmediatamente (caché caliente).
2. **Prueba de colisión (`GATE-001`):** Resolver `collision.poc.test` con la entrada en `hosts` y sin ella (solo DNS cacheado). Comparar bit a bit todos los eventos ETW emitidos.
3. **Modificación dinámica:** Añadir/modificar una entrada en `hosts` y medir cuándo `Dnscache` refleja el cambio.
4. **Atribución multiusuario (`GATE-002`):** Dos usuarios activos (Fast User Switching / RDP), procesos estándar y procesos elevados (`RunAs`), y script de estrés para provocar reutilización de PID.
5. **Navegadores y DoH:** Probar Chrome/Edge/Firefox con DoH activado y desactivado para documentar cobertura real.
6. **Suspensión y reanudación:** Suspender VM y verificar si la sesión ETW sobrevive sin pérdida silenciosa.

---

## T. Criterios GO / NO-GO

| Resultado | Criterio exacto | Acción |
|---|---|---|
| **GO** | `GATE-001` superado: existe evidencia determinista en ETW (o mecanismo pasivo equivalente) que distingue `hosts` de caché DNS incluso en `collision.poc.test` con 0 falsos positivos en Win10 22H2 y Win11. `GATE-002` superado con atribución fiable de SID/Session ID. | Autorizar diseño detallado e implementación de v0.1. |
| **NO-GO** | La PoC demuestra que los hits de `hosts` en caché son indistinguibles de hits de DNS en caché sin sondas activas ni hooking (solo inferencias posibles). | **Cancelar el proyecto** según requisito eliminatorio. |
| **INDETERMINATE** | Resultados inconsistentes entre builds de Windows o pérdida de eventos sin causa identificada. | Diseñar experimento de acotación adicional antes de decidir. |

---

## U. Auditoría del repositorio [external-reference]

> **Declaración de limitación de verificación (Regla 21):** En este entorno de ejecución no dispongo de acceso a red ni a la API de GitHub para descargar o leer `[external-reference]`. En cumplimiento estricto de las reglas de investigación, **no invento un commit SHA, fecha de consulta del repositorio ni contenidos de archivos no inspeccionados**.

* **Commit examinado:** `NO VERIFICABLE EN ESTE ENTORNO (sin acceso a red)`.
* **Estado de los archivos solicitados (`AGENTS.md`, `CLAUDE.md`, `Cargo.toml`, `deny.toml`, `.github/workflows/*`, `docs/adr/*`, `docs/agent-map/*`, etc.):** Pendientes de inspección directa.
* **Controles cuya activación real nunca puede verificarse solo leyendo el repo (incluso con `git clone`):** Branch protection rules, GitHub Rulesets activos, obligatoriedad real de aprobaciones de PR, Merge Queue y secretos configurados en GitHub Actions (requieren consulta autenticada vía `gh api` o permisos de administrador).

**Procedimiento reproducible para completar la auditoría antes de crear el repositorio:**
```bash
git clone --depth 1 [external-reference] /tmp/[external-reference]-audit
cd /tmp/[external-reference]-audit
git rev-parse HEAD
git log -1 --format="%H %ci"
ls -la AGENTS.md CLAUDE.md CONTRIBUTING.md SECURITY.md Cargo.toml deny.toml .github/workflows/ docs/
```

---

## V. Matriz Adopt / Adapt / Reject de prácticas de referencia

*Nota: Evaluadas como prácticas de ingeniería de referencia asociadas a la estructura solicitada de [external-reference], sujetas a verificación final tras ejecutar el comando de auditoría anterior.*

| Práctica | Objetivo | Riesgo / Coste | Aplicabilidad | Decisión |
|---|---|---|---|---|
| `AGENTS.md` como contrato de desarrollo | Alinear agentes IA y humanos en invariantes y DoD | Desactualización si duplica código | Muy alta | **Adopt** |
| `CLAUDE.md` | Instrucciones específicas para Claude | Duplicación con `AGENTS.md` | Media (solo como puntero corto a `AGENTS.md`) | **Adapt** |
| `docs/adr/` | Trazabilidad de decisiones arquitectónicas | Burocracia si se usa para cambios triviales | Muy alta | **Adopt** |
| `docs/agent-map/` | Mapa de responsabilidades y fronteras de seguridad | Deriva documental | Alta (mantener minimalista) | **Adapt** |
| `deny.toml` (`cargo-deny`) | Auditoría de licencias, vulnerabilidades y fuentes | Mantenimiento periódico de excepciones | Muy alta | **Adopt** |
| `.github/workflows/smoke-windows.yml` | Validar el ejecutable real en Windows | Runners de GitHub son Windows Server, no Win10/11 | Muy alta (complementar con VMs locales) | **Adapt** |
| Stack de app (Tauri/React/WebView2/Tokio/SQLite/MCP) | App multiplataforma rica | Viola requisitos de ligereza extrema y Win32 nativo | Nula | **Reject** |
| Herramientas externas (Plane, plugins) | Gestión compleja | Sobrecarga innecesaria para 1 mantenedor | Nula | **Reject** |

---

## W. Engineering Governance propuesta

* **Principio rector:** Gobernanza proporcional a un proyecto open source de seguridad/sistema mantenido inicialmente por una sola persona, asistido por agentes de IA.
* **Idioma:** Código, comentarios, commits, PRs, ADR y documentación técnica en **inglés**; interfaz de usuario y mensajes al usuario final en **inglés y español** desde la primera versión.
* **Componentes críticos:** Cualquier cambio en detección, atribución, IPC, privilegios, escritura de `hosts`, actualizaciones, CI/CD, `AGENTS.md` o `deny.toml` exige **revisión humana obligatoria** (un agente IA nunca puede auto-aprobar ni mergear cambios críticos). CI complementa pero **no demuestra ausencia de vulnerabilidades**.

---

## X. Contrato de desarrollo `AGENTS.md`

Estructura obligatoria del futuro `AGENTS.md`:
1. **Lectura obligatoria previa:** `docs/architecture.md`, `docs/threat-model.md` y los ADR relevantes al componente.
2. **Invariantes no negociables:** Pasividad absoluta (`GATE-003`), atribución verificada (`GATE-002`), no inventar evidencia (`GATE-001`), mínimos privilegios (`GATE-004`).
3. **Reglas de Rust:** Cero `unsafe` en el crate `core`; todo bloque `unsafe` en adaptadores Win32 debe llevar comentario `// SAFETY:` justificando invariantes; prohibido `.unwrap()`/`.expect()` en rutas operativas; RAII obligatorio para todos los `HANDLE`.
4. **Prohibiciones estrictas:** Prohibido debilitar tests, relajar `clippy` o saltar `cargo-deny` para lograr CI verde; prohibido declarar como ejecutadas pruebas que fueron omitidas (`skipped` != `passed`).
5. **Flujo de trabajo:** Una rama por tarea, commits pequeños, actualización de ADR si cambia la arquitectura, documentación explícita de limitaciones descubiertas.

---

## Y. Metodología ADR

Plantilla obligatoria en `docs/adr/NNNN-titulo.md`:
`Status` (`Proposed` | `Accepted` | `Deprecated` | `Superseded`), `Context`, `Decision`, `Alternatives`, `Evidence`, `Consequences`, `Security implications`, `Validation`, `Conditions for reconsideration`, `Supersedes`, `Superseded by`.

**Regla:** Ningún ADR pasa a `Accepted` antes de superar su validación. No se editan silenciosamente; se reemplazan mediante un nuevo ADR.

**ADRs iniciales propuestos:**
* `ADR-0001`: Mecanismo de detección y modelo de evidencia (`GATE-001`) *(Status: Proposed hasta fin de PoC)*.
* `ADR-0002`: Arquitectura Servicio + Tray + Editor elevado y modelo de privilegios.
* `ADR-0003`: Protocolo IPC por Named Pipes y atribución de usuario (`GATE-002`).
* `ADR-0004`: Escritura segura y parser lossless del fichero `hosts`.
* `ADR-0005`: Estrategia de actualizaciones autenticadas pre-v1.0 y v1.0+.

---

## Z. Agent map y documentación

`docs/agent-map/` contendrá archivos breves (1 por crate/módulo principal) con: Responsabilidad, Fronteras de seguridad, Invariantes, ADR aplicables, Tests asociados y Errores frecuentes.

**Fuente de verdad (sin duplicación):**
* Código y tipos Rust → Fuente de verdad de contratos internos.
* `docs/adr/` → Fuente de verdad del "por qué" arquitectónico.
* `docs/threat-model.md` → Fuente de verdad de amenazas y mitigaciones.
* `AGENTS.md` → Fuente de verdad de reglas de contribución.

---

## AA. Git workflow

* **Estrategia recomendada:** **Trunk-based development** sobre `main` con ramas cortas por tarea (`feat/`, `fix/`, `poc/`, `docs/`). Sin rama permanente `dev` (reduce fricción innecesaria). Ramas `release/vX.Y` solo si se requieren hotfixes post-v1.0.
* **Controles en GitHub:** GitHub Rulesets en `main` (sin force push, sin borrado, required status checks). Merge mediante **Squash and merge** para historial lineal limpio y eliminación automática de ramas temporales.
* **Realidad de un único mantenedor:** La regla de "aprobación de un segundo revisor" no es aplicable con 1 mantenedor; se compensa con PRs obligatorios (incluso propios), CI bloqueante y checklist de auto-revisión de seguridad en `.github/pull_request_template.md`.
* **Commits:** Conventional Commits (`feat:`, `fix:`, `sec:`, `docs:`). **DCO sign-off (`Signed-off-by`)** es una declaración legal de autoría, **no** una firma criptográfica; se recomienda además habilitar **Signed commits y Signed tags** (GPG o SSH) para integridad criptográfica.

---

## AB. Gestión del trabajo

* **Herramienta:** **GitHub Issues + GitHub Projects** (nativo, cero mantenimiento extra; se descarta Plane).
* **Plantilla de tarea:** Identificador, Objetivo, Contexto, Alcance, Restricciones, Criterios de aceptación, Pruebas requeridas, ADR relacionados y Definition of Done.
* **Alcance:** Cualquier trabajo descubierto fuera del alcance original se registra en un nuevo Issue; no se mezcla en la misma rama.

---

## AC. CI/CD y Quality Gates

* **Permisos mínimos:** `permissions: contents: read` por defecto a nivel de workflow; elevar solo en jobs específicos.
* **Seguridad de workflows:** Todas las GitHub Actions fijadas por **commit SHA completo** (nunca `@v4`). `timeout-minutes` y `concurrency` con cancelación de ejecuciones obsoletas. Separación estricta entre `ci.yml` (PRs, sin secretos) y `release.yml` (tags firmados).
* **Quality Gates en PR (`ci.yml`):**
  * `cargo fmt --all --check`
  * `cargo clippy --workspace --all-targets --locked -- -D warnings`
  * `cargo test --workspace --locked`
  * `cargo deny check`
  * Detección de secretos (ej. `gitleaks`).
* **Release Rehearsal (`release-dry-run.yml`):** Construye los mismos binarios y el MSI que una release real, valida coincidencia de versión entre tag, `Cargo.toml` y MSI, y ejecuta smoke tests, **sin permisos de publicación ni acceso a secretos de firma**.
* **Publicación (`release.yml`):** Genera Draft Release, SBOM (SPDX/CycloneDX), GitHub Artifact Attestations (build provenance) y release notes versionadas.

---

## AD. Software Supply Chain Security

* **`Cargo.lock`:** Versionado en el repositorio (proyecto con binarios).
* **Toolchain:** Fijada en `rust-toolchain.toml` (versión exacta de `rustc`, `clippy`, `rustfmt`).
* **`deny.toml`:** Solo fuentes `crates.io` oficiales; bloqueo de vulnerabilidades RustSec (`yanked`, `unmaintained` revisados); lista blanca de licencias compatibles (MIT, Apache-2.0, BSD, ISC, Unicode-3.0). Toda excepción debe tener fecha de caducidad y justificación.
* **Reproducibilidad:** Distinguir entre *compilación con dependencias fijadas* (`--locked`, objetivo desde día 1) y *builds reproducibles bit a bit* (objetivo secundario que requiere normalización de rutas, timestamps y toolchain WiX).
* **Divulgación responsable:** `SECURITY.md` con canal privado (GitHub Private Vulnerability Reporting) y tiempos objetivo de respuesta.

---

## AE. Estrategia de testing

* **Pirámide adaptada:**
  * **Unit tests:** Núcleo puro (`core`), parser de `hosts`, máquinas de estados, anonimizador.
  * **Property-based (`proptest`) y Fuzzing (`cargo-fuzz` / libFuzzer fuera de PR):** Entradas arbitrarias de `hosts` (Unicode/IDN, IPv4/IPv6, comentarios, alias, duplicados, archivos corruptos/gigantes), eventos ETW incompletos o fuera de orden, mensajes IPC malformados, PID reuse. Semillas reproducibles en CI.
  * **Integration & Security tests:** Pruebas negativas obligatorias (intento de conexión IPC desde otro usuario, symlink en `hosts`, eventos sin SID).
  * **Smoke tests en Windows (`smoke-windows.yml`):** Ejecución del binario real en runner Windows Server para validar arranque, CLI y cierre limpio.
  * **Matriz de validación real (VMs):** Pruebas manuales/automatizadas en **Windows 10 22H2 y Windows 11 x64** (recordatorio: Windows Server y WSL no validan el comportamiento del escritorio, DND ni sesiones interactivas).
* **Regla de reporte:** Distinguir siempre `passed`, `failed`, `skipped` y `not executed`. Un test omitido nunca cuenta como superado. Cada bug corregido exige un test de regresión.

---

## AF. Definition of Done (DoD)

Una tarea se considera terminada únicamente cuando:
1. Cumple todos los criterios de aceptación del Issue.
2. Supera todos los Quality Gates locales y de CI (`fmt`, `clippy`, `test`, `deny`) sin desactivar advertencias.
3. Incluye tests positivos y negativos (y test de regresión si es un bug).
4. Los bloques `unsafe` nuevos están aislados, justificados con `// SAFETY:` y revisados por un humano.
5. La documentación afectada (`docs/adr/`, `docs/agent-map/`, `CHANGELOG.md`) está actualizada.

---

## AG. Estructura del repositorio

Estructura proporcionada (sin sobrefragmentación):
```text
.
├── AGENTS.md
├── Cargo.toml                  # Workspace
├── Cargo.lock
├── rust-toolchain.toml
├── deny.toml
├── README.md / CONTRIBUTING.md / SECURITY.md / CODE_OF_CONDUCT.md / LICENSE / CHANGELOG.md
├── .github/
│   ├── CODEOWNERS
│   ├── pull_request_template.md
│   ├── ISSUE_TEMPLATE/
│   └── workflows/              # ci.yml, smoke-windows.yml, release-dry-run.yml, release.yml
├── crates/
│   ├── core/                   # Lógica pura: clasificación, parser hosts, máquinas de estados (0 unsafe)
│   ├── win-adapters/           # FFI Win32: ETW/TDH, tokens, Named Pipes, ReadDirectoryChangesW
│   └── protocol/               # Tipos IPC compartidos y validación estricta
├── apps/
│   ├── monitor-svc/            # Servicio Windows
│   ├── tray-ui/                # Cliente System Tray + Popup nativo
│   └── hosts-editor/           # Editor elevado bajo demanda
├── installer/                  # Proyecto WiX MSI
├── benchmarks/                 # Harness de rendimiento
├── testing/                    # Fixtures, scripts de laboratorio VM y fuzz targets
├── scripts/                    # Scripts auxiliares de CI/build
└── docs/
    ├── architecture.md
    ├── threat-model.md
    ├── privacy.md
    ├── performance.md
    ├── test-plan.md
    ├── release-process.md
    ├── adr/
    ├── agent-map/
    └── releases/
```

---

## AH. Roadmap condicionado al éxito de la PoC

* **Fase 0 — Technical PoC (Actual):** Validar `GATE-001` y `GATE-002` en VMs Win10/Win11. **Punto de decisión GO/NO-GO.**
* **Fase 1 — Fundación (v0.1):** Repositorio, CI/CD, `core`, `win-adapters`, servicio + tray mínimo con popup básico.
* **Fase 2 — Usabilidad y Editor (v0.2 - v0.5):** Cola agrupada, silenciamientos, sesiones (Win+L/suspensión), editor de `hosts` lossless con backup y flush DNS, i18n EN/ES, instalador MSI, avisos de actualización manual.
* **Fase 3 — Endurecimiento (v0.9):** Fuzzing intensivo, benchmarks, soak tests 24h, auditoría de seguridad, diagnósticos anonimizados.
* **Fase 4 — Producción (v1.0):** Actualizaciones con firma criptográfica, telemetría opt-in, documentación completa.

---

## AI. Propuestas de nombre y licencia

### Propuestas de nombre (12 candidatos)
*Nota: Disponibilidad jurídica y de marcas no comprobada; requiere verificación en registros y GitHub antes de elegir.*

1. **HostWatch** — Muy claro, pero alta probabilidad de colisión en GitHub.
2. **HostsLens** — Claro, sugiere inspección pasiva, buena pronunciación internacional.
3. **EtcHostsMon** — Muy técnico, inequívoco para sysadmins, menos amigable para usuarios domésticos.
4. **HostBeacon** — Sugiere alerta/notificación, fácil de pronunciar.
5. **LocalHostGuard** — Puede confundirse con un antivirus o firewall.
6. **HostsPulse** — Ligero, sugiere monitorización en tiempo real.
7. **NameOrigin** — Enfocado en la procedencia de resolución, menos obvio que es sobre `hosts`.
8. **HostsSentinel** — Claro en ciberseguridad, algo genérico.
9. **WinHostsMon** — Muy descriptivo de plataforma y función, estilo Sysinternals.
10. **HostSight** — Corto, memorable, alude a visibilidad.
11. **HostsEcho** — Original, pero menos descriptivo de la función.
12. **ResolveOrigin** — Preciso técnicamente, menos directo para usuarios domésticos.

### Comparativa de licencias

| Licencia | Uso comercial | Patentes | Copyleft | Compatibilidad ecosistema Rust |
|---|---|---|---|---|
| **MIT** | Permitido | Implícita (no explícita) | No | Máxima |
| **Apache 2.0** | Permitido | Concesión explícita + cláusula de represalia | No | Máxima |
| **MIT / Apache 2.0 (Dual)** | Permitido | Sí (vía Apache 2.0) | No | **Estándar del ecosistema Rust** |
| **GPLv3** | Permitido (con fuente) | Sí | Fuerte | Media (restringe reutilización en proyectos permisivos) |

**Recomendación:** **MIT / Apache 2.0 dual** (estándar en Rust, máxima adopción y protección de patentes) o **Apache 2.0** si se prefiere una sola licencia con cláusula explícita de patentes.

---

## AJ. Registro de riesgos

| ID | Riesgo | Impacto | Probabilidad | Mitigación |
|---|---|---|---|---|
| **R-01** | ETW `Microsoft-Windows-DNS-Client` no distingue caché `hosts` de caché DNS (`GATE-001`). | Crítico (Cancelación) | Alta | Ejecutar PoC antes de cualquier desarrollo. |
| **R-02** | Cambios silenciosos en Event IDs o esquemas ETW en futuras actualizaciones de Windows 11. | Alto | Media | Decodificación dinámica con TDH + matriz de pruebas en builds nuevas. |
| **R-03** | Falsos negativos por DoH interno y cachés de navegadores. | Medio | Alta | Documentar claramente limitaciones de cobertura en UI y docs. |
| **R-04** | Falsos positivos de antivirus/EDR por acceso a ETW y tokens de procesos. | Alto | Media | Cero hooking, binarios limpios, firma Authenticode a futuro. |
| **R-05** | `SHQueryUserNotificationState` ignora estados modernos de Focus Assist / DND. | Bajo/Medio | Alta | Validar en VMs y ofrecer silenciamiento global rápido en tray. |

---

## AK. Decisiones pendientes

1. **Bloqueante:** Resultado empírico de la PoC sobre `GATE-001` y `GATE-002`.
2. **Bloqueante para gobernanza:** Ejecutar la auditoría local de `[external-reference]` (ver Sección U) para contrastar sus archivos reales.
3. **De producto (propietario):** Selección final del nombre y de la licencia.
4. **Técnica (post-PoC):** Cuenta exacta del servicio Windows (`Performance Log Users` vs `SYSTEM`) según el mínimo privilegio que permita leer `TokenUser` de procesos elevados.

---

## AL. Matriz ponderada de Engineering Governance

*Esta matriz evalúa exclusivamente la madurez de las prácticas propuestas y **no compensa** la incertidumbre de `GATE-001`.*

| Criterio | Peso | Puntuación (0-10) | Ponderado | Justificación |
|---|---:|---:|---:|---|
| Seguridad de la cadena de suministro | 25% | 9.0 | 2.25 | Actions por SHA, `Cargo.lock`, `cargo-deny`, SBOM, firma en v1.0, sin auto-update inseguro pre-v1.0. |
| Calidad y cobertura de testing | 25% | 8.5 | 2.13 | Pirámide completa, property/fuzz testing, VMs reales Win10/11, prohibición de falsear resultados. |
| Gobernanza del código | 20% | 8.5 | 1.70 | Trunk-based, ADR estrictos, revisión humana en componentes críticos, DCO + commits firmados. |
| Mantenibilidad y documentación | 15% | 8.5 | 1.28 | Fuente única de verdad, `agent-map` ligero, sin sobrefragmentación de crates. |
| Adecuación al desarrollo con agentes IA | 10% | 9.0 | 0.90 | `AGENTS.md` con invariantes claros, prohibición de relajar tests, límites de `unsafe`. |
| Complejidad operativa | 5% | 8.0 | 0.40 | Proporcionada a 1 mantenedor (GitHub Issues/Projects, sin herramientas externas). |
| **Total** | **100%** | | **8.66 / 10** | **Madurez alta, lista para aplicar si la PoC supera `GATE-001`.** |

---

## AM. Referencias verificables

* **Microsoft Learn — Event Tracing for Windows (ETW):** `StartTraceW`, `EnableTraceEx2`, `OpenTraceW`, `ProcessTrace`, Trace Data Helper (`TdhGetEventInformation`, `TdhGetProperty`).
* **Microsoft Learn — Winsock & DNS API:** `GetAddrInfoW`, `GetAddrInfoExW`, `DnsQuery_W`, `DnsQueryEx`.
* **Microsoft Learn — Process & Security:** `OpenProcess`, `OpenProcessToken`, `GetTokenInformation` (`TokenUser`, `TokenSessionId`), `GetProcessTimes`, `GetNamedPipeClientProcessId`, `ImpersonateNamedPipeClient`, `SetDefaultDllDirectories`.
* **Microsoft Learn — File System & Sessions:** `ReadDirectoryChangesW`, `GetFinalPathNameByHandleW`, `WTSRegisterSessionNotification`, `RegisterPowerSettingNotification`, `SHQueryUserNotificationState`.
* **Rust & Supply Chain:** Documentación oficial de Cargo (`Cargo.lock`, Workspaces), `windows-rs` / `windows-sys`, `cargo-deny` (Embark Studios), RustSec Advisory Database, GitHub Docs (Artifact Attestations, Rulesets, Security Hardening for GitHub Actions).
* **Repositorio de referencia (pendiente de verificación directa en entorno con red):** `[external-reference]`.

---

## Veredicto final

### **VEREDICTO: CONDITIONAL GO**

**Justificación:** Existe una arquitectura candidata sólida, segura y ligera (Servicio Windows + Cliente Tray + Editor elevado en Rust), respaldada por un modelo de gobernanza de ingeniería maduro. Sin embargo, el requisito eliminatorio **`GATE-001` (Procedencia verificable)** no puede darse por demostrado únicamente con la documentación pública de Microsoft debido al funcionamiento en caché de `Dnscache`.

**Separación explícita de conclusiones:**

1. **Viabilidad del producto:** **INDETERMINATE** (depende exclusivamente de si la PoC demuestra distinción determinista entre caché de `hosts` y caché DNS).
2. **Arquitectura candidata:** **APROBADA CONDICIONALMENTE** (Alternativa 3: Servicio Windows + Tray no elevado + Editor elevado bajo demanda).
3. **Madurez de las prácticas de ingeniería propuestas:** **ALTA (8.66 / 10)**, con auditoría directa de [external-reference] pendiente de ejecución en entorno con acceso a GitHub.
4. **Autorización para desarrollar la PoC:** **AUTORIZADA** (alcance estrictamente limitado al diseño de la Sección S).
5. **Autorización para implementar el producto:** **NO AUTORIZADA** hasta que la PoC emita un resultado **GO** verificable para `GATE-001` y `GATE-002`.
