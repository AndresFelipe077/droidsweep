//! Known bloatware: ads, telemetry and preinstalled third-party apps.
//!
//! Only packages that are safe to remove for user 0 belong here. Removal is
//! always reversible with `cmd package install-existing <package>`.

/// Where a bloatware package comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Xiaomi / MIUI / HyperOS.
    Xiaomi,
    /// Facebook, Amazon, Netflix, games and other preinstalled third-party apps.
    ThirdParty,
    /// Samsung, Oppo, Realme, Motorola.
    OtherVendor,
    /// Google apps that are rarely used.
    Google,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BloatApp {
    pub package: &'static str,
    /// Description shown to the user (Spanish).
    pub description: &'static str,
    pub category: Category,
}

const fn app(package: &'static str, description: &'static str, category: Category) -> BloatApp {
    BloatApp {
        package,
        description,
        category,
    }
}

use Category::*;

pub const KNOWN: &[BloatApp] = &[
    // Xiaomi: ads and telemetry
    app("com.miui.msa.global", "MSA: sistema de anuncios de MIUI", Xiaomi),
    app("com.miui.analytics", "Analíticas/telemetría de Xiaomi", Xiaomi),
    app("com.miui.daemon", "Recolector de datos de uso MIUI", Xiaomi),
    app(
        "com.xiaomi.joyose",
        "Joyose: telemetría y limitador de rendimiento",
        Xiaomi,
    ),
    app("com.miui.bugreport", "Reporte de errores MIUI", Xiaomi),
    app("com.miui.hybrid", "Quick Apps (anuncios)", Xiaomi),
    app("com.miui.hybrid.accessory", "Quick Apps accesorio", Xiaomi),
    app("com.miui.yellowpage", "Páginas amarillas Xiaomi", Xiaomi),
    app("com.xiaomi.mipicks", "GetApps (tienda con anuncios)", Xiaomi),
    app(
        "com.xiaomi.discover",
        "Actualizador de apps del sistema Xiaomi",
        Xiaomi,
    ),
    app("com.mi.globalbrowser", "Mi Browser", Xiaomi),
    app("com.mi.globalminusscreen", "App Vault (panel izquierdo)", Xiaomi),
    app("com.miui.videoplayer", "Mi Video", Xiaomi),
    app("com.miui.player", "Mi Música", Xiaomi),
    app("com.xiaomi.glgm", "Mi Games", Xiaomi),
    app("com.miui.cleaner", "Limpiador MIUI (con anuncios)", Xiaomi),
    app("com.miui.android.fashiongallery", "Carrusel de fondos", Xiaomi),
    app("com.miui.miservice", "Servicios y comentarios", Xiaomi),
    app("com.xiaomi.payment", "Mi Pay", Xiaomi),
    app("com.mipay.wallet.in", "Mi Pay India", Xiaomi),
    app("com.miui.cloudbackup", "Mi Cloud backup", Xiaomi),
    app("com.miui.micloudsync", "Mi Cloud sync", Xiaomi),
    app("com.xiaomi.midrop", "ShareMe", Xiaomi),
    app("com.miui.compass", "Brújula Mi", Xiaomi),
    app("com.miui.fm", "Radio FM", Xiaomi),
    app("com.xiaomi.scanner", "Escáner Mi", Xiaomi),
    app("cn.wps.xiaomi.abroad.lite", "Mi Doc Viewer (WPS)", Xiaomi),
    app("com.miui.notes", "Notas Mi", Xiaomi),
    app("com.miui.weather2", "Clima Mi", Xiaomi),
    app("com.xiaomi.mirecycle", "Mi Recycle", Xiaomi),
    app("com.miui.touchassistant", "Bola flotante", Xiaomi),
    app("com.miui.translation.kingsoft", "Traducción Kingsoft", Xiaomi),
    app("com.miui.translation.youdao", "Traducción Youdao", Xiaomi),
    app("com.miui.translator", "Traductor Mi", Xiaomi),
    app("com.miui.contentcatcher", "Content catcher", Xiaomi),
    app("com.miui.catcherpatch", "Catcher patch", Xiaomi),
    app("com.miui.mishare.connectivity", "Mi Share", Xiaomi),
    app("com.miui.qr", "Escáner QR antiguo", Xiaomi),
    app("com.miui.newmidrive", "Mi Drive", Xiaomi),
    app("com.miui.gallery.cloud", "Galería en la nube", Xiaomi),
    // Preinstalled third-party apps (any brand)
    app(
        "com.facebook.appmanager",
        "Facebook App Manager (oculto)",
        ThirdParty,
    ),
    app("com.facebook.services", "Facebook Services (oculto)", ThirdParty),
    app(
        "com.facebook.system",
        "Facebook App Installer (oculto)",
        ThirdParty,
    ),
    app("com.facebook.katana", "Facebook (preinstalado)", ThirdParty),
    app("com.netflix.partner.activation", "Activación Netflix", ThirdParty),
    app("com.netflix.mediaclient", "Netflix (preinstalado)", ThirdParty),
    app("com.amazon.appmanager", "Amazon App Manager", ThirdParty),
    app(
        "com.amazon.mShop.android.shopping",
        "Amazon Shopping (preinstalado)",
        ThirdParty,
    ),
    app("com.spotify.music", "Spotify (preinstalado)", ThirdParty),
    app("com.linkedin.android", "LinkedIn (preinstalado)", ThirdParty),
    app("com.booking", "Booking (preinstalado)", ThirdParty),
    app("com.ss.android.ugc.trill", "TikTok (preinstalado)", ThirdParty),
    app("com.zhiliaoapp.musically", "TikTok (preinstalado)", ThirdParty),
    app(
        "com.block.juggle",
        "Block Juggle (juego preinstalado)",
        ThirdParty,
    ),
    app("com.sukhavati.gotoheaven.blast", "Juego preinstalado", ThirdParty),
    app("com.logame.eliminateintruder3d", "Juego preinstalado", ThirdParty),
    app("com.agoda.mobile.consumer", "Agoda (preinstalado)", ThirdParty),
    app("com.opera.preinstall", "Opera preinstall", ThirdParty),
    app("com.opera.browser", "Opera (preinstalado)", ThirdParty),
    app(
        "com.ironsource.appcloud.oobe",
        "AppCloud: instala apps con anuncios",
        ThirdParty,
    ),
    app(
        "com.aura.oobe.deutsche",
        "Aura OOBE (instalador de anuncios)",
        ThirdParty,
    ),
    app(
        "com.dti.xiaomi",
        "DT Ignite (instala apps con anuncios)",
        ThirdParty,
    ),
    app("com.dti.folderlauncher", "DT Ignite carpetas", ThirdParty),
    // Other vendors
    app(
        "com.samsung.android.app.spage",
        "Samsung Free / Bixby Home",
        OtherVendor,
    ),
    app("com.samsung.android.bixby.agent", "Bixby Voice", OtherVendor),
    app(
        "com.samsung.android.game.gamehome",
        "Game Launcher Samsung",
        OtherVendor,
    ),
    app("com.coloros.gamespaceui", "Game Space ColorOS", OtherVendor),
    app("com.heytap.browser", "Navegador HeyTap", OtherVendor),
    app("com.heytap.market", "Tienda HeyTap", OtherVendor),
    app("com.oppo.market", "Tienda Oppo", OtherVendor),
    app("com.motorola.help", "Ayuda Motorola", OtherVendor),
    app("com.motorola.demo", "Modo demo Motorola", OtherVendor),
    // Rarely used Google apps
    app(
        "com.google.android.apps.tachyon",
        "Google Meet/Duo preinstalado",
        Google,
    ),
    app("com.google.android.videos", "Google TV (películas)", Google),
    app("com.google.android.apps.subscriptions.red", "Google One", Google),
    app("com.google.android.apps.youtube.music", "YouTube Music", Google),
    app(
        "com.google.android.feedback",
        "Envío de comentarios Google",
        Google,
    ),
    app("com.google.android.apps.wellbeing", "Bienestar digital", Google),
];

/// Known bloatware present in `installed`, in catalogue order.
pub fn find_installed(installed: &[String]) -> Vec<&'static BloatApp> {
    KNOWN
        .iter()
        .filter(|b| installed.iter().any(|i| i == b.package))
        .collect()
}

/// Looks up a package in the catalogue.
pub fn lookup(package: &str) -> Option<&'static BloatApp> {
    KNOWN.iter().find(|b| b.package == package)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_has_no_duplicates_and_valid_names() {
        let mut names: Vec<_> = KNOWN.iter().map(|b| b.package).collect();
        assert!(names
            .iter()
            .all(|p| p.contains('.') && !p.contains(char::is_whitespace)));
        names.sort_unstable();
        let len = names.len();
        names.dedup();
        assert_eq!(names.len(), len, "duplicated package in bloat::KNOWN");
    }

    #[test]
    fn finds_only_installed() {
        let installed = vec!["com.miui.msa.global".to_string(), "com.example.app".to_string()];
        let found = find_installed(&installed);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].category, Category::Xiaomi);
        assert!(lookup("com.example.app").is_none());
    }
}
