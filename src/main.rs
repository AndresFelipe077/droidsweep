//! droidsweep command-line interface (Spanish UI).

use std::io::{self, Write};
use std::process::ExitCode;

use droidsweep::actions;
use droidsweep::apps::{self, AppEntry};
use droidsweep::battery::wakeups;
use droidsweep::battery::BatteryReport;
use droidsweep::bloat;
use droidsweep::connectivity::{self, friendly};
use droidsweep::device::{self, DeviceInfo};
use droidsweep::display;
use droidsweep::dns::{self, DnsMode};
use droidsweep::format::human_kb;
use droidsweep::network::{self, human_bytes};
use droidsweep::privacy;
use droidsweep::registry::Registry;
use droidsweep::selection::parse_selection;
use droidsweep::shell::{self, AdbShell, Shell};
use droidsweep::storage;
use droidsweep::{shizuku, Error};

mod style {
    pub const RESET: &str = "\x1b[0m";
    pub const BOLD: &str = "\x1b[1m";
    pub const GREEN: &str = "\x1b[32m";
    pub const YELLOW: &str = "\x1b[33m";
    pub const RED: &str = "\x1b[31m";
    pub const CYAN: &str = "\x1b[36m";
    pub const GRAY: &str = "\x1b[90m";
}
use style::*;

const HELP: &str = "\
droidsweep — limpia y acelera tu Android por ADB

Uso:
  droidsweep                       menú interactivo
  droidsweep todo                  limpieza completa (caché + basura + cerrar apps)
  droidsweep cache                 borra la caché de todas las apps
  droidsweep basura                borra miniaturas, cachés externas y logs
  droidsweep optimizar             compila las apps (abren más rápido)
  droidsweep animaciones [0|0.5|1] cambia la velocidad de las animaciones
  droidsweep bloat                 quitar bloatware (interactivo)
  droidsweep restaurar             restaurar apps quitadas
  droidsweep grandes               archivos de más de 100 MB (puedes borrarlos)
  droidsweep bateria               informe de batería: salud y apps que más gastan
  droidsweep apps                  limitar segundo plano y congelar apps
  droidsweep almacenamiento        medios de WhatsApp/Telegram, APKs, duplicados y apps pesadas
  droidsweep privacidad            quién usó cámara, micrófono y ubicación; quitar permisos
  droidsweep pantalla [60|90]      frecuencia de la pantalla (fluidez o batería)
  droidsweep red                   diagnóstico de datos móviles (H+ sin internet, sin 4G)
  droidsweep datos                 datos móviles por app y bloqueo en 2º plano
  droidsweep dns [proveedor|auto|anterior]  bloqueo de anuncios por DNS privado
  droidsweep shizuku               inicia Shizuku (para usar la app de droidsweep en el teléfono)
  droidsweep info                  información del teléfono
  droidsweep --version             versión";

// ───────────────────────── terminal helpers ─────────────────────────

fn ask(msg: &str) -> String {
    print!("{msg}");
    io::stdout().flush().ok();
    let mut s = String::new();
    io::stdin().read_line(&mut s).ok();
    s.trim().to_string()
}

fn confirm(msg: &str) -> bool {
    matches!(
        ask(&format!("{msg} [s/N] ")).to_lowercase().as_str(),
        "s" | "si" | "sí" | "y" | "yes"
    )
}

fn step(msg: &str) {
    println!("{CYAN}▸{RESET} {msg}");
}

fn done(msg: &str) {
    println!("  {GREEN}✔{RESET} {msg}");
}

fn fail(msg: &str) {
    println!("  {RED}✘{RESET} {msg}");
}

// ───────────────────────── device selection ─────────────────────────

fn connect() -> Result<AdbShell, Error> {
    let mut serials = shell::list_devices()?;
    let serial = if serials.len() == 1 {
        serials.remove(0)
    } else {
        println!("Hay varios dispositivos:");
        for (i, s) in serials.iter().enumerate() {
            println!("  {}) {s}", i + 1);
        }
        let n: usize = ask("¿Cuál? ").parse().unwrap_or(1);
        let idx = n.saturating_sub(1).min(serials.len() - 1);
        serials.swap_remove(idx)
    };
    Ok(AdbShell::new(serial))
}

