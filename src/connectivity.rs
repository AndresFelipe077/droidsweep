//! Mobile connectivity diagnosis and fixes.
//!
//! Typical problem it targets: the phone stays on 3G ("H"/"H+") and data never
//! works, even with a data plan. The diagnosis reads, per SIM, the voice/data
//! registration, radio technology, signal, whether any 4G cell is visible, the
//! allowed network types and the APN. The fixes are reversible:
//! - reset the radio (airplane mode on/off) to force a fresh registration;
//! - temporarily allow only 4G on a SIM, which makes the modem look for 4G cells
//!   instead of settling for 3G (and proves whether 4G works at all here);
//! - turn mobile data on or off.

use crate::shell::Shell;
use crate::{Error, Result};

/// Android's NetworkTypeBitMask: bit (network type - 1). Names as printed by `cmd phone`.
const TYPE_BITS: &[(&str, u32)] = &[
    ("GPRS", 0),
    ("EDGE", 1),
    ("UMTS", 2),
    ("CDMA", 3),
    ("EVDO_0", 4),
    ("EVDO_A", 5),
    ("1xRTT", 6),
    ("HSDPA", 7),
    ("HSUPA", 8),
    ("HSPA", 9),
    ("IDEN", 10),
    ("EVDO_B", 11),
    ("LTE", 12),
    ("EHRPD", 13),
    ("HSPA+", 14),
    ("GSM", 15),
    ("TD_SCDMA", 16),
    ("IWLAN", 17),
    ("LTE_CA", 18),
    ("NR", 19),
];

const LTE_ONLY: u32 = (1 << 12) | (1 << 18);
/// GSM, WCDMA family, LTE and LTE-CA: what a 4G phone allows by default.
const DEFAULT_TYPES: u32 = 316_295;

/// State of one SIM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimStatus {
    pub slot: u32,
    pub carrier: String,
    /// The SIM used for mobile data.
    pub is_data_sim: bool,
    pub voice_registered: bool,
    pub data_registered: bool,
    /// Radio technology for voice and data, e.g. `UMTS`, `LTE`, `HSPAP`, `Unknown`.
    pub voice_tech: String,
    pub data_tech: String,
    /// Signal in dBm of the primary cell and the technology it belongs to.
    pub signal_dbm: Option<i32>,
    pub signal_tech: String,
    /// Any 4G cell (registered or neighbour) visible.
    pub lte_seen: bool,
    pub allowed_types: u32,
}

impl SimStatus {
    pub fn lte_allowed(&self) -> bool {
        self.allowed_types & (1 << 12) != 0
    }

    pub fn lte_only(&self) -> bool {
        self.allowed_types == LTE_ONLY
    }
}

/// The preferred APN of the data SIM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apn {
    pub name: String,
    pub apn: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub sims: Vec<SimStatus>,
    pub mobile_data_on: bool,
    pub airplane_mode: bool,
    pub apn: Option<Apn>,
    /// Plain-language findings (Spanish), most important first.
    pub findings: Vec<String>,
}

/// Reads the connectivity state of every active SIM and explains what is wrong.
pub fn diagnose(sh: &impl Shell) -> Report {
    let isub = sh.run("dumpsys isub");
    let registry = sh.run("dumpsys telephony.registry");
    let slots = parse_slots(&isub);
    let data_sub = field_after(&isub, "defaultDataSubId=").and_then(|v| v.parse::<i32>().ok());

    let sims: Vec<SimStatus> = slots
        .iter()
        .filter_map(|&(slot, sub_id)| {
            let block = phone_block(&registry, slot)?;
            let allowed_out = sh.run(&format!(
                "cmd phone get-allowed-network-types-for-users -s {slot}"
            ));
            Some(parse_sim(
                slot,
                sub_id,
                block,
                &isub,
                data_sub,
                parse_types(&allowed_out),
            ))
        })
        .collect();

    let mobile_data_on = sh.run("settings get global mobile_data").trim() == "1";
    let airplane_mode = sh.run("settings get global airplane_mode_on").trim() == "1";
    let apn = parse_apn(&sh.run("content query --uri content://telephony/carriers/preferapn"));
    let findings = explain(&sims, mobile_data_on, airplane_mode, apn.as_ref());
    Report {
        sims,
        mobile_data_on,
        airplane_mode,
        apn,
        findings,
    }
}

/// Airplane mode on and off, so the modem registers again from scratch.
pub fn reset_radio(sh: &impl Shell) -> Result<()> {
    let out =
        sh.run("cmd connectivity airplane-mode enable && sleep 4 && cmd connectivity airplane-mode disable");
    check(&out)?;
    if sh.run("settings get global airplane_mode_on").trim() == "1" {
        sh.run("cmd connectivity airplane-mode disable");
        return Err(Error::CommandFailed(
            "el modo avión no se desactivó, revísalo en el teléfono".into(),
        ));
    }
    Ok(())
}

