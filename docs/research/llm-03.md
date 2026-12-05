# Windows Hosts Resolution Monitor

## Independent Architecture, Feasibility & Engineering Governance Research v0.3

- **Fecha de investigación:** 4 de diciembre de 2026
- **Nombre provisional:** HostTrace
- **Plataforma:** Windows 10 22H2 y Windows 11 x64
- **Lenguaje:** Rust
- **Fase:** Investigación previa al desarrollo
- **Estado de arquitectura:** No aprobada

> Documento Markdown derivado del informe de investigación. Los diagramas se expresan en Mermaid; las referencias se presentan mediante enlaces convencionales. No se han ejecutado nuevos experimentos ni realizado una nueva auditoría del repositorio al convertir el informe.

## Índice

- [A. Resumen ejecutivo](#a-resumen-ejecutivo)
- [B. Interpretación de requisitos](#b-interpretación-de-requisitos)
- [C. Requisitos eliminatorios](#c-requisitos-eliminatorios)
- [D. Windows Internals](#d-investigación-de-windows-internals)
- [E. Mecanismos de detección](#e-matriz-de-mecanismos-de-detección)
- [F. Evidencia y atribución](#f-evidencia-y-atribución-al-usuario)
- [G. Cobertura](#g-limitaciones-de-cobertura)
- [H. Arquitecturas](#h-alternativas-de-arquitectura)
- [I. Matriz de arquitectura](#i-matriz-ponderada-de-arquitectura)
- [J. Stack](#j-stack-tecnológico)
- [K. Eventos](#k-modelo-de-eventos)
- [L. Sesiones e interfaz](#l-sesiones-interfaz-y-notificaciones)
- [M. Editor de hosts](#m-editor-de-hosts)
- [N. Threat model](#n-threat-model)
- [O. Privilegios](#o-modelo-de-privilegios)
- [P. Privacidad](#p-privacidad-y-telemetría)
- [Q. MSI y actualizaciones](#q-instalación-msi-y-actualizaciones)
- [R. Benchmarking](#r-metodología-de-benchmarking)
- [S. PoC](#s-diseño-detallado-de-la-technical-proof-of-concept)
- [T. GO / NO-GO](#t-criterios-go--no-go)
- [U. Auditoría [external-reference]](#u-auditoría-del-repositorio-[external-reference])
- [V. Adopt / Adapt / Reject](#v-matriz-adopt--adapt--reject)
- [W. Governance](#w-engineering-governance-propuesta)
- [X. AGENTS.md](#x-propuesta-de-contrato-agentsmd)
- [Y. ADR](#y-metodología-adr)
- [Z. Agent map](#z-agent-map-y-fuentes-de-verdad)
- [AA. Git workflow](#aa-git-workflow)
- [AB. Gestión del trabajo](#ab-gestión-del-trabajo)
- [AC. CI/CD](#ac-cicd-y-quality-gates)
- [AD. Supply chain](#ad-software-supply-chain-security)
- [AE. Testing](#ae-estrategia-de-testing)
- [AF. Definition of Done](#af-definition-of-done)
- [AG. Estructura](#ag-estructura-del-repositorio)
- [AH. Roadmap](#ah-roadmap-condicionado-al-éxito-de-la-poc)
- [AI. Nombre y licencia](#ai-nombre-y-licencia)
- [AJ. Riesgos](#aj-registro-de-riesgos)
- [AK. Decisiones pendientes](#ak-decisiones-pendientes)
- [AL. Matriz de governance](#al-matriz-ponderada-de-engineering-governance)
- [AM. Referencias](#am-referencias-verificables)
- [AN. Consolidación](#an-consolidación-de-las-tres-investigaciones-independientes)
- [Veredicto](#veredicto-final)

---

# A. Resumen ejecutivo

El principal riesgo del proyecto no reside en Rust, en el consumo de recursos, en la interfaz gráfica ni en la distribución mediante MSI. Reside en determinar si Windows expone información suficiente para demostrar la procedencia de una resolución de nombres concreta.

Microsoft documenta que las entradas del fichero `hosts` se incorporan a la caché del cliente DNS de Windows. Esto significa que una resolución servida desde caché no necesariamente procede de un servidor DNS, pero tampoco necesariamente procede de `hosts`. Véanse [DNS Queries and Lookups](https://learn.microsoft.com/en-us/windows-server/networking/dns/queries-lookups) y [Troubleshoot DNS Client Name Resolution Issues](https://learn.microsoft.com/en-us/troubleshoot/windows-client/networking/troubleshoot-dns-client-resolution-issues).

Existe un candidato razonable para investigar: **Event Tracing for Windows (ETW), combinado con los eventos del proveedor `Microsoft-Windows-DNS-Client` y mecanismos fiables de identificación de procesos y usuarios**.

Sin embargo, observar una resolución, su resultado, una coincidencia con `hosts` y la ausencia de tráfico DNS no constituye una demostración suficiente de procedencia. Por tanto, el producto no puede considerarse todavía técnicamente viable.

| Evaluación preliminar | Estado |
|---|---|
| Procedencia verificable de hosts | No demostrada |
| Monitorización pasiva | Candidato viable |
| Atribución fiable al usuario | Pendiente de pruebas |
| Implementación nativa en Rust | Viable |
| Compatibilidad Windows 10/11 | No validada |
| Desarrollo de la PoC | Recomendado |
| Implementación del producto | No autorizada |

La recomendación de partida es establecer una fase de investigación experimental con criterios eliminatorios objetivos. No desarrollar interfaces, instaladores ni funcionalidades secundarias hasta resolver el problema de procedencia. Paralelamente, se puede diseñar el modelo de gobernanza del futuro workspace sin asumir que el producto terminará desarrollándose.

# B. Interpretación de requisitos

| Subsistema | Responsabilidad | Riesgo |
|---|---|---|
| Detection Engine | Demostrar la procedencia de una resolución | Crítico |
| User Attribution | Identificar al usuario solicitante | Crítico |
| Desktop Application | Notificaciones, tray y configuración | Moderado |
| Hosts Management | Lectura, edición y vigilancia del fichero | Alto |

El editor de `hosts` es viable como funcionalidad independiente, pero su viabilidad no justifica continuar con el producto si el motor incumple GATE-001.

## B.1. Invariantes del producto

- Ninguna inferencia puede presentarse como una detección confirmada.
- Ningún evento de otro usuario puede llegar a la interfaz, historial, diagnósticos o telemetría.
- El monitor no genera consultas DNS.
- La pérdida de eventos no puede provocar clasificaciones positivas falsas.
- La aplicación no debe ser una dependencia funcional de la resolución de nombres de Windows.
- Las escrituras sobre `hosts` únicamente se realizan como consecuencia de una operación autorizada.
- Los silenciamientos y el historial de resoluciones permanecen exclusivamente en memoria.

## B.2. Clasificación de evidencias

| Categoría | Significado |
|---|---|
| DOC | Capacidad respaldada por documentación primaria |
| SRC | Comportamiento identificable en código o configuraciones inspeccionadas |
| EXP | Comportamiento comprobado experimentalmente |
| HYP | Hipótesis pendiente de validación |
| UNK | Información insuficiente |

Esta investigación no presenta resultados experimentales propios. Las propuestas de PoC, benchmarks y pruebas de compatibilidad no equivalen a pruebas ejecutadas.

# C. Requisitos eliminatorios

| Gate | Estado | Condición pendiente |
|---|---|---|
| GATE-001 | Indeterminado | Evidencia causal de procedencia |
| GATE-002 | Indeterminado | Identidad fiable del solicitante |
| GATE-003 | Viable en diseño | Confirmar pasividad del mecanismo |
| GATE-004 | Condicionado | Validar privilegios y fronteras de seguridad |
| GATE-005 | Indeterminado | Validar builds reales de Windows |

**GATE-001 tiene prioridad absoluta.** Si los experimentos demuestran que solamente es posible correlacionar datos e inferir la utilización de `hosts`, deberá recomendarse la cancelación del producto bajo los requisitos actuales.

# D. Investigación de Windows Internals

## D.1. Funcionamiento del resolver

```mermaid
flowchart TD
    A[Aplicación solicitante] --> B[Winsock / DNSAPI]
    B --> C[Resolución de Windows]
    C --> D[Caché del resolver: hosts y registros DNS]
    C --> E[Consulta externa: DNS y otros mecanismos]
    D --> F[Resultado de resolución]
    E --> F
```

Modelo conceptual simplificado; no representa todos los caminos internos. El problema fundamental se encuentra en la caché compartida: observar el resultado no permite reconstruir necesariamente su origen. Incluso con información completa sobre hostname, IP, PID y timestamp, pueden existir varias explicaciones compatibles con el mismo evento observado.

## D.2. Event Tracing for Windows

| API | Función |
|---|---|
| `StartTraceW` | Creación de la sesión ETW |
| `EnableTraceEx2` | Habilitación y filtrado de proveedores |
| `OpenTraceW` | Apertura de sesión para consumo |
| `ProcessTrace` | Procesamiento de eventos |
| `ControlTraceW` | Control y estadísticas |
| `TdhGetEventInformation` | Obtención del esquema |
| `TdhEnumerateManifestProviderEvents` | Enumeración de eventos de un proveedor |

Microsoft recomienda TDH para interpretar los eventos y obtener sus metadatos. Las sesiones ETW entre procesos son un recurso limitado y deben mantenerse lo más acotadas posible. ETW no garantiza por sí sola un consumo reducido. Véanse [Consuming Events](https://learn.microsoft.com/en-us/windows/win32/etw/consuming-events), [TDH](https://learn.microsoft.com/en-us/windows/win32/etw/retrieving-event-data-using-tdh) y [StartTraceW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew).

## D.3. Microsoft-Windows-DNS-Client

Existen herramientas públicas que consumen este proveedor. Los siguientes eventos fueron identificados en implementaciones y documentación secundaria en el informe original:

| Event ID | Función observada | Utilidad potencial |
|---|---|---|
| 3006 | Inicio de consulta | Identificación de solicitud |
| 3008 | Finalización de consulta | Resultado y estado |
| 3010 | Envío de consulta DNS | Evidencia de actividad externa |
| 3018 | Consulta de caché | Identificación de cache hits |
| 3020 | Respuesta de consulta | Correlación de resultados |

Fuentes secundarias: [DNSLookupView](https://www.nirsoft.net/utils/dns_lookup_view.html), [inventario de eventos DNS](https://github.com/matthastings/PSalander/blob/master/PSWasp/Providers/MS-Windows-DNS-Client/Monitored-DNS-Events) y [Velociraptor ETW](https://www.velociraptor-docs.org/blog/2021/2021-08-18-velociraptor-and-etw/).

**No es un contrato estable de Microsoft.** Identificadores, versiones, campos, keywords y semántica deberán obtenerse directamente de cada build examinada. No se ha encontrado evidencia primaria suficiente de un campo público estable que identifique inequívocamente una respuesta como procedente de `hosts`.

## D.4. DNSAPI y Winsock

| Constante | Valor | Función |
|---|---|---|
| `DNS_QUERY_BYPASS_CACHE` | `0x00000008` | Omitir caché |
| `DNS_QUERY_NO_WIRE_QUERY` | `0x00000010` | Consultar únicamente caché local |
| `DNS_QUERY_NO_HOSTS_FILE` | `0x00000040` | Impedir consultar hosts |

Fuente: [DNS Constants](https://learn.microsoft.com/en-us/windows/win32/dns/dns-constants). Estas opciones resultan útiles para experimentos controlados, no como técnica activa de detección del producto. `GetAddrInfoW`, `GetAddrInfoExW`, `DnsQuery_W` y `DnsQueryEx` deben formar parte de los generadores de tráfico de la PoC.

## D.5. Ejemplo de indistinguibilidad

```text
hosts:
192.0.2.10 example.test

DNS:
example.test A 192.0.2.10

Resultado observado:
example.test → 192.0.2.10
```

El resultado, un cache hit y el contenido actual de `hosts` no permiten establecer inequívocamente la procedencia. La coincidencia no demuestra causalidad. La PoC deberá determinar si existe instrumentación adicional que permita distinguir ambos caminos.

# E. Matriz de mecanismos de detección

| Mecanismo | Observa resolución | Demuestra origen hosts | Pasivo | Decisión |
|---|---|---|---|---|
| ETW DNS Client | Sí, parcialmente | Por demostrar | Sí | Investigar |
| Windows Event Log | Parcialmente | No demostrado | Sí | Investigar |
| Sysmon DNS events | Parcialmente | No demostrado | Sí | Referencia |
| Inspección de caché | Estado de caché | No por sí sola | Sí, si es lectura | Complementario |
| Captura de tráfico | Consultas externas visibles | No | Sí | Laboratorio |
| Windows Filtering Platform | Actividad de red | No por sí sola | Depende | Rechazar como detector principal |
| Monitorización del fichero | Cambios y posibles accesos | No | Sí | Funcionalidad secundaria |
| Comparación hostname/IP | Coincidencias | No | Sí | Solo inferencias |
| Consultas DNS de contraste | Resultados alternativos | No necesariamente | No | Solo laboratorio |
| Hooking DNSAPI/Winsock | Llamadas y resultados | No necesariamente | No garantizado | Rechazar inicialmente |
| Inyección en DNS Client | Posible estado interno | Por demostrar | No garantizado | Rechazar |
| Driver propio | Depende | No demostrado | Depende | Rechazar |

[Sysmon](https://learn.microsoft.com/en-us/sysinternals/downloads/sysmon) puede servir como herramienta de contraste para atribución y visibilidad, pero no se ha demostrado que aporte la procedencia requerida. No se recomienda desarrollar un driver, interceptar funciones de terceros ni modificar el servicio DNS para conseguir artificialmente una capacidad de observación incompatible con los requisitos.

# F. Evidencia y atribución al usuario

## F.1. Clasificación de procedencia

| Clasificación | Condición |
|---|---|
| `Confirmed` | Evidencia causal y validada de utilización de hosts para esa resolución y dirección |
| `Inferred` | Evidencia circunstancial compatible con hosts |
| `Unknown` | Información insuficiente, ambigua, incompleta o contradictoria |

No se utilizarán porcentajes de confianza arbitrarios. Una detección confirmada requerirá:

1. Solicitud identificable.
2. Vinculación inequívoca entre solicitud y resultado.
3. Señal de procedencia directa o cadena causal validada que excluya explicaciones alternativas dentro del modelo de amenaza.
4. Esquema de eventos conocido y validado para la build correspondiente.
5. Atribución fiable al usuario.
6. Ausencia de pérdidas relevantes durante la correlación.

La clasificación se aplicará por dirección resultante cuando una resolución devuelva varias direcciones con posible procedencia diferente.

## F.2. Identidad del usuario

ETW puede incluir datos extendidos correspondientes a SID, Terminal Services Session ID y Process Start Key. Véanse [ENABLE_TRACE_PARAMETERS](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/ns-evntrace-enable_trace_parameters) y [EVENT_HEADER_EXTENDED_DATA_ITEM](https://learn.microsoft.com/en-us/windows/win32/api/evntcons/ns-evntcons-event_header_extended_data_item).

```text
UserIdentity
├── User SID
├── Logon identity
├── Session ID
└── Monitoring epoch

ProcessIdentity
├── PID
├── Process Start Key / creation time
├── User identity
└── Executable name (optional)
```

| Escenario | Tratamiento |
|---|---|
| Proceso normal del usuario | Admitir si identidad demostrada |
| Proceso elevado del mismo usuario | Admitir |
| Elevación mediante credenciales de otro usuario | Descartar |
| Servicio SYSTEM | Descartar salvo atribución causal fiable al cliente |
| Otro usuario interactivo | Descartar |
| Otra sesión RDP | Descartar en el modelo inicial |
| PID reutilizado | No reutilizar atribución anterior |
| Proceso terminado | Descartar sin identidad histórica fiable |
| Token inaccesible | Descartar sin evidencia alternativa suficiente |

Se investigarán `OpenProcess`, `OpenProcessToken`, `GetTokenInformation`, `GetProcessTimes` y `ProcessIdToSessionId`.

**Un SID presente en ETW puede identificar al emisor del evento y no al solicitante original.** Es obligatorio verificar esta diferencia para cada tipo de evento. Como decisión propuesta, una instancia de monitorización quedará vinculada al SID y a la sesión interactiva concretos, incluso para varias sesiones de la misma cuenta.

# G. Limitaciones de cobertura

| Escenario | Cobertura esperada |
|---|---|
| Aplicaciones Winsock | Candidata |
| Aplicaciones DNSAPI | Candidata |
| Caché de Windows | Por determinar |
| DoH gestionado por Windows | Por determinar |
| DoH propio de navegador | Potencialmente fuera de cobertura |
| Caché interna de navegador | Fuera de cobertura si no llega al resolver |
| LLMNR, mDNS y NetBIOS | Por determinar |
| Lectura directa de hosts | Generalmente fuera de cobertura |
| Conexión directa por IP | No constituye resolución |
| WSL | No asumir cobertura |
| Máquinas virtuales | Fuera de cobertura del host |

El producto no debe presentarse como un monitor universal. La cobertura se medirá independientemente de la precisión: un detector sin falsos positivos pero que solo observa una fracción mínima puede resultar poco útil.

# H. Alternativas de arquitectura

## H.1. Proceso único no privilegiado

```mermaid
flowchart TD
    subgraph U[User process - Standard privileges]
        A[Windows Event Consumer] --> B[Detection and Attribution Core]
        B --> C[Notification State Machine]
        C --> D[Native Win32 UI]
    end
```

Ventajas: consumo potencialmente reducido, mínima superficie de ataque, ausencia de IPC y despliegue sencillo. La creación de sesiones ETW entre procesos requiere determinados permisos; Microsoft identifica administradores, Performance Log Users y determinadas cuentas de servicio como entidades autorizadas ([StartTraceW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew)). Añadir al usuario a ese grupo podría otorgar privilegios excesivos. Investigar primero, sin asumir viabilidad.

## H.2. Aplicación no privilegiada con helper bajo demanda

```mermaid
flowchart TD
    subgraph U[Standard privileges]
        A[Tray + Monitor + Editor]
    end
    A -->|Solicitud de escritura autorizada| B[UAC]
    B --> C[Elevated Hosts Writer: vida limitada]
    C --> D[System32/drivers/etc/hosts]
```

El helper se ejecutaría únicamente para operaciones explícitas de escritura y terminaría al completar la transacción. No resuelve por sí mismo los permisos de monitorización continua de ETW. Arquitectura preferida si la monitorización no privilegiada resulta viable.

## H.3. Servicio Windows y aplicación de tray

```mermaid
flowchart TD
    subgraph S[Windows Service - Session 0]
        A[ETW Consumer] --> B[Evidence and Attribution Core]
        B --> C[User Isolation / Event Router]
    end
    C --> D[Authenticated Named Pipes - ACL]
    subgraph U1[Usuario A]
        E[Tray / UI] --> F[Session state]
        F --> G[History / Editor]
    end
    subgraph U2[Usuario B]
        H[Tray / UI] --> I[Session state]
        I --> J[History / Editor]
    end
    D --> E
    D --> H
```

Servicio exclusivamente de lectura y monitorización; escritura mediante helper separado. Arquitectura de respaldo cuando la instrumentación requiere privilegios permanentes. Utilizar la identidad menos privilegiada viable; `LocalSystem` no será la opción predeterminada.

## H.4. Alternativas descartadas inicialmente

| Arquitectura | Motivo |
|---|---|
| Proxy DNS local | Interfiere con el camino normal de resolución |
| Servidor DNS propio | No observa resoluciones satisfechas antes de consultar al servidor |
| Driver de red | Actividad de red no demuestra procedencia |
| DLL inyectada en todos los procesos | Riesgos de estabilidad, seguridad y cobertura |
| Aplicación completa como administrador | Privilegios permanentes innecesarios |

# I. Matriz ponderada de arquitectura

Puntuaciones estimadas de diseño, no resultados experimentales. Las tres opciones dependen de un mecanismo de evidencia válido.

| Criterio | Peso | Proceso único | Con helper | Servicio + tray |
|---|---:|---:|---:|---:|
| Precisión potencial | 30% | 5 | 5 | 5 |
| Consumo estimado | 25% | 9 | 9 | 7 |
| Seguridad | 15% | 8 | 9 | 7 |
| Compatibilidad | 10% | 4 | 4 | 8 |
| Mantenibilidad | 10% | 9 | 8 | 6 |
| UX | 5% | 6 | 9 | 9 |
| Distribución | 5% | 9 | 8 | 6 |
| **Total provisional** | **100%** | **7,00** | **7,15** | **6,45** |

> Nota de conversión: se ha recalculado el total de servicio + tray (6,45; el informe anterior indicaba 6,40).

Ninguna arquitectura obtiene aprobación por puntuación, ya que GATE-001 permanece sin verificar. Orden de preferencia: monitor no privilegiado con helper bajo demanda; servicio con cliente no privilegiado y helper independiente; cancelación si ninguna alternativa satisface los requisitos eliminatorios.

# J. Stack tecnológico

| Componente | Tecnología propuesta | Estado |
|---|---|---|
| Lenguaje | Rust | Requisito confirmado |
| Target | `x86_64-pc-windows-msvc` | Propuesto |
| APIs Win32 | `windows` o `windows-sys` | Evaluación |
| Motor de eventos | ETW + TDH | Candidato |
| Interfaz | Win32 nativo | Preferido |
| System tray | `Shell_NotifyIconW` | Candidato |
| Configuración | TOML o JSON | Pendiente |
| IPC | Named pipes | Condicionado |
| Internacionalización | Recursos locales UTF-8/UTF-16 | Propuesto |
| Instalador | WiX Toolset / MSI | Candidato |
| Unit testing | Rust test harness | Preferido |
| Property testing | `proptest` | Candidato |
| Fuzzing | `cargo-fuzz` | Candidato |
| Supply chain | `cargo-deny` | Preferido |

## windows frente a windows-sys

Ambos pertenecen a [Rust for Windows](https://github.com/microsoft/windows-rs).

| Aspecto | `windows` | `windows-sys` |
|---|---|---|
| Abstracción | Mayor | Bajo nivel |
| COM y WinRT | Adecuado | Menos conveniente |
| Ergonomía | Mayor | Más trabajo manual |
| Control de FFI | Bueno | Directo |
| Recursos | Facilita algunas abstracciones | Requiere wrappers propios |
| Consumo final | Debe medirse | Debe medirse |

No seleccionar `windows-sys` suponiendo que siempre genera un ejecutable más ligero. Comparar tamaño, código generado y complejidad de operaciones inseguras.

No se justifican inicialmente Tauri, React, TypeScript, WebView2, Electron, SQLite, Tokio, MCP, plugins ni frameworks multiplataforma. Partir de la biblioteca estándar y bindings de Windows; añadir dependencias cuando solucionen un problema identificado.

# K. Modelo de eventos

Contrato conceptual, no implementación aprobada:

```text
ResolutionEvent
├── Schema version
├── Resolution identity
├── Timestamp
├── Monitoring epoch
├── Original hostname
├── Normalized hostname
├── Query type
├── Result status
├── Results[]
│   ├── IP address
│   ├── Evidence classification
│   └── Evidence references
├── Requester identity
│   ├── User SID
│   ├── Session ID
│   ├── Process identity (optional)
│   └── Process name (optional)
└── Capture integrity
```

| Tipo | Finalidad |
|---|---|
| `ResolutionObserved` | Resolución atribuida y clasificada |
| `HostsChanged` | Modificación del fichero |
| `MonitoringDegraded` | Pérdidas o errores de monitorización |
| `MonitoringReset` | Inicio de una nueva sesión |
| `MonitoringUnavailable` | Mecanismo no disponible o incompatible |

No conservar eventos de otros usuarios en colas, archivos de depuración ni historiales. Una versión desconocida del esquema ETW deshabilitará la clasificación confirmada de los eventos afectados.

# L. Sesiones, interfaz y notificaciones

## L.1. Propuesta de interfaz

```mermaid
flowchart TB
    subgraph POP[HostTrace - Popup de ejemplo]
        A[Confirmed hosts resolution]
        B[api.example.test - 192.0.2.10]
        C[chrome.exe - PID 8240]
        D[8 resolutions detected]
        E[Silenciar: 5 / 15 / 30 / 60 min o sesión]
        A --- B --- C --- D --- E
        E --> F[Dismiss]
        E --> G[Mute]
    end
```

Datos ficticios. La UI es una capa de presentación sin autoridad para elevar una inferencia a confirmación ni modificar las políticas de atribución. Popup propio por defecto, persistente hasta cierre manual; alternativa de notificaciones nativas, sonido opcional y respeto de pantalla completa y DND. Un único popup visible y agrupación por hostname; cerrar sin silenciar permite que reaparezca.

## L.2. Menú del tray

```mermaid
flowchart TD
    T[HostTrace: Monitoring active]
    T --> M[Mute all notifications]
    T --> H[Recent events]
    T --> E[Edit hosts file]
    T --> S[Settings]
    T --> U[Check for updates]
    T --> A[About]
    T --> X[Exit]
```

## L.3. Máquina de estados de monitorización

```mermaid
stateDiagram-v2
    [*] --> Stopped
    Stopped --> Initializing: Start
    Initializing --> Active: Provider ready
    Initializing --> Unavailable: Initialization failure
    Active --> Degraded: Event loss / failure
    Active --> Paused: Lock / suspend
    Active --> Unavailable: Provider failure
    Degraded --> Initializing: Recover
    Paused --> Initializing: Resume / unlock
    Unavailable --> Initializing: Retry
    Active --> Stopped: Stop
    Degraded --> Stopped: Stop
    Paused --> Stopped: Stop
    Unavailable --> Stopped: Stop
```

La sesión tendrá un identificador nuevo ante los eventos de reinicio definidos. Investigar `WTSRegisterSessionNotification` para cambios de sesión y `WM_POWERBROADCAST` para transiciones energéticas. Véase [WTSRegisterSessionNotification](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification).

| Evento | Comportamiento propuesto |
|---|---|
| Win + L | Invalidar silenciamientos y pausar interfaz |
| Desbloqueo | Nueva sesión de monitorización |
| Suspensión | Invalidar silenciamientos |
| Reanudación | Reinicializar estado y verificar proveedor |
| Hibernación | Mismo criterio que suspensión |
| Reinicio del servicio | Invalidar sesión de clientes afectados |
| Reconexión RDP | Nueva sesión si se pierde continuidad fiable |
| Reinicio de Explorer | Recrear icono sin reiniciar necesariamente monitor |
| Cambio de usuario | Aislar el nuevo contexto |

## L.4. Límites y backpressure

| Estructura | Límite |
|---|---:|
| Historial | 100 eventos |
| Popup visible | 1 |
| Hostnames pendientes | 128 |
| Silenciamientos individuales | 512 |
| Eventos en cola interna | 1.024 |
| Agregaciones simultáneas | 512 |

El historial procede de requisitos; el resto son presupuestos iniciales. En saturación, descartar con política explícita y contadores de pérdidas, sin bloquear el resolver ni unir eventos ambiguos. Investigar [SHQueryUserNotificationState](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shqueryusernotificationstate) para DND, sin asumir que refleja todos los estados modernos de Windows 11.

# M. Editor de hosts

Conservar la representación original; la UI tabular no es la fuente de verdad.

```text
HostsDocument
├── Encoding
├── Line endings
└── Lines[]
    ├── Blank
    ├── Comment
    ├── Mapping
    └── Unrecognized
```

Cada línea válida puede contener una dirección, varios alias, espacios y comentarios.

## M.1. Transacción de escritura propuesta

```mermaid
flowchart TD
    A[Leer fichero, identidad y metadatos] --> B[Presentar estado editable]
    B --> C[Validar cambios]
    C --> D[Autorización y elevación si procede]
    D --> E[Revalidar identidad y versión desde helper]
    E --> F{Cambio concurrente no autorizado?}
    F -->|Sí| X[Abortar y solicitar nueva decisión]
    F -->|No| G[Preparar backup protegido y temporal]
    G --> H[Reemplazar y verificar contenido y metadatos]
    H --> I{Guardado correcto?}
    I -->|No| Y[Comunicar error y aplicar recuperación prevista]
    I -->|Sí| J[Vaciar caché DNS]
    J --> K[Terminar helper y comunicar resultado]
```

[ReplaceFileW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew) es candidato para reemplazo con backup, pero se debe analizar su comportamiento ante errores, permisos, atributos y condiciones de carrera. El helper nunca aceptará ruta arbitraria, comando de shell ni ejecutable elegido por el cliente.

## M.2. Cambios externos

Usar [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) sobre el directorio, no únicamente el fichero original, para detectar reemplazos y renombrados. Releer, calcular diferencias semánticas y textuales, invalidar correlaciones dependientes de versiones anteriores, agrupar escrituras, distinguir cambios propios de externos y recuperar estado mediante lectura ante pérdidas.

El vaciado de caché es global; informar de que los cambios en `hosts` pueden afectar a otros usuarios.

# N. Threat model

| Amenaza STRIDE | Riesgo | Control propuesto |
|---|---|---|
| Spoofing | Suplantación de otro usuario por IPC | Token del cliente, logon SID, ACL |
| Spoofing | PID reutilizado | Identidad histórica |
| Tampering | Manipulación de hosts durante guardado | Comprobar identidad y concurrencia |
| Tampering | Sustitución del backup | Directorio protegido y validación |
| Tampering | Reparse points y enlaces | Validar objetos y rutas mediante handles |
| Tampering | Configuración manipulada | AppData como entrada no confiable |
| Repudiation | Escrituras no autorizadas | Confirmación y resultado explícitos |
| Information disclosure | Datos de otros usuarios | Filtrado antes de colas e IPC |
| Information disclosure | Diagnósticos privados | Exportación por allowlist |
| Denial of service | Saturación ETW | Colas acotadas y degradación |
| Denial of service | Hosts malformado o excesivo | Parser robusto y límites |
| Elevation of privilege | Helper escritor arbitrario | Operaciones tipadas |
| Elevation of privilege | DLL hijacking | Rutas y carga seguras |
| Supply chain | Dependencia comprometida | Lockfile, auditoría y revisión |
| Supply chain | Workflow malicioso | CODEOWNERS y aprobación independiente |
| Supply chain | Actualización manipulada | Firma y verificación |
| Supply chain | Downgrade | Política de versiones y rollback autorizado |
| Supply chain | Código inseguro de agentes | Revisión humana y pruebas negativas |

No se garantiza aislamiento absoluto frente al administrador local con control completo del sistema.

# O. Modelo de privilegios

| Operación | Proceso autorizado |
|---|---|
| Mostrar interfaz | Tray no privilegiado |
| Leer configuración | Tray |
| Gestionar silenciamientos | Tray |
| Leer hosts | Tray o monitor |
| Consumir eventos | Monitor, según permisos |
| Clasificar evidencia | Núcleo del monitor |
| Escribir hosts | Helper autorizado |
| Vaciar caché tras guardar | Helper autorizado |
| Consultar actualizaciones | Cliente no privilegiado |
| Instalar actualizaciones | Instalador autenticado y autorizado |

Para IPC: DACL explícita, identificación mediante token y logon SID, rechazo de clientes remotos, límites de mensajes, protocolo versionado, autorización por operación y ninguna confianza en SID/PID declarados por el cliente. Véase [Named Pipe Security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights). Descartar los eventos cuyo usuario no se pueda establecer antes de llegar al cliente.

# P. Privacidad y telemetría

| Información | Persistencia | Telemetría ordinaria |
|---|---|---|
| Hostnames resueltos | No | No |
| Direcciones IP | No | No |
| Nombres y rutas de procesos | No | No |
| Contenido de hosts | Solo backups explícitos del editor | No |
| Silenciamientos | No | No |
| Configuración | AppData | No por defecto |
| Versión de aplicación | Sí | Opt-in |
| Contadores de pérdidas | Memoria | Opt-in |
| Métricas agregadas de rendimiento | Opcional | Opt-in |

Telemetría fuera de primeras fases. Diagnósticos por allowlist, no mediante eliminación posterior de campos sensibles de logs arbitrarios. Un hash de hostname no garantiza anonimización por ataques de diccionario; utilizar identificadores efímeros y eliminar valores reales.

# Q. Instalación MSI y actualizaciones

Investigar WiX Toolset para MSI x64.

| Modalidad | Aplicación |
|---|---|
| Per-user MSI | Monitor sin servicio ni componentes privilegiados persistentes |
| Per-machine MSI | Monitor que requiere servicio o helper en ubicación protegida |

No ejecutar componentes privilegiados desde ubicaciones modificables por usuarios estándar. La desinstalación no modifica `hosts`; definir gestión de backups.

| Fase | Política de actualización |
|---|---|
| PoC | Sin actualizador |
| Preview | Comprobación y descarga manual desde GitHub Releases |
| Pre-v1.0 | Sin instalación automática de paquetes no autenticados |
| v1.0 | Actualizaciones verificadas criptográficamente |

Usar manifiesto firmado que vincule versión, plataforma, tamaño y digest a clave de confianza distribuida con la aplicación. SHA-256 publicado junto al MSI no basta si un atacante puede sustituir ambos. Authenticode es complementario y recomendable, pero no es la única forma de autenticar actualizaciones.

# R. Metodología de benchmarking

No hay resultados de rendimiento disponibles. Los valores siguientes son **objetivos preliminares**, no mediciones.

| Métrica | Objetivo inicial |
|---|---:|
| Private Bytes de componentes residentes | ≤ 20 MiB |
| Private Working Set conjunto | ≤ 15 MiB |
| CPU media en reposo | ≤ 0,1% |
| CPU bajo carga habitual | ≤ 1% |
| Actividad de disco en reposo | Sin escrituras periódicas propias |
| Actividad de red del monitor | 0 |
| Tamaño del ejecutable principal | ≤ 5 MiB |
| Tamaño del MSI | ≤ 10 MiB |
| Latencia P95 de clasificación | ≤ 250 ms |
| Latencia P99 de clasificación | ≤ 500 ms |
| Pérdidas bajo carga habitual controlada | 0 |
| Crecimiento de memoria en 24 horas | Sin crecimiento sostenido |

Normalizar CPU respecto a capacidad total del sistema y registrar tiempo de CPU absoluto.

## R.1. Escenarios

| Benchmark | Duración propuesta |
|---|---:|
| Reposo sin resoluciones | 30 minutos |
| Uso habitual del escritorio | 60 minutos |
| 10 resoluciones por segundo | 10 minutos |
| 100 resoluciones por segundo | 10 minutos |
| 1.000 resoluciones por segundo | 60 segundos |
| Saturación controlada | 60 segundos |
| Soak test | 24 horas |
| Soak test ampliado | 72 horas |

Probar ficheros `hosts` de 10, 100, 1.000, 10.000 y 100.000 entradas.

## R.2. Herramientas

Windows Performance Recorder, Windows Performance Analyzer, Performance Monitor, Process Explorer, PowerShell, contadores internos de eventos recibidos/procesados/descartados y servidor DNS controlado.

Medir también el impacto sobre el servicio DNS y el sistema por habilitar ETW. Medir solo el proceso de aplicación podría ocultar consumo trasladado a Windows.

## R.3. Regresiones

Conservar resultados asociados a:

```text
Git commit
Windows edition and build
Hardware configuration
Rust toolchain
Build profile
Benchmark scenario
Dependency lockfile
Raw measurements
```

Regresión superior al 20% respecto a baseline estable: investigar antes de aceptar. Umbral provisional.

# S. Diseño detallado de la Technical Proof of Concept

La PoC no debe convertirse en una primera versión de la aplicación. Su única responsabilidad será producir evidencia suficiente para tomar decisiones.

## S.1. Entorno disponible

```text
MCP server: windows-lab
Endpoint: http://127.0.0.1:8000/mcp
Windows workspace: C:\AgentLab
```

El laboratorio preparado para los agentes permite plantear experimentos Win32 reales. No se ha conectado ni ejecutado pruebas en esta investigación. MCP es infraestructura de desarrollo, no dependencia del producto distribuido.

## S.2. Topología de laboratorio

```mermaid
flowchart TD
    A[Development workspace - Experiment orchestration] --> B[MCP windows-lab]
    B --> C
    subgraph W[Windows test environment]
        C[Query generator]
        D[ETW collector]
        E[Hosts fixtures]
        F[Ground truth]
        E --> C
        C -. Events .-> D
        C --> F
        D --> F
    end
    C --> G[Controlled DNS server]
    G --> H[Independent query logs]
    H --> F
```

## S.3. Matriz de sistemas operativos

| Sistema | Build base | Prioridad |
|---|---:|---|
| Windows 10 22H2 | 19045 | Obligatoria |
| Windows 11 21H2 | 22000 | Compatibilidad histórica |
| Windows 11 22H2 | 22621 | Compatibilidad histórica |
| Windows 11 23H2 | 22631 | Alta |
| Windows 11 24H2 | 26100 | Obligatoria |
| Windows 11 25H2 | 26200 | Obligatoria |
| Windows 11 26H1 | 28000 | Sujeta a disponibilidad |
| Windows 11 26H2 | 26300 | Obligatoria |

Windows 10 alcanzó el final de soporte ordinario el 14 de octubre de 2025, aunque existen programas ESU. El informe original sitúa Windows 11 26H2 como disponible desde el 29 de septiembre de 2026; revisar esta información en [Windows Release Health](https://learn.microsoft.com/windows/release-health/) antes de ejecutar la matriz. Registrar revisión completa, no solo build base. Windows Server en GitHub Actions no sustituye pruebas de Windows desktop.

## S.4. EXP-001 — Inventario de instrumentación

Objetivo: descubrir qué información expone realmente el proveedor DNS Client.

Comandos iniciales de laboratorio, no ejecutados:

```powershell
$Lab = 'C:\AgentLab\experiments\EXP-001'

New-Item -ItemType Directory -Force $Lab

Get-ItemProperty `
  'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' |
  Select-Object ProductName, DisplayVersion, CurrentBuild, UBR |
  ConvertTo-Json |
  Set-Content "$Lab\windows-build.json"

Get-WinEvent -ListProvider 'Microsoft-Windows-DNS-Client' |
  Format-List * |
  Out-File "$Lab\dns-provider.txt"

(Get-WinEvent -ListProvider 'Microsoft-Windows-DNS-Client').Events |
  Format-List * |
  Out-File "$Lab\dns-events.txt"

wevtutil gp Microsoft-Windows-DNS-Client /ge:true /gm:true |
  Out-File "$Lab\provider-metadata.txt"

logman query providers "Microsoft-Windows-DNS-Client" |
  Out-File "$Lab\provider-keywords.txt"
```

Entregables: catálogo de eventos, versiones, campos, keywords, permisos necesarios y diferencias entre sistemas operativos. No limitarse inicialmente a 3006 y 3008.

## S.5. EXP-002 — Captura ETW

Captura diagnóstica inicial desde consola elevada del laboratorio (no ejecutada):

```powershell
logman start HostTraceLab `
  -p "Microsoft-Windows-DNS-Client" 0xffffffffffffffff 0xff `
  -o "C:\AgentLab\experiments\dns.etl" `
  -ets
```

Después de ejecutar escenarios controlados:

```powershell
logman stop HostTraceLab -ets

tracerpt "C:\AgentLab\experiments\dns.etl" `
  -o "C:\AgentLab\experiments\dns.xml" `
  -of XML -y
```

La captura amplia de keywords se limita al descubrimiento, no constituye configuración aceptable para el monitor distribuido. Determinar si existen eventos que distingan procedencia, tipos de registros cacheados o rutas internas del resolver.

## S.6. EXP-003 — Matriz de procedencia

Dominios reservados para pruebas con respuestas controladas por DNS de laboratorio.

| ID | Hosts | DNS | Resultado esperado |
|---|---|---|---|
| P01 | A presente | NXDOMAIN | Resolución hosts IPv4 |
| P02 | AAAA presente | NXDOMAIN | Resolución hosts IPv6 |
| P03 | IP distinta de DNS | A presente | Validar precedencia |
| P04 | IP idéntica a DNS | A presente | Comprobar indistinguibilidad |
| P05 | Presente | Sin respuesta | Resolución local |
| P06 | Ausente | A presente | Resolución DNS |
| P07 | Ausente | AAAA presente | Resolución DNS IPv6 |
| P08 | Ausente | Registro cacheado | Caché DNS |
| P09 | Presente | Registro previamente cacheado | Investigar transición |
| P10 | Eliminado durante ejecución | A presente | Cambio dinámico |
| P11 | Modificado durante ejecución | A presente | Cambio de IP |
| P12 | Varias direcciones | Configuración mixta | Procedencia por dirección |
| P13 | Loopback | NXDOMAIN | Caso positivo |
| P14 | `0.0.0.0` o `::` | NXDOMAIN | Caso positivo |
| P15 | Ausente | NXDOMAIN | Resolución fallida |
| P16 | Alias y duplicados | Configuración mixta | Comportamiento parser/resolver |

Repetir cada escenario con caché fría/caliente, procesos nuevos/existentes, `GetAddrInfoW`, `GetAddrInfoExW`, `DnsQuery_W`, `DnsQueryEx`, opciones especiales para pruebas negativas y resoluciones secuenciales/concurrentes. El generador de consultas proporciona estímulos conocidos; no forma parte del detector.

## S.7. Ground truth independiente

```text
Experiment ID
Scenario ID
Windows build
Requester PID and process creation time
Requester SID
Query API and flags
Hostname
Hosts snapshot and version
DNS server configuration
DNS server request/response logs
Returned addresses
Expected resolution path
Captured event references
```

Si la procedencia no puede determinarse independientemente, clasificar como `GroundTruthUnknown`. Especialmente cuando DNS y `hosts` contienen exactamente la misma dirección. La clasificación del detector no puede utilizarse como verdad de referencia para validar ese detector.

## S.8. EXP-004 — Correlación

| Elemento | Validación |
|---|---|
| Activity ID | Estabilidad y correspondencia |
| Related Activity ID | Continuidad entre componentes |
| PID/TID | Correspondencia con solicitante |
| Timestamp | Ordenación y precisión |
| QueryName | Normalización |
| QueryType | Diferenciación A/AAAA |
| QueryOptions | Diferenciación de caminos |
| Resultados | Asociación individual |
| Extended data | SID, sesión y clave de proceso |

Hostname y proximidad temporal no bastan como único mecanismo de correlación.

## S.9. EXP-005 — Atribución y aislamiento

Preparar dos cuentas locales A y B.

| ID | Escenario | Resultado exigido |
|---|---|---|
| U01 | A realiza consulta | Visible para A |
| U02 | B realiza consulta | No visible para A |
| U03 | A ejecuta proceso elevado | Visible para A si atribuible |
| U04 | A utiliza credenciales de B | No atribuir a A |
| U05 | SYSTEM realiza consulta | Descartar |
| U06 | Proceso termina inmediatamente | Atribuir o descartar |
| U07 | PID reutilizado | No reutilizar identidad |
| U08 | A y B consultan mismo nombre simultáneamente | Aislamiento completo |
| U09 | Fast User Switching | Separación de sesiones |
| U10 | RDP | Separación de sesiones |
| U11 | Token inaccesible | Descartar sin evidencia suficiente |

Probar PID reuse mediante creación y terminación controlada de procesos sin asumir que puede provocarse determinísticamente en un número concreto de intentos.

## S.10. Experimentos adicionales

| Experimento | Objetivo |
|---|---|
| EXP-006 | Permisos ETW de usuarios normales y servicios |
| EXP-007 | Navegadores, DoH y cachés internas |
| EXP-008 | LLMNR, mDNS y NetBIOS |
| EXP-009 | Pérdidas, saturación y concurrencia |
| EXP-010 | Bloqueo, suspensión, hibernación y RDP |
| EXP-011 | Impacto sobre resolver y consumo de ETW |
| EXP-012 | Comparación de esquemas entre builds |

## S.11. Estructura de evidencias

```text
docs/research/
└── experiments/
    ├── EXP-001-provider-inventory.md
    ├── EXP-002-etw-capture.md
    ├── EXP-003-resolution-provenance.md
    ├── EXP-004-correlation.md
    └── EXP-005-user-attribution.md

testing/
└── lab/
    ├── README.md
    ├── fixtures/
    ├── scenarios/
    └── evidence/
```

No publicar automáticamente evidencias sensibles o grandes. Cada experimento registrará hipótesis, procedimiento exacto, entorno, resultados esperados y observados, artefactos y digests, limitaciones, conclusión, estado y condiciones de reproducción.

# T. Criterios GO / NO-GO

## T.1. Métricas

- Precision = TP / (TP + FP)
- Recall = TP / (TP + FN)
- Coverage = resoluciones observables / resoluciones generadas

Medir precisión de atribución y porcentaje descartado por identidad desconocida. Un `Inferred` no cuenta como verdadero positivo de detección confirmada.

## T.2. Criterios iniciales propuestos

| Criterio | Exigencia |
|---|---|
| Señal de procedencia causal | Obligatoria |
| Falsos positivos en corpus determinista | 0 observados |
| Filtraciones entre usuarios | 0 observadas |
| Consultas DNS generadas por monitor | 0 |
| Modificaciones del resolver | 0 |
| IPv4 e IPv6 | Obligatorios |
| Compatibilidad | Todas las builds declaradas soportadas |
| Eventos desconocidos | Fallar de forma conservadora |
| Pérdidas relevantes | Detectadas y tratadas |
| Recall sobre caminos declarados | Objetivo preliminar ≥ 95% |

Cero errores observados no demuestra matemáticamente tasa de error nula en producción.

## T.3. Árbol de decisión

```mermaid
flowchart TD
    P[Technical Proof of Concept] --> A{Procedencia demostrada? GATE-001}
    A -->|Imposibilidad demostrada| N[NO-GO]
    A -->|Evidencia insuficiente| I[INDETERMINATE]
    A -->|Sí| B{Atribución y demás gates superados?}
    B -->|Imposibilidad demostrada| N
    B -->|Evidencia insuficiente| I
    B -->|Sí| G[GO]
    G --> D[Aprobar arquitectura y desarrollo mediante decisión humana]
    I --> E[Obtener evidencia adicional]
    E --> P
```

La ausencia de un evento útil en una primera captura no constituye NO-GO. Comprobar instrumentación, permisos, configuración, escenarios y procedimientos.

# U. Auditoría del repositorio [external-reference]

- **Repositorio:** [[external-reference]]([external-reference])
- **Referencia consultada:** `refs/heads/main`
- **Versión observada en Cargo.toml:** `0.20.0`
- **Fecha de consulta del informe original:** 4 de diciembre de 2026

**Limitación:** se inspeccionaron archivos principales mediante referencias de GitHub, pero no se recuperó SHA exacto de HEAD ni enumeración completa de directorios. No es un snapshot inmutable de un único commit. Esta conversión no repite la auditoría.

## U.1. Inventario inspeccionado

| Fuente | Inspección declarada en informe original |
|---|---|
| [AGENTS.md]([external-reference]) | Directa |
| [CLAUDE.md]([external-reference]) | Directa |
| [CONTRIBUTING.md]([external-reference]) | Directa |
| [SECURITY.md]([external-reference]) | Directa |
| [CODE_OF_CONDUCT.md]([external-reference]) | Directa |
| [README.md]([external-reference]) | Directa |
| [Cargo.toml]([external-reference]) | Directa |
| [Cargo.lock]([external-reference]) | Parcial |
| [deny.toml]([external-reference]) | Directa |
| [.github/CODEOWNERS]([external-reference]) | Directa |
| [Pull request template]([external-reference]) | Directa |
| [.github/ISSUE_TEMPLATE/]([external-reference]) | Parcial: formulario de bugs |
| [ci.yml]([external-reference]) | Directa |
| [release.yml]([external-reference]) | Directa |
| [smoke-windows.yml]([external-reference]) | Directa |
| [docs/architecture.md]([external-reference]) | Directa |
| [docs/adr/]([external-reference]) | Índice y ADR-012 |
| [docs/agent-map/]([external-reference]) | Referenciado; contenido no verificado directamente |
| [docs/releases/]([external-reference]) | Release 0.20.0 |
| [scripts/]([external-reference]) | Parcial: release notes |
| [testing/]([external-reference]) | Parcial: documentación Docker |

## U.2. Hallazgos principales

### 1. AGENTS.md como contrato de ingeniería

Reglas compartidas para agentes y humanos. Consultar arquitectura y ADR antes de cambios. No duplicar innecesariamente estado actual del proyecto. Separar instrucciones operativas, arquitectura y decisiones.

### 2. CLAUDE.md como adaptador mínimo

```text
@AGENTS.md
```

Evita dos contratos independientes. Adoptar directamente.

### 3. ADR como autoridad arquitectónica

Índice distingue decisiones aceptadas y condicionadas a experimentos de riesgo. Supersesión formal. Impide que agentes seleccionen arquitecturas incompatibles durante primeras iteraciones.

### 4. CI como mecanismo principal de revisión

ADR-012 formaliza revisión automática con compilador, análisis estático, auditoría de dependencias y pruebas reales de integración. Adaptar: automatización necesaria, pero insuficiente para privilegios, atribución, FFI y evidencia.

### 5. CODEOWNERS selectivo

Identifica archivos asociados a fronteras de seguridad y asigna propietarios. Existencia de reglas observada; exigencia efectiva de aprobación no verificada.

### 6. CI y concurrencia de agentes

Workflows contienen ejecución sobre PR y merge groups, permisos de lectura, cancelación de ejecuciones obsoletas, timeouts y SHA pinning. Documentación describe merge queue sobre `dev`; activación y configuración no verificadas.

### 7. Optimización selectiva de CI

`needs-rust.sh` permite omitir comprobaciones Rust para cambios que no afectan a entradas; ante errores de identificación, ejecuta comprobaciones. Útil en grandes repositorios, pero un error de clasificación puede evitar pruebas necesarias. No justificado inicialmente.

### 8. Release rehearsal

Workflow de publicación diferencia ramas de ensayo y publicaciones mediante tags, condiciones de ejecución y permisos, coherencia de versión y releases en borrador. Práctica especialmente valiosa.

### 9. Smoke tests sobre aplicación real

Workflow Windows prueba ejecutable construido, recoge logs y capturas ante fallos y documenta escenarios no cubiertos. Adoptar validación del binario distribuible, no WebView2.

### 10. Dependencias auditadas

Existencia de `Cargo.lock`, dependencias centralizadas, `cargo-deny` con excepciones justificadas y job de licencias/vulnerabilidades.

### 11. Divergencia documental

ADR-012 conserva descripciones del flujo inicial mientras workflows y AGENTS.md reflejan evolución hacia merge queue y `dev`. Riesgo de documentación histórica: registrar formalmente qué aspectos evolucionaron y mediante qué cambios.

## U.3. Controles configurados frente a declarados

| Control | Evidencia |
|---|---|
| Workflow CI | Configuración inspeccionada |
| Workflow release | Configuración inspeccionada |
| CODEOWNERS | Archivo inspeccionado |
| Cargo.lock | Archivo existente |
| Cargo-deny | Configuración y job existentes |
| Referencias SHA de acciones | Observadas |
| Merge group | Configurado en CI |
| Merge queue activa | No verificado |
| Branch protection | Declarada, no verificada |
| Required reviews | Declaradas, no verificadas |
| Required status checks | Declarados, no verificados |
| Prohibición efectiva de force push | No verificada |
| Ejecuciones satisfactorias de toda la matriz | No verificadas |

# V. Matriz Adopt / Adapt / Reject

| Práctica | Fuente | Beneficio | Riesgo / coste | Decisión |
|---|---|---|---|---|
| Contrato común de agentes | AGENTS.md | Consistencia | Bajo | Adopt |
| CLAUDE.md como referencia | CLAUDE.md | Evitar duplicidad | Mínimo | Adopt |
| ADR condicionados | docs/adr | Decisiones basadas en evidencia | Bajo | Adopt |
| Supersesión de ADR | docs/adr | Trazabilidad | Bajo | Adopt |
| Agent map | AGENTS.md | Orientación de agentes | Obsolescencia | Adapt |
| Núcleo independiente de UI | architecture.md | Testing y aislamiento | Bajo | Adopt |
| Una tarea, una rama | AGENTS.md | Aislamiento | Bajo | Adopt |
| Fetch y rebase | AGENTS.md | Reducir conflictos | Bajo | Adopt |
| Ramas dev/main permanentes | AGENTS.md | Separar integración y releases | Medio | Adapt |
| Merge queue | ci.yml | Validar integración concurrente | Medio | Adapt |
| CI como único revisor | ADR-012 | Automatización | Alto en código crítico | Reject |
| CODEOWNERS selectivo | CODEOWNERS | Proteger fronteras críticas | Medio | Adopt |
| Cargo Workspace | Cargo.toml | Gestión compartida | Bajo si justificado | Adapt |
| Cargo.lock versionado | Cargo.lock | Resolución fijada | Bajo | Adopt |
| Auditoría de dependencias | deny.toml | Supply chain security | Bajo | Adopt |
| Excepciones justificadas | deny.toml | Gestionar riesgos conocidos | Medio | Adapt |
| SHA pinning | ci.yml | Integridad workflow | Bajo | Adopt |
| Timeouts y cancelación | ci.yml | Control de recursos | Bajo | Adopt |
| Cachés controladas | ci.yml | Rendimiento | Medio | Adopt |
| Omisión selectiva de tests | needs-rust.sh | Acelerar CI | Riesgo de bypass | Reject inicialmente |
| Release rehearsal | release.yml | Validar distribución | Medio | Adopt |
| Release notes versionadas | docs/releases | Trazabilidad | Bajo | Adopt |
| Draft releases | release.yml | Publicación controlada | Bajo | Adopt |
| Integración con entornos reales | testing/docker | Pruebas representativas | Medio | Adapt a Windows |
| Smoke tests reales | smoke-windows.yml | Validación ejecutable | Medio | Adopt |
| Plane | CONTRIBUTING.md | Planificación | Infraestructura adicional | Reject inicialmente |
| DCO sign-off | PR template | Procedencia contribuciones | Bajo | Adopt |
| Stack Tauri/React | architecture.md | Multiplataforma | Innecesario | Reject |
| Arquitectura de plugins | Cargo.toml | Extensibilidad | Complejidad innecesaria | Reject |

**Adoptar la metodología de [external-reference], no replicar su infraestructura ni arquitectura tecnológica.**

# W. Engineering Governance propuesta

El repositorio debe funcionar como memoria técnica persistente, independiente del agente utilizado.

```mermaid
flowchart TD
    R[Product Requirements - Qué debe cumplir] --> E[Research and Evidence - Qué sabemos]
    E --> D[Architecture Decision Records - Qué está autorizado]
    D --> A[Architecture + Agent Map - Dónde y cómo trabajar]
    A --> T[Tasks / Implementation / CI - Cambios verificables]
    T -. Nuevas evidencias .-> E
```

Los agentes no deben depender de conversaciones antiguas ni considerar el historial de un LLM superior al repositorio.

## W.1. Jerarquía de autoridad

| Prioridad | Fuente |
|---:|---|
| 1 | Requisitos aprobados e invariantes de seguridad |
| 2 | ADR aceptados |
| 3 | Contratos e interfaces formalizados |
| 4 | Arquitectura y agent map |
| 5 | Tarea autorizada |
| 6 | Implementación actual |
| 7 | Propuestas de agentes |

Si una tarea contradice un ADR aceptado, registrar conflicto y proponer modificación arquitectónica; no resolver unilateralmente mediante código.

# X. Propuesta de contrato AGENTS.md

Borrador en inglés para consistencia entre agentes, documentación, código y contribuciones.

```markdown
# Engineering Rules for Agents and Contributors

## Project status

The project is in Phase 0: technical feasibility research.

Rust and the product requirements are approved. The detection mechanism, privilege model, final architecture, product name and license are not yet approved.

Product implementation is prohibited until the mandatory feasibility gates have been satisfied and the maintainer has explicitly authorized the next phase.

## Before touching anything

- Read `docs/requirements.md`.
- Read `docs/architecture.md`.
- Consult `docs/adr/README.md` and the ADRs governing the affected behavior.
- Read the applicable research findings and experimental evidence.
- Locate the relevant component guidance in `docs/agent-map/`.
- Identify the authorized task and its acceptance criteria.

Accepted ADRs are authoritative. Do not silently contradict or amend an accepted decision.

## Scope of work

- One task, one short-lived branch.
- Do not modify unrelated components.
- Do not work on another contributor's branch.
- Record newly discovered work as separate tasks.
- Do not introduce dependencies, privileges or architecture changes without justification.
- Do not implement speculative features.

## Security invariants

- Never present inferred resolution provenance as confirmed.
- Never expose events belonging to another user or session.
- Discard events with unreliable requester attribution.
- The monitor must not perform additional DNS queries.
- The monitor must not modify resolver behavior.
- Privileged operations must be isolated and explicitly authorized.
- Never expose secrets, hostnames, addresses or private process information through ordinary diagnostics or telemetry.

## Rust standards

- Prefer safe Rust.
- Keep the domain core independent of Windows FFI and the UI.
- Isolate unsafe operations in narrowly scoped platform adapters.
- Document the safety preconditions of every unsafe block.
- Use typed errors and explicit state transitions.
- Avoid panics in operational paths.
- Use bounded queues and explicit cancellation.
- Release Windows handles and resources deterministically.
- Do not introduce asynchronous runtimes without a demonstrated requirement.

## Dependencies

Dependencies must have a documented purpose, an acceptable license, a maintained upstream and a reviewed security impact.

Keep dependency features minimal.

Commit the Cargo lockfile. Do not manually edit dependency resolution metadata.

Dependency exceptions require an owner, rationale, review date and removal condition.

## Testing

Every behavioral change must include appropriate tests.

Security-sensitive changes require negative tests.

A fixed defect must include a regression test whenever possible.

Tests must distinguish passed, failed, skipped and not executed.

Never weaken a test, CI workflow or acceptance criterion merely to obtain a successful result.

Never claim that a test was executed unless its execution and result are recorded.

Windows API behavior must be validated on the declared Windows targets. Linux, WSL and Windows Server results do not establish Windows desktop compatibility.

## Evidence

Research claims must distinguish documentation, observed source behavior, experimental findings and hypotheses.

Experiments must record the environment, commands, results, limitations and reproducible artifacts.

Unknown event schemas must not produce confirmed detections.

## Git workflow

Start from an up-to-date protected integration branch.

Use short-lived task branches and descriptive English commit messages.

Sign off commits using the Developer Certificate of Origin.

Run applicable local checks before opening a pull request.

Do not force-push protected branches.

Do not merge changes that have not satisfied the required checks.

## Critical changes

Changes to detection, attribution, privileges, IPC, unsafe code, hosts writing, updates, installer behavior, dependencies and CI require explicit security review.

An AI review is not an independent human approval.

If independent review is unavailable, record the limitation and apply the approved release restrictions.

## Definition of Done

A task is done only when:

- Its acceptance criteria are satisfied.
- Required checks have been executed.
- Test results and skipped checks are disclosed.
- Security invariants remain satisfied.
- Relevant documentation and ADRs remain accurate.
- No unrelated changes are included.
- The pull request is approved under the applicable policy.

## Documentation and language

Use English for code, comments, technical documentation and commit messages.

The product must support English and Spanish through its localization system.

Maintain one authoritative source for each type of information.

Do not duplicate architectural decisions or product state across agent-specific instruction files.
```

El contrato cambiará de fase mediante decisión explícita del mantenedor, no por terminar de crear el workspace.

# Y. Metodología ADR

## Y.1. Estados

| Estado | Significado |
|---|---|
| Proposed | Propuesta pendiente |
| Conditional | Dependiente de validación |
| Accepted | Decisión autorizada |
| Rejected | Alternativa descartada |
| Superseded | Sustituida formalmente |

## Y.2. Plantilla

```markdown
# ADR-XXXX: Decision title

- Status: Proposed
- Date: YYYY-MM-DD
- Decision owner:
- Related requirements:
- Related experiments:
- Related issues:
- Supersedes:
- Superseded by:

## Context

Describe the problem, constraints and relevant background.

## Decision

State the proposed or accepted decision explicitly.

## Alternatives

Describe the evaluated alternatives and their trade-offs.

## Evidence

Separate documented facts, experimental findings, assumptions and unresolved uncertainty.

## Consequences

Describe positive and negative consequences.

## Security implications

Document trust boundaries, privileges, privacy considerations and potential abuse.

## Validation

Define reproducible acceptance tests and required evidence.

## Conditions for reconsideration

Describe changes or findings that would justify revisiting this decision.
```

## Y.3. ADR iniciales

| ADR | Decisión | Estado propuesto |
|---|---|---|
| 0001 | Rust as implementation language | Accepted: requisito explícito |
| 0002 | Evidence-based feasibility gates | Accepted: requisito explícito |
| 0003 | Passive monitoring invariant | Accepted: requisito explícito |
| 0004 | ETW as detection candidate | Conditional |
| 0005 | Resolution provenance classification | Proposed |
| 0006 | User and session attribution model | Conditional |
| 0007 | Platform-independent domain core | Proposed |
| 0008 | Windows privilege architecture | Conditional |
| 0009 | Native Win32 desktop interface | Proposed |
| 0010 | Hosts file transactional editor | Proposed |
| 0011 | CI and quality gates | Proposed |
| 0012 | Critical code review policy | Proposed |
| 0013 | Dependency governance | Proposed |
| 0014 | Git integration workflow | Proposed |
| 0015 | MSI installation architecture | Conditional |
| 0016 | Authenticated update mechanism | Proposed |
| 0017 | Privacy and diagnostic boundaries | Proposed |
| 0018 | Supported Windows builds | Conditional |

No crear todos como aceptados. La lista refleja asuntos que requieren resolución formal.

# Z. Agent map y fuentes de verdad

Índice operativo, no segunda descripción de arquitectura.

```text
docs/agent-map/
├── README.md
├── detection.md
├── attribution.md
├── windows-platform.md
├── session-lifecycle.md
├── notifications.md
├── hosts-editor.md
├── privileged-operations.md
├── privacy.md
└── release-engineering.md
```

| Campo | Contenido |
|---|---|
| Responsibility | Responsabilidad del componente |
| Entry points | Archivos y símbolos relevantes |
| Contracts | Interfaces y contratos |
| Invariants | Referencias a invariantes |
| ADRs | Decisiones aplicables |
| Tests | Pruebas obligatorias |
| Security boundary | Frontera de seguridad |
| Common failures | Errores conocidos |
| Validation | Procedimiento de comprobación |

Phase 0: solo mapas de componentes o experimentos reales. No rellenar mapas ficticios de código inexistente.

## Z.1. Fuentes de verdad

| Información | Fuente |
|---|---|
| Qué debe hacer el producto | `docs/requirements.md` |
| Qué está demostrado | `docs/research/` |
| Decisiones técnicas | `docs/adr/` |
| Cómo encajan componentes | `docs/architecture.md` |
| Localizar código y pruebas | `docs/agent-map/` |
| Reglas colaboración | `AGENTS.md` |
| Trabajo pendiente | GitHub Issues |
| Estado release | `docs/releases/` |
| Versión distribuida | `Cargo.toml` y metadata MSI |
| Dependencias resueltas | `Cargo.lock` |
| Controles automatizados | Workflows y scripts |
| Amenazas y mitigaciones | `docs/threat-model.md` |

# AA. Git workflow

## AA.1. Comparación

| Aspecto | Trunk-based | dev/main |
|---|---|---|
| Ramas permanentes | 1 | 2 |
| Complejidad operativa | Baja | Media |
| Integración frecuente | Alta | Alta |
| Separación releases | Tags | Rama main |
| Conflictos ramas permanentes | Ninguno | Posibles |
| Adecuación mantenedor único | Alta | Media |
| Agentes concurrentes | Alta con PR y CI | Alta con PR y CI |

Propuesta: **trunk-based con `main` protegida y ramas cortas por tarea**. [external-reference] utiliza `dev` y `main`, pero no se justifica necesariamente para Phase 0.

```mermaid
gitGraph
    commit id: "Bootstrap"
    branch research/EXP-001
    checkout research/EXP-001
    commit id: "Inventory"
    commit id: "Validation"
    checkout main
    merge research/EXP-001 id: "PR 1 + CI"
    branch research/EXP-002
    checkout research/EXP-002
    commit id: "Capture"
    commit id: "Evidence"
    checkout main
    merge research/EXP-002 id: "PR 2 + CI"
```

Diagrama conceptual de integración por PR; no prescribe merge commits frente a squash.

## AA.2. Política propuesta

| Control | Decisión |
|---|---|
| Pull requests obligatorias | Sí |
| Required status checks | Sí |
| Force push en main | Prohibido |
| Eliminación de main | Prohibida |
| Ramas cortas | Sí |
| Eliminación tras merge | Sí |
| Squash merge | Preferido |
| Rebase merge | Alternativa |
| Merge commits habituales | No |
| Merge queue | Cuando exista concurrencia suficiente |
| DCO sign-off | Sí |
| Conventional Commits | Opcional |
| Commits descriptivos en inglés | Sí |
| Tags de release firmados | Recomendado |
| Commits criptográficamente firmados | Evaluar |

Verificar disponibilidad y configuración de [GitHub Rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets). DCO sign-off y firma criptográfica son mecanismos diferentes.

## AA.3. Mantenedor único

No puede proporcionar revisión humana independiente de sus propias modificaciones. Controles compensatorios: agentes independientes sin considerarlos aprobación humana, separar implementación y revisión, pruebas negativas, revisión manual del diff, auditoría externa antes de publicar componentes privilegiados, bloqueo de releases ante incumplimiento de condiciones críticas. No configurar reglas imposibles de satisfacer.

# AB. Gestión del trabajo

## AB.1. Herramientas

| Herramienta | Decisión |
|---|---|
| GitHub Issues | Adoptar |
| GitHub Projects | Adoptar cuando sea necesario |
| Plane | No adoptar inicialmente |

Issues basta para trazar requisitos, experimentos, ADR, ramas y PR.

## AB.2. Estados

```mermaid
stateDiagram-v2
    [*] --> Backlog
    Backlog --> Ready
    Ready --> InProgress
    InProgress --> Validation
    Validation --> Review
    Review --> Done
    Validation --> InProgress: Failed
    Review --> InProgress: Changes requested
    InProgress --> Blocked
    Blocked --> InProgress: Unblocked
    Done --> [*]
```

Blocked es estado o etiqueta transversal.

## AB.3. Plantilla de tarea

```markdown
## Task ID

## Objective

## Context

## Scope

## Out of scope

## Constraints and security invariants

## Related requirements

## Related ADRs

## Acceptance criteria

- [ ] Criterion 1
- [ ] Criterion 2

## Required tests

## Expected evidence

## Dependencies and blockers

## Definition of Done

- [ ] Acceptance criteria satisfied.
- [ ] Required tests executed.
- [ ] Results and limitations recorded.
- [ ] Relevant documentation updated.
- [ ] No unrelated changes.
- [ ] Required review completed.
```

## AB.4. Primer backlog

| ID | Tarea | Dependencia |
|---|---|---|
| GOV-001 | Inicializar documentación de gobernanza | Ninguna |
| GOV-002 | Consolidar requisitos aprobados | GOV-001 |
| GOV-003 | Establecer ADR y registro de decisiones | GOV-002 |
| LAB-001 | Inventariar laboratorio Windows | Ninguna |
| RES-001 | Inventario proveedor DNS Client | LAB-001 |
| RES-002 | Captura ETW de descubrimiento | RES-001 |
| RES-003 | Validar procedencia de hosts | RES-002 |
| RES-004 | Validar correlación | RES-002 |
| RES-005 | Validar atribución de usuarios | RES-004 |
| RES-006 | Evaluar privilegios | RES-002 |
| RES-007 | Compatibilidad entre builds | RES-003 |
| RES-008 | Benchmark mecanismo candidato | RES-003 |
| GATE-001 | Revisar resultado viabilidad | Evidencias completas |

# AC. CI/CD y Quality Gates

## AC.1. Workflows propuestos

| Workflow | Responsabilidad |
|---|---|
| `ci.yml` | Validaciones de código |
| `security.yml` | Auditorías y secretos |
| `lab-validation.yml` | Pruebas controladas sobre Windows |
| `smoke-windows.yml` | Validación del binario real |
| `performance.yml` | Benchmarks y regresiones |
| `release.yml` | Publicación |
| `release-rehearsal.yml` | Ensayo sin permisos de publicación |

No todos deben existir durante Phase 0. Incorporarlos conforme aparezcan los componentes que requieren esas validaciones.

## AC.2. Quality gates Rust

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
```

Para Windows:

```bash
cargo clippy --workspace --all-targets \
  --target x86_64-pc-windows-msvc \
  --locked -- -D warnings
```

Definir combinaciones de features deliberadamente. `--all-features` no sustituye pruebas individuales si hay comportamientos mutuamente excluyentes.

## AC.3. Pipeline de referencia

```mermaid
flowchart TD
    P[Pull request] --> R[Rust quality]
    P --> S[Security]
    P --> W[Windows tests]
    R --> C[Required checks]
    S --> C
    W --> C
    C --> H[Human review - Required for critical changes]
    H --> M[Merge]
```

## AC.4. Seguridad de workflows

Fijar acciones externas mediante SHA completo, conforme a [GitHub Actions Secure Use](https://docs.github.com/en/actions/reference/security/secure-use). No ejecutar código de PR no confiables en el laboratorio Windows personal ni en runners persistentes con credenciales o acceso privilegiado, incluido `windows-lab`. Los runners de laboratorio deben estar aislados de contribuciones públicas y utilizarse exclusivamente para código autorizado.

## AC.5. Release rehearsal

Mismos scripts de empaquetado y configuración de producción, salvo firma y publicación.

| Capacidad | Rehearsal | Release |
|---|---|---|
| Compilar binario release | Sí | Sí |
| Generar MSI | Sí | Sí |
| Instalar en VM | Sí | Sí |
| Ejecutar smoke tests | Sí | Sí |
| Validar versión | Sí | Sí |
| Generar SBOM | Sí | Sí |
| Acceder a claves de firma | No | Autorizado |
| Publicar GitHub Release | No | Autorizado |
| Generar metadata autenticada de actualización | No | Sí |

Las pruebas del propio workflow deben validar condiciones de ejecución, permisos, scripts de versión y rechazo de artefactos de testing.

# AD. Software Supply Chain Security

## AD.1. Política de dependencias

| Criterio | Requisito |
|---|---|
| Necesidad | Problema concreto |
| Alternativa estándar | Evaluada |
| Licencia | Compatible |
| Mantenimiento | Revisado |
| Dependencias transitivas | Revisadas |
| Features | Mínimas |
| Unsafe | Riesgo evaluado |
| Build scripts | Evaluados |
| Procedencia | Fuente autorizada |

[Cargo Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html) comparte `Cargo.lock` y permite centralizar metadata, dependencias y lints. El lockfile registra la resolución exacta de dependencias: mejora repetibilidad, pero no demuestra reproducibilidad binaria.

## AD.2. Excepciones

Cada excepción de vulnerabilidad o licencia requiere:

```text
Advisory ID
Affected dependency
Reason
Impact assessment
Mitigations
Owner
Review date
Expiration date
Removal condition
```

No aceptar excepciones indefinidas basadas únicamente en ausencia de actualización.

## AD.3. Artefactos de publicación

| Artefacto | Propósito |
|---|---|
| MSI | Instalación |
| SHA-256 | Integridad |
| SBOM CycloneDX o SPDX | Inventario |
| Build provenance | Procedencia |
| Attestation | Vinculación verificable con build |
| Manifiesto firmado | Autenticación de actualizaciones |
| Release notes | Cambios |
| Información de licencias | Cumplimiento |

GitHub dispone de [artifact attestations](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) para establecer procedencia de builds y SBOM, incluidas publicaciones de repositorios públicos.

## AD.4. Reproducibilidad

Considerar una build reproducible solo después de obtener artefactos equivalentes bajo condiciones declaradas mediante compilaciones independientes. Investigar timestamps, metadata PE, rutas de compilación, identificadores MSI y firma.

# AE. Estrategia de testing

## AE.1. Pirámide de pruebas

```mermaid
flowchart TD
    A[E2E]
    B[Windows Integration]
    C[Property tests / Fuzzing]
    D[Unit tests / Regression tests]
    A --> B --> C --> D
    S[Security and performance] -.-> A
    S -.-> B
    S -.-> C
    S -.-> D
```

Las pruebas de seguridad y rendimiento atraviesan todos los niveles.

## AE.2. Cobertura por componente

| Componente | Pruebas |
|---|---|
| Clasificación de evidencia | Casos positivos, negativos y ambiguos |
| Atribución | SID, sesiones, tokens y PID reuse |
| Parser hosts | Unit, property y fuzz |
| Editor | Round-trip, errores, permisos y concurrencia |
| IPC | Autorización, mensajes inválidos y saturación |
| Sesiones | Transiciones, suspensión y reinicio |
| Notificaciones | Cola, agregación y silenciamiento |
| Diagnósticos | Redacción y aislamiento |
| Actualizaciones | Firma inválida, downgrade y metadata corrupta |
| MSI | Install, upgrade, repair y uninstall |
| FFI | Recursos, errores Win32 y cancelación |

## AE.3. Property-based testing

- Una entrada inválida nunca provoca un panic.
- Leer y serializar un documento no modificado conserva su representación cuando sea posible.
- Un evento ambiguo nunca se clasifica como `Confirmed`.
- Un evento de otro usuario nunca alcanza el cliente.
- Una cola nunca supera sus límites.
- Reiniciar una sesión elimina sus silenciamientos.
- Un mensaje IPC inválido nunca ejecuta una operación privilegiada.
- Los diagnósticos ordinarios nunca contienen campos sensibles prohibidos.

## AE.4. Frecuencia de ejecución

| Prueba | PR | Programada | Release |
|---|---|---|---|
| Unit | Sí | Sí | Sí |
| Clippy y fmt | Sí | Sí | Sí |
| Property testing | Sí | Ampliado | Sí |
| Fuzzing | Corto | Intensivo | Sí |
| Windows integration | Según entorno seguro | Sí | Sí |
| Smoke tests | Sí cuando exista binario | Sí | Sí |
| Compatibility matrix | Parcial | Completa | Completa |
| Soak tests | No | Sí | Según riesgo |
| Performance | Básica | Completa | Sí |
| Installer tests | Si cambia empaquetado | Sí | Sí |
| Security audit | Sí | Sí | Sí |

# AF. Definition of Done

Una tarea no está terminada únicamente porque compile.

- [ ] Alcance autorizado respetado.
- [ ] Criterios de aceptación satisfechos.
- [ ] Pruebas positivas ejecutadas.
- [ ] Pruebas negativas ejecutadas cuando proceda.
- [ ] Resultados y omisiones documentados.
- [ ] Regresión cubierta.
- [ ] Invariantes de seguridad preservados.
- [ ] ADR y documentación actualizados.
- [ ] Dependencias revisadas.
- [ ] Sin cambios ajenos a la tarea.
- [ ] CI satisfactorio.
- [ ] Revisión requerida completada.

# AG. Estructura del repositorio

## AG.1. Workspace inicial — Phase 0

Inicializar después de consolidar resultados de investigaciones independientes. No representa una arquitectura de implementación.

```text
windows-hosts-monitor/
├── AGENTS.md
├── CLAUDE.md
├── README.md
├── CONTRIBUTING.md
├── SECURITY.md
├── CODE_OF_CONDUCT.md
├── .gitignore
├── .gitattributes
│
├── docs/
│   ├── requirements.md
│   ├── architecture.md
│   ├── threat-model.md
│   ├── test-plan.md
│   │
│   ├── adr/
│   │   ├── README.md
│   │   └── template.md
│   │
│   ├── agent-map/
│   │   └── README.md
│   │
│   └── research/
│       ├── README.md
│       ├── independent-reviews/
│       │   ├── review-01.md
│       │   ├── review-02.md
│       │   └── review-03.md
│       ├── synthesis.md
│       ├── reference-audit.md
│       ├── evidence-register.md
│       └── experiments/
│
├── testing/
│   └── lab/
│       └── README.md
│
└── .github/
    ├── CODEOWNERS
    ├── pull_request_template.md
    ├── ISSUE_TEMPLATE/
    └── workflows/
```

No generar todavía crates vacíos, interfaz de ejemplo, Hello World, instalador, servicio Windows, motor ficticio, licencia no seleccionada ni workflows que afirmen validar código inexistente. No publicar como proyecto open source antes de resolver licencia.

## AG.2. Estructura candidata después del GO

```text
windows-hosts-monitor/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── deny.toml
├── LICENSE
├── CHANGELOG.md
├── AGENTS.md
├── CLAUDE.md
├── README.md
├── CONTRIBUTING.md
├── SECURITY.md
├── CODE_OF_CONDUCT.md
│
├── crates/
│   ├── core/
│   └── windows-platform/
│
├── apps/
│   ├── desktop/
│   ├── hosts-helper/
│   └── monitor-service/       # Only if justified
│
├── installer/
├── benchmarks/
├── testing/
│   ├── fixtures/
│   ├── integration/
│   ├── security/
│   └── lab/
│
├── scripts/
├── docs/
│   ├── requirements.md
│   ├── architecture.md
│   ├── threat-model.md
│   ├── privacy.md
│   ├── performance.md
│   ├── test-plan.md
│   ├── release-process.md
│   ├── adr/
│   ├── agent-map/
│   ├── research/
│   └── releases/
│
└── .github/
    ├── CODEOWNERS
    ├── ISSUE_TEMPLATE/
    ├── pull_request_template.md
    └── workflows/
```

Inicialmente bastarían dos librerías principales: **`core`**, políticas de evidencia, contratos, estados, parser de hosts y validación independiente de Windows; **`windows-platform`**, acceso Win32, ETW, identidad de procesos, sesiones, filesystem y wrappers de recursos. Los ejecutables las consumirían mediante adaptadores. Dividir más componentes solo cuando haya fronteras de dependencias, seguridad o reutilización justificadas.

# AH. Roadmap condicionado al éxito de la PoC

```mermaid
flowchart TD
    A[Phase 0A - Engineering bootstrap] --> B[Phase 0B - Technical experiments]
    B --> G{Gate Review}
    G -->|NO-GO| X[Cancelar producto]
    G -->|INDETERMINATE| B
    G -->|GO y aprobación humana| C[Phase 1 - Detection core]
    C --> D[Phase 2 - Desktop application]
    D --> E[Phase 3 - Hosts management]
    E --> F[Phase 4 - Preview release]
    F --> H[Phase 5 - Stable v1.0]
```

| Fase | Objetivo |
|---|---|
| Phase 0A — Engineering bootstrap | Consolidar tres investigaciones independientes, requisitos, governance, ADR y registro de incertidumbres |
| Phase 0B — Technical experiments | Descubrimiento ETW, procedencia, correlación, atribución, privilegios y compatibilidad |
| Gate Review | GO, NO-GO o necesidad de evidencia adicional; aprobación humana explícita |
| Phase 1 — Detection core | Motor validado, clasificación de evidencia, identidad y regresiones |
| Phase 2 — Desktop application | System tray, notificaciones, historial y sesiones |
| Phase 3 — Hosts management | Editor, backups, cambios externos y operaciones privilegiadas |
| Phase 4 — Preview release | MSI, smoke tests, documentación, compatibilidad y distribución manual |
| Phase 5 — Stable v1.0 | Actualizaciones autenticadas, revisión de seguridad, rendimiento validado y telemetría opt-in |

# AI. Nombre y licencia

## AI.1. Propuestas de nombre

| Nombre | Claridad | Originalidad estimada | Observaciones |
|---|---:|---:|---|
| HostTrace | 9/10 | 4/10 | Colisión encontrada |
| HostsLens | 8/10 | 4/10 | Colisión encontrada |
| HostsSignal | 9/10 | 7/10 | Muy descriptivo |
| HostsProof | 9/10 | 7/10 | Implica evidencia demostrable |
| HostOrigin | 7/10 | 5/10 | Puede confundirse con hosting |
| HostsWatch | 9/10 | 4/10 | Nombre genérico |
| HostsScope | 8/10 | 7/10 | Orientado a observabilidad |
| Resolens | 6/10 | 8/10 | Marca más abstracta |
| Resolvigil | 6/10 | 8/10 | Original, menos fácil de pronunciar |
| HostsBeacon | 8/10 | 7/10 | Adecuado para notificaciones |
| HostsPulse | 8/10 | 7/10 | Monitorización |
| NameOrigin | 7/10 | 6/10 | Alcance potencialmente amplio |
| HostsWitness | 8/10 | 8/10 | Asociado a evidencia |
| HostsSentinel | 8/10 | 5/10 | Puede sugerir seguridad activa |
| ResolveMark | 7/10 | 7/10 | Nombre flexible |

Colisiones localizadas en informe original: [HostTrace](https://github.com/fyyyn1210/hosttrace), [HostsLens](https://0x69.ru/utilities/hostslens/). La búsqueda del resto no fue exhaustiva. Las puntuaciones representan valoración lingüística y posicionamiento, no disponibilidad jurídica.

Preferidos: **HostsSignal** (monitorización), **HostsProof** (procedencia verificable), **HostsWitness** (observación pasiva con evidencia). Mantener identificador provisional neutral durante Phase 0.

## AI.2. Comparación de licencias

| Característica | MIT | Apache 2.0 | MIT/Apache dual | GPLv3 |
|---|---|---|---|---|
| Uso comercial | Sí | Sí | Sí | Sí |
| Uso propietario | Sí | Sí | Sí | Limitado por copyleft |
| Concesión expresa de patentes | No específica | Sí | Según licencia elegida | Sí |
| Copyleft | No | No | No | Sí |
| Complejidad | Baja | Media | Media | Alta |
| Adopción empresarial | Favorable | Favorable | Favorable | Depende |
| Ecosistema Rust | Habitual | Habitual | Muy habitual | Menos frecuente |

**Recomendación provisional: Apache License 2.0.** Facilita contribuciones, distribución y uso empresarial e incluye concesión expresa de patentes. Es la licencia utilizada por [external-reference] según el informe original. La licencia dual MIT/Apache 2.0 también es una alternativa habitual en Rust. Decisión final del propietario.

Referencias: [MIT](https://opensource.org/license/mit), [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0), [GPLv3](https://www.gnu.org/licenses/gpl-3.0.html).

# AJ. Registro de riesgos

| ID | Riesgo | Impacto | Prioridad |
|---|---|---|---|
| R01 | No existe señal causal de procedencia | Cancelación | Crítica |
| R02 | Eventos ETW ambiguos | Falsos positivos | Crítica |
| R03 | Atribución incorrecta al usuario | Privacidad | Crítica |
| R04 | Cambio de esquemas entre builds | Incompatibilidad | Alta |
| R05 | ETW requiere privilegios amplios | Seguridad | Alta |
| R06 | Consumo trasladado a DNS Client | Rendimiento | Alta |
| R07 | Cobertura insuficiente en navegadores | Utilidad reducida | Alta |
| R08 | Pérdidas de eventos | Fiabilidad | Alta |
| R09 | Helper vulnerable | Escalada de privilegios | Crítica |
| R10 | Escrituras concurrentes sobre hosts | Corrupción | Alta |
| R11 | Backup manipulado | Integridad | Alta |
| R12 | Actualizaciones no autenticadas | Supply chain | Crítica |
| R13 | DND no observable correctamente | UX | Media |
| R14 | Cambios inseguros de agentes | Seguridad | Alta |
| R15 | CI verde con pruebas omitidas | Falsa confianza | Alta |
| R16 | Documentación contradictoria | Mantenibilidad | Alta |
| R17 | Dependencias innecesarias | Consumo y seguridad | Media |
| R18 | Laboratorio accesible a código no confiable | Compromiso del entorno | Crítica |
| R19 | Ausencia de revisión independiente | Seguridad | Alta |
| R20 | Sobreingeniería antes de resolver viabilidad | Coste | Alta |

# AK. Decisiones pendientes

| Decisión | Bloqueante para producto | Bloqueante para PoC |
|---|---|---|
| Procedencia confirmada de hosts | Sí | No |
| Atribución fiable | Sí | No |
| Permisos necesarios | Sí | No |
| Arquitectura final | Sí | No |
| Nombre definitivo | No | No |
| Licencia | Para publicación | No |
| `windows` frente a `windows-sys` | Sí | No |
| Servicio residente | Sí | No |
| Política exacta de sesiones múltiples | Sí | No |
| Presupuesto de rendimiento definitivo | Sí | No |
| Compatibilidad Windows histórica | Sí | No |
| Estrategia de actualización | Antes de release | No |
| Revisión humana independiente | Antes de cambios críticos | No |
| Configuración GitHub definitiva | Antes de colaboración | No |

No hay requisitos adicionales imprescindibles para diseñar los primeros experimentos.

# AL. Matriz ponderada de Engineering Governance

Valoraciones de diseño, no resultados de auditoría de madurez operativa.

| Criterio | Peso | [external-reference] adaptado mínimamente | Modelo propuesto | Desarrollo informal |
|---|---:|---:|---:|---:|
| Supply chain security | 25% | 8 | 9 | 3 |
| Testing | 25% | 9 | 9 | 4 |
| Gobernanza del código | 20% | 8 | 9 | 3 |
| Documentación | 15% | 9 | 9 | 4 |
| Adecuación a agentes | 10% | 10 | 9 | 3 |
| Complejidad operativa | 5% | 5 | 8 | 10 |
| **Total** | **100%** | **8,45** | **8,95** | **3,75** |

```mermaid
xychart-beta
    title "Engineering Governance - valoración de diseño"
    x-axis ["Propuesta", "[external-reference] adaptado", "Informal"]
    y-axis "Puntuación / 10" 0 --> 10
    bar [8.95, 8.45, 3.75]
```

El modelo propuesto recibe valoración ligeramente superior por revisión humana de fronteras críticas, reducción de herramientas innecesarias y fase experimental previa a implementación. No significa que sea más maduro que [external-reference] en funcionamiento: [external-reference] dispone de controles implementados; este modelo es una propuesta. La tabla conserva los datos si el visor Mermaid no admite `xychart-beta`.

# AM. Referencias verificables

## Microsoft Windows

| Referencia | Utilidad |
|---|---|
| [DNS Queries and Lookups](https://learn.microsoft.com/en-us/windows-server/networking/dns/queries-lookups) | Resolver y caché |
| [Troubleshoot DNS Client Name Resolution Issues](https://learn.microsoft.com/en-us/troubleshoot/windows-client/networking/troubleshoot-dns-client-resolution-issues) | Comportamiento de hosts |
| [DNS Constants](https://learn.microsoft.com/en-us/windows/win32/dns/dns-constants) | Flags de consulta |
| [DNSAPI](https://learn.microsoft.com/en-us/windows/win32/api/_dns/) | APIs DNS |
| [StartTraceW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew) | Sesiones y privilegios |
| [Consuming Events](https://learn.microsoft.com/en-us/windows/win32/etw/consuming-events) | Consumo ETW |
| [Retrieving Event Data Using TDH](https://learn.microsoft.com/en-us/windows/win32/etw/retrieving-event-data-using-tdh) | Decodificación |
| [ENABLE_TRACE_PARAMETERS](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/ns-evntrace-enable_trace_parameters) | Filtros y extended data |
| [EVENT_HEADER_EXTENDED_DATA_ITEM](https://learn.microsoft.com/en-us/windows/win32/api/evntcons/ns-evntcons-event_header_extended_data_item) | Identidad ETW |
| [WTSRegisterSessionNotification](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification) | Ciclo de vida |
| [Named Pipe Security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights) | Aislamiento IPC |
| [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) | Vigilancia de hosts |
| [ReplaceFileW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew) | Reemplazo fichero |
| [SHQueryUserNotificationState](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shqueryusernotificationstate) | Estado notificaciones |
| [Windows Release Health](https://learn.microsoft.com/windows/release-health/) | Versiones soportadas |

## Rust y GitHub

| Referencia | Utilidad |
|---|---|
| [Microsoft windows-rs](https://github.com/microsoft/windows-rs) | Bindings Windows |
| [Cargo Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html) | Organización |
| [Cargo.toml vs Cargo.lock](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html) | Dependencias |
| [RustSec](https://rustsec.org/) | Vulnerabilidades |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | Licencias y dependencias |
| [GitHub Actions Secure Use](https://docs.github.com/en/actions/reference/security/secure-use) | Seguridad CI |
| [GitHub Rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets) | Gobernanza Git |
| [Artifact Attestations](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) | Build provenance |

## Investigación secundaria

Útil para identificar mecanismos que requieren validación experimental, no contratos oficiales de Windows:

- [NirSoft DNSLookupView](https://www.nirsoft.net/utils/dns_lookup_view.html).
- [ETW DNS example](https://github.com/asgarciap/etw-dns).
- [Velociraptor: Event Tracing for Windows](https://www.velociraptor-docs.org/blog/2021/2021-08-18-velociraptor-and-etw/).
- [PSalander DNS provider event inventory](https://github.com/matthastings/PSalander/blob/master/PSWasp/Providers/MS-Windows-DNS-Client/Monitored-DNS-Events).

# AN. Consolidación de las tres investigaciones independientes

No elegir el informe con la arquitectura más atractiva. Consolidar mediante una matriz de afirmaciones y evidencias.

| Claim ID | Afirmación | LLM 1 | LLM 2 | LLM 3 | Evidencia | Estado |
|---|---|---|---|---|---|---|
| C001 | ETW observa resoluciones | Pendiente | Pendiente | Pendiente | Documentación | Verificar |
| C002 | ETW distingue hosts de caché DNS | Pendiente | Pendiente | Pendiente | Experimental | Sin resolver |
| C003 | SID identifica al solicitante | Pendiente | Pendiente | Pendiente | Experimental | Sin resolver |
| C004 | Monitor viable sin servicio | Pendiente | Pendiente | Pendiente | Permisos | Sin resolver |
| C005 | Interfaz nativa Rust viable | Pendiente | Pendiente | Pendiente | APIs | Candidato |

Cada desacuerdo debe convertirse en experimento, búsqueda documental adicional o decisión explícita del mantenedor.

**El consenso entre tres modelos no constituye evidencia técnica.** Si los tres reproducen la misma interpretación incorrecta de un evento ETW, el resultado sigue siendo incorrecto.

El workspace inicial debe conservar los tres informes originales, su síntesis y las referencias utilizadas. AGENTS.md se nutrirá de prácticas aprobadas; los ADR permanecerán condicionados a evidencia.

```mermaid
flowchart TD
    A[Independent review 1] --> S[Synthesis and claim register]
    B[Independent review 2] --> S
    C[Independent review 3] --> S
    S --> D{Disagreement or unverified claim?}
    D -->|Sí| E[Experiment / primary source / maintainer decision]
    E --> S
    D -->|No| F[Evidence register and proposed ADRs]
    F --> G[Maintainer approval]
    G --> H[Governed workspace and authorized tasks]
```

---

# Veredicto final

**CONDITIONAL GO**

Existe un candidato técnicamente razonable para desarrollar una PoC, pero no existe evidencia suficiente para aprobar la implementación del producto.

| Aspecto | Resultado |
|---|---|
| Viabilidad del producto | Indeterminada |
| Arquitectura candidata | Condicionada |
| Gobernanza de ingeniería | Diseñada |
| Inicialización del workspace | Recomendada |
| Desarrollo de la PoC | Recomendado |
| Implementación del producto | No autorizada |

**Limitaciones de la investigación:** no se han ejecutado experimentos sobre Windows, no se ha verificado un snapshot inmutable de [external-reference], su auditoría de directorios es parcial y no se han comprobado las configuraciones efectivas de protección de ramas. Los presupuestos de rendimiento, puntuaciones arquitectónicas y límites internos son propuestas pendientes de validación. No se ha creado ningún repositorio, escrito código del producto ni modificado el laboratorio Windows.

La siguiente fase debería consolidar las tres investigaciones, inicializar el workspace de gobernanza y resolver los experimentos de Phase 0 utilizando `windows-lab`.

La primera cuestión técnica que debe resolver ese workspace es:

> Can Windows expose passive, causally attributable evidence that a specific name resolution originated from the hosts file, rather than a DNS-derived cache entry, while reliably identifying the requesting user?

Hasta que esa pregunta tenga una respuesta afirmativa respaldada por evidencia reproducible, el proyecto debe permanecer en fase de investigación.
