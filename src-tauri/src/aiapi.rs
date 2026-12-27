// Bauteil mit KI anlegen, Teil 11: weitere KI-Anbieter neben Claude (NVIDIA, Mistral, Google Gemini,
// OpenRouter und Ollama auf dem eigenen PC).
// Der Ablauf in ai.rs, aiident.rs, aicheck.rs und aichange.rs bleibt für alle gleich: Er baut die Anfrage im Format der
// Claude-API, dieses Modul übersetzt sie für den Anbieter und die Antwort zurück. PDF-Seiten gehen an Gemini als PDF,
// an die übrigen als Bild mit dem ausgelesenen Text. Eine Websuche gibt es bei Claude und bei Gemini
// mit aktiver Abrechnung.
use crate::ai::{chain, err, AiError};
use crate::{env, ollama};
use anthropic::types::messages::{Message, MessageCreateParams};
use anthropic::{Client, Unvalidated};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const MAX_TOKENS: u64 = 64_000; // das Nachdenken zählt mit, deshalb immer die volle Länge
const GEMMA_TOKENS: u64 = 32_000; // mehr gibt Gemma bei OpenRouter nicht aus
const LOCAL_TOKENS: u64 = 16_000;
const LOCAL_CONTEXT: (u64, u64) = (16_384, 131_072); // kleinster und größter Kontext für Ollama
const SIDE: f32 = 1500.0; // längere Seite eines Seitenbilds in Pixeln
const TEXT_MAX: usize = 12_000; // Zeichen je Seite
const WAITS: u32 = 6; // so oft wird ein Limit pro Minute abgewartet
const WAIT_MAX: u64 = 90;
const KEEP: &str = "2m"; // Ollama: so lange bleibt das Modell zwischen zwei Anfragen eines Auftrags geladen, danach gibt es unload() frei
const FREE: &str = "AiGoogleFree"; // „1“: Google-Projekt ohne Abrechnung, die Nutzung kostet nichts

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Style {
    Claude,
    OpenAi, // NVIDIA, Mistral und OpenRouter
    Ollama,
    Google,
}

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub setting: &'static str, // Einstellung mit dem verschlüsselten Schlüssel
    base: &'static str,
    pub style: Style,
}

pub static PROVIDERS: [Provider; 6] = [
    Provider { id: "claude", name: "Claude", setting: "ClaudeApiKey", base: "", style: Style::Claude },
    Provider { id: "nvidia", name: "NVIDIA", setting: "NvidiaApiKey", base: "https://integrate.api.nvidia.com", style: Style::OpenAi },
    Provider { id: "mistral", name: "Mistral", setting: "MistralApiKey", base: "https://api.mistral.ai", style: Style::OpenAi },
    Provider { id: "google", name: "Google", setting: "GoogleApiKey", base: "https://generativelanguage.googleapis.com", style: Style::Google },
    Provider { id: "openrouter", name: "OpenRouter", setting: "OpenRouterApiKey", base: "https://openrouter.ai/api", style: Style::OpenAi },
    Provider { id: "ollama", name: "Ollama", setting: "", base: "http://127.0.0.1:11434", style: Style::Ollama },
];

pub fn provider(id: &str) -> &'static Provider {
    PROVIDERS.iter().find(|p| p.id == id).unwrap_or(&PROVIDERS[0])
}

pub fn google_free() -> bool {
    env::get_setting(FREE).as_deref() == Some("1")
}

impl Provider {
    // läuft auf diesem PC und braucht keinen Schlüssel
    pub fn local(&self) -> bool {
        self.style == Style::Ollama
    }

    pub fn has_key(&self) -> bool {
        self.local() || env::get_setting(self.setting).is_some_and(|v| !v.is_empty())
    }

    pub fn check_key(&self) -> Result<(), AiError> {
        if self.has_key() { Ok(()) } else { Err(err("no_key", "").at(self)) }
    }

    pub fn load_key(&self) -> Result<String, AiError> {
        self.check_key()?;
        if self.local() {
            return Ok(String::new());
        }
        env::get_secret(self.setting).filter(|k| !k.trim().is_empty()).ok_or_else(|| err("key_read", "").at(self))
    }
}

pub(crate) enum Api {
    Claude(Client),
    Other(Other),
}

// Zugang zu einem anderen Anbieter, gilt für ein Gespräch
pub(crate) struct Other {
    pub provider: &'static Provider,
    http: reqwest::Client,
    key: String,
    base: String,
    said: Mutex<Vec<Value>>, // bisherige Antworten im Format des Anbieters; sie gehen samt Denkspur unverändert zurück
    pages: Mutex<HashMap<u64, Vec<Part>>>, // schon umgewandelte PDFs
    web: AtomicBool,                       // Websuche von Google; aus, wenn der Zugang sie nicht hergibt
    blind: AtomicBool,                     // der Anbieter nimmt gerade keine Bilder an, es geht nur Text mit
    context: AtomicU64,                    // Ollama: Kontext dieses Gesprächs, er wächst nur
    formed: Mutex<Option<String>>,         // Ollama: Werkzeug, dessen Aufruf schon einmal nicht lesbar war
    pub quick: AtomicBool,                 // Verbindungsprüfung: bei einem ausgelasteten Modell nicht warten
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Image(String, String), // Art und Daten (Base64)
    Pdf(String),
}

struct Fail {
    error: AiError,
    wait: Option<u64>, // Limit pro Minute: nach so vielen Sekunden geht es weiter
}

impl From<AiError> for Fail {
    fn from(error: AiError) -> Self {
        Fail { error, wait: None }
    }
}

const NO_IMAGE: &str = "(Bild fehlt: Der Anbieter nimmt gerade keine Bilder an. Was nur in Zeichnungen steht, meldest du als unsicher und rätst es nicht.)";
const NO_WEB: &str = "\n\nEine Websuche gibt es in diesem Auftrag nicht. Was weder im Datenblatt noch in den mitgelieferten Daten oder Suchergebnissen steht, meldest du als unsicher oder nicht gefunden. Webadressen verwendest du nur, wenn sie in den Daten stehen.";

// Token für ein Seitenbild bei Ollama, eher zu viel als zu wenig
fn image_tokens(model: &str) -> u64 {
    match model.split(':').next() {
        Some("ministral-3") => 2_300,
        Some("qwen3-vl") => 1_800,
        _ => 1_200,
    }
}

// Modelle bei Ollama ohne Denkmodus lehnen „think“ ab
fn thinks(model: &str) -> bool {
    !model.starts_with("ministral-3")
}

impl Other {
    pub fn new(provider: &'static Provider, key: String, base_url: Option<&str>) -> Result<Self, AiError> {
        // NVIDIA schickt bei langen Antworten minutenlang nichts und trennt nach etwa 300 Sekunden selbst
        let b = reqwest::Client::builder().connect_timeout(Duration::from_secs(20));
        // Auf dem eigenen PC kann schon das Lesen der Anfrage viele Minuten dauern
        let b = if provider.local() { b.no_proxy().read_timeout(Duration::from_secs(1800)) } else { b.read_timeout(Duration::from_secs(330)) };
        let http = b.build().map_err(|e| err("api", chain(&e)))?;
        let web = AtomicBool::new(provider.style == Style::Google && !google_free());
        Ok(Other { provider, http, key, base: base_url.unwrap_or(provider.base).trim_end_matches('/').into(), said: Mutex::default(), pages: Mutex::default(), web, blind: AtomicBool::new(false), context: AtomicU64::new(0), formed: Mutex::default(), quick: AtomicBool::new(false) })
    }

    // Hat die KI in diesem Gespräch nur Text bekommen?
    pub fn blind(&self) -> bool {
        self.blind.load(Ordering::SeqCst)
    }

    // Ollama: Modell bis zum Ende des Auftrags geladen halten
    pub fn hold(&self, model: &str) -> Option<Hold> {
        self.provider.local().then(|| Hold::new(&self.base, model))
    }

    // eine Antwort holen; wartet Limits pro Minute ab und wiederholt abgebrochene Anfragen
    pub async fn send(&self, params: &MessageCreateParams, log: &dyn Fn(String)) -> Result<Message, AiError> {
        let p = serde_json::to_value(params).map_err(|e| err("api", e.to_string()))?;
        let model = p["model"].as_str().unwrap_or("").to_string();
        let build = || {
            match self.provider.style {
                Style::Google => self.google_body(&p),
                Style::Ollama => self.ollama_body(&p),
                _ => self.openai_body(&p),
            }
            .to_string()
        };
        if self.provider.local() && self.base == self.provider.base {
            ollama::ensure(ollama::PORT, None, log).await.map_err(|e| e.at(self.provider))?;
        }
        let mut body = build();
        let (mut waits, mut tries) = (0, 0);
        let mut form: Option<String> = None; // Werkzeug, dessen Eingabe im festen Format verlangt ist
        // Nachbessern nach einer unlesbaren Abgabe: gleich im festen Format, sonst entsteht jede Abgabe zweimal
        let known = self.formed.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some((name, b)) = known.filter(|n| refused(&p, n)).and_then(|n| self.ollama_form(&p, &n, true).map(|b| (n, b))) {
            body = b.to_string();
            form = Some(name);
        }
        loop {
            let f = match self.once(&model, &body, form.as_deref()).await {
                Ok((raw, message, searched)) => {
                    if !searched.is_empty() {
                        log(format!("Im Web gesucht: {}", searched.join(", ")));
                    }
                    self.said.lock().unwrap_or_else(|e| e.into_inner()).push(raw);
                    return Ok(message);
                }
                Err(f) => f,
            };
            // Ollama konnte den Werkzeugaufruf nicht lesen: dieselbe Eingabe noch einmal, diesmal in einem fest vorgegebenen Format
            if f.error.code == "bad_call" && form.is_none() {
                if let Some((name, b)) = called(&f.error.detail).and_then(|n| self.ollama_form(&p, &n, false).map(|b| (n, b))) {
                    *self.formed.lock().unwrap_or_else(|e| e.into_inner()) = Some(name.clone());
                    log("Die Abgabe der KI war nicht lesbar, neuer Versuch in einem festen Format".into());
                    body = b.to_string();
                    form = Some(name);
                    continue;
                }
            }
            // Die Inhaltsprüfung von NVIDIA scheitert vor allem an Bildern: noch einmal nur mit Text
            if f.error.code == "screening" && !self.blind() && body.contains("\"image_url\"") {
                self.blind.store(true, Ordering::SeqCst);
                log(format!("{} nimmt gerade keine Bilder an, neuer Versuch nur mit Text", self.provider.name));
                body = build();
                continue;
            }
            // Ohne aktive Abrechnung lehnt Google Anfragen mit Websuche ab. Beim Limit pro Minute erst einmal warten.
            let refused = match f.error.code.as_str() {
                "api" | "denied" | "quota" => true,
                "rate" => waits > 0 || f.wait.is_none_or(|s| s > WAIT_MAX),
                _ => false,
            };
            if refused && self.web_tool(&p).is_some() {
                self.web.store(false, Ordering::SeqCst);
                log(format!("{} lehnt die Websuche ab, weiter ohne Websuche", self.provider.name));
                body = build();
                continue;
            }
            let again = match f.error.code.as_str() {
                "overloaded" => 2,
                "timeout" | "incomplete" => 1,
                "bad_call" if form.is_none() => 1,
                _ => 0,
            };
            // Den gemeinsamen Zugang nutzen viele, mehr Anfragen helfen nicht: Pausen länger werden lassen
            let shared = f.error.code == "shared";
            if shared && self.quick.load(Ordering::SeqCst) {
                return Err(f.error.at(self.provider));
            }
            let wait = f.wait.map(|s| if shared { s.max(20 * (waits as u64 + 1)).min(WAIT_MAX.max(s)) } else { s });
            let secs = match wait {
                Some(s) if waits < WAITS && s <= WAIT_MAX => {
                    waits += 1;
                    log(if shared { format!("Das kostenlose Modell bei {} ist gerade ausgelastet, neuer Versuch in {} Sekunden", self.provider.name, s) } else { format!("Limit von {} erreicht, weiter in {} Sekunden", self.provider.name, s) });
                    s
                }
                None if tries < again => {
                    tries += 1;
                    log(if f.error.code == "overloaded" { format!("{} ist ausgelastet, neuer Versuch …", self.provider.name) } else { format!("Keine vollständige Antwort von {}, neuer Versuch …", self.provider.name) });
                    5 * tries
                }
                _ => return Err(f.error.at(self.provider)),
            };
            tokio::time::sleep(Duration::from_secs(secs)).await;
        }
    }