fn print_connection_help(err: &Error) {
    match err {
        Error::AdbNotFound => {
            println!("{RED}No encuentro el comando `adb`.{RESET}");
            println!(
                "Instálalo: Fedora `sudo dnf install android-tools`, Debian/Ubuntu `sudo apt install adb`,"
            );
            println!("macOS `brew install android-platform-tools`.");
        }
        Error::Unauthorized => {
            println!("{YELLOW}El teléfono está conectado pero sin autorizar.{RESET}");
            println!("Desbloquéalo y acepta \"¿Permitir depuración USB?\" (marca \"Permitir siempre\").");
        }
        _ => {
            println!("{YELLOW}No hay ningún teléfono conectado.{RESET}\n");
            println!("{BOLD}Cómo conectarlo (Xiaomi / Redmi / POCO):{RESET}");
            println!("  1. Ajustes → Sobre el teléfono → toca 7 veces \"Versión de MIUI/HyperOS\".");
            println!("  2. Ajustes → Ajustes adicionales → Opciones de desarrollador:");
            println!("       • activa {BOLD}Depuración USB{RESET}");
            println!(
                "       • activa {BOLD}Depuración USB (ajustes de seguridad){RESET}  ← necesario en Xiaomi"
            );
            println!("  3. Conecta el cable USB y acepta el aviso en la pantalla del teléfono.");
            println!("\n{GRAY}Otras marcas: Ajustes → Acerca del teléfono → toca 7 veces \"Número de compilación\",");
            println!("luego Opciones de desarrollador → Depuración USB.{RESET}");
        }
    }
}

// ───────────────────────── commands ─────────────────────────

fn show_info(sh: &impl Shell) {
    let i = DeviceInfo::read(sh);
    println!("\n{BOLD}📱 {} {}{RESET}", i.manufacturer, i.model);
    if i.vendor_os.is_empty() {
        println!("   Android {}", i.android);
    } else {
        println!("   Android {}  ·  {}", i.android, i.vendor_os);
    }
    let pct = i.storage.used_percent();
    let color = match pct {
        91.. => RED,
        76..=90 => YELLOW,
        _ => GREEN,
    };
    println!(
        "   Almacenamiento: {color}{} libres{RESET} de {} ({pct}% usado)",
        human_kb(i.storage.free_kb),
        human_kb(i.storage.total_kb)
    );
    println!(
        "   RAM disponible: {} de {}",
        human_kb(i.mem_available_kb),
        human_kb(i.mem_total_kb)
    );
    if let Some(b) = i.battery_percent {
        println!("   Batería: {b}%");
    }
    println!(
        "   Apps: {} en total ({} instaladas por ti)\n",
        i.packages, i.user_packages
    );
}

fn cmd_cache(sh: &impl Shell) {
    step("Borrando la caché de todas las apps…");
    let freed = actions::clear_app_cache(sh);
    done(&format!("Caché interna borrada ({})", human_kb(freed)));
}

fn cmd_junk(sh: &impl Shell) {
    step("Borrando archivos basura (miniaturas, cachés externas, logs)…");
    let freed = actions::clean_junk(sh);
    done(&format!("Basura borrada ({})", human_kb(freed)));
}

fn cmd_kill(sh: &impl Shell) {
    step("Cerrando apps en segundo plano…");
    actions::kill_background(sh);
    done("Apps en segundo plano cerradas");
}

fn cmd_optimize(sh: &impl Shell) {
    step("Optimizando (compilando) las apps… puede tardar varios minutos, no desconectes.");
    match actions::optimize_apps(sh) {
        Ok(()) => done("Apps optimizadas: abrirán más rápido y gastarán menos batería"),
        Err(e) => fail(&e.to_string()),
    }
}

fn cmd_quick_clean(sh: &impl Shell) {
    let before = device::free_kb(sh);
    cmd_cache(sh);
    cmd_junk(sh);
    cmd_kill(sh);
    let freed = device::free_kb(sh).saturating_sub(before);
    println!(
        "\n{GREEN}{BOLD}✨ Listo. Espacio liberado: {}{RESET}",
        human_kb(freed)
    );
}

fn cmd_set_animations(sh: &impl Shell, scale: &str) {
    match actions::set_animation_scale(sh, scale) {
        Ok(()) => done(&format!("Animaciones a {scale}×")),
        Err(e) => fail(&e.to_string()),
    }
}

fn cmd_animations_menu(sh: &impl Shell) {
    println!(
        "\n{BOLD}Velocidad de animaciones{RESET}  (actual: {})",
        actions::animation_scale(sh)
    );
    println!("  1) Rápidas (0.5×)  {GRAY}← recomendado{RESET}");
    println!("  2) Sin animaciones (0×)");
    println!("  3) Normales (1×)  {GRAY}← restaurar{RESET}");
    let scale = match ask("Opción: ").as_str() {
        "1" => "0.5",
        "2" => "0",
        "3" => "1",
        _ => return,
    };
    cmd_set_animations(sh, scale);
}