/// Allows only 4G on a SIM (`true`) or restores `previous` (or the default 4G/3G/2G set).
pub fn set_lte_only(sh: &impl Shell, slot: u32, on: bool, previous: Option<u32>) -> Result<()> {
    if slot > 3 {
        return Err(Error::CommandFailed(format!("ranura inválida: {slot}")));
    }
    let mask = if on {
        LTE_ONLY
    } else {
        previous
            .filter(|m| *m != LTE_ONLY && *m != 0)
            .unwrap_or(DEFAULT_TYPES)
    };
    let out = sh.run(&format!(
        "cmd phone set-allowed-network-types-for-users -s {slot} {mask:020b}"
    ));
    check(&out)?;
    let now = parse_types(&sh.run(&format!(
        "cmd phone get-allowed-network-types-for-users -s {slot}"
    )));
    if now == mask {
        Ok(())
    } else {
        Err(Error::CommandFailed(format!(
            "el teléfono no aplicó el cambio: {}",
            out.trim()
        )))
    }
}

/// Turns mobile data on or off.
pub fn set_mobile_data(sh: &impl Shell, on: bool) -> Result<()> {
    check(&sh.run(if on {
        "cmd phone data enable"
    } else {
        "cmd phone data disable"
    }))
}

/// Pings a public server through the mobile network interface, if there is one.
/// `None` when no mobile data connection is up.
pub fn test_mobile_internet(sh: &impl Shell) -> Option<bool> {
    let iface = mobile_interface(&sh.run("dumpsys connectivity"))?;
    let out = sh.run(&format!("ping -c 3 -W 3 -I {iface} 8.8.8.8 2>&1"));
    Some(out.contains(" 0% packet loss") || out.contains("bytes from"))
}

fn check(out: &str) -> Result<()> {
    if out.contains("SecurityException") {
        Err(Error::PermissionDenied(
            "activa \"Depuración USB (ajustes de seguridad)\" en Opciones de desarrollador".into(),
        ))
    } else if out.to_lowercase().contains("error") || out.contains("Exception") {
        Err(Error::CommandFailed(out.trim().to_string()))
    } else {
        Ok(())
    }
}

fn explain(sims: &[SimStatus], data_on: bool, airplane: bool, apn: Option<&Apn>) -> Vec<String> {
    let mut f = Vec::new();
    if airplane {
        f.push("El modo avión está activado.".to_string());
    }
    if sims.is_empty() {
        f.push("No hay ninguna SIM activa.".to_string());
        return f;
    }
    for s in sims {
        let name = format!("SIM {} ({})", s.slot + 1, s.carrier);
        if !s.lte_allowed() {
            f.push(format!(
                "{name}: el 4G está desactivado en el tipo de red. Actívalo (\"4G preferido\")."
            ));
        } else if !s.lte_seen && s.voice_registered {
            f.push(format!(
                "{name}: no ve ninguna antena 4G, solo {}. Así se queda en H/H+, y en Colombia la red 3G \
                 ya casi no da datos. Prueba \"Solo 4G\" en un lugar abierto: si ni así encuentra 4G, el \
                 problema es del teléfono o de la SIM, no de tu plan.",
                friendly(&s.signal_tech)
            ));
        }
        if s.is_data_sim && data_on && !s.data_registered && s.voice_registered {
            f.push(format!(
                "{name}: la red acepta llamadas pero no registra los datos. Reinicia la radio; si sigue \
                 igual, pide a tu operador que revise el aprovisionamiento de datos/4G de la línea."
            ));
        }
        if !s.voice_registered {
            f.push(format!("{name}: sin servicio de red ahora mismo."));
        }
    }
    if !data_on {
        f.push("Los datos móviles están apagados (normal si estás con Wi-Fi).".to_string());
    }
    if apn.is_none() {
        f.push("No hay un APN seleccionado para los datos.".to_string());
    }
    if f.is_empty() {
        f.push("No veo problemas: el teléfono está registrado y con 4G.".to_string());
    }
    f
}

/// `UMTS` → `3G (UMTS)`, etc.
pub fn friendly(tech: &str) -> String {
    let generation = match tech {
        "LTE" | "LTE_CA" | "LteCa" => "4G",
        "NR" => "5G",
        "UMTS" | "HSDPA" | "HSUPA" | "HSPA" | "HSPAP" | "HSPA+" | "Wcdma" | "WCDMA" | "TD_SCDMA" => "3G",
        "GSM" | "GPRS" | "EDGE" | "Gsm" => "2G",
        _ => return tech.to_string(),
    };
    format!("{generation} ({tech})")
}