    async fn once(&self, model: &str, body: &str, form: Option<&str>) -> Result<(Value, Message, Vec<String>), Fail> {
        let (google, local) = (self.provider.style == Style::Google, self.provider.local());
        let url = match self.provider.style {
            Style::Google => format!("{}/v1beta/models/{}:streamGenerateContent?alt=sse", self.base, model),
            Style::Ollama => format!("{}/api/chat", self.base),
            _ => format!("{}/v1/chat/completions", self.base),
        };
        let q = self.http.post(url).header("content-type", "application/json").header("accept", "text/event-stream");
        let mut r = self.auth(q).body(body.to_string()).send().await.map_err(|e| {
            let mut f = net(e);
            if local && f.error.code == "offline" {
                f.error.code = "local_off".into();
            }
            f
        })?;
        // NVIDIA: Die Anfrage wartet noch, das Ergebnis wird mit ihrer Nummer abgeholt
        let mut polls = 0;
        while r.status().as_u16() == 202 {
            let id = r.headers().get("nvcf-reqid").and_then(|v| v.to_str().ok()).filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).map(String::from);
            let Some(id) = id.filter(|_| polls < 100) else { return Err(err("timeout", "HTTP 202").into()) };
            polls += 1;
            tokio::time::sleep(Duration::from_secs(3)).await;
            r = self.auth(self.http.get(format!("{}/v1/status/{}", self.base, id))).send().await.map_err(net)?;
        }
        let status = r.status().as_u16();
        if status != 200 {
            let after = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
            let text = r.text().await.unwrap_or_default();
            return Err(if local { local_failure(status, &text) } else { failure(status, after, &text) });
        }
        let stream = r.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|t| t.contains("event-stream"));
        let mut events = Vec::new();
        if stream || local {
            let read = |line: &[u8]| if local { local_event(line) } else { event(line) };
            let mut buf: Vec<u8> = Vec::new();
            while let Some(c) = r.chunk().await.map_err(net)? {
                buf.extend_from_slice(&c);
                while let Some(i) = buf.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=i).collect();
                    events.extend(read(&line)?);
                }
            }
            events.extend(read(&buf)?);
        } else {
            let t = r.text().await.map_err(net)?;
            events.push(serde_json::from_str(&t).map_err(|_| err("incomplete", short(&t)))?);
        }
        if let Some(name) = form {
            events = vec![as_call(&events, name)?];
        }
        let turn = self.said.lock().unwrap_or_else(|e| e.into_inner()).len();
        let (raw, content, stop, usage) = if google { google_reply(&events, turn)? } else { openai_reply(&events, turn)? };
        let m = json!({
            "id": format!("msg_{}", turn), "type": "message", "role": "assistant", "model": model, "content": content, "stop_reason": stop,
            "stop_sequence": null, "stop_details": null, "container": null, "diagnostics": null, "usage": usage,
        });
        let m = m.to_string().parse::<Unvalidated<Message>>().and_then(Message::try_from).map_err(|e| err("api", chain(&e)))?;
        Ok((raw, m, if google { searches(&events) } else { Vec::new() }))
    }

    fn auth(&self, q: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self.provider.style {
            Style::Google => q.header("x-goog-api-key", &self.key),
            Style::Ollama => q,
            _ => q.bearer_auth(&self.key),
        }
    }

    // Websuche: höchstens so viele Suchen, None: nicht verlangt oder nicht möglich
    fn web_tool(&self, p: &Value) -> Option<i64> {
        if !self.web.load(Ordering::SeqCst) {
            return None;
        }
        list(&p["tools"]).iter().find(|t| t["type"].as_str().is_some_and(|x| x.starts_with("web_search"))).map(|t| t["max_uses"].as_i64().unwrap_or(5))
    }

    // ------------------------------------------------------------ Anfrage übersetzen
    // PDF als Bilder mit Text; je Gespräch nur einmal, denn jede Anfrage enthält den ganzen Verlauf
    fn pages(&self, b64: &str) -> Vec<Part> {
        let mut h = DefaultHasher::new();
        b64.hash(&mut h);
        self.pages.lock().unwrap_or_else(|e| e.into_inner()).entry(h.finish()).or_insert_with(|| STANDARD.decode(b64).map(|d| pdf_parts(d)).unwrap_or_default()).clone()
    }

    fn openai_parts(&self, parts: Vec<Part>) -> Vec<Value> {
        let mut out = Vec::new();
        for p in parts {
            match p {
                Part::Text(t) => out.push(json!({ "type": "text", "text": t })),
                Part::Image(..) if self.blind() => out.push(json!({ "type": "text", "text": NO_IMAGE })),
                Part::Image(kind, d) => {
                    let url = format!("data:{};base64,{}", kind, d);
                    out.push(json!({ "type": "image_url", "image_url": { "url": url } }));
                }
                Part::Pdf(d) => out.extend(self.openai_parts(self.pages(&d))),
            }
        }
        out
    }

    fn openai_body(&self, p: &Value) -> Value {
        let nvidia = self.provider.id == "nvidia";
        let router = self.provider.id == "openrouter";
        let said = self.said.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut said = said.into_iter();
        let mut msgs = vec![json!({ "role": "system", "content": system(p, None) })];
        for m in list(&p["messages"]) {
            if m["role"] == "assistant" {
                msgs.extend(said.next());
                continue;
            }
            let mut rest = Vec::new();
            for b in blocks(&m["content"]) {
                if b["type"] != "tool_result" {
                    rest.extend(self.openai_parts(parts(&b)));
                    continue;
                }
                let id = &b["tool_use_id"];
                let all = self.openai_parts(result_parts(&b));
                if all.iter().all(|x| x["type"] == "text") {
                    msgs.push(json!({ "role": "tool", "tool_call_id": id, "content": texts(&all) }));
                } else if self.provider.id != "mistral" {
                    // Bilder nehmen die übrigen nur in Nachrichten des Nutzers sicher an
                    msgs.push(json!({ "role": "tool", "tool_call_id": id, "content": "Das Ergebnis steht in der nächsten Nachricht." }));
                    rest.extend(all);
                } else {
                    msgs.push(json!({ "role": "tool", "tool_call_id": id, "content": all }));
                }
            }
            if rest.iter().all(|x| x["type"] == "text") {
                if !rest.is_empty() {
                    msgs.push(json!({ "role": "user", "content": texts(&rest) }));
                }
            } else {
                msgs.push(json!({ "role": "user", "content": rest }));
            }
        }
        let tools: Vec<Value> = own_tools(p).map(|t| json!({ "type": "function", "function": { "name": t["name"], "description": t["description"], "parameters": t["input_schema"] } })).collect();
        let model = p["model"].as_str().unwrap_or("");
        let mut b = json!({ "model": model, "messages": msgs, "max_tokens": if router { GEMMA_TOKENS } else { MAX_TOKENS }, "stream": true });
        if model.starts_with("qwen/") {
            // Qwen kennt keine Stufen, das Nachdenken lässt sich nur abschalten
            b["chat_template_kwargs"] = json!({ "enable_thinking": effort(p) != "low" });
        } else if router {
            b["reasoning"] = json!({ "enabled": effort(p) != "low" });
        } else {
            // Kimi bleibt möglichst auf der niedrigen Stufe, sonst trennt NVIDIA die Verbindung häufiger
            b["reasoning_effort"] = match effort(p) {
                "high" => json!("high"),
                "medium" if !model.contains("kimi") => json!("high"),
                _ => json!("low"),
            };
            if nvidia {
                b["stream_options"] = json!({ "include_usage": true });
            }
        }
        if !tools.is_empty() {
            b["tools"] = json!(tools);
        }
        b
    }

    // Ollama: dieselbe Anfrage in der eigenen Schreibweise, denn nur dort lässt sich der Kontext einstellen. Sonst wären es
    // auf den meisten PCs 4.096 Token, und Ollama ließe den Anfang der Anfrage stillschweigend weg.
    fn ollama_body(&self, p: &Value) -> Value {
        let o = self.openai_body(p);
        let wrapped = wraps(o["model"].as_str().unwrap_or(""));
        let mut names: HashMap<String, Value> = HashMap::new();
        let mut size = o["tools"].to_string().chars().count() as u64 / 3;
        let mut msgs = Vec::new();
        for m in list(&o["messages"]) {
            let parts = blocks(&m["content"]);
            let text = texts(&parts);
            let images: Vec<&str> = parts.iter().filter_map(|x| x["image_url"]["url"].as_str()).filter_map(|u| u.split_once(";base64,")).map(|x| x.1).collect();
            size += text.chars().count() as u64 / 3 + images.len() as u64 * image_tokens(o["model"].as_str().unwrap_or(""));
            let mut n = json!({ "role": m["role"], "content": text });
            if !images.is_empty() {
                n["images"] = json!(images);
            }
            if let Some(t) = m["reasoning_content"].as_str() {
                n["thinking"] = json!(t);
            }
            let calls: Vec<Value> = list(&m["tool_calls"])
                .iter()
                .map(|c| {
                    let f = &c["function"];
                    names.insert(c["id"].as_str().unwrap_or("").into(), f["name"].clone());
                    let args: Value = f["arguments"].as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_else(|| json!({}));
                    let args = if wrapped { wrap(&args) } else { args };
                    json!({ "id": c["id"], "function": { "name": f["name"], "arguments": args } })
                })
                .collect();
            if !calls.is_empty() {
                size += json!(calls).to_string().chars().count() as u64 / 3;
                n["tool_calls"] = json!(calls);
            }
            if let Some(id) = m["tool_call_id"].as_str() {
                n["tool_call_id"] = json!(id);
                n["tool_name"] = names.get(id).cloned().unwrap_or_default();
            }
            msgs.push(n);
        }
        // Bei jeder Änderung lädt Ollama das Modell neu, deshalb nur in großen Schritten wachsen
        let mut context = self.context.load(Ordering::SeqCst).max(LOCAL_CONTEXT.0);
        while context < size + LOCAL_TOKENS && context < LOCAL_CONTEXT.1 {
            context *= 2;
        }
        self.context.store(context, Ordering::SeqCst);
        let mut b = json!({
            "model": o["model"], "messages": msgs, "stream": true, "think": effort(p) != "low" && thinks(o["model"].as_str().unwrap_or("")), "truncate": false, "shift": false,
            "keep_alive": KEEP, "options": { "num_ctx": context, "num_predict": LOCAL_TOKENS },
        });
        if o["tools"].is_array() {
            b["tools"] = if wrapped { json!(list(&o["tools"]).iter().map(wrap_tool).collect::<Vec<_>>()) } else { o["tools"].clone() };
        }
        b
    }

    // Eingabe eines Werkzeugs im festen Format: Ollama lässt dann nur Text zu, der zum Schema passt. Ohne Werkzeuge in der
    // Anfrage läuft auch die Stelle in Ollama nicht mit, die richtige Aufrufe mit vielen Texten ablehnt (Gemma 4, Ollama 0.40.26).
    // again: Die vorige Abgabe war lesbar, hat aber die Prüfung nicht bestanden
    fn ollama_form(&self, p: &Value, name: &str, again: bool) -> Option<Value> {
        let t = own_tools(p).find(|t| t["name"] == name)?;
        let mut b = self.ollama_body(p);
        b.as_object_mut()?.remove("tools");
        b["format"] = t["input_schema"].clone();
        b["think"] = json!(false);
        let text = format!(
            "{} Werkzeuge stehen für diese Antwort nicht zur Verfügung. Antworte jetzt nur mit der vollständigen Eingabe für {name} als JSON, ohne weiteren Text.\n\n{name}: {}\n\nSchema der Eingabe:\n{}",
            if again { "Behebe die genannte Ursache.".to_string() } else { format!("Dein Aufruf von {name} war nicht lesbar.") },
            t["description"].as_str().unwrap_or(""),
            t["input_schema"]
        );
        b["messages"].as_array_mut()?.push(json!({ "role": "user", "content": text }));
        Some(b)
    }

    fn google_body(&self, p: &Value) -> Value {
        let said = self.said.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let web = self.web_tool(p);
        let mut contents = Vec::new();
        let mut names: HashMap<String, (String, bool)> = HashMap::new();
        let mut turn = 0;
        for m in list(&p["messages"]) {
            if m["role"] == "assistant" {
                if let Some(raw) = said.get(turn) {
                    for (id, own, c) in google_calls(raw, turn) {
                        names.insert(id, (c["name"].as_str().unwrap_or("").into(), own));
                    }
                    let mut raw = raw.clone();
                    if web.is_none() {
                        // frühere Suchen nimmt Google nur an, solange die Websuche eingeschaltet ist
                        if let Some(a) = raw["parts"].as_array_mut() {
                            a.retain(|x| !x["toolCall"].is_object() && !x["toolResponse"].is_object());
                            if a.is_empty() {
                                a.push(json!({ "text": "(leer)" }));
                            }
                        }
                    }
                    contents.push(raw);
                }
                turn += 1;
                continue;
            }
            let mut out = Vec::new();
            for b in blocks(&m["content"]) {
                if b["type"] != "tool_result" {
                    out.extend(parts(&b).into_iter().map(google_part));
                    continue;
                }
                let id = b["tool_use_id"].as_str().unwrap_or("");
                let (name, own) = names.get(id).cloned().unwrap_or_default();
                let (text, files): (Vec<Part>, Vec<Part>) = result_parts(&b).into_iter().partition(|x| matches!(x, Part::Text(_)));
                let text: Vec<String> = text.into_iter().filter_map(|x| if let Part::Text(t) = x { Some(t) } else { None }).collect();
                let key = if b["is_error"] == true { "error" } else { "output" };
                let mut r = json!({ "name": name, "response": { key: text.join("\n") } });
                if own {
                    r["id"] = json!(id);
                }
                if !files.is_empty() {
                    r["parts"] = files.into_iter().map(google_part).collect();
                }
                out.push(json!({ "functionResponse": r }));
            }
            contents.push(json!({ "role": "user", "parts": out }));
        }
        let level = effort(p);
        let mut b = json!({
            "systemInstruction": { "parts": [{ "text": system(p, web) }] }, "contents": contents,
            "generationConfig": { "maxOutputTokens": MAX_TOKENS, "thinkingConfig": { "thinkingLevel": level } },
        });
        let tools: Vec<Value> = own_tools(p).map(|t| json!({ "name": t["name"], "description": t["description"], "parametersJsonSchema": t["input_schema"] })).collect();
        if !tools.is_empty() {
            b["tools"] = json!([{ "functionDeclarations": tools }]);
        }
        if web.is_some() {
            // Neben eigenen Werkzeugen verlangt Google die Suchen im Verlauf und geprüfte Aufrufe
            if let Some(a) = b["tools"].as_array_mut() {
                a.push(json!({ "googleSearch": {} }));
            } else {
                b["tools"] = json!([{ "googleSearch": {} }]);
            }
            b["toolConfig"] = json!({ "includeServerSideToolInvocations": true, "functionCallingConfig": { "mode": "VALIDATED" } });
        }
        b
    }
}