fn cmd_debloat(sh: &impl Shell) {
    step("Buscando bloatware instalado…");
    let found = bloat::find_installed(&device::packages(sh));
    if found.is_empty() {
        done("No encontré bloatware conocido. ¡Tu teléfono está limpio!");
        return;
    }
    println!("\nEncontré {BOLD}{}{RESET} apps innecesarias:\n", found.len());
    for (i, app) in found.iter().enumerate() {
        println!(
            "  {:>2}) {}  {GRAY}{}{RESET}",
            i + 1,
            app.description,
            app.package
        );
    }
    println!("\n{GRAY}Se quitan solo para tu usuario y puedes restaurarlas con \"Restaurar apps\".{RESET}");
    let chosen = parse_selection(
        &ask("\n¿Cuáles quito? (ej: 1,3,5-8 · \"todos\" · Enter = ninguna): "),
        found.len(),
    );
    if chosen.is_empty() || !confirm(&format!("¿Quitar {} apps?", chosen.len())) {
        return;
    }

    let mut registry = Registry::load(Registry::default_path());
    let (mut ok, mut failed) = (0, 0);
    for app in chosen.into_iter().map(|i| found[i]) {
        match actions::uninstall_for_user(sh, app.package) {
            Ok(()) => {
                done(app.description);
                registry.add(app.package);
                ok += 1;
            }
            Err(e) => {
                fail(&format!("{}: {e}", app.description));
                failed += 1;
            }
        }
    }
    if let Err(e) = registry.save() {
        fail(&format!("No pude guardar el registro: {e}"));
    }
    let failed_msg = if failed > 0 {
        format!(", {failed} fallaron")
    } else {
        String::new()
    };
    println!("\n{GREEN}{ok} apps quitadas{RESET}{failed_msg}.");
    println!("{GRAY}Registro: {}{RESET}", registry.path().display());
}

fn cmd_restore(sh: &impl Shell) {
    let mut registry = Registry::load(Registry::default_path());
    let packages = registry.packages().to_vec();
    if packages.is_empty() {
        println!("No hay apps quitadas registradas.");
        println!("{GRAY}Manual: adb shell cmd package install-existing <paquete>{RESET}");
        return;
    }
    for (i, p) in packages.iter().enumerate() {
        let desc = bloat::lookup(p).map_or("", |b| b.description);
        println!("  {:>2}) {desc}  {GRAY}{p}{RESET}", i + 1);
    }
    for i in parse_selection(&ask("¿Cuáles restauro? (ej: 1,3 · \"todos\"): "), packages.len()) {
        let p = &packages[i];
        match actions::restore(sh, p) {
            Ok(()) => {
                done(&format!("Restaurada {p}"));
                registry.remove(p);
            }
            Err(e) => fail(&format!("{p}: {e}")),
        }
    }
    if let Err(e) = registry.save() {
        fail(&format!("No pude guardar el registro: {e}"));
    }
}

fn cmd_large_files(sh: &impl Shell) {
    step("Buscando archivos de más de 100 MB…");
    let files = actions::large_files(sh, 100);
    if files.is_empty() {
        done("No hay archivos grandes.");
        return;
    }
    let total: u64 = files.iter().map(|f| f.size_kb).sum();
    println!(
        "\n  {BOLD}{} archivos, {} en total{RESET}\n",
        files.len(),
        human_kb(total)
    );
    let shown: Vec<_> = files.iter().take(30).collect();
    for (i, f) in shown.iter().enumerate() {
        println!(
            "  {:>2}) {:>10}  {}",
            i + 1,
            human_kb(f.size_kb),
            f.path.trim_start_matches("/sdcard/")
        );
    }
    let chosen = parse_selection(&ask("\n¿Cuáles borro? (ej: 1,3; Enter = ninguno): "), shown.len());
    if chosen.is_empty() {
        return;
    }
    for &i in &chosen {
        println!("  {RED}borrar{RESET} {}", shown[i].path);
    }
    if !confirm("Se borrarán para siempre (no van a la papelera). ¿Continuar?") {
        return;
    }
    let paths: Vec<String> = chosen.into_iter().map(|i| shown[i].path.clone()).collect();
    match storage::delete_files(sh, &paths) {
        Ok(freed) => done(&format!("{} liberados", human_bytes(freed))),
        Err(e) => fail(&e.to_string()),
    }
}

fn cmd_battery(sh: &impl Shell) {
    step("Leyendo el estado de la batería…");
    let r = BatteryReport::read(sh);
    println!();
    let level = r.level.map_or("?".to_string(), |l| format!("{l}%"));
    let charging = if r.charging { " (cargando)" } else { "" };
    println!("  {BOLD}🔋 Batería: {level}{charging}{RESET}");
    let temp = r.temperature_c.map_or("?".to_string(), |t| format!("{t:.1} °C"));
    let temp_color = match r.temperature_c {
        Some(t) if t >= 42.0 => RED,
        Some(t) if t >= 37.0 => YELLOW,
        _ => GREEN,
    };
    println!(
        "     Salud: {}   Temperatura: {temp_color}{temp}{RESET}",
        r.health
    );
    if let Some(v) = r.voltage_mv {
        println!("     Voltaje: {v} mV");
    }
    if let (Some(drain), Some(cap)) = (r.drain_mah, r.capacity_mah) {
        println!(
            "     Desde la última carga completa: {drain} mAh gastados de {cap} mAh, {} con batería",
            r.time_on_battery
        );
    }
    let top: Vec<_> = r.apps.iter().filter(|a| a.total_mah >= 1.0).take(12).collect();
    if top.is_empty() {
        println!("\n  {GRAY}Aún no hay datos de consumo por app (se reinician al cargar al 100%).{RESET}");
        return;
    }
    println!("\n  {BOLD}Apps que más gastan desde la última carga{RESET}  {GRAY}(mAh total · en segundo plano){RESET}\n");
    for a in top {
        let bg_color = if a.background_mah >= 20.0 { YELLOW } else { GRAY };
        println!(
            "  {:>7.1}  {bg_color}{:>6.1} 2º plano{RESET}  {}",
            a.total_mah, a.background_mah, a.package
        );
    }
    let wake = wakeups(sh);
    if !wake.is_empty() {
        println!(
            "\n  {BOLD}Apps que más despiertan al teléfono{RESET}  {GRAY}(desde que se encendió){RESET}\n"
        );
        for w in wake.iter().take(10) {
            println!("  {:>6} despertares  {}", w.wakeups, w.package);
        }
    }
    println!("\n{GRAY}Consejo: limita en segundo plano las que gastan mucho o despiertan mucho al teléfono (droidsweep apps).{RESET}");
}

