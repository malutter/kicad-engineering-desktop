// Bauteil mit KI anlegen, Teil 7: Felder ohne KI. Kennwerte von LCSC in die Schreibweise der Library bringen und
// Name, Beschreibung und Stichwörter nach den Regeln der Kategoriedateien (ai/kategorien) zusammensetzen.
// Was hier None ergibt, fragt das Programm bei der KI an.
use serde_json::Value;

pub struct Input<'a> {
    pub lib: &'a str, // Kategorie, also der übliche Name der Bibliothek
    pub params: &'a [(String, String)],
    pub text: String, // Kategorie und Kurzbeschreibung von LCSC, klein
    pub mpn: &'a str,
    pub maker: &'a str, // Schreibweise der Library
    pub package: &'a str,
    pub series: Option<&'a crate::library::Part>, // Bauteil derselben Serie und Baugröße
}

pub fn text_of(lcsc: &Value) -> String {
    ["parentCatalogName", "catalogName", "productNameEn", "productIntroEn", "productDescEn"].map(|k| lcsc[k].as_str().unwrap_or("")).join(" ").to_lowercase()
}

// ================================================================== Schreibweise
// Zahl und Einheit: „62.5mW“ -> (62.5, „mW“)
fn split(v: &str) -> Option<(f64, String)> {
    let v = v.trim();
    let end = v.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || *i == 0 && "+-".contains(*c))).map(|x| x.0).unwrap_or(v.len());
    Some((v[..end].parse().ok()?, v[end..].trim().replace(['µ', 'μ'], "u").replace('\u{2126}', "Ω")))
}