// ================================================================== Bausteine der Anfrage
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

// Inhalt einer Nachricht; ein einfacher Text wird zum Textblock
fn blocks(v: &Value) -> Vec<Value> {
    match v {
        Value::String(t) => vec![json!({ "type": "text", "text": t })],
        _ => list(v).to_vec(),
    }
}

fn parts(b: &Value) -> Vec<Part> {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    match b["type"].as_str().unwrap_or("") {
        "text" => vec![Part::Text(s(&b["text"]))],
        "image" => vec![Part::Image(s(&b["source"]["media_type"]), s(&b["source"]["data"]))],
        "document" => {
            let title = s(&b["title"]);
            let mut v = if title.is_empty() { Vec::new() } else { vec![Part::Text(format!("{}:", title))] };
            v.push(Part::Pdf(s(&b["source"]["data"])));
            v
        }
        _ => Vec::new(),
    }
}

fn result_parts(b: &Value) -> Vec<Part> {
    let mut v: Vec<Part> = blocks(&b["content"]).iter().flat_map(parts).collect();
    if b["is_error"] == true {
        v.insert(0, Part::Text("Fehler:".into()));
    }
    v
}

fn texts(v: &[Value]) -> String {
    v.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n")
}

fn system(p: &Value, web: Option<i64>) -> String {
    let t = texts(&blocks(&p["system"]));
    match web {
        Some(n) => format!("{}\n\nDie Websuche nutzt du in diesem Auftrag höchstens {}-mal. Weiterleitungsadressen von Google gibst du nicht als Quelle oder Webadresse an, sondern den Namen der Website.", t, n),
        None if own_tools(p).next().is_some() => t + NO_WEB,
        None => t,
    }
}

// ohne die Web-Werkzeuge von Claude, die haben kein eigenes Schema
fn own_tools(p: &Value) -> impl Iterator<Item = &Value> {
    list(&p["tools"]).iter().filter(|t| t["input_schema"].is_object())
}

fn effort(p: &Value) -> &str {
    match p["output_config"]["effort"].as_str() {
        Some("low") => "low",
        Some("high") => "high",
        _ => "medium",
    }
}

fn google_part(p: Part) -> Value {
    match p {
        Part::Text(t) => json!({ "text": t }),
        Part::Image(kind, d) => json!({ "inlineData": { "mimeType": kind, "data": d } }),
        Part::Pdf(d) => json!({ "inlineData": { "mimeType": "application/pdf", "data": d } }),
    }
}

// Seiten eines PDFs als Bild, dazu der lesbare Text: Er macht kleine Schrift und Tabellen zuverlässiger
fn pdf_parts(data: Vec<u8>) -> Vec<Part> {
    let texts = crate::aifind::texts_of(lopdf::Document::load_mem(&data).ok());
    let images = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| page_images(data))).unwrap_or_default();
    let n = texts.len().max(images.len());
    if n == 0 {
        return vec![Part::Text("Das PDF lässt sich nicht darstellen.".into())];
    }
    let mut out = Vec::new();
    for i in 0..n {
        let t: String = texts.get(i).map(|t| t.trim().chars().take(TEXT_MAX).collect()).unwrap_or_default();
        out.push(Part::Text(format!("Blatt {} von {}{}", i + 1, n, if t.is_empty() { String::new() } else { format!(", ausgelesener Text (das Bild ist maßgeblich):\n{}", t) })));
        if let Some(Some(d)) = images.get(i) {
            out.push(Part::Image("image/png".into(), STANDARD.encode(d)));
        }
    }
    out
}

fn page_images(data: Vec<u8>) -> Vec<Option<Vec<u8>>> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
    let Ok(pdf) = hayro::hayro_syntax::Pdf::new(data) else { return Vec::new() };
    let (cache, set) = (RenderCache::new(), InterpreterSettings::default());
    let mut out = Vec::new();
    for page in pdf.pages().iter() {
        let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (w, h) = page.render_dimensions();
            let k = SIDE / w.max(h).max(1.0);
            let map = render(page, &cache, &set, &RenderSettings::default(), &PixmapSettings { x_scale: k, y_scale: k, bg_color: WHITE });
            gray_png(map.width() as u32, map.height() as u32, map.data_as_u8_slice())
        }));
        out.push(one.ok().flatten());
    }
    out
}

// Graustufen genügen für Datenblätter und halten die Anfrage klein
fn gray_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let gray: Vec<u8> = rgba.chunks_exact(4).map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8).collect();
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Grayscale);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(&gray).ok()?;
    Some(out)
}

// ================================================================== Antwort übersetzen
type Reply = (Value, Vec<Value>, &'static str, Value); // im Format des Anbieters, Inhalt, Grund des Endes, Verbrauch

fn usage(input: i64, cached: i64, output: i64, searches: usize) -> Value {
    let tools = if searches > 0 { json!({ "web_search_requests": searches, "web_fetch_requests": 0 }) } else { Value::Null };
    json!({
        "input_tokens": (input - cached).max(0), "cache_read_input_tokens": cached, "cache_creation_input_tokens": 0, "output_tokens": output,
        "cache_creation": null, "inference_geo": null, "output_tokens_details": null, "server_tool_use": tools, "service_tier": null, "speed": null,
    })
}

// eine Zeile des Datenstroms
fn event(line: &[u8]) -> Result<Option<Value>, Fail> {
    let t = String::from_utf8_lossy(line);
    let Some(d) = t.trim().strip_prefix("data:").map(str::trim).filter(|d| !d.is_empty() && *d != "[DONE]") else { return Ok(None) };
    let v: Value = serde_json::from_str(d).map_err(|_| err("incomplete", short(d)))?;
    if v["error"].is_object() || v["error"].is_string() {
        let code = v["error"]["code"].as_u64().filter(|c| (400..600).contains(c)).unwrap_or(500);
        return Err(failure(code as u16, None, d));
    }
    Ok(Some(v))
}

// eine Zeile von Ollama, umgesetzt in die Form der anderen Dienste
fn local_event(line: &[u8]) -> Result<Option<Value>, Fail> {
    let t = String::from_utf8_lossy(line);
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let v: Value = serde_json::from_str(t).map_err(|_| err("incomplete", short(t)))?;
    if v["error"].is_string() {
        return Err(local_failure(500, t));
    }
    let m = &v["message"];
    let calls = if wraps(v["model"].as_str().unwrap_or("")) { unwrap(&m["tool_calls"]) } else { m["tool_calls"].clone() };
    let mut e = json!({ "choices": [{ "delta": { "content": m["content"], "reasoning_content": m["thinking"], "tool_calls": calls } }] });
    if v["done"] == true {
        e["choices"][0]["finish_reason"] = json!(v["done_reason"].as_str().filter(|r| !r.is_empty()).unwrap_or("stop"));
        e["usage"] = json!({ "prompt_tokens": v["prompt_eval_count"], "completion_tokens": v["eval_count"], "prompt_tokens_details": { "cached_tokens": v["prompt_eval_cached_count"] } });
    }
    Ok(Some(e))
}

// Gemma 4: Ollama 0.40.26 liest einen Aufruf mit mehr als 44 Texten nicht, wenn danach eine Liste mit zwei Texten folgt
// (gemma4ArgsToJSON). Listen aus Texten gehen deshalb als Listen aus Objekten { text } hin und zurück.
fn wraps(model: &str) -> bool {
    model.starts_with("gemma4")
}

fn wrap(v: &Value) -> Value {
    match v {
        Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_string) => json!(a.iter().map(|t| json!({ "text": t })).collect::<Vec<_>>()),
        Value::Array(a) => json!(a.iter().map(wrap).collect::<Vec<_>>()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), wrap(v))).collect()),
        _ => v.clone(),
    }
}