fn describe_minutes(m: u64) -> String {
    match m {
        0..=59 => format!("hace {m} min"),
        60..=1439 => format!("hace {} h", m / 60),
        _ => format!("hace {} días", m / 1440),
    }
}

fn cmd_privacy(sh: &impl Shell) {
    loop {
        step("Revisando quién usó cámara, micrófono y ubicación (últimos 7 días)…");
        let list = privacy::recent_access(sh, 7);
        if list.is_empty() {
            done("Ninguna app usó cámara, micrófono ni ubicación en los últimos 7 días.");
            return;
        }
        println!("\n  {GRAY}#   uso           cuándo             permiso    paquete{RESET}");
        for (i, a) in list.iter().enumerate() {
            let when = format!(
                "{}{}",
                describe_minutes(a.minutes_ago),
                if a.background { " (2º plano)" } else { "" }
            );
            let perm = if a.protected {
                format!("{GRAY}protegida{RESET}")
            } else if a.allowed {
                "concedido".to_string()
            } else {
                format!("{GRAY}quitado{RESET}  ")
            };
            println!(
                "  {:>2}) {:<12}  {:<17}  {perm}  {}",
                i + 1,
                a.sensor.label(),
                when,
                a.package
            );
        }
        println!("\n{GRAY}Quitar un permiso es reversible: la app lo volverá a pedir y puedes concederlo en Ajustes.{RESET}");
        let chosen = parse_selection(
            &ask("¿A cuáles quito el permiso? (ej: 1,3; Enter = salir): "),
            list.len(),
        );
        if chosen.is_empty() {
            return;
        }
        for a in chosen.into_iter().map(|i| &list[i]) {
            match privacy::revoke(sh, &a.package, a.sensor) {
                Ok(()) => done(&format!("{}: sin permiso de {}", a.package, a.sensor.label())),
                Err(e) => fail(&format!("{}: {e}", a.package)),
            }
        }
    }
}

fn cmd_refresh_rate(sh: &impl Shell, arg: Option<&str>) {
    let info = display::refresh_rate(sh);
    let hz = match arg.and_then(|a| a.parse::<u32>().ok()) {
        Some(hz) => hz,
        None => {
            println!(
                "\n{BOLD}🖥️  Frecuencia de pantalla{RESET}: ahora {} Hz",
                info.current
            );
            println!("{GRAY}   Más Hz = más fluido; 60 Hz = ahorra batería.{RESET}");
            let options: Vec<String> = info.supported.iter().map(|h| format!("{h}")).collect();
            match ask(&format!(
                "Elige ({}) o Enter para no cambiar: ",
                options.join("/")
            ))
            .parse()
            {
                Ok(hz) => hz,
                Err(_) => return,
            }
        }
    };
    match display::set_refresh_rate(sh, hz) {
        Ok(()) => done(&format!("Pantalla a {hz} Hz")),
        Err(e) => fail(&e.to_string()),
    }
}

fn describe_use(days: Option<u32>) -> String {
    match days {
        None => "sin uso registrado".to_string(),
        Some(0) => "hoy".to_string(),
        Some(1) => "ayer".to_string(),
        Some(d) => format!("hace {d} días"),
    }
}

fn print_apps(list: &[AppEntry]) {
    println!("\n  {GRAY}#   estado        último uso            2º plano  paquete{RESET}");
    for (i, a) in list.iter().enumerate() {
        let state = if a.frozen {
            format!("{YELLOW}congelada{RESET}  ")
        } else if a.restricted {
            format!("{CYAN}limitada{RESET}   ")
        } else if a.protected {
            format!("{GRAY}protegida{RESET}  ")
        } else {
            "normal     ".to_string()
        };
        println!(
            "  {:>2}) {state}  {:<20}  {:>6.1}  {}",
            i + 1,
            describe_use(a.days_since_use),
            a.background_mah,
            a.package
        );
    }
}