fn num(v: f64) -> String {
    let t = format!("{:.4}", v);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn prefix(c: &str) -> Option<f64> {
    Some(match c {
        "p" => 1e-12,
        "n" => 1e-9,
        "u" => 1e-6,
        "m" => 1e-3,
        "" => 1.0,
        "k" | "K" => 1e3,
        "M" => 1e6,
        "G" => 1e9,
        _ => return None,
    })
}

// Wert in der Grundeinheit: „62.5mW“ mit unit „W“ -> 0.0625
fn base(v: &str, unit: &str) -> Option<f64> {
    let (n, u) = split(v)?;
    Some(n * prefix(u.strip_suffix(unit)?)?)
}

// Bereich und Zeichen: „-55℃~+155℃@(Ta)“ -> „-55…+155°C“, „1.8V~2.4V“ -> „1.8…2.4V“
fn tidy(v: &str) -> String {
    let v = v.trim().replace('℃', "°C").replace("@(Ta)", "").replace("@(Tj)", "");
    if let Some((a, b)) = v.split_once('~') {
        if let (Some((_, ua)), Some((_, ub))) = (split(a), split(b)) {
            if ua == ub && !b.contains('~') {
                return format!("{}…{}", a.trim().trim_end_matches(ua.as_str()), b.trim());
            }
        }
        return v.replace('~', "…");
    }
    v
}

// Einheitenbuchstabe statt Komma: 4.7 mit „K“ -> „4K7“
fn letter(n: f64, l: &str) -> String {
    let t = num(n);
    match t.split_once('.') {
        Some((a, b)) => format!("{}{}{}", a, l, b),
        None => format!("{}{}", t, l),
    }
}

fn ohms(v: &str) -> Option<String> {
    let r = base(v.split('@').next()?, "Ω")?;
    Some(if r == 0.0 {
        "0R".into()
    } else if r < 0.999 {
        letter(r * 1e3, "m")
    } else if r < 999.9 {
        letter(r, "R")
    } else if r < 999.9e3 {
        letter(r / 1e3, "K")
    } else {
        letter(r / 1e6, "M")
    })
}

// (Zahl, Buchstabe) in der üblichen Vorsilbe: 1 nF, 100 nF, 4.7 µF; ab 1 mF bleibt es bei µF
fn farads(v: &str) -> Option<(f64, &'static str)> {
    let c = base(v, "F")?;
    let r = |x: f64| (x * 1e4).round() / 1e4;
    Some(if c < 0.9995e-9 {
        (r(c * 1e12), "p")
    } else if c < 0.9995e-6 {
        (r(c * 1e9), "n")
    } else {
        (r(c * 1e6), "u")
    })
}

// Strom in A ab 1 A, sonst mA; Leistung ebenso, auf ganze mW
fn watts(v: &str) -> Option<String> {
    let p = base(v, "W")?;
    Some(if p >= 1.0 { format!("{}W", num(p)) } else { format!("{}mW", (p * 1e3).round()) })
}

fn no_sign(v: &str) -> String {
    v.trim().trim_start_matches('±').to_string()
}

// ================================================================== Felder
impl Input<'_> {
    // Kennwert nach Namen; mehrere Schreibweisen möglich
    fn p(&self, names: &[&str]) -> Option<String> {
        names.iter().find_map(|n| self.params.iter().find(|(k, _)| k.trim().eq_ignore_ascii_case(n)).map(|x| x.1.trim().to_string()))
    }

    // Kennwert mit genau einem Wert; Listen („47mΩ@10V;60mΩ@4.5V“) entscheidet nicht das Programm
    fn one(&self, names: &[&str]) -> Option<String> {
        self.p(names).filter(|v| !v.contains(';')).map(|v| tidy(&v))
    }

    // Angabe, die innerhalb einer Serie und Baugröße gleich ist
    fn series(&self, k: &str) -> Option<String> {
        self.series.and_then(|p| p.props.get(k)).filter(|v| v.chars().any(|c| c.is_alphanumeric()) && !matches!(v.as_str(), "n/a" | "see datasheet")).cloned()
    }

    fn is(&self, w: &str) -> bool {
        self.text.contains(w)
    }

    pub fn value(&self) -> Option<String> {
        match self.lib {
            "Widerstand" | "Shunt" => ohms(&self.p(&["Resistance"])?),
            "Ferrit" => ohms(&self.p(&["Impedance @ Frequency"])?),
            "Kondensator" | "ELKO" => farads(&self.p(&["Capacitance"])?).map(|(n, l)| letter(n, l)),
            "Sicherung" => base(&self.p(&["Hold Current"])?, "A").map(|a| format!("{}A", num(a))),
            "Diode" | "Transistor" => Some(self.mpn.split([' ', ',']).next()?.to_string()),
            "Taktgeber" => self.one(&["Frequency"]),
            "LED" => self.color(),
            "Taster" => self.side().map(|s| format!("SPST-{}", s.to_uppercase())),
            _ => None,
        }
    }

    fn color(&self) -> Option<String> {
        let c = self.one(&["Illumination Color", "Emitted Color"])?;
        // „Emerald Green“, „Warm White“: die Library führt nur die Grundfarbe
        ["Green", "Blue", "Red", "Orange", "Yellow", "White"].iter().find(|x| c.ends_with(**x) && !c.contains(',')).map(|x| x.to_string())
    }

    fn side(&self) -> Option<&'static str> {
        let t = self.p(&["Mounting Type"])?.to_lowercase();
        if t.contains("right angle") || t.contains("side") {
            Some("Side")
        } else if t.contains("vertical") {
            Some("Top")
        } else {
            None
        }
    }

    // Technologie der Elkos aus der Kategorie: (Feld, Kürzel im Namen, Text der Beschreibung)
    fn elko(&self) -> Option<(&'static str, &'static str, &'static str)> {
        if self.is("hybrid") {
            Some(("Hybrid Polymer Aluminum", "HybridAl", "hybrid polymer aluminum"))
        } else if self.is("tantalum - polymer") || self.is("tantalum polymer") {
            Some(("Tantalum Polymer", "PolyTa", "tantalum polymer"))
        } else if self.is("aluminum - polymer") || self.is("aluminum polymer") {
            Some(("Aluminum Polymer", "PolyAl", "aluminum polymer"))
        } else if self.is("aluminum electrolytic") {
            Some(("Aluminum Electrolytic", "Al", "aluminum electrolytic"))
        } else {
            None
        }
    }

    fn dielectric(&self) -> Option<String> {
        self.one(&["Temperature Coefficient"]).map(|t| if t == "NP0" || t == "NPO" { "C0G".into() } else { t })
    }

    fn thick(&self) -> Option<&'static str> {
        let t = self.p(&["Type"])?.to_lowercase();
        ["Thick", "Thin"].into_iter().find(|x| t.contains(&x.to_lowercase()))
    }

    fn shunt_current(&self) -> Option<String> {
        let (r, p) = (base(&self.p(&["Resistance"])?, "Ω")?, base(&self.p(&["Power(Watts)"])?, "W")?);
        (r > 0.0).then(|| format!("{:.1}A", (p / r).sqrt()))
    }

    fn negative(&self, v: String) -> String {
        if self.lib == "Transistor" && self.channel() == Some("P-Channel") && !v.starts_with('-') { format!("-{}", v) } else { v }
    }

    pub fn channel(&self) -> Option<&'static str> {
        let t = format!("{} {}", self.p(&["Type"]).unwrap_or_default(), self.p(&["Number"]).unwrap_or_default()).to_lowercase();
        match (t.contains("n-channel"), t.contains("p-channel")) {
            (true, false) if !t.contains('2') => Some("N-Channel"),
            (false, true) if !t.contains('2') => Some("P-Channel"),
            _ => None,
        }
    }

    pub fn is_tvs(&self) -> bool {
        self.is("tvs") || self.is("esd")
    }

    // Wert eines Feldes, None: unbekannt
    pub fn field(&self, name: &str) -> Option<String> {
        let l = self.lib;
        Some(match name {
            "MPN" => self.mpn.to_string(),
            "Manufacturer" => self.maker.to_string(),
            "Value" => self.value()?,
            "Height" => match l {
                "Taster" if self.p(&["Height"]).is_some() => self.one(&["Height"])?,
                "Sicherung" if self.p(&["Height"]).is_some() => format!("{:.2}mm", base(&self.p(&["Height"])?, "m")? * 1e3),
                "ELKO" if self.p(&["Height - Seated (Max)"]).is_some() => format!("{:.2}mm", base(&self.p(&["Height - Seated (Max)"])?, "m")? * 1e3),
                _ => self.series("Height")?,
            },
            "Mounting" | "Aging" | "Series" => self.series(name)?,
            "Operating Temperature" => match self.one(&["Operating Temperature", "Operating Junction Temperature Range"]) {
                Some(t) => t,
                None if l == "Kondensator" => match self.dielectric()?.as_str() {
                    "X7R" | "C0G" => "-55…+125°C".into(),
                    "X5R" => "-55…+85°C".into(),
                    _ => return None,
                },
                None => return None,
            },
            "Tolerance" => no_sign(&self.one(&["Tolerance"])?),
            "Max Working Voltage" => self.one(if l == "Sicherung" { &["Voltage - Max"] } else { &["Voltage Rating"] })?,
            "TCR" => self.one(&["Temperature Coefficient"])?,
            "Power" => watts(&self.p(&["Power(Watts)"])?)?,
            "Technology" => match l {
                "Widerstand" => self.thick()?.into(),
                "Shunt" => "Metal Alloy".into(),
                "Kondensator" => self.dielectric()?,
                "ELKO" => self.elko()?.0.into(),
                "Ferrit" => "Multilayer Ferrite".into(),
                "Sicherung" if self.is("resettable") => "Polymeric PTC".into(),
                _ => return None,
            },
            "DC Bias @3.3V" => match l {
                "ELKO" => "100%".into(),
                "Kondensator" if self.dielectric()? == "C0G" => "100%".into(),
                _ => "n/a".into(),
            },
            "ESR" => self.one(&["Equivalent Series Resistance(ESR)"])?.split('@').next()?.to_string(),
            "Ripple Current" => {
                let v = self.one(&["Ripple Current"])?;
                let (a, f) = v.split_once('@')?;
                format!("{}mA@{}", num(base(a, "A")? * 1e3), f)
            }
            "Lifetime" => self.one(&["Lifetime"])?.replace("hrs", "h"),
            "Rated Current" => match l {
                "Shunt" => self.shunt_current()?,
                _ => self.one(&["Current Rating"])?,
            },
            "Impedance" => self.one(&["Impedance @ Frequency"])?,
            "DC Resistance (max)" => self.one(&["DC Resistance(DCR)"])?,
            "Hold Current" | "Trip Current" => format!("{}A", num(base(&self.p(&[name])?, "A")?)),
            "Max Fault Current" => self.one(&["Current - Max"])?,
            "Resistance" => self.one(&["Resistance @ 25°C", "Resistance @ 25℃"])?,
            "Resistance Post-Trip (max)" => self.one(&["Resistance - Post Trip (R1) (Max)"])?,
            "Time to Trip (max)" => self.one(&["Time to Trip(Max)"])?,
            "Power Dissipation" if l == "Sicherung" => format!("{}W", num(base(&self.p(&["Power Dissipation"])?, "W")?)),
            "Power Dissipation" => self.one(&["Pd - Power Dissipation"])?,
            "Reverse Voltage" => self.one(&["Voltage - DC Reverse (Vr) (Max)"])?,
            "Forward Current" => self.one(&["Current - Rectified"])?,
            "Forward Voltage" if l == "Diode" => {
                // mehrere Messpunkte: der mit dem höchsten Strom steht hinten
                self.p(&["Voltage - Forward(Vf@If)"])?.split(';').next_back()?.trim().to_string()
            }
            "Forward Voltage" => self.one(&["Voltage - Forward(Vf)"])?,
            "Surge Current" => self.one(&["Non-Repetitive Peak Forward Surge Current"])?,
            "Standoff Voltage" => self.one(&["Reverse Stand-Off Voltage (Vrwm)"])?,
            "Breakdown Voltage" => self.one(&["Voltage - Breakdown"])?,
            "Clamping Voltage" => self.one(&["Clamping Voltage"])?,
            "Peak Pulse Current" | "Peak Pulse Power" => {
                let v = self.one(if name.ends_with("Current") { &["Peak Pulse Current (Ipp)"] } else { &["Peak Pulse Power Dissipation (Ppp)"] })?;
                match v.split_once('@') {
                    Some((a, b)) => format!("{} ({})", a, b),
                    None => v,
                }
            }
            "Polarity" if l == "Transistor" => self.channel()?.into(),
            "Polarity" => self.one(&["Polarity"])?,
            "Drain-Source Voltage" => self.negative(self.one(&["Drain to Source Voltage"])?),
            "Continuous Drain Current" => self.negative(self.one(&["Current - Continuous Drain(Id)"])?),
            // höchstens zwei Messpunkte: LCSC nennt die höchste Gatespannung zuerst
            "RDS(on)" => self.p(&["RDS(on)"])?.split(';').take(2).map(str::trim).collect::<Vec<_>>().join(", "),
            "Gate Threshold Voltage" => format!("{}V", num(base(&self.negative(self.one(&["Gate Threshold Voltage (Vgs(th))"])?), "V")?)),
            "Gate Charge" => self.one(&["Gate Charge(Qg)"])?,
            "Input Capacitance" => format!("{}pF", num(base(&self.p(&["Ciss-Input Capacitance"])?, "F")? * 1e12)),
            "Color" => self.color()?,
            "Wavelength" => self.one(&["Peak Wavelength"])?,
            "Frequency" => self.one(&["Frequency"])?,
            "Load Capacitance" => match self.one(&["Load Capacitance"]) {
                Some(v) => v,
                None => format!("{} (built-in)", self.one(&["Built - in Load Capacitance"])?),
            },
            "Frequency Tolerance" => self.one(&["Normal temperature Frequency Tolerance"])?,
            "Frequency Stability" => self.one(&["Frequency Stability"])?,
            "Resonant Impedance" => format!("{} max", self.one(&["Resonant Impedance"])?),
            "Actuation" => self.side()?.into(),
            "Operating Force" => {
                let v = self.one(&["Operating Force"])?;
                format!("{} ({}gf)", v, (base(&v, "N")? * 100.0).round())
            }
            "Contact Rating" => format!("{} {}", self.one(&["Contact Current"])?, self.one(&["Voltage Rating"])?),
            "Switching Life" => {
                let n: f64 = self.p(&["Switching Life"])?.split_whitespace().next()?.replace(',', "").parse().ok()?;
                format!("{}k cycles", num(n / 1e3))
            }
            "Description" => self.description()?,
            "ki_keywords" => self.keywords()?,
            _ => return None,
        })
    }

    fn description(&self) -> Option<String> {
        let f = |k: &str| self.field(k);
        let end = format!("{}, {} {}", self.package, self.maker, self.mpn);
        let volt = f("Max Working Voltage");
        Some(match self.lib {
            "Widerstand" if self.value()? == "0R" => return None,
            "Widerstand" | "Shunt" => {
                let (r, u) = split(&self.p(&["Resistance"])?)?;
                let u = u.strip_suffix('Ω')?.to_string();
                let r = if self.lib == "Widerstand" && r.fract() == 0.0 && r < 10.0 { format!("{:.1}", r) } else { num(r) };
                if self.lib == "Shunt" {
                    format!("Resistor Shunt Metal Alloy {} {}Ω ±{} {} {} {} {}", r, u, f("Tolerance")?, f("Power")?, f("Rated Current")?, f("TCR")?, end)
                } else {
                    format!("Resistor {} Film {} {}Ω ±{} {} {} {} {}", self.thick()?, r, u, f("Tolerance")?, volt?, f("Power")?, f("TCR")?, end)
                }
            }
            "Kondensator" | "ELKO" => {
                let (n, l) = farads(&self.p(&["Capacitance"])?)?;
                let l = if l == "u" { "µ" } else { l };
                if self.lib == "ELKO" {
                    format!("Capacitor polarized {} {} {}F ±{} {} {}", self.elko()?.2, num(n), l, f("Tolerance")?, volt?, end)
                } else {
                    format!("Capacitor MLCC {} {}F ±{} {} {} {}", num(n), l, f("Tolerance")?, volt?, self.dielectric()?, end)
                }
            }
            "Ferrit" => format!("Ferrite Bead {} ±{} {} {} DCR {}", f("Impedance")?, f("Tolerance")?, f("Rated Current")?, f("DC Resistance (max)")?, end),
            "Sicherung" if self.is("resettable") => format!("Polyfuse PTC resettable {} hold {} trip {} {} max {}", f("Hold Current")?, f("Trip Current")?, volt?, f("Max Fault Current")?, end),
            "Diode" if self.is_tvs() => format!("TVS diode {} {} {}", f("Polarity")?.to_lowercase(), f("Standoff Voltage")?, end),
            "Diode" => format!("{} {} {} {}", self.diode()?.1, f("Reverse Voltage")?, f("Forward Current")?, end),
            "LED" => format!("LED {} {}, {}, {}, {} {}", self.color()?.to_lowercase(), self.package, f("Wavelength")?, self.one(&["Luminous Intensity"])?, self.maker, self.mpn),
            "Transistor" => format!("{} MOSFET {} {}, RDS(on) {}, {}", self.channel()?, f("Drain-Source Voltage")?.trim_start_matches('-'), f("Continuous Drain Current")?.trim_start_matches('-'), f("RDS(on)")?.split(',').next()?, end),
            "Taktgeber" => {
                let q = f("Frequency")?;
                let (n, u) = split(&q)?;
                if self.is("resonator") && !self.is(" crystals ") && self.p(&["Built - in Load Capacitance"]).is_some() {
                    format!("Ceramic resonator {} with built-in load capacitors {}, {}", q, self.one(&["Built - in Load Capacitance"])?, end)
                } else {
                    format!("Crystal {} {} {}, CL {}, {}", num(n), u, f("Frequency Tolerance")?, f("Load Capacitance")?, end)
                }
            }
            "Taster" => format!("Tactile switch SPST, {}x{} mm, H {}, SMD, {}, {} {}", num(base(&self.p(&["Length"])?, "m")? * 1e3), num(base(&self.p(&["Width"])?, "m")? * 1e3), f("Height")?.replace("mm", " mm"), f("Operating Force")?.split_once('(')?.1.trim_end_matches(')').replace("gf", " gf"), self.maker, self.mpn),
            _ => return None,
        })
    }

    // (Name der Art im Symbolnamen, Text der Beschreibung)
    pub fn diode(&self) -> Option<(&'static str, &'static str)> {
        if self.is_tvs() {
            Some(("TVS", "TVS diode"))
        } else if self.is("schottky") {
            Some(("Schottky", "Schottky diode"))
        } else {
            None
        }
    }

    fn keywords(&self) -> Option<String> {
        let (v, s) = (self.value()?, self.package);
        Some(match self.lib {
            "Widerstand" => format!("R res resistor {} {} {}", s, v, self.mpn),
            "Shunt" => format!("R res resistor shunt current sense {} {} {}", s, v, self.mpn),
            "Kondensator" => format!("C cap capacitor MLCC ceramic {} {} {} {}", s, v, self.dielectric()?, self.mpn),
            "ELKO" => format!("CP C cap capacitor polarized electrolytic {} {} {} {}", self.elko()?.2, s, v, self.mpn),
            "Ferrit" => format!("FB ferrite bead EMI filter {} {} {}", s, v, self.mpn),
            "Sicherung" if self.is("resettable") => format!("F fuse polyfuse PTC resettable {} {} {}", s, v, self.mpn),
            "Diode" => format!("D diode {} {} {}", self.diode()?.0, s, self.mpn).replace("Schottky", "schottky"),
            "LED" => format!("D LED {} {} {}", s, v.to_lowercase(), self.mpn),
            "Transistor" => format!("Q transistor MOSFET {} {} {}", self.channel()?, s, self.mpn),
            "Taktgeber" => format!("Y {} {} {} {}", if self.p(&["Built - in Load Capacitance"]).is_some() { "resonator ceramic" } else { "crystal quartz" }, v, s, self.mpn),
            "Taster" => format!("SW switch push button tactile {} {}", self.side()?.to_lowercase(), self.mpn),
            _ => return None,
        })
    }

    // Symbolname nach dem Schema der Kategorie
    pub fn name(&self) -> Option<String> {
        let f = |k: &str| self.field(k);
        let (v, s) = (self.value()?, self.package);
        let volt = || f("Max Working Voltage").map(|x| if x.contains('.') { x.trim_end_matches('V').replace('.', "V") } else { x });
        let watt = || base(&self.p(&["Power(Watts)"])?, "W").map(|p| if p < 1.0 { format!("{}W", num((p * 1e3).round() / 1e3)) } else { format!("{}W", num(p)) });
        let n = match self.lib {
            "Widerstand" if v == "0R" => return None,
            "Widerstand" => format!("R_{}_{}_{}_{}_{}", v, s, f("Tolerance")?, watt()?, self.thick()?.to_uppercase()),
            "Shunt" => format!("R_{}_{}_{}_{}_SHUNT", v, s, f("Tolerance")?, watt()?),
            "Kondensator" => format!("C_{}_{}_{}_{}", v, volt()?, s, self.dielectric()?),
            "ELKO" => format!("CP_{}_{}_{}_{}", v, volt()?, s.split(['-', ' ']).next()?, self.elko()?.1),
            "Ferrit" => format!("FB_{}_{}_{}", v, s, f("Rated Current")?),
            "Sicherung" if self.is("resettable") => format!("PTC_{}_{}_{}", v, f("Max Working Voltage")?, s),
            "Diode" => format!("D_{}_{}", self.diode()?.0, v),
            "LED" => format!("LED_{}_{}", v.to_uppercase(), s),
            "Transistor" => format!("Q_{}MOS_{}", &self.channel()?[..1], v),
            "Taktgeber" => {
                let d: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
                if self.p(&["Built - in Load Capacitance"]).is_some() { format!("RES_{}_{}", v, d) } else { format!("XTAL_{}_{}_{}", v, d, f("Load Capacitance")?) }
            }
            "Taster" => format!("SW_{}", self.mpn),
            _ => return None,
        };
        Some(n.chars().map(|c| if c.is_whitespace() || "\":/\\".contains(c) { '_' } else { c }).collect())
    }
}