fn unwrap(v: &Value) -> Value {
    let text = |x: &Value| x.as_object().filter(|m| m.len() == 1).and_then(|m| m.get("text")).filter(|t| t.is_string()).cloned();
    match v {
        Value::Array(a) => json!(a.iter().map(|x| text(x).unwrap_or_else(|| unwrap(x))).collect::<Vec<_>>()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), unwrap(v))).collect()),
        _ => v.clone(),
    }
}

// Schema eines Werkzeugs: { type: array, items: { type: string … } } bekommt Objekte als Einträge
fn wrap_tool(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut o: serde_json::Map<String, Value> = m.iter().map(|(k, v)| (k.clone(), wrap_tool(v))).collect();
            if v["type"] == "array" && v["items"]["type"] == "string" {
                o.insert("items".into(), json!({ "type": "object", "properties": { "text": v["items"] }, "required": ["text"] }));
            }
            Value::Object(o)
        }
        Value::Array(a) => json!(a.iter().map(wrap_tool).collect::<Vec<_>>()),
        _ => v.clone(),
    }
}

// Hat das Programm den letzten Aufruf dieses Werkzeugs zurückgewiesen? Nennt die Antwort ein anderes Werkzeug,
// zum Beispiel start_drawing, muss die KI frei wählen können, dann gilt das feste Format nicht.
fn refused(p: &Value, name: &str) -> bool {
    let m = list(&p["messages"]);
    let [.., call, last] = m else { return false };
    let id = list(&call["content"]).iter().find(|c| c["type"] == "tool_use" && c["name"] == name).map(|c| c["id"].clone());
    let Some(r) = id.and_then(|id| list(&last["content"]).iter().find(|r| r["type"] == "tool_result" && r["tool_use_id"] == id && r["is_error"] == true)) else { return false };
    let text = r["content"].to_string();
    !own_tools(p).any(|t| t["name"].as_str().is_some_and(|n| n != name && text.contains(n)))
}

// Werkzeug, dessen Aufruf Ollama nicht lesen konnte
fn called(detail: &str) -> Option<String> {
    detail.split_once("in call to tool \"")?.1.split_once('"').map(|x| x.0.to_string())
}

// Antwort im festen Format als Aufruf des Werkzeugs, so wie ihn die übrigen Schritte erwarten
fn as_call(events: &[Value], name: &str) -> Result<Value, Fail> {
    let mut last = events.last().cloned().unwrap_or_default();
    let choice = |e: &Value| e["choices"][0].clone();
    match choice(&last)["finish_reason"].as_str() {
        None => return Err(err("incomplete", "").into()),
        Some("length") => return Err(err("no_result", "max_tokens").into()),
        _ => {}
    }
    let text: String = events.iter().filter_map(|e| choice(e)["delta"]["content"].as_str().map(String::from)).collect();
    let input = serde_json::from_str::<Value>(text.trim()).ok().filter(Value::is_object).ok_or_else(|| err("bad_call", short(&text)))?;
    last["choices"][0]["delta"] = json!({ "content": "", "tool_calls": [{ "function": { "name": name, "arguments": input } }] });
    Ok(last)
}

#[derive(Default)]
struct Call {
    index: u64,
    id: String,
    name: String,
    args: String,
}

fn openai_reply(events: &[Value], turn: usize) -> Result<Reply, Fail> {
    let (mut text, mut reasoning, mut finish) = (String::new(), String::new(), String::new());
    let mut think: Option<Map<String, Value>> = None; // Mistral: Denkspur als eigener Baustein
    let mut think_text = String::new();
    let mut calls: Vec<Call> = Vec::new();
    let mut details: Vec<Value> = Vec::new(); // OpenRouter: Denkspur in Bausteinen, geht unverändert zurück
    let mut used = Value::Null;
    for e in events {
        if e["usage"].is_object() {
            used = e["usage"].clone();
        }
        let c = &e["choices"][0];
        if let Some(f) = c["finish_reason"].as_str() {
            finish = f.into();
        }
        let d = if c["delta"].is_object() { &c["delta"] } else { &c["message"] };
        reasoning.push_str(d["reasoning_content"].as_str().or(d["reasoning"].as_str()).unwrap_or(""));
        details.extend(list(&d["reasoning_details"]).iter().cloned());
        match &d["content"] {
            Value::String(t) => text.push_str(t),
            Value::Array(a) => {
                for x in a {
                    if x["type"] == "thinking" {
                        let m = think.get_or_insert_with(Map::new);
                        m.extend(x.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
                        think_text.push_str(&x["thinking"].as_str().map(String::from).unwrap_or_else(|| list(&x["thinking"]).iter().filter_map(|t| t["text"].as_str()).collect()));
                    } else {
                        text.push_str(x["text"].as_str().unwrap_or(""));
                    }
                }
            }
            _ => {}
        }
        for t in list(&d["tool_calls"]) {
            let (index, id) = (t["index"].as_u64().or(t["function"]["index"].as_u64()).unwrap_or(0), t["id"].as_str().filter(|i| *i != "null").unwrap_or(""));
            // manche Dienste nummerieren mehrere Aufrufe nicht, dann unterscheidet sie die Kennung
            let i = calls.iter().rposition(|c| c.index == index && (id.is_empty() || c.id.is_empty() || c.id == id)).unwrap_or_else(|| {
                calls.push(Call { index, ..Default::default() });
                calls.len() - 1
            });
            let c = &mut calls[i];
            if c.id.is_empty() {
                c.id = id.into();
            }
            if c.name.is_empty() {
                c.name = t["function"]["name"].as_str().unwrap_or("").into();
            }
            match &t["function"]["arguments"] {
                Value::String(a) => c.args.push_str(a),
                Value::Null => {}
                a => c.args.push_str(&a.to_string()),
            }
        }
    }
    let stop = match finish.as_str() {
        "" => return Err(err("incomplete", "").into()), // Verbindung mitten in der Antwort beendet
        "error" => return Err(err("overloaded", "finish_reason: error").into()),
        "length" | "model_length" => "max_tokens",
        "content_filter" => "refusal",
        _ if !calls.is_empty() => "tool_use",
        _ => "end_turn",
    };
    let mut content = Vec::new();
    if !text.is_empty() {
        content.push(json!({ "type": "text", "text": text }));
    }
    let mut raw_calls = Vec::new();
    for (i, c) in calls.iter().enumerate() {
        let id = if c.id.is_empty() { format!("call_{}_{}", turn, i) } else { c.id.clone() };
        let parsed = if c.args.trim().is_empty() { Some(json!({})) } else { serde_json::from_str::<Value>(&c.args).ok().filter(Value::is_object) };
        // unlesbare Angaben gehen als Text weiter, das Werkzeug lehnt sie dann mit einer Meldung ab
        let input = parsed.clone().unwrap_or_else(|| json!(c.args));
        content.push(json!({ "type": "tool_use", "id": id, "name": c.name, "input": input }));
        raw_calls.push(json!({ "id": id, "type": "function", "function": { "name": c.name, "arguments": parsed.unwrap_or_else(|| json!({})).to_string() } }));
    }
    let mut raw = json!({ "role": "assistant" });
    raw["content"] = match think {
        Some(mut m) => {
            m.insert("type".into(), json!("thinking"));
            m.insert("thinking".into(), json!([{ "type": "text", "text": think_text }]));
            let mut a = vec![Value::Object(m)];
            if !text.is_empty() {
                a.push(json!({ "type": "text", "text": text }));
            }
            json!(a)
        }
        None if text.is_empty() && raw_calls.is_empty() => json!("(leer)"), // ganz leere Nachrichten lehnen die Dienste ab
        None => json!(text),
    };
    if !details.is_empty() {
        raw["reasoning_details"] = json!(details);
    } else if !reasoning.is_empty() {
        raw["reasoning_content"] = json!(reasoning);
    }
    if !raw_calls.is_empty() {
        raw["tool_calls"] = json!(raw_calls);
    }
    let n = |v: &Value| v.as_i64().unwrap_or(0);
    let u = usage(n(&used["prompt_tokens"]), n(&used["prompt_tokens_details"]["cached_tokens"]), n(&used["completion_tokens"]), 0);
    Ok((raw, content, stop, u))
}

// Werkzeugaufrufe einer Antwort von Gemini: Kennung, ob sie von Google stammt, Aufruf
fn google_calls(raw: &Value, turn: usize) -> Vec<(String, bool, Value)> {
    list(&raw["parts"])
        .iter()
        .filter(|p| p["functionCall"].is_object())
        .enumerate()
        .map(|(i, p)| {
            let c = p["functionCall"].clone();
            match c["id"].as_str().filter(|x| !x.is_empty()).map(String::from) {
                Some(id) => (id, true, c),
                None => (format!("call_{}_{}", turn, i), false, c),
            }
        })
        .collect()
}

// Suchbegriffe der Websuche von Google, jeder einmal
fn searches(events: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in events {
        let c = &e["candidates"][0];
        let calls = list(&c["content"]["parts"]).iter().flat_map(|p| list(&p["toolCall"]["args"]["queries"]));
        for q in list(&c["groundingMetadata"]["webSearchQueries"]).iter().chain(calls).filter_map(|q| q.as_str()).map(str::trim) {
            if !q.is_empty() && !out.iter().any(|x| x == q) {
                out.push(q.into());
            }
        }
    }
    out
}

fn google_reply(events: &[Value], turn: usize) -> Result<Reply, Fail> {
    let mut all: Vec<Value> = Vec::new();
    let (mut finish, mut used) = (String::new(), Value::Null);
    for e in events {
        if let Some(b) = e["promptFeedback"]["blockReason"].as_str() {
            return Err(err("refusal", b).into());
        }
        if e["usageMetadata"].is_object() {
            used = e["usageMetadata"].clone();
        }
        let c = &e["candidates"][0];
        if let Some(f) = c["finishReason"].as_str() {
            finish = f.into();
        }
        all.extend(list(&c["content"]["parts"]).iter().filter(|p| p["thought"] != true).cloned());
    }
    let text: String = all.iter().filter_map(|p| p["text"].as_str()).collect();
    if all.is_empty() {
        all.push(json!({ "text": "(leer)" }));
    }
    let raw = json!({ "role": "model", "parts": all });
    let calls = google_calls(&raw, turn);
    let stop = match finish.as_str() {
        "STOP" if !calls.is_empty() => "tool_use",
        "STOP" => "end_turn",
        "MAX_TOKENS" | "CONTINUATION" => "max_tokens",
        "SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" | "ESCALATION" => "refusal",
        f => return Err(err("incomplete", f).into()), // abgebrochen oder ungültiger Werkzeugaufruf
    };
    let mut content = Vec::new();
    if !text.is_empty() {
        content.push(json!({ "type": "text", "text": text }));
    }
    for (id, _, c) in &calls {
        let input = if c["args"].is_object() { c["args"].clone() } else { json!({}) };
        content.push(json!({ "type": "tool_use", "id": id, "name": c["name"], "input": input }));
    }
    let n = |k: &str| used[k].as_i64().unwrap_or(0);
    let u = usage(n("promptTokenCount") + n("toolUsePromptTokenCount"), n("cachedContentTokenCount"), n("candidatesTokenCount") + n("thoughtsTokenCount"), searches(events).len());
    Ok((raw, content, stop, u))
}

// ================================================================== Ollama: Speicher freigeben
// Ollama behält ein Modell nach der letzten Anfrage im Grafikspeicher. Solange ein Auftrag läuft, spart das Zeit. Mit dem
// Ende des letzten Auftrags, auch nach Abbruch oder Fehler, wird das Modell entladen. Ollama selbst läuft weiter,
// andere Programme können es nutzen.
struct Loaded {
    base: String,
    model: String,
    users: usize,
    freeing: bool, // unload() läuft
}

static LOADED: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());