fn cmd_apps(sh: &impl Shell) {
    loop {
        step("Analizando tus apps (uso, consumo y estado)…");
        let list = apps::list(sh);
        if list.is_empty() {
            done("No encontré apps instaladas por ti.");
            return;
        }
        print_apps(&list);
        println!("\n{GRAY}Limitar: la app funciona al abrirla, pero no corre en segundo plano (puede retrasar sus notificaciones).");
        println!("Congelar: desaparece y no gasta nada hasta que la descongeles; conserva sus datos.{RESET}");
        println!("\n  l) Limitar segundo plano   p) Permitir segundo plano   c) Congelar   d) Descongelar   Enter) Salir");
        let (action, label) = match ask("> ").to_lowercase().as_str() {
            "l" => ("limit", "limitar"),
            "p" => ("allow", "permitir"),
            "c" => ("freeze", "congelar"),
            "d" => ("unfreeze", "descongelar"),
            _ => return,
        };
        let chosen = parse_selection(
            &ask(&format!("¿Qué apps quieres {label}? (ej: 1,3,5-8): ")),
            list.len(),
        );
        for a in chosen.into_iter().map(|i| &list[i]) {
            let result = match action {
                "limit" => apps::set_background_restricted(sh, &a.package, true),
                "allow" => apps::set_background_restricted(sh, &a.package, false),
                "freeze" => apps::set_frozen(sh, &a.package, true),
                _ => apps::set_frozen(sh, &a.package, false),
            };
            match result {
                Ok(()) => done(&a.package),
                Err(e) => fail(&format!("{}: {e}", a.package)),
            }
        }
        println!();
    }
}

fn print_connectivity(r: &connectivity::Report) {
    println!("\n{BOLD}📡 Conectividad móvil{RESET}");
    for s in &r.sims {
        let data = if s.is_data_sim {
            format!(" {CYAN}[datos]{RESET}")
        } else {
            String::new()
        };
        println!("\n  SIM {} · {}{data}", s.slot + 1, s.carrier);
        println!(
            "    Llamadas: {}   Datos: {}",
            if s.voice_registered {
                format!("{GREEN}sí{RESET} ({})", friendly(&s.voice_tech))
            } else {
                format!("{RED}no{RESET}")
            },
            if s.data_registered {
                format!("{GREEN}sí{RESET} ({})", friendly(&s.data_tech))
            } else {
                format!("{RED}no registrados{RESET}")
            }
        );
        println!(
            "    Señal: {}   4G visible: {}   Tipo de red: {}",
            s.signal_dbm.map_or("?".to_string(), |d| format!(
                "{d} dBm {}",
                friendly(&s.signal_tech)
            )),
            if s.lte_seen {
                format!("{GREEN}sí{RESET}")
            } else {
                format!("{RED}no{RESET}")
            },
            if s.lte_only() {
                "solo 4G"
            } else if s.lte_allowed() {
                "4G preferido"
            } else {
                "sin 4G"
            }
        );
    }
    println!(
        "\n  Datos móviles: {}   APN: {}",
        if r.mobile_data_on {
            "encendidos"
        } else {
            "apagados"
        },
        r.apn
            .as_ref()
            .map_or("ninguno".to_string(), |a| format!("{} ({})", a.name, a.apn))
    );
    println!("\n{BOLD}  Diagnóstico{RESET}");
    for f in &r.findings {
        println!("  • {f}");
    }
}

fn cmd_connectivity(sh: &impl Shell) {
    loop {
        step("Revisando la red móvil…");
        let report = connectivity::diagnose(sh);
        print_connectivity(&report);
        println!("\n  r) Reiniciar radio (modo avión 4 s)   4) Probar solo 4G en una SIM   n) Volver a 4G preferido");
        println!(
            "  d) Encender/apagar datos móviles      t) Probar internet por datos móviles   Enter) Salir"
        );
        let choice = ask("> ").to_lowercase();
        let pick_slot = || -> Option<u32> {
            let n: u32 = ask("¿Qué SIM? (1/2): ").parse().ok()?;
            report.sims.iter().find(|s| s.slot + 1 == n).map(|s| s.slot)
        };
        let result = match choice.as_str() {
            "r" => connectivity::reset_radio(sh),
            "4" => match pick_slot() {
                Some(slot) => {
                    println!("{GRAY}  Si no hay 4G donde estás, esa SIM se quedará sin señal hasta que elijas \"n\".{RESET}");
                    connectivity::set_lte_only(sh, slot, true, None)
                }
                None => continue,
            },
            "n" => match pick_slot() {
                Some(slot) => connectivity::set_lte_only(sh, slot, false, None),
                None => continue,
            },
            "d" => connectivity::set_mobile_data(sh, !report.mobile_data_on),
            "t" => {
                match connectivity::test_mobile_internet(sh) {
                    None => fail("No hay conexión de datos móviles activa."),
                    Some(true) => done("Hay internet por datos móviles."),
                    Some(false) => fail("Conectado a la red de datos, pero sin internet."),
                }
                Ok(())
            }
            _ => return,
        };
        match result {
            Ok(()) => done("Hecho. Espera unos segundos a que la red se estabilice."),
            Err(e) => fail(&e.to_string()),
        }
    }
}