/// `Logical SIM slot 0: subId=3` lines → (slot, subId).
fn parse_slots(isub: &str) -> Vec<(u32, i32)> {
    isub.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("Logical SIM slot ")?;
            let (slot, sub) = rest.split_once(": subId=")?;
            let sub: i32 = sub.trim().parse().ok()?;
            (sub >= 0).then_some((slot.parse().ok()?, sub))
        })
        .collect()
}

fn field_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let start = text.find(key)? + key.len();
    let rest = &text[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == ',' || c == '}')
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

/// The `Phone Id=N` section of `dumpsys telephony.registry`.
fn phone_block(registry: &str, slot: u32) -> Option<&str> {
    let marker = format!("Phone Id={slot}");
    let start = registry.find(&marker)?;
    let rest = &registry[start + marker.len()..];
    let end = rest.find("Phone Id=").unwrap_or(rest.len());
    Some(&rest[..end])
}

fn parse_sim(
    slot: u32,
    sub_id: i32,
    block: &str,
    isub: &str,
    data_sub: Option<i32>,
    allowed: u32,
) -> SimStatus {
    let tech = |key: &str| {
        field_after(block, key)
            .and_then(|v| {
                v.split_once('(')
                    .map(|(_, t)| t.trim_end_matches(')').to_string())
            })
            .unwrap_or_else(|| "Unknown".into())
    };
    let carrier = isub
        .split("SubscriptionInfoInternal: id=")
        .find(|s| s.starts_with(&format!("{sub_id} ")))
        .and_then(|s| field_after(s, "carrierName="))
        .unwrap_or("?")
        .to_string();
    let signal = block
        .lines()
        .find(|l| l.contains("mSignalStrength="))
        .unwrap_or("");
    let primary = field_after(signal, "primary=CellSignalStrength")
        .unwrap_or("")
        .to_string();
    // dBm of the primary technology: `ss=` for WCDMA/GSM-like, `rsrp=` for LTE/NR.
    let primary_part = signal
        .split(&format!("CellSignalStrength{primary}:"))
        .nth(1)
        .unwrap_or("");
    let signal_dbm = ["rsrp=", "ss=", "rssi="]
        .iter()
        .find_map(|k| field_after(primary_part, k).and_then(|v| v.parse::<i32>().ok()))
        .filter(|v| (-150..0).contains(v));
    let lte_seen =
        block.contains("CellInfoLte") || !signal.contains("mLte=invalid") && signal.contains("mLte=");

    SimStatus {
        slot,
        carrier,
        is_data_sim: data_sub == Some(sub_id),
        voice_registered: block.contains("mVoiceRegState=0(IN_SERVICE)"),
        data_registered: block.contains("mDataRegState=0(IN_SERVICE)"),
        voice_tech: tech("getRilVoiceRadioTechnology="),
        data_tech: tech("getRilDataRadioTechnology="),
        signal_dbm,
        signal_tech: primary,
        lte_seen,
        allowed_types: allowed,
    }
}

/// `GPRS|EDGE|UMTS|…|LTE_CA` → bitmask.
fn parse_types(out: &str) -> u32 {
    out.lines()
        .find(|l| l.contains('|') || TYPE_BITS.iter().any(|(n, _)| l.trim() == *n))
        .map(|l| {
            l.trim()
                .split('|')
                .filter_map(|name| TYPE_BITS.iter().find(|(n, _)| *n == name.trim()))
                .fold(0, |acc, (_, bit)| acc | (1 << bit))
        })
        .unwrap_or(0)
}

fn parse_apn(out: &str) -> Option<Apn> {
    let row = out.lines().find(|l| l.starts_with("Row:"))?;
    let get = |key: &str| {
        row.split(", ")
            .find_map(|kv| kv.strip_prefix(key))
            .map(str::to_string)
            .unwrap_or_default()
    };
    let name = row
        .split(", name=")
        .nth(1)?
        .split(", numeric=")
        .next()?
        .to_string();
    Some(Apn {
        name,
        apn: get("apn="),
    })
}