fn loaded() -> std::sync::MutexGuard<'static, Vec<Loaded>> {
    LOADED.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) struct Hold {
    base: String,
    model: String,
}

impl Hold {
    fn new(base: &str, model: &str) -> Self {
        let mut g = loaded();
        match g.iter_mut().find(|x| x.base == base && x.model == model) {
            Some(x) => x.users += 1,
            None => g.push(Loaded { base: base.into(), model: model.into(), users: 1, freeing: false }),
        }
        Hold { base: base.into(), model: model.into() }
    }

    pub fn is(&self, model: &str) -> bool {
        self.model == model
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut g = loaded();
        if let Some(x) = g.iter_mut().find(|x| x.base == self.base && x.model == self.model) {
            x.users = x.users.saturating_sub(1);
            free(x);
        }
    }
}

// im Hintergrund, damit das Ergebnis des Auftrags nicht darauf wartet
fn free(x: &mut Loaded) {
    if x.users == 0 && !x.freeing {
        x.freeing = true;
        let (base, model) = (x.base.clone(), x.model.clone());
        std::thread::spawn(move || unload(&base, &model));
    }
}

fn unload(base: &str, model: &str) {
    // Wird das Modell inzwischen wieder gebraucht, bleibt es geladen
    let needed = || {
        let mut g = loaded();
        let x = g.iter_mut().find(|x| x.base == base && x.model == model && x.users > 0);
        x.map(|x| x.freeing = false).is_some()
    };
    let work = async {
        let Ok(http) = reqwest::Client::builder().no_proxy().connect_timeout(Duration::from_secs(2)).timeout(Duration::from_secs(10)).build() else { return false };
        // Nach einem Abbruch beendet Ollama erst die laufende Anfrage, deshalb nachsehen und wiederholen
        for _ in 0..20 {
            if needed() {
                return true;
            }
            let body = json!({ "model": model, "keep_alive": 0 }).to_string();
            match http.post(format!("{}/api/generate", base)).header("content-type", "application/json").body(body).send().await {
                Err(e) if e.is_connect() => return false,
                _ => {}
            }
            let list_of = async { http.get(format!("{}/api/ps", base)).send().await.ok()?.text().await.ok() };
            let running: Value = list_of.await.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            if running["models"].is_array() && !list(&running["models"]).iter().any(|m| m["name"] == model || m["model"] == model) {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        false
    };
    let kept = crate::ai::runtime().map(|rt| rt.block_on(work)).unwrap_or(false);
    if !kept {
        let mut g = loaded();
        g.retain(|x| x.base != base || x.model != model || x.users > 0);
        g.iter_mut().filter(|x| x.base == base && x.model == model).for_each(|x| x.freeing = false);
    }
}

// beim Beenden des Programms: alles freigeben, höchstens so lange warten
pub fn unload_all(max: Duration) {
    loaded().iter_mut().for_each(|x| {
        x.users = 0;
        free(x);
    });
    let start = std::time::Instant::now();
    while !loaded().is_empty() && start.elapsed() < max {
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ================================================================== Fehler
fn short(t: &str) -> String {
    t.trim().chars().take(400).collect()
}

fn net(e: reqwest::Error) -> Fail {
    let e = e.without_url();
    let code = if e.is_timeout() {
        "timeout"
    } else if e.is_connect() {
        "offline"
    } else {
        "incomplete" // Verbindung während der Antwort abgerissen
    };
    err(code, chain(&e)).into()
}

// Ollama nennt den Grund nur im Text
fn local_failure(status: u16, body: &str) -> Fail {
    let mut f = failure(status, None, body);
    let low = body.to_lowercase();
    f.wait = None;
    f.error.code = match status {
        404 => "local_model",
        // Der Text kann Angaben aus dem Aufruf enthalten, deshalb vor den übrigen prüfen
        500 if ["in call to tool", "invalid character", "unexpected end of json input", "expected 'call:' prefix", "expected '{' in tool call", "error parsing tool call"].iter().any(|x| low.contains(x)) || low.contains("tool '") && low.contains("' not found") => "bad_call",
        _ if low.contains("memory") => "local_memory",
        413 => "too_large",
        _ if low.contains("context length") || low.contains("available context") => "too_large",
        _ => "api",
    }
    .into();
    f
}

fn failure(status: u16, after: Option<u64>, body: &str) -> Fail {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    let v = if v.is_array() { v[0].clone() } else { v };
    let e = &v["error"];
    let msg = [&e["message"], e, &v["message"], &v["detail"], &v["title"]].into_iter().find_map(|x| x.as_str()).map(short).unwrap_or_else(|| short(body));
    // OpenRouter: Der Anbieter dahinter ist ausgelastet, das Limit des eigenen Kontos ist nicht erreicht
    let meta = &e["metadata"];
    let shared = status == 429 && (meta["provider_name"].is_string() || body.to_lowercase().contains("rate-limited upstream"));
    let msg = if shared { meta["raw"].as_str().map(short).filter(|t| !t.is_empty()).unwrap_or(msg) } else { msg };
    let msg = if msg.is_empty() { format!("HTTP {}", status) } else { msg };
    let low = body.to_lowercase();
    let details = list(&e["details"]);
    let daily = details.iter().flat_map(|d| list(&d["violations"])).any(|x| x["quotaId"].as_str().is_some_and(|q| q.contains("PerDay")));
    let code = match status {
        _ if low.contains("content safety screening") => "screening",
        404 if low.contains("data policy") => "policy",
        401 => "key",
        400 if low.contains("api_key_invalid") || low.contains("api key not valid") => "key",
        402 => "credit",
        403 => "denied",
        404 | 410 => "model",
        413 => "too_large",
        400 | 422 if low.contains("context length") || low.contains("maximum context") || low.contains("exceeds the maximum number of tokens") || low.contains("too large") => "too_large",
        429 if shared => "shared",
        429 if daily || low.contains("per-day") => "quota",
        429 => "rate",
        408 | 504 => "timeout",
        500..=599 => "overloaded",
        _ => "api",
    };
    let delay = details.iter().find_map(|d| d["retryDelay"].as_str()).and_then(|s| s.trim_end_matches('s').parse::<f64>().ok()).map(|s| s.ceil() as u64 + 1);
    let wait = matches!(code, "rate" | "shared").then(|| delay.or(after).unwrap_or(20).max(1));
    Fail { error: err(code, msg), wait }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::types::messages::{ContentBlockParam, DocumentBlockParam, EffortLevel, MessageParam, OutputConfig, TextBlockParam, ToolResultBlockParam, ToolResultBlockParamContentItem, ToolUnion, WebSearchTool20260318};
    use std::io::{Read, Write};
    use std::sync::mpsc;

    // Testserver: beantwortet Anfragen der Reihe nach und liefert Kopf und Inhalt zurück
    fn server(replies: Vec<(u16, &'static str, String)>) -> (String, mpsc::Receiver<(String, Value)>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (status, head, body) in replies {
                let (mut s, _) = l.accept().unwrap();
                let mut got = Vec::new();
                let mut buf = [0u8; 65536];
                let (at, len) = loop {
                    let n = s.read(&mut buf).unwrap();
                    got.extend_from_slice(&buf[..n]);
                    if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                        let h = String::from_utf8_lossy(&got[..i]).to_lowercase();
                        break (i + 4, h.lines().find_map(|l| l.strip_prefix("content-length: ").map(|x| x.trim().parse::<usize>().unwrap())).unwrap_or(0));
                    }
                };
                while got.len() < at + len {
                    let n = s.read(&mut buf).unwrap();
                    got.extend_from_slice(&buf[..n]);
                }
                let _ = tx.send((String::from_utf8_lossy(&got[..at]).into(), serde_json::from_slice(&got[at..]).unwrap_or_default()));
                let _ = write!(s, "HTTP/1.1 {} X\r\n{}content-length: {}\r\nconnection: close\r\n\r\n{}", status, head, body.len(), body);
            }
        });
        (url, rx)
    }

    const SSE: &str = "content-type: text/event-stream\r\n";

    fn sse(v: &[Value]) -> String {
        v.iter().map(|x| format!("data: {}\n\n", x)).collect()
    }

    fn choice(delta: Value, finish: Option<&str>) -> Value {
        json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] })
    }

    fn api(id: &str, url: &str) -> Other {
        Other::new(provider(id), "geheim-123".into(), Some(url)).unwrap()
    }

    fn send(o: &Other, p: &MessageCreateParams) -> (Result<Message, AiError>, Vec<String>) {
        let log = Mutex::new(Vec::new());
        let r = crate::ai::runtime().unwrap().block_on(o.send(p, &|t| log.lock().unwrap().push(t)));
        (r, log.into_inner().unwrap())
    }

    // zweiseitiges PDF mit Text
    fn pdf() -> Vec<u8> {
        use lopdf::{dictionary, Object, Stream};
        let mut d = lopdf::Document::with_version("1.5");
        let pages = d.new_object_id();
        let font = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let kids: Vec<Object> = ["Pin 1 GND ground terminal of the regulator, connect to the plane", "Package SOT-23-5 body 2.9 mm x 1.6 mm, lead pitch 0.95 mm, height 1.1 mm"]
            .iter()
            .map(|t| {
                let c = d.add_object(Stream::new(dictionary! {}, format!("BT /F1 14 Tf 40 700 Td ({}) Tj ET", t).into_bytes()));
                d.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "Contents" => c, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()], "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } }).into()
            })
            .collect();
        d.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Count" => 2, "Kids" => kids }));
        let cat = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        d.trailer.set("Root", cat);
        let mut out = Vec::new();
        d.save_to(&mut out).unwrap();
        out
    }

    fn params(model: &str) -> MessageCreateParams {
        let blocks: Vec<ContentBlockParam> = vec![DocumentBlockParam::from_pdf_bytes(pdf()).title("Datenblatt C1").into(), "Lege das Bauteil an".to_string().into()];
        let tools: Vec<ToolUnion> = vec![crate::ai::tool("read_symbol", "Liest ein Symbol", json!({ "type": "object", "properties": { "symbol": { "type": "string" } }, "required": ["symbol"] })), WebSearchTool20260318::new().max_uses(3).into()];
        MessageCreateParams::new(model, [MessageParam::user(blocks)], 16_000).system(vec![TextBlockParam::new("Anweisung")]).tools(tools).output_config(OutputConfig::new().effort(EffortLevel::Medium))
    }

    // Antworten auf alle Werkzeugaufrufe, die erste mit einem PDF
    fn results(m: &Message) -> MessageParam {
        let r: Vec<ToolResultBlockParam> = m
            .tool_uses()
            .enumerate()
            .map(|(i, c)| {
                let items: Vec<ToolResultBlockParamContentItem> = vec![TextBlockParam::new("Seite 1 bis 2").into(), DocumentBlockParam::from_pdf_bytes(pdf()).into()];
                if i == 0 { c.result(items) } else { c.error_result("Symbol fehlt") }
            })
            .collect();
        MessageParam::user(r)
    }

    fn images(v: &Value) -> usize {
        v.as_array().map(|a| a.iter().filter(|x| x["type"] == "image_url").count()).unwrap_or(0)
    }

    #[test]
    fn kimi_talks_with_tools_and_pictures() {
        let first = sse(&[
            choice(json!({ "role": "assistant", "content": "" }), None),
            choice(json!({ "reasoning_content": "Ich " }), None),
            choice(json!({ "reasoning_content": "denke" }), None),
            choice(json!({ "tool_calls": [{ "index": 0, "id": "read_symbol:0", "type": "function", "function": { "name": "read_symbol", "arguments": "{\"symbol\":" } }] }), None),
            choice(json!({ "tool_calls": [{ "index": 0, "function": { "arguments": "\"Größe\"}" } }, { "index": 1, "id": "read_symbol:1", "function": { "name": "read_symbol", "arguments": "{kaputt" } }] }), None),
            choice(json!({}), Some("tool_calls")),
            json!({ "choices": [], "usage": { "prompt_tokens": 1000, "completion_tokens": 50, "prompt_tokens_details": { "cached_tokens": 200 } } }),
        ]) + "data: [DONE]\n\n";
        let last = sse(&[choice(json!({ "content": "Fertig" }), Some("stop"))]);
        let (url, rx) = server(vec![(200, SSE, first), (200, SSE, last)]);
        let o = api("nvidia", &url);
        let p = params("moonshotai/kimi-k3.1-pro");
        let m = send(&o, &p).0.unwrap();
        assert_eq!(m.stop_reason.as_ref().unwrap().as_str(), "tool_use");
        assert_eq!((m.usage.input_tokens, m.usage.cache_read_input_tokens, m.usage.output_tokens), (800, Some(200), 50));
        let calls: Vec<_> = m.tool_uses().cloned().collect();
        assert_eq!(calls[0].input["symbol"], "Größe");
        assert!(calls[1].input.is_string());
        let m2 = send(&o, &p.add_message(m.clone()).add_message(results(&m))).0.unwrap();
        assert_eq!(m2.text(), "Fertig");

        let (head, b) = rx.recv().unwrap();
        assert!(head.starts_with("POST /v1/chat/completions "));
        assert!(head.to_lowercase().contains("authorization: bearer geheim-123"));
        assert_eq!((b["model"].as_str(), b["reasoning_effort"].as_str(), b["stream"].as_bool()), (Some("moonshotai/kimi-k3.1-pro"), Some("low"), Some(true)));
        assert_eq!(b["tools"].as_array().unwrap().len(), 1); // ohne Websuche
        assert!(b["messages"][0]["content"].as_str().unwrap().contains("Eine Websuche gibt es"));
        let user = &b["messages"][1]["content"];
        assert_eq!(images(user), 2);
        assert!(user[1]["text"].as_str().unwrap().contains("Pin 1 GND"));
        let (_, b) = rx.recv().unwrap();
        let roles: Vec<&str> = b["messages"].as_array().unwrap().iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["system", "user", "assistant", "tool", "tool", "user"]);
        assert_eq!(b["messages"][2]["reasoning_content"], "Ich denke");
        assert_eq!(b["messages"][2]["tool_calls"][1]["function"]["arguments"], "{}");
        assert_eq!(b["messages"][4]["content"], "Fehler:\nSymbol fehlt");
        assert_eq!(images(&b["messages"][5]["content"]), 2);
    }

    // Nemotron und Qwen steuern das Nachdenken anders als Kimi
    #[test]
    fn nvidia_models_get_their_own_settings() {
        let body = |model: &str, e: EffortLevel| {
            let p = params(model).output_config(OutputConfig::new().effort(e));
            api("nvidia", "http://x").openai_body(&serde_json::to_value(&p).unwrap())
        };
        let b = body("nvidia/nemotron-3.5-super-vl-120b-a12b", EffortLevel::Medium);
        assert_eq!((b["reasoning_effort"].as_str(), b["stream_options"]["include_usage"].as_bool()), (Some("high"), Some(true)));
        assert!(b["max_tokens"].as_u64().unwrap() <= 131_072);
        assert_eq!(body("nvidia/nemotron-3.5-super-vl-120b-a12b", EffortLevel::Low)["reasoning_effort"], "low");
        let b = body("qwen/qwen4-35b-a3b", EffortLevel::Medium);
        assert_eq!(b["chat_template_kwargs"]["enable_thinking"], true);
        assert!(b.get("reasoning_effort").is_none() && b.get("stream_options").is_none());
        assert_eq!(images(&b["messages"][1]["content"]), 2);
        assert_eq!(body("qwen/qwen4-35b-a3b", EffortLevel::Low)["chat_template_kwargs"]["enable_thinking"], false);
    }

    // Verbindungsprüfung: Zeitgrenze, Abbrechen und Dauer der Antwort
    #[test]
    fn the_connection_check_ends_in_time() {
        let m = crate::ai::MODELS.iter().find(|m| m.provider == "nvidia").unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); // nimmt an, antwortet aber nie
        let silent = format!("http://{}", l.local_addr().unwrap());
        let ask = |url: &str, ms: u64| crate::ai::ask(m, &Api::Other(api("nvidia", url)), crate::ai::start_test(), Duration::from_millis(ms), &|_| {});
        let e = ask(&silent, 300).err().unwrap();
        assert_eq!((e.code.as_str(), e.provider.as_str()), ("busy", "NVIDIA"));
        let t = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            crate::ai::cancel_test();
        });
        assert_eq!(ask(&silent, 20_000).err().unwrap().code, "cancelled");
        t.join().unwrap();
        let (url, _rx) = server(vec![(200, SSE, sse(&[choice(json!({ "content": "OK" }), Some("stop"))]))]);
        assert_eq!(ask(&url, 20_000).unwrap().text(), "OK");
    }

    #[test]
    fn mistral_gets_its_thinking_back() {
        let think = |t: &str| json!({ "content": [{ "type": "thinking", "thinking": [{ "type": "text", "text": t }] }] });
        // beide Aufrufe ohne eigene Nummer
        let call = |id: &str| json!({ "id": id, "function": { "name": "read_symbol", "arguments": "{\"symbol\":\"A\"}" } });
        let first = sse(&[choice(think("erst "), None), choice(think("prüfen"), None), choice(json!({ "content": "Gut." }), None), choice(json!({ "content": "", "tool_calls": [call("aaa111bbb"), call("ccc222ddd")] }), Some("tool_calls"))]);
        let last = sse(&[choice(json!({ "content": "ok" }), Some("length"))]);
        let (url, rx) = server(vec![(200, SSE, first), (200, SSE, last)]);
        let o = api("mistral", &url);
        let p = params("mistral-5-flash");
        let m = send(&o, &p).0.unwrap();
        assert_eq!((m.text(), m.tool_uses().count()), ("Gut.".into(), 2));
        let m2 = send(&o, &p.add_message(m.clone()).add_message(results(&m))).0.unwrap();
        assert_eq!(m2.stop_reason.unwrap().as_str(), "max_tokens");
        assert_eq!(rx.recv().unwrap().1["reasoning_effort"], "high");
        let b = rx.recv().unwrap().1;
        assert_eq!(b["messages"][2]["content"][0]["thinking"][0]["text"], "erst prüfen");
        assert_eq!(b["messages"][3]["tool_call_id"], "aaa111bbb");
        assert_eq!(images(&b["messages"][3]["content"]), 2);
        assert_eq!(b["messages"].as_array().unwrap().len(), 5); // nach Werkzeugen folgt keine Nachricht des Nutzers
        assert!(b.get("stream_options").is_none());
    }

    #[test]
    fn gemini_keeps_signatures_and_reads_pdfs() {
        let part = |p: Value, f: Option<&str>| json!({ "candidates": [{ "content": { "role": "model", "parts": [p] }, "finishReason": f }], "usageMetadata": { "promptTokenCount": 900, "candidatesTokenCount": 20, "thoughtsTokenCount": 30 } });
        let call = |id: Option<&str>| {
            let mut c = json!({ "name": "read_symbol", "args": { "symbol": "A" } });
            if let Some(i) = id {
                c["id"] = json!(i);
            }
            c
        };
        let first = sse(&[part(json!({ "functionCall": call(Some("g1")), "thoughtSignature": "SIG" }), None), part(json!({ "functionCall": call(None) }), Some("STOP"))]);
        let (url, rx) = server(vec![(200, SSE, first), (200, SSE, sse(&[part(json!({ "text": "ok" }), Some("STOP"))]))]);
        let o = api("google", &url);
        let p = params("gemini-helium");
        let m = send(&o, &p).0.unwrap();
        assert_eq!((m.stop_reason.as_ref().unwrap().as_str(), m.usage.output_tokens), ("tool_use", 50));
        assert_eq!(send(&o, &p.add_message(m.clone()).add_message(results(&m))).0.unwrap().text(), "ok");
        let (head, b) = rx.recv().unwrap();
        assert!(head.starts_with("POST /v1beta/models/gemini-helium:streamGenerateContent?alt=sse "));
        assert!(head.to_lowercase().contains("x-goog-api-key: geheim-123"));
        assert_eq!(b["contents"][0]["parts"][1]["inlineData"]["mimeType"], "application/pdf");
        assert_eq!(b["generationConfig"]["thinkingConfig"]["thinkingLevel"], "medium");
        assert_eq!(b["tools"][0]["functionDeclarations"].as_array().unwrap().len(), 1);
        let b = rx.recv().unwrap().1;
        assert_eq!(b["contents"][1]["parts"][0]["thoughtSignature"], "SIG");
        let r = &b["contents"][2]["parts"];
        assert_eq!((r[0]["functionResponse"]["id"].as_str(), r[0]["functionResponse"]["name"].as_str()), (Some("g1"), Some("read_symbol")));
        assert_eq!(r[0]["functionResponse"]["parts"][0]["inlineData"]["mimeType"], "application/pdf");
        assert!(r[1]["functionResponse"].get("id").is_none());
        assert_eq!(r[1]["functionResponse"]["response"]["error"], "Fehler:\nSymbol fehlt");
    }

    #[test]
    fn gemini_searches_the_web_or_goes_on_without() {
        let first = sse(&[
            json!({ "candidates": [{ "content": { "parts": [
                { "toolCall": { "id": "s1", "toolType": "GOOGLE_SEARCH_WEB", "args": { "queries": ["BSS138 pinout"] } }, "thoughtSignature": "A" },
                { "toolResponse": { "id": "s1", "toolType": "GOOGLE_SEARCH_WEB", "response": {} }, "thoughtSignature": "B" }] } }] }),
            json!({ "candidates": [{ "content": { "parts": [{ "functionCall": { "id": "f1", "name": "read_symbol", "args": { "symbol": "A" } }, "thoughtSignature": "C" }] }, "finishReason": "STOP", "groundingMetadata": { "webSearchQueries": ["BSS138 pinout", "BSS138 SOT-23"] } }] }),
        ]);
        let ok = sse(&[json!({ "candidates": [{ "content": { "parts": [{ "text": "ok" }] }, "finishReason": "STOP" }] })]);
        let no = r#"{"error":{"code":400,"message":"Search is not available"}}"#;
        let (url, rx) = server(vec![(200, SSE, first), (400, "", no.into()), (200, SSE, ok)]);
        let o = api("google", &url);
        o.web.store(true, Ordering::SeqCst);
        let p = params("gemini-helium");
        let (m, log) = send(&o, &p);
        let m = m.unwrap();
        assert_eq!(m.usage.server_tool_use.as_ref().unwrap().web_search_requests, 2);
        assert_eq!(m.tool_uses().count(), 1);
        assert_eq!(log, ["Im Web gesucht: BSS138 pinout, BSS138 SOT-23"]);
        let (m2, log) = send(&o, &p.add_message(m.clone()).add_message(results(&m)));
        assert_eq!((m2.unwrap().text().as_str(), log.len()), ("ok", 1));

        let b = rx.recv().unwrap().1;
        assert_eq!(b["tools"].as_array().unwrap().len(), 2);
        assert!(b["tools"][1]["googleSearch"].is_object());
        assert_eq!((b["toolConfig"]["includeServerSideToolInvocations"].as_bool(), b["toolConfig"]["functionCallingConfig"]["mode"].as_str()), (Some(true), Some("VALIDATED")));
        assert!(b["systemInstruction"]["parts"][0]["text"].as_str().unwrap().contains("höchstens 3-mal"));
        // die Suche geht samt Signatur zurück, nach der Ablehnung ohne sie
        let b = rx.recv().unwrap().1;
        assert_eq!((b["contents"][1]["parts"].as_array().unwrap().len(), b["contents"][1]["parts"][1]["thoughtSignature"].as_str()), (3, Some("B")));
        let b = rx.recv().unwrap().1;
        assert_eq!((b["contents"][1]["parts"].as_array().unwrap().len(), b["tools"].as_array().unwrap().len()), (1, 1));
        assert!(b.get("toolConfig").is_none());
        assert!(b["systemInstruction"]["parts"][0]["text"].as_str().unwrap().contains("Eine Websuche gibt es"));
    }

    #[test]
    fn waits_for_limits_and_repeats_cut_replies() {
        let limit = r#"{"error":{"code":429,"message":"quota","details":[{"retryDelay":"0.2s"}]}}"#;
        let ok = sse(&[json!({ "candidates": [{ "content": { "parts": [{ "text": "ok" }] }, "finishReason": "STOP" }] })]);
        let (url, _rx) = server(vec![(429, "", limit.into()), (200, SSE, ok)]);
        let (r, log) = send(&api("google", &url), &params("gemini-helium"));
        assert_eq!(r.unwrap().text(), "ok");
        assert_eq!(log, ["Limit von Google erreicht, weiter in 2 Sekunden"]);

        // NVIDIA beendet die Verbindung ohne Abschluss: einmal wiederholen, dann melden
        let cut = sse(&[choice(json!({ "role": "assistant" }), None)]);
        let (url, _rx) = server(vec![(200, SSE, cut.clone()), (200, SSE, cut)]);
        let (r, log) = send(&api("nvidia", &url), &params("moonshotai/kimi-k3.1-pro"));
        let e = r.err().unwrap();
        assert_eq!((e.code.as_str(), e.provider.as_str(), log.len()), ("incomplete", "NVIDIA", 1));
    }

    #[test]
    fn fetches_a_queued_reply() {
        let done = json!({ "choices": [{ "message": { "role": "assistant", "content": "ok" }, "finish_reason": "stop" }], "usage": { "prompt_tokens": 5, "completion_tokens": 1 } });
        let (url, rx) = server(vec![(202, "nvcf-reqid: ab-1\r\n", String::new()), (200, "content-type: application/json\r\n", done.to_string())]);
        assert_eq!(send(&api("nvidia", &url), &params("moonshotai/kimi-k3.1-pro")).0.unwrap().text(), "ok");
        rx.recv().unwrap();
        assert!(rx.recv().unwrap().0.starts_with("GET /v1/status/ab-1 "));
    }

    // NVIDIA: Die Inhaltsprüfung scheitert an Bildern, dann geht nur der Text mit
    #[test]
    fn goes_on_with_text_when_pictures_are_refused() {
        let ok = sse(&[choice(json!({ "content": "ok" }), Some("stop"))]);
        for (status, body) in [(503, r#"{"error":{"message":"content safety screening is temporarily unavailable"}}"#), (422, r#"{"error":{"message":"input rejected by content safety screening"}}"#)] {
            let (url, rx) = server(vec![(status, "", body.into()), (200, SSE, ok.clone()), (status, "", body.into())]);
            let o = api("nvidia", &url);
            let (r, log) = send(&o, &params("nvidia/nemotron-3.5-super-vl-120b-a12b"));
            assert_eq!((r.unwrap().text().as_str(), log.len(), o.blind()), ("ok", 1, true));
            assert_eq!(images(&rx.recv().unwrap().1["messages"][1]["content"]), 2);
            let b = rx.recv().unwrap().1;
            let t = b["messages"][1]["content"].as_str().unwrap();
            assert!(t.contains("Pin 1 GND") && t.contains("Bild fehlt"));
            // ohne Bilder gibt es keinen weiteren Versuch
            let e = send(&o, &params("nvidia/nemotron-3.5-super-vl-120b-a12b")).0.err().unwrap();
            assert_eq!((e.code.as_str(), e.provider.as_str()), ("screening", "NVIDIA"));
        }
    }

    #[test]
    fn openrouter_keeps_the_reasoning_blocks() {
        let first = ": OPENROUTER PROCESSING\n\n".to_string() + &sse(&[
            choice(json!({ "reasoning": "Ich", "reasoning_details": [{ "type": "reasoning.text", "text": "Ich", "index": 0 }] }), None),
            choice(json!({ "reasoning_details": [{ "type": "reasoning.encrypted", "data": "SIG", "index": 1 }], "tool_calls": [{ "index": 0, "id": "c1", "function": { "name": "read_symbol", "arguments": "{\"symbol\":\"A\"}" } }] }), Some("tool_calls")),
        ]);
        let (url, rx) = server(vec![(200, SSE, first), (200, SSE, sse(&[choice(json!({ "content": "ok" }), Some("stop"))]))]);
        let o = api("openrouter", &url);
        let p = params("google/gemma-4-31b-it:free");
        let m = send(&o, &p).0.unwrap();
        assert_eq!(send(&o, &p.add_message(m.clone()).add_message(results(&m))).0.unwrap().text(), "ok");
        let b = rx.recv().unwrap().1;
        assert_eq!((b["reasoning"]["enabled"].as_bool(), b["max_tokens"].as_u64()), (Some(true), Some(32_000)));
        assert!(b.get("reasoning_effort").is_none() && b.get("stream_options").is_none());
        let b = rx.recv().unwrap().1;
        assert_eq!(b["messages"][2]["reasoning_details"][1]["data"], "SIG");
        assert!(b["messages"][2].get("reasoning_content").is_none());
        assert_eq!((b["messages"][3]["role"].as_str(), images(&b["messages"][4]["content"])), (Some("tool"), 2));
    }

    #[test]
    fn ollama_runs_without_a_key() {
        let line = |v: Value| format!("{}\n", v);
        let call = |s: &str| json!({ "function": { "name": "read_symbol", "arguments": { "symbol": s } } });
        let first = line(json!({ "message": { "role": "assistant", "content": "", "thinking": "Hm" }, "done": false }))
            + &line(json!({ "message": { "role": "assistant", "content": "", "tool_calls": [{ "id": "a", "function": { "index": 0, "name": "read_symbol", "arguments": { "symbol": "A" } } }, { "id": "b", "function": { "index": 1, "name": "read_symbol", "arguments": { "symbol": "B" } } }] }, "done": false }))
            + &line(json!({ "message": { "role": "assistant", "content": "" }, "done": true, "done_reason": "stop", "prompt_eval_count": 900, "eval_count": 30 }));
        let last = line(json!({ "message": { "role": "assistant", "content": "ok" }, "done": true, "done_reason": "stop" }));
        let nd = "content-type: application/x-ndjson\r\n";
        let (url, rx) = server(vec![(200, nd, first), (200, nd, last), (404, "", r#"{"error":"model 'gemma4:12b' not found"}"#.into()), (500, "", r#"{"error":"model requires more system memory (9.1 GiB) than is available (4.0 GiB)"}"#.into())]);
        let o = Other::new(provider("ollama"), String::new(), Some(&url)).unwrap();
        let p = params("gemma4:12b");
        let m = send(&o, &p).0.unwrap();
        assert_eq!((m.stop_reason.as_ref().unwrap().as_str(), m.tool_uses().count(), m.usage.input_tokens), ("tool_use", 2, 900));
        assert_eq!(send(&o, &p.clone().add_message(m.clone()).add_message(results(&m))).0.unwrap().text(), "ok");

        let (head, b) = rx.recv().unwrap();
        assert!(head.starts_with("POST /api/chat ") && !head.to_lowercase().contains("authorization"));
        assert_eq!((b["truncate"].as_bool(), b["think"].as_bool(), b["options"]["num_ctx"].as_u64()), (Some(false), Some(true), Some(32_768)));
        assert_eq!(b["messages"][1]["images"].as_array().unwrap().len(), 2);
        assert!(b["messages"][1]["content"].as_str().unwrap().contains("Pin 1 GND"));
        let b = rx.recv().unwrap().1;
        assert_eq!((&b["messages"][2]["thinking"], &b["messages"][2]["tool_calls"][1]["function"]), (&json!("Hm"), &call("B")["function"]));
        assert_eq!((b["messages"][4]["tool_name"].as_str(), b["messages"][4]["content"].as_str()), (Some("read_symbol"), Some("Fehler:\nSymbol fehlt")));
        assert_eq!(send(&o, &p).0.err().unwrap().code, "local_model");
        assert_eq!(send(&o, &p).0.err().unwrap().code, "local_memory");
        // nichts nimmt an: Ollama läuft nicht
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let o = Other::new(provider("ollama"), String::new(), Some(&format!("http://{}", free))).unwrap();
        assert_eq!(send(&o, &p).0.err().unwrap().code, "local_off");
    }

    // C4748917 mit Gemma 4 12B: Ollama konnte den Aufruf nicht lesen und verwarf die ganze Antwort
    #[test]
    fn an_unreadable_call_is_repeated_in_a_fixed_format() {
        let bad = r#"{"error":"invalid arguments in call to tool \"read_symbol\": invalid character 'v' looking for beginning of object key string\nrepair failed to produce valid JSON arguments"}"#;
        let nd = "content-type: application/x-ndjson\r\n";
        let part = |t: &str, end: Option<&str>| format!("{}\n", json!({ "message": { "role": "assistant", "content": t }, "done": end.is_some(), "done_reason": end, "eval_count": 7 }));
        // Der Fehler kommt mitten in der Antwort, nach dem Nachdenken
        let first = format!("{}\n{}\n", json!({ "message": { "role": "assistant", "content": "", "thinking": "Hm" }, "done": false }), bad);
        let (url, rx) = server(vec![
            (200, nd, first),
            (200, nd, part("{\"symbol\":", None) + &part(" \"A, B\"}", Some("stop"))),
            (200, nd, part("ok", Some("stop"))),
            (500, "", bad.into()),
            (200, nd, part("{\"symbol\": \"A", Some("length"))),
            (500, "", bad.into()),
            (200, nd, part("Nein", Some("stop"))),
        ]);
        let o = Other::new(provider("ollama"), String::new(), Some(&url)).unwrap();
        let p = params("gemma4:12b");
        let (m, log) = send(&o, &p);
        let m = m.unwrap();
        assert_eq!(log.len(), 1);
        let c = m.tool_uses().next().unwrap();
        assert_eq!((m.stop_reason.as_ref().unwrap().as_str(), c.name.as_str(), c.input["symbol"].as_str()), ("tool_use", "read_symbol", Some("A, B")));
        assert!(rx.recv().unwrap().1["tools"].is_array());
        let b = rx.recv().unwrap().1;
        assert!(b.get("tools").is_none() && b["think"] == false);
        assert_eq!(b["format"]["required"][0], "symbol");
        assert!(b["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().contains("read_symbol"));
        // Danach geht es wie nach einem gewöhnlichen Aufruf weiter, wieder mit Werkzeugen
        assert_eq!(send(&o, &p.clone().add_message(m.clone()).add_message(results(&m))).0.unwrap().text(), "ok");
        let b = rx.recv().unwrap().1;
        assert!(b["tools"].is_array() && b.get("format").is_none());
        assert_eq!(b["messages"][2]["tool_calls"][0]["function"], json!({ "name": "read_symbol", "arguments": { "symbol": "A, B" } }));
        // abgeschnitten ist kein Formatfehler
        let e = send(&o, &p).0.err().unwrap();
        assert_eq!((e.code.as_str(), e.detail.as_str()), ("no_result", "max_tokens"));
        assert_eq!(send(&o, &p).0.err().unwrap().code, "bad_call");
        // ohne Namen des Werkzeugs
        assert_eq!(local_failure(500, r#"{"error":"invalid character '}' after object key"}"#).error.code, "bad_call");
        assert_eq!(local_failure(400, r#"{"error":"invalid character"}"#).error.code, "api");
    }

    #[test]
    fn ollama_models_get_what_they_support() {
        let o = Other::new(provider("ollama"), String::new(), None).unwrap();
        let body = |m: &str| o.ollama_body(&serde_json::to_value(params(m)).unwrap());
        for (m, think) in [("gemma4:12b", true), ("qwen3-vl:8b", true), ("ministral-3:14b", false)] {
            assert!(crate::ai::MODELS.iter().any(|x| x.id == m && x.provider == "ollama"), "{}", m);
            assert_eq!(body(m)["think"], think, "{}", m);
        }
    }

    // OpenRouter: Das Modell ist ausgelastet, nicht das Limit des Kontos erreicht
    #[test]
    fn a_busy_free_model_is_not_the_own_limit() {
        let busy = r#"{"error":{"message":"Provider returned error","code":429,"metadata":{"raw":"google/gemma-4-31b-it:free is temporarily rate-limited upstream. Please retry shortly.","provider_name":"Google AI Studio","is_byok":false}}}"#;
        let f = failure(429, None, busy);
        assert_eq!((f.error.code.as_str(), f.wait), ("shared", Some(20)));
        assert!(f.error.detail.contains("rate-limited upstream"));
        // eigenes Limit pro Minute
        let own = r#"{"error":{"message":"Rate limit exceeded: free-models-per-min.","code":429,"metadata":{"headers":{"X-RateLimit-Limit":"20"},"provider_name":null}}}"#;
        assert_eq!(failure(429, None, own).error.code, "rate");
        // Die Verbindungsprüfung schickt nur eine Anfrage und meldet das sofort
        let (url, rx) = server(vec![(429, "", busy.into()), (429, "", busy.into())]);
        let m = crate::ai::MODELS.iter().find(|m| m.provider == "openrouter").unwrap();
        let e = crate::ai::ask(m, &Api::Other(api("openrouter", &url)), crate::ai::start_test(), Duration::from_secs(20), &|_| {}).err().unwrap();
        assert_eq!((e.code.as_str(), e.provider.as_str()), ("shared", "OpenRouter"));
        assert_eq!(rx.try_iter().count(), 1);
    }

    // Ollama: Erst wenn kein Auftrag das Modell mehr braucht, wird der Speicher frei
    #[test]
    fn ollama_frees_the_memory_after_the_last_job() {
        let on = r#"{"models":[{"name":"gemma4:12b","model":"gemma4:12b"}]}"#;
        let (url, rx) = server(vec![(200, "", "{}".into()), (200, "", on.into()), (200, "", "{}".into()), (200, "", r#"{"models":[]}"#.into())]);
        let o = Other::new(provider("ollama"), String::new(), Some(&url)).unwrap();
        let (a, b) = (o.hold("gemma4:12b").unwrap(), o.hold("gemma4:12b").unwrap());
        drop(a);
        std::thread::sleep(Duration::from_millis(200));
        assert!(rx.try_recv().is_err());
        drop(b);
        // noch geladen: ein zweites Mal
        for i in 0..2 {
            let (head, body) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(head.starts_with("POST /api/generate "), "{}", i);
            assert_eq!((body["model"].as_str(), body["keep_alive"].as_u64(), body.get("prompt")), (Some("gemma4:12b"), Some(0), None));
            assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().0.starts_with("GET /api/ps "));
        }
        let start = std::time::Instant::now();
        while loaded().iter().any(|x| x.base == url) {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(api("openrouter", &url).hold("x").is_none());
    }

    #[test]
    fn errors_get_the_right_code() {
        for (status, body, code) in [
            (401, r#"{"detail":"Invalid API Key"}"#, "key"),
            (400, r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key."}}"#, "key"),
            (400, r#"[{"error":{"code":400,"message":"Bad","status":"INVALID_ARGUMENT"}}]"#, "api"),
            (402, r#"{"message":"No credits","code":"2314"}"#, "credit"),
            (403, r#"{"title":"Forbidden"}"#, "denied"),
            (404, "404 page not found", "model"),
            (429, r#"{"error":{"message":"x","details":[{"violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]},{"retryDelay":"9s"}]}}"#, "quota"),
            (429, r#"{"error":{"message":"Rate limit exceeded: free-models-per-day. Add 10 credits","code":429}}"#, "quota"),
            (404, r#"{"error":{"message":"No endpoints found matching your data policy (Free model training)","code":404}}"#, "policy"),
            (503, "", "overloaded"),
        ] {
            let f = failure(status, None, body);
            assert_eq!((f.error.code.as_str(), f.wait), (code, None), "{}", body);
            assert!(!f.error.detail.is_empty());
        }
        assert_eq!(failure(429, Some(7), "{}").wait, Some(7));
        let (url, _rx) = server(vec![(401, "", "{}".into())]);
        let e = send(&api("mistral", &url), &params("mistral-5-flash")).0.err().unwrap();
        assert_eq!((e.code.as_str(), e.provider.as_str()), ("key", "Mistral"));
        assert!(!e.detail.contains("geheim"));
    }

    #[test]
    fn every_model_has_a_provider() {
        for m in crate::ai::MODELS.iter() {
            assert_eq!(m.provider().id, m.provider, "{}", m.name);
        }
    }

    // mit einem echten Ollama: KED_OLLAMA=1 cargo test frees_a_real_ollama -- --ignored --nocapture (gemma4:12b muss geladen sein)
    #[test]
    #[ignore]
    fn frees_a_real_ollama() {
        std::env::var("KED_OLLAMA").unwrap();
        let m = crate::ai::MODELS.iter().find(|m| m.id == "gemma4:12b").unwrap();
        let running = || {
            crate::ai::runtime().unwrap().block_on(async {
                let t = reqwest::Client::builder().no_proxy().build().unwrap().get("http://127.0.0.1:11434/api/ps").send().await.unwrap().text().await.unwrap();
                list(&serde_json::from_str::<Value>(&t).unwrap()["models"]).len()
            })
        };
        // ganze Antwort, Abbruch beim Laden, Abbruch während der Antwort
        for ms in [120_000, 700, 3_000] {
            let o = Other::new(provider("ollama"), String::new(), None).unwrap();
            let held = o.hold(m.id);
            let r = crate::ai::ask(m, &Api::Other(o), crate::ai::start_test(), Duration::from_millis(ms), &|_| {});
            let before = running();
            let start = std::time::Instant::now();
            drop(held);
            while !loaded().is_empty() {
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("Grenze {} ms: {:?}, geladen {}, danach {} nach {:?}", ms, r.map(|m| m.stop_reason).map_err(|e| e.code), before, running(), start.elapsed());
            assert_eq!(running(), 0);
            std::thread::sleep(Duration::from_secs(5));
            assert_eq!(running(), 0);
        }
    }

    // Ausgabe zum Ansehen: KED_PDF=<Datei> cargo test shows_pages -- --ignored
    #[test]
    #[ignore]
    fn shows_pages() {
        let p = std::env::var("KED_PDF").unwrap();
        for (i, d) in page_images(std::fs::read(&p).unwrap()).into_iter().flatten().enumerate() {
            std::fs::write(format!("{}.{}.png", p, i + 1), d).unwrap();
        }
    }

    #[test]
    fn gemma_lists_as_objects() {
        let v = json!({ "fields": [{ "name": "Value", "value": "X" }], "uncertain": ["a", "b"], "empty": [], "n": [1, 2] });
        let w = wrap(&v);
        assert_eq!(w["uncertain"], json!([{ "text": "a" }, { "text": "b" }]));
        assert_eq!(unwrap(&w), v);
        let t = wrap_tool(&json!({ "type": "array", "description": "d", "items": { "type": "string" } }));
        assert_eq!(t["items"]["properties"]["text"]["type"], "string");
        assert_eq!(t["description"], "d");
        // Texte mit weiteren Angaben sind keine verpackten Listen
        let g = json!([{ "text": "a", "x": 1 }]);
        assert_eq!(unwrap(&g), g);
    }

    #[test]
    fn refused_only_after_failed_check() {
        let told = |bad: bool, text: &str| json!({ "tools": [{ "name": "submit_part", "description": "", "input_schema": {} }, { "name": "start_drawing", "description": "", "input_schema": {} }], "messages": [
            { "role": "user", "content": "x" },
            { "role": "assistant", "content": [{ "type": "tool_use", "id": "1", "name": "submit_part", "input": {} }] },
            { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "1", "is_error": bad, "content": [{ "type": "text", "text": text }] }] }
        ] });
        let p = |bad: bool| told(bad, "Pin 3 fehlt");
        assert!(!refused(&told(true, "Bitte zuerst start_drawing aufrufen"), "submit_part"));
        assert!(refused(&p(true), "submit_part"));
        assert!(!refused(&p(false), "submit_part"));
        assert!(!refused(&p(true), "submit_change"));
    }
}