fn cmd_storage(sh: &impl Shell) {
    loop {
        println!("\n{BOLD}💾 Análisis de almacenamiento{RESET}");
        println!("  1) Medios de WhatsApp y Telegram");
        println!("  2) APKs olvidados");
        println!("  3) Archivos duplicados");
        println!("  4) Apps que más ocupan");
        println!("  Enter) Salir");
        match ask("> ").as_str() {
            "1" => storage_media(sh),
            "2" => storage_files(sh, "APKs", storage::apk_files(sh)),
            "3" => storage_duplicates(sh),
            "4" => storage_apps(sh),
            _ => return,
        }
    }
}

fn storage_media(sh: &impl Shell) {
    let days: u32 = ask("Antigüedad en días para \"antiguos\" (Enter = 90, 0 = todo): ")
        .parse()
        .unwrap_or(90);
    step("Midiendo carpetas de medios…");
    let folders = storage::media_folders(sh, days);
    if folders.is_empty() {
        done("No encontré medios de WhatsApp ni Telegram.");
        return;
    }
    println!("\n  {GRAY}#   total      archivos  antiguos            carpeta{RESET}");
    for (i, f) in folders.iter().enumerate() {
        println!(
            "  {:>2}) {:>9}  {:>8}  {:>9} ({:>5})  {} · {}",
            i + 1,
            human_bytes(f.size_bytes),
            f.files,
            human_bytes(f.old_bytes),
            f.old_files,
            f.app,
            f.kind
        );
    }
    let chosen = parse_selection(
        &ask(&format!(
            "\n¿De qué carpetas borro los archivos de más de {days} días? (Enter = ninguna): "
        )),
        folders.len(),
    );
    if chosen.is_empty() || !confirm("Se borrarán para siempre (no van a la papelera). ¿Continuar?") {
        return;
    }
    for f in chosen.into_iter().map(|i| &folders[i]) {
        match storage::delete_old_media(sh, &f.path, days) {
            Ok(freed) => done(&format!(
                "{} · {}: {} liberados",
                f.app,
                f.kind,
                human_bytes(freed)
            )),
            Err(e) => fail(&e.to_string()),
        }
    }
}

fn storage_files(sh: &impl Shell, what: &str, files: Vec<storage::StoredFile>) {
    if files.is_empty() {
        done(&format!("No encontré {what}."));
        return;
    }
    for (i, f) in files.iter().enumerate() {
        println!("  {:>2}) {:>9}  {}", i + 1, human_bytes(f.size_bytes), f.path);
    }
    let chosen = parse_selection(
        &ask("\n¿Cuáles borro? (ej: 1,3 o todos; Enter = ninguno): "),
        files.len(),
    );
    if chosen.is_empty() || !confirm("Se borrarán para siempre. ¿Continuar?") {
        return;
    }
    let paths: Vec<String> = chosen.into_iter().map(|i| files[i].path.clone()).collect();
    match storage::delete_files(sh, &paths) {
        Ok(freed) => done(&format!("{} liberados", human_bytes(freed))),
        Err(e) => fail(&e.to_string()),
    }
}

fn storage_duplicates(sh: &impl Shell) {
    step("Buscando duplicados de más de 1 MB (puede tardar)…");
    let groups: Vec<_> = storage::duplicates(sh, 1024).into_iter().take(30).collect();
    if groups.is_empty() {
        done("No encontré archivos duplicados.");
        return;
    }
    for (i, g) in groups.iter().enumerate() {
        println!(
            "\n  {:>2}) {} × {} copias",
            i + 1,
            human_bytes(g.size_bytes),
            g.files.len()
        );
        println!("      {GREEN}conservar{RESET} {}", g.files[0].path);
        for f in &g.files[1..] {
            println!("      {RED}borrar{RESET}    {}", f.path);
        }
    }
    let wasted: u64 = groups.iter().map(storage::DuplicateGroup::wasted_bytes).sum();
    println!("\n  Se pueden liberar {}.", human_bytes(wasted));
    let chosen = parse_selection(
        &ask("¿En qué grupos borro las copias? (ej: 1,3 o todos): "),
        groups.len(),
    );
    if chosen.is_empty() || !confirm("Se borrarán las copias marcadas. ¿Continuar?") {
        return;
    }
    let paths: Vec<String> = chosen
        .into_iter()
        .flat_map(|i| groups[i].files[1..].iter().map(|f| f.path.clone()))
        .collect();
    match storage::delete_files(sh, &paths) {
        Ok(freed) => done(&format!("{} liberados", human_bytes(freed))),
        Err(e) => fail(&e.to_string()),
    }
}