/// Interface of the connected cellular network (e.g. `ccmni1`, `rmnet_data0`).
fn mobile_interface(dump: &str) -> Option<String> {
    dump.lines()
        .filter(|l| l.contains("NetworkAgentInfo{") && l.contains("Transports: CELLULAR"))
        .filter(|l| l.contains("INTERNET"))
        .find_map(|l| field_after(l, "InterfaceName: ").map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    const ISUB: &str = "  Logical SIM slot 0: subId=3\n  Logical SIM slot 1: subId=2\ndefaultDataSubId=2\n\
        [SubscriptionInfoInternal: id=2 iccId=1 simSlotIndex=1 carrierName=Claro isOpportunistic=0]\n\
        [SubscriptionInfoInternal: id=3 iccId=1 simSlotIndex=0 carrierName=Movistar isOpportunistic=0]\n";

    fn block(id: u32, lte: bool) -> String {
        let (sig, cells) = if lte {
            ("mLte=CellSignalStrengthLte: rssi=-60 rsrp=-98 rsrq=-9,mNr=invalid,primary=CellSignalStrengthLte", "CellInfoLte:{}")
        } else {
            ("mWcdma=CellSignalStrengthWcdma: ss=-95 ber=99,mTdscdma=invalid,mLte=invalid,mNr=invalid,primary=CellSignalStrengthWcdma", "CellInfoWcdma:{}")
        };
        format!(
            "  Phone Id={id}\n    mServiceState={{mVoiceRegState=0(IN_SERVICE), mDataRegState=1(OUT_OF_SERVICE), \
             getRilVoiceRadioTechnology=3(UMTS), getRilDataRadioTechnology=0(Unknown), x=1}}\n    \
             mSignalStrength=SignalStrength:{{mCdma=invalid,{sig}}}\n    mCellInfo=[{cells}]\n"
        )
    }

    #[test]
    fn diagnoses_a_phone_stuck_on_3g() {
        let registry = format!("{}{}", block(0, false), block(1, false));
        let sh = MockShell::with(&[
            ("dumpsys isub", ISUB),
            ("dumpsys telephony.registry", &registry),
            (
                "cmd phone get-allowed",
                "GPRS|EDGE|UMTS|HSDPA|HSUPA|HSPA|LTE|HSPA+|GSM|LTE_CA\n",
            ),
            ("settings get global mobile_data", "1\n"),
            ("settings get global airplane_mode_on", "0\n"),
            (
                "content query",
                "Row: 0 _id=1, name=WEB Comcel 3GSM, numeric=732101, apn=internet.comcel.com.co, user=x\n",
            ),
        ]);
        let r = diagnose(&sh);
        assert_eq!(r.sims.len(), 2);
        let sim2 = &r.sims[1];
        assert_eq!(
            (sim2.slot, sim2.carrier.as_str(), sim2.is_data_sim),
            (1, "Claro", true)
        );
        assert_eq!(r.sims[0].carrier, "Movistar");
        assert_eq!(
            (sim2.voice_tech.as_str(), sim2.data_tech.as_str()),
            ("UMTS", "Unknown")
        );
        assert_eq!((sim2.signal_dbm, sim2.signal_tech.as_str()), (Some(-95), "Wcdma"));
        assert!(!sim2.lte_seen && sim2.lte_allowed() && !sim2.data_registered);
        assert_eq!(sim2.allowed_types, DEFAULT_TYPES);
        assert_eq!(r.apn.as_ref().unwrap().apn, "internet.comcel.com.co");
        assert!(r.findings.iter().any(|f| f.contains("no ve ninguna antena 4G")));
        assert!(r.findings.iter().any(|f| f.contains("no registra los datos")));
    }

    #[test]
    fn sees_lte_when_present() {
        let registry = block(0, true);
        let sh = MockShell::with(&[
            (
                "dumpsys isub",
                "  Logical SIM slot 0: subId=3\n  Logical SIM slot 1: subId=-1\n",
            ),
            ("dumpsys telephony.registry", &registry),
            ("cmd phone get-allowed", "LTE|LTE_CA\n"),
        ]);
        let r = diagnose(&sh);
        assert_eq!(r.sims.len(), 1);
        assert!(r.sims[0].lte_seen && r.sims[0].lte_only());
        assert_eq!(r.sims[0].signal_dbm, Some(-98));
    }

    #[test]
    fn lte_only_uses_the_documented_bitmask_and_restores() {
        let sh = MockShell::with(&[("cmd phone get-allowed", "LTE|LTE_CA\n"), ("cmd phone set", "")]);
        assert!(set_lte_only(&sh, 1, true, None).is_ok());
        assert!(sh
            .log
            .borrow()
            .iter()
            .any(|c| c.ends_with("-s 1 01000001000000000000")));
        // Restoring checks that the default set was applied (mock still says LTE only → error).
        assert!(set_lte_only(&sh, 1, false, None).is_err());
        assert!(sh
            .log
            .borrow()
            .iter()
            .any(|c| c.ends_with(&format!("-s 1 {DEFAULT_TYPES:020b}"))));
        assert!(set_lte_only(&sh, 9, true, None).is_err());
    }

    #[test]
    fn finds_the_mobile_interface() {
        let dump = "NetworkAgentInfo{network{100} lp{{InterfaceName: wlan0 }} nc{[ Transports: WIFI Capabilities: INTERNET ]}}\n\
                    NetworkAgentInfo{network{101} lp{{InterfaceName: ccmni1 }} nc{[ Transports: CELLULAR Capabilities: INTERNET&NOT_RESTRICTED ]}}\n";
        assert_eq!(mobile_interface(dump).as_deref(), Some("ccmni1"));
        assert_eq!(friendly("HSPAP"), "3G (HSPAP)");
    }
}