fn storage_apps(sh: &impl Shell) {
    println!("\n  {GRAY}total      app        datos      caché      paquete{RESET}");
    for a in storage::app_sizes(sh).iter().take(25) {
        println!(
            "  {:>9}  {:>9}  {:>9}  {:>9}  {}",
            human_bytes(a.total_bytes()),
            human_bytes(a.app_bytes),
            human_bytes(a.data_bytes),
            human_bytes(a.cache_bytes),
            a.package
        );
    }
    println!("{GRAY}  Datos de Android, se actualizan cada cierto tiempo.{RESET}");
}

fn cmd_data(sh: &impl Shell) {
    loop {
        step("Midiendo el uso de datos de los últimos 30 días…");
        let list: Vec<_> = network::usage(sh, 30).into_iter().take(40).collect();
        if list.is_empty() {
            done("No hay datos de uso todavía.");
            return;
        }
        println!("\n  {GRAY}#   móvil      (2º plano)  Wi-Fi      estado      paquete{RESET}");
        for (i, a) in list.iter().enumerate() {
            let state = if a.background_blocked {
                format!("{CYAN}bloqueada{RESET} ")
            } else if a.protected {
                format!("{GRAY}protegida{RESET} ")
            } else {
                "normal    ".to_string()
            };
            println!(
                "  {:>2}) {:>9}  ({:>9})  {:>9}  {state}  {}",
                i + 1,
                human_bytes(a.mobile_bytes),
                human_bytes(a.mobile_background_bytes),
                human_bytes(a.wifi_bytes),
                a.package
            );
        }
        println!("\n{GRAY}Bloquear: la app no usa datos móviles en segundo plano. Con Wi-Fi o abierta funciona igual.{RESET}");
        println!("\n  b) Bloquear datos en 2º plano   p) Permitir   Enter) Salir");
        let (blocked, label) = match ask("> ").to_lowercase().as_str() {
            "b" => (true, "bloquear"),
            "p" => (false, "permitir"),
            _ => return,
        };
        let chosen = parse_selection(
            &ask(&format!("¿A qué apps quieres {label}? (ej: 1,3,5-8): ")),
            list.len(),
        );
        for a in chosen.into_iter().map(|i| &list[i]) {
            match network::set_background_data_blocked(sh, &a.package, blocked) {
                Ok(()) => done(&a.package),
                Err(e) => fail(&format!("{}: {e}", a.package)),
            }
        }
        println!();
    }
}

/// Where the DNS setting before droidsweep's first change is kept.
fn previous_dns_path() -> std::path::PathBuf {
    Registry::default_path().with_file_name("dns-previous.txt")
}

fn cmd_dns(sh: &impl Shell, arg: Option<&str>) {
    let current = dns::current(sh);
    let previous_path = previous_dns_path();
    let previous = std::fs::read_to_string(&previous_path)
        .ok()
        .and_then(|s| DnsMode::parse(s.trim()).ok());

    let target = match arg {
        Some(arg) => arg.to_string(),
        None => {
            println!("\n{BOLD}🛡️  Bloqueo de anuncios (DNS privado){RESET}");
            println!("   Ahora: {}", current.describe());
            println!(
                "\n{GRAY}Bloquea anuncios y rastreadores en todas las apps y navegadores. Si usas una VPN"
            );
            println!("(como la app 1.1.1.1), la VPN tiene prioridad.{RESET}\n");
            for (i, p) in dns::PROVIDERS.iter().enumerate() {
                println!("  {}) {}: bloquea {}", i + 1, p.name, p.blocks);
            }
            println!("  a) Automático (sin bloqueo, como viene el teléfono)");
            if let Some(prev) = previous.as_ref().filter(|p| **p != current) {
                println!("  v) Volver al anterior: {}", prev.describe());
            }
            match ask("\nOpción (Enter = no cambiar): ").to_lowercase().as_str() {
                "a" => "auto".to_string(),
                "v" => "anterior".to_string(),
                n => match n
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| dns::PROVIDERS.get(i.wrapping_sub(1)))
                {
                    Some(p) => p.id.to_string(),
                    None => return,
                },
            }
        }
    };

    let mode = match target.as_str() {
        "anterior" => match previous {
            Some(p) => p,
            None => {
                fail("No hay un DNS anterior guardado.");
                return;
            }
        },
        id => match dns::PROVIDERS.iter().find(|p| p.id == id) {
            Some(p) => DnsMode::Hostname(p.hostname.to_string()),
            None => match DnsMode::parse(id) {
                Ok(m) => m,
                Err(e) => {
                    fail(&e.to_string());
                    return;
                }
            },
        },
    };
    if mode == current {
        done(&format!("Ya está así: {}", mode.describe()));
        return;
    }
    // Keep the user's own setting (e.g. a family filter) the first time we replace it.
    if !previous_path.exists() && current.provider().is_none() {
        if let Some(dir) = previous_path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        std::fs::write(&previous_path, current.as_arg()).ok();
    }
    match dns::apply(sh, &mode) {
        Ok(()) => done(&format!("DNS privado: {}", mode.describe())),
        Err(e) => fail(&e.to_string()),
    }
}

fn cmd_shizuku(sh: &impl Shell) {
    if shizuku::is_running(sh) {
        done("Shizuku ya está en marcha.");
        return;
    }
    step("Iniciando Shizuku…");
    match shizuku::start(sh) {
        Ok(()) => {
            done("Shizuku iniciado. Ya puedes usar droidsweep en el teléfono (también sin cable).");
            println!(
                "{GRAY}Se detendrá al reiniciar el teléfono: vuelve a ejecutar `droidsweep shizuku`.{RESET}"
            );
        }
        Err(e) => {
            fail(&e.to_string());
            println!("{GRAY}Instala Shizuku desde https://shizuku.rikka.app/download/{RESET}");
        }
    }
}

fn interactive(sh: &AdbShell) {
    show_info(sh);
    loop {
        println!("{BOLD}¿Qué quieres hacer?{RESET}");
        println!("  1) 🧹 Limpieza completa  {GRAY}(recomendado){RESET}");
        println!("  2) Borrar caché de apps");
        println!("  3) Borrar archivos basura");
        println!("  4) Cerrar apps en segundo plano");
        println!("  5) ⚡ Optimizar apps");
        println!("  6) ⚡ Velocidad de animaciones");
        println!("  7) Quitar bloatware / anuncios");
        println!("  8) Restaurar apps quitadas");
        println!("  9) Archivos grandes (ver y borrar)");
        println!("  b) 🔋 Informe de batería");
        println!("  a) Limitar / congelar apps");
        println!("  n) 📡 Diagnóstico de red móvil");
        println!("  p) 🔒 Privacidad (cámara, micrófono, ubicación)");
        println!("  f) 🖥️ Frecuencia de pantalla");
        println!("  e) 💾 Análisis de almacenamiento");
        println!("  m) 📶 Datos móviles por app");
        println!("  d) 🛡️ Bloqueo de anuncios (DNS)");
        println!("  s) Iniciar Shizuku (app del teléfono)");
        println!("  i) Info del teléfono");
        println!("  r) Reiniciar teléfono");
        println!("  0) Salir");
        match ask("\n> ").to_lowercase().as_str() {
            "1" => {
                cmd_quick_clean(sh);
                if confirm("¿Optimizar también las apps? (tarda unos minutos)") {
                    cmd_optimize(sh);
                }
            }
            "2" => cmd_cache(sh),
            "3" => cmd_junk(sh),
            "4" => cmd_kill(sh),
            "5" => cmd_optimize(sh),
            "6" => cmd_animations_menu(sh),
            "7" => cmd_debloat(sh),
            "8" => cmd_restore(sh),
            "9" => cmd_large_files(sh),
            "b" => cmd_battery(sh),
            "a" => cmd_apps(sh),
            "n" => cmd_connectivity(sh),
            "p" => cmd_privacy(sh),
            "f" => cmd_refresh_rate(sh, None),
            "e" => cmd_storage(sh),
            "m" => cmd_data(sh),
            "d" => cmd_dns(sh, None),
            "s" => cmd_shizuku(sh),
            "i" => show_info(sh),
            "r" => {
                if confirm("¿Reiniciar el teléfono ahora?") {
                    match sh.reboot() {
                        Ok(()) => done("Reiniciando…"),
                        Err(e) => fail(&e.to_string()),
                    }
                }
            }
            "0" | "q" | "salir" | "" => break,
            _ => {}
        }
        println!();
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);

    match command {
        Some("-h" | "--help" | "ayuda") => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Some("-V" | "--version") => {
            println!("droidsweep {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    let sh = match connect() {
        Ok(sh) => sh,
        Err(e) => {
            print_connection_help(&e);
            return ExitCode::FAILURE;
        }
    };

    match command {
        None => interactive(&sh),
        Some("todo") => cmd_quick_clean(&sh),
        Some("cache") => cmd_cache(&sh),
        Some("basura") => cmd_junk(&sh),
        Some("optimizar") => cmd_optimize(&sh),
        Some("animaciones") => match args.get(1) {
            Some(scale) => cmd_set_animations(&sh, scale),
            None => cmd_animations_menu(&sh),
        },
        Some("bloat") => cmd_debloat(&sh),
        Some("restaurar") => cmd_restore(&sh),
        Some("grandes") => cmd_large_files(&sh),
        Some("bateria" | "batería") => cmd_battery(&sh),
        Some("apps") => cmd_apps(&sh),
        Some("shizuku") => cmd_shizuku(&sh),
        Some("datos") => cmd_data(&sh),
        Some("almacenamiento") => cmd_storage(&sh),
        Some("red") => cmd_connectivity(&sh),
        Some("privacidad") => cmd_privacy(&sh),
        Some("pantalla") => cmd_refresh_rate(&sh, args.get(1).map(String::as_str)),
        Some("dns") => cmd_dns(&sh, args.get(1).map(String::as_str)),
        Some("info") => show_info(&sh),
        Some(other) => {
            eprintln!("Comando desconocido: {other}\n\n{HELP}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
