// Bauteil mit KI anlegen oder ändern: Fenster (Eingabe, Auswahl des Bauteils, Fortschritt, Rückfrage, Vorschau, Ergebnis) und der Bereich „KI-Zugriff“ in den Einstellungen.
// Der Ablauf selbst steckt in src-tauri/src/ai.rs. In die Bibliothek geschrieben wird erst nach „Speichern“ in der Vorschau.

// Anbieter der KI-Modelle (Kennung wie in src-tauri/src/aiapi.rs). key: hier entsteht der Schlüssel, bill: Abrechnung oder
// Limits [Knopf, Adresse], pay: Hinweis im Fenster zum Schlüssel, guide: Kurzanleitung [Text, Link, Adresse], note: Hinweis darunter
const AI_ENTER = [
  ['Hier auf „API-Schlüssel …“ klicken, beim Anbieter „Eintragen“ wählen, den Schlüssel einfügen und speichern.'],
  ['Mit „Verbindung prüfen“ testen.'],
];
const AI_PROVIDERS = {
  claude: { name: 'Claude', key: 'https://platform.claude.com/settings/keys', bill: ['Abrechnung öffnen', 'https://platform.claude.com/settings/billing'], hint: 'sk-ant-…', pay: 'Bezahlt wird über das Nutzungsguthaben des Kontos bei Claude.' },
  nvidia: {
    name: 'NVIDIA', key: 'https://build.nvidia.com/nvidia/nemotron-3.5-super-vl-120b-a12b', hint: 'nvapi-…', pay: 'Der Zugang bei NVIDIA ist kostenlos und zum Testen gedacht.',
    guide: [
      ['Bei NVIDIA anmelden oder ein kostenloses Entwicklerkonto anlegen. NVIDIA verlangt dafür eine bestätigte Telefonnummer.', 'Nemotron 3.5 Super VL bei NVIDIA öffnen', 'https://build.nvidia.com/nvidia/nemotron-3.5-super-vl-120b-a12b'],
      ['Dort auf „Generate API Key“ klicken und den Schlüssel kopieren.'],
      ...AI_ENTER,
    ],
    note: 'Der kostenlose Zugang ist oft ausgelastet. Eine Antwort kann einige Minuten dauern oder abbrechen, das Programm versucht es dann einmal neu. Seit Dezember 2026 lehnt NVIDIA viele Anfragen mit Bildern ab. Das Programm versucht es dann nur mit dem Text des Datenblatts.',
  },
  mistral: {
    name: 'Mistral', key: 'https://console.mistral.ai/api-keys', bill: ['Abrechnung öffnen', 'https://admin.mistral.ai/organization/billing'], hint: '', pay: 'Bezahlt wird über das Guthaben des Kontos bei Mistral.',
    guide: [
      ['Bei Mistral anmelden, eine Zahlungsart hinterlegen und mit „Add credits“ Guthaben kaufen. Ohne Guthaben lehnt Mistral die Anfragen ab.', 'Abrechnung bei Mistral öffnen', 'https://admin.mistral.ai/organization/billing'],
      ['Unter „API Keys“ einen neuen Schlüssel anlegen und gleich kopieren. Er wird nur einmal angezeigt.', 'API-Schlüssel bei Mistral öffnen', 'https://console.mistral.ai/api-keys'],
      ...AI_ENTER,
    ],
  },
  google: {
    name: 'Google', key: 'https://aistudio.google.com/apikey', bill: ['Limits öffnen', 'https://aistudio.google.com/rate-limit'], hint: '', pay: 'Ohne Abrechnung im Google-Projekt ist die Nutzung kostenlos, aber begrenzt.',
    guide: [
      ['Google AI Studio mit dem Google-Konto öffnen, auf „API-Schlüssel erstellen“ klicken und den Schlüssel kopieren.', 'Google AI Studio öffnen', 'https://aistudio.google.com/apikey'],
      ['Für die kostenlose Nutzung im Google-Projekt keine Abrechnung aktivieren und hier „kostenloser Zugang“ ankreuzen.'],
      ...AI_ENTER,
    ],
    note: 'Kostenlos sind nur wenige Anfragen pro Minute und Tag möglich, ein Bauteil braucht mehrere. Beim Limit pro Minute wartet das Programm. Im kostenlosen Zugang darf Google die gesendeten Daten zur Verbesserung seiner Produkte verwenden.',
  },
  openrouter: {
    name: 'OpenRouter', key: 'https://openrouter.ai/settings/keys', bill: ['Guthaben öffnen', 'https://openrouter.ai/settings/credits'], hint: 'sk-or-…', pay: 'Bezahlt wird über das Guthaben des Kontos bei OpenRouter.',
    guide: [
      ['Bei OpenRouter anmelden und Guthaben kaufen.', 'Guthaben bei OpenRouter öffnen', 'https://openrouter.ai/settings/credits'],
      ['Einen neuen Schlüssel anlegen und gleich kopieren.', 'API-Schlüssel bei OpenRouter öffnen', 'https://openrouter.ai/settings/keys'],
      ...AI_ENTER,
    ],
    note: 'OpenRouter leitet die Anfragen an einen von mehreren Anbietern weiter, zum Beispiel DeepInfra oder io.net. Deren Preise unterscheiden sich etwas, das Programm rechnet mit dem höchsten. Welche Anbieter deine Daten bekommen dürfen, legst du in den Datenschutz-Einstellungen von OpenRouter fest.',
  },
  ollama: {
    name: 'Ollama', local: true, hint: '', pay: '',
    guide: [
      ['Ollama installieren. Das Programm startet es bei Bedarf selbst, ohne Fenster.', 'Ollama herunterladen', 'https://ollama.com/download'],
      ['In der Eingabeaufforderung das Modell laden:'],
      ['Mit „Verbindung prüfen“ testen. Ollama lädt das Modell dabei in den Speicher, das kann einige Minuten dauern.'],
    ],
  },
};

// Abweichungen einzelner Modelle von ihrem Anbieter; price: Hinweis neben der Auswahl; lokale Modelle: size = Download, vram = empfohlener Grafikspeicher, mem = Bedarf im Speicher, falls er vom Download abweicht (GB)
const nvidiaGuide = (name, url, start) => [
  [start || AI_PROVIDERS.nvidia.guide[0][0], `${name} bei NVIDIA öffnen`, url],
  ['Ein Schlüssel von NVIDIA gilt für alle Modelle von NVIDIA. Ist schon einer hinterlegt, reicht „Verbindung prüfen“.'],
  ...AI_PROVIDERS.nvidia.guide.slice(1),
];
const AI_MODELS = {
  'nvidia/nemotron-3.5-super-vl-120b-a12b': {
    key: 'https://build.nvidia.com/nvidia/nemotron-3.5-super-vl-120b-a12b',
    guide: nvidiaGuide('Nemotron 3.5 Super VL', 'https://build.nvidia.com/nvidia/nemotron-3.5-super-vl-120b-a12b'),
    note: 'Nemotron liest Datenblätter nicht immer genau. Es eignet sich eher für einfache Bauteile als für ICs. Seit Dezember 2026 lehnt NVIDIA viele Anfragen mit Bildern ab. Das Programm versucht es dann nur mit dem Text des Datenblatts.',
  },
  'qwen/qwen4-35b-a3b': {
    key: 'https://build.nvidia.com/qwen/qwen4-35b-a3b', price: 'nicht kostenlos bei NVIDIA, Kosten werden nicht gezählt',
    guide: nvidiaGuide('Qwen4 35B', 'https://build.nvidia.com/qwen/qwen4-35b-a3b', 'Bei NVIDIA anmelden. Auf der Seite des Modells steht, ob es für das Konto verfügbar ist.'),
    note: 'NVIDIA bietet für Qwen4 keinen kostenlosen Zugang an, nur einen über Partner. Meldet die Prüfung „Kein Zugriff“ oder „Das Modell ist nicht verfügbar“, ist das Modell für dieses Konto nicht freigeschaltet. Seit Dezember 2026 lehnt NVIDIA viele Anfragen mit Bildern ab. Das Programm versucht es dann nur mit dem Text des Datenblatts.',
  },
  'gemma4:12b': { size: 8, vram: 12, cmd: 'ollama pull gemma4:12b', note: 'Der Download hat etwa 8 GB. Empfohlen ist eine Grafikkarte mit mindestens 12 GB Speicher. Ohne passende Grafikkarte kann ein Bauteil sehr lange dauern.' },
  'ministral-3:14b': { size: 9, vram: 16, cmd: 'ollama pull ministral-3:14b', note: 'Der Download hat etwa 9 GB. Empfohlen ist eine Grafikkarte mit mindestens 16 GB Speicher. Ohne passende Grafikkarte kann ein Bauteil sehr lange dauern.' },
  'qwen3-vl:8b': { size: 6, vram: 12, cmd: 'ollama pull qwen3-vl:8b', note: 'Der Download hat etwa 6 GB. Empfohlen ist eine Grafikkarte mit mindestens 12 GB Speicher. Ohne passende Grafikkarte kann ein Bauteil sehr lange dauern.' },
  // Ollama liest 13 GB davon (N-Gramm-Tabelle) bei Bedarf von der Festplatte
  'qwen4:35b-a3b': { size: 37, vram: 24, mem: 21, cmd: 'ollama pull qwen4:35b-a3b', note: 'Der Download hat etwa 37 GB, davon liegen beim Rechnen etwa 21 GB im Speicher. Empfohlen ist eine Grafikkarte mit mindestens 24 GB Speicher. Das Modell braucht Ollama ab Version 0.40.21. Ohne passende Grafikkarte kann ein Bauteil sehr lange dauern.' },
  'gemma4:31b': { size: 20, vram: 24, cmd: 'ollama pull gemma4:31b', note: 'Der Download hat etwa 20 GB. Empfohlen ist eine Grafikkarte mit mindestens 24 GB Speicher. Ohne passende Grafikkarte kann ein Bauteil sehr lange dauern.' },
  'muse-glimmer-1.5:30b': { size: 19, vram: 24, cmd: 'ollama pull muse-glimmer-1.5:30b', note: 'Der Download hat etwa 19 GB. Empfohlen ist eine Grafikkarte mit mindestens 24 GB Speicher. Das Modell braucht Ollama ab Version 0.40.25. Mit dieser Version melden einzelne Nutzer Fehler bei Bildern und Abstürze auf Karten mit 16 GB. Ohne passende Grafikkarte kann ein Bauteil sehr lange dauern.' },
};
// Übersicht „Kostenlos nutzen“: [Modell, Weg, Grenze, Eignung]
const AI_FREE = [
  ['gemma4:12b', 'Gemma 4 mit Ollama, lokal auf dem eigenen PC', 'keine Limits, Download 8 bis 20 GB, braucht eine gute Grafikkarte', 'Ohne Konto und Schlüssel. Datenblätter und Eingaben bleiben auf dem PC.'],
  ['ministral-3:14b', 'Ministral 3 14B mit Ollama, lokal auf dem eigenen PC', 'keine Limits, Download etwa 9 GB, Grafikkarte mit 16 GB empfohlen', 'Ohne Konto und Schlüssel. Datenblätter und Eingaben bleiben auf dem PC.'],
  ['qwen3-vl:8b', 'Qwen3-VL 8B mit Ollama, lokal auf dem eigenen PC', 'keine Limits, Download etwa 6 GB, Grafikkarte mit 12 GB empfohlen', 'Ohne Konto und Schlüssel. Datenblätter und Eingaben bleiben auf dem PC.'],
  ['qwen4:35b-a3b', 'Qwen4 35B mit Ollama, lokal auf dem eigenen PC', 'keine Limits, Download etwa 37 GB, Grafikkarte mit 24 GB empfohlen', 'Ohne Konto und Schlüssel. Datenblätter und Eingaben bleiben auf dem PC.'],
  ['muse-glimmer-1.5:30b', 'Muse Glimmer 1.5 mit Ollama, lokal auf dem eigenen PC', 'keine Limits, Download etwa 19 GB, Grafikkarte mit 24 GB empfohlen', 'Ohne Konto und Schlüssel. Datenblätter und Eingaben bleiben auf dem PC.'],
  ['gemini-helium', 'Gemini über Google AI Studio', 'wenige Anfragen pro Minute und Tag', 'Laut Google dürfen Programme für Nutzer im EWR, in der Schweiz und in Großbritannien nur den bezahlten Zugang verwenden. Ob das auch mit eigenem Schlüssel gilt, ist unklar.'],
  ['nvidia/nemotron-3.5-super-vl-120b-a12b', 'Nemotron bei NVIDIA', 'nur zum Testen gedacht, oft ausgelastet', 'Derzeit unzuverlässig: NVIDIA lehnt viele Anfragen mit Bildern ab, dann fehlen die Zeichnungen aus dem Datenblatt.'],
];
const AI_TEST_MAX = 120, AI_TEST_LOCAL = 300; // Sekunden, wie TEST_MAX und TEST_LOCAL in src-tauri/src/ai.rs
const AI_FILES = ['pdf', 'png', 'jpg', 'jpeg', 'txt', 'md', 'csv'], AI_FILES_MAX = 8; // eigene Dateien, wie in src-tauri/src/aiown.rs

// Fehlercode -> [Titel, Hinweis, Knöpfe], {P} steht für den Anbieter; Knöpfe: settings (KI-Zugriff öffnen), billing (Abrechnung öffnen), show (vorhandenes Bauteil zeigen)
const AI_ERRORS = {
  no_key: ['Kein API-Schlüssel hinterlegt', 'Für die KI braucht das Programm einen API-Schlüssel von {P}. Er wird in den Einstellungen unter „KI-Zugriff“ eingetragen.', ['settings']],
  key_read: ['Der API-Schlüssel ist nicht lesbar', 'Der gespeicherte Schlüssel lässt sich mit diesem Windows-Benutzerkonto nicht entschlüsseln. Bitte neu eintragen.', ['settings']],
  key: ['Der API-Schlüssel ist ungültig', '{P} hat den Schlüssel abgelehnt. Wurde er gelöscht oder nicht vollständig kopiert? Bitte neu eintragen.', ['settings']],
  credit: ['Das Nutzungsguthaben ist aufgebraucht', 'Das Konto bei {P} hat kein Guthaben mehr. Nach dem Aufladen geht es sofort weiter.', ['billing']],
  limit: ['Das Ausgabenlimit ist erreicht', 'Im Konto bei {P} ist ein Ausgabenlimit gesetzt und erreicht. Es lässt sich dort anheben oder läuft mit dem nächsten Zeitraum ab.', ['billing']],
  rate: ['Zu viele Anfragen', '{P} nimmt von diesem Konto gerade keine weiteren Anfragen an. Bitte in einigen Minuten erneut versuchen.', []],
  shared: ['Das Modell ist ausgelastet', 'Der Anbieter, an den {P} die Anfrage weitergibt, nimmt gerade keine weiteren an. Dein eigenes Limit ist nicht erreicht, und den Schlüssel hat {P} angenommen. Bitte später erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  policy: ['Der Datenschutz im Konto sperrt das Modell', 'Die Datenschutz-Einstellungen im Konto bei {P} lassen keinen Anbieter für dieses Modell zu. Sie lassen sich unter openrouter.ai/settings/privacy ändern.', ['settings']],
  quota: ['Das Tageslimit ist erreicht', 'Für heute nimmt {P} keine weiteren Anfragen für dieses Modell an. Bitte morgen erneut versuchen oder in den Einstellungen ein anderes Modell wählen.', ['settings', 'billing']],
  denied: ['Kein Zugriff', 'Der Schlüssel darf dieses Modell oder diese Funktion nicht verwenden. Bitte die Rechte des Schlüssels im Konto bei {P} prüfen oder ein anderes Modell wählen.', ['settings']],
  model: ['Das Modell ist nicht verfügbar', 'Das gewählte Modell steht diesem Konto nicht zur Verfügung. Bitte in den Einstellungen ein anderes wählen.', ['settings']],
  too_large: ['Die Anfrage ist zu groß', 'Datenblatt und Bibliothek passen zusammen nicht in eine Anfrage.', []],
  overloaded: ['{P} ist überlastet', 'Der Dienst ist gerade ausgelastet. Bitte in einigen Minuten erneut versuchen.', []],
  api: ['{P} meldet einen Fehler', 'Die Anfrage konnte nicht verarbeitet werden. Die Meldung steht unten.', []],
  timeout: ['Keine Antwort von {P}', 'Die Verbindung wurde wegen Zeitüberschreitung beendet. Bitte erneut versuchen.', []],
  busy: ['{P} ist gerade ausgelastet', 'Innerhalb von 2 Minuten kam keine Antwort. Ob der Schlüssel funktioniert, ist damit noch offen. Bitte später erneut versuchen oder ein anderes Modell wählen.', []],
  screening: ['Die Inhaltsprüfung von {P} blockiert die Anfrage', '{P} prüft Anfragen auf unerlaubte Inhalte. Diese Prüfung ist gestört oder hat die Anfrage fälschlich abgelehnt. Am Schlüssel und an deiner Eingabe liegt es nicht. Bitte in den Einstellungen ein Modell eines anderen Anbieters wählen.', ['settings']],
  local_missing: ['Ollama ist nicht installiert', 'Das Programm findet Ollama auf diesem PC nicht. Der Link zum Herunterladen steht in den Einstellungen unter „KI-Zugriff“.', ['settings']],
  local_off: ['Ollama lässt sich nicht starten', 'Das Programm hat Ollama im Hintergrund gestartet, aber keine Antwort bekommen. Bitte Ollama einmal selbst öffnen und erneut versuchen.', ['settings']],
  bad_call: ['Die Antwort der KI war nicht lesbar', 'Das Modell hat seine Angaben in einem fehlerhaften Format geschickt, auch beim zweiten Versuch. Bitte erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  local_model: ['Das Modell ist noch nicht geladen', 'Ollama kennt das Modell auf diesem PC nicht. Der Befehl zum Laden steht in den Einstellungen unter „KI-Zugriff“.', ['settings']],
  local_memory: ['Der Speicher reicht für das Modell nicht', 'Bitte andere Programme schließen oder ein kleineres Modell wählen.', ['settings']],
  local_slow: ['Ollama braucht zu lange', 'Innerhalb von 5 Minuten kam keine Antwort. Vielleicht wird das Modell noch in den Speicher geladen, dann bitte noch einmal prüfen. Kommt wieder nichts, ist der PC für dieses Modell zu langsam.', []],
  incomplete: ['Unvollständige Antwort von {P}', 'Die Verbindung wurde beendet, bevor die Antwort fertig war. Bitte erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  offline: ['Keine Verbindung zu {P}', 'Bitte die Internetverbindung, Firewall und Proxy prüfen.', []],
  cancelled: ['Abgebrochen', 'Die Neuanlage wurde abgebrochen.', []],
  bad_number: ['Keine gültige LCSC-Nummer', 'Eine LCSC-Nummer beginnt mit C, danach folgen nur Ziffern, zum Beispiel C25744.', []],
  duplicate: ['Das Bauteil ist schon in der Bibliothek', 'Die LCSC-Nummer oder Herstellernummer gehört schon zu diesem Bauteil:', ['show']],
  slot: ['Das vorhandene Bauteil passt nicht', 'Bei diesem Bauteil lässt sich die Quelle nicht eintragen.', []],
  not_found: ['Kein passendes Bauteil gefunden', 'Bitte genauer beschreiben, zum Beispiel mit Wert, Bauform und Hersteller, oder die MPN oder LCSC-Nummer eingeben.', []],
  declined: ['Die KI hat nichts geändert', '', []],
  draft_gone: ['Der Entwurf ist nicht mehr vorhanden', 'Bitte das Fenster schließen und neu beginnen.', []],
  web_code: ['Die C-Nummer gehört zu einem anderen Bauteil', 'LCSC führt unter dieser Nummer ein anderes Bauteil. Bitte die Nummer korrigieren oder das Feld leer lassen.', []],
  lcsc_unknown: ['LCSC kennt die Nummer nicht', 'Bitte die Nummer auf der Produktseite von LCSC prüfen.', []],
  lcsc: ['Keine Daten von LCSC', 'Die Abfrage bei LCSC ist fehlgeschlagen. Bitte erneut versuchen.', []],
  rejected: ['Die KI hat das Bauteil abgelehnt', 'Begründung:', []],
  check_failed: ['Die Angaben der KI bestehen die Prüfung nicht', 'Das Programm hat den Auftrag beendet, weil die KI die Fehler auch nach mehreren Versuchen nicht behoben hat. Bitte erneut versuchen oder ein anderes Modell wählen. Der letzte Grund steht unten.', ['settings']],
  no_result: ['Kein vollständiges Ergebnis', 'Die KI hat den Auftrag nicht zu Ende geführt. Bitte erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  refusal: ['{P} hat die Anfrage nicht bearbeitet', 'Die Anfrage wurde aus Sicherheitsgründen abgelehnt. Bitte erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  file: ['Datei nicht lesbar oder schreibbar', 'Der Zugriff auf eine Datei ist fehlgeschlagen.', []],
  no_alternative: ['Keine gleichwertige Alternative gefunden', 'Im Feld „Bauteil“ lässt sich auch selbst eine MPN, LCSC-Nummer oder Beschreibung eingeben.', []],
  no_number: ['Das Bauteil lässt sich nicht prüfen', 'Für den Vergleich braucht es eine MPN, LCSC- oder Mouser-Nummer.', []],
  open: ['Das Bauteil lässt sich nicht öffnen', '', []],
  design_io: ['Das hat nicht geklappt', '', []],
  design_place: ['Die Bauteile passen nicht auf die Platine', '', []],
  design_failed: ['Kein fehlerfreies Ergebnis', 'Das Programm prüft jeden Vorschlag der KI. Auch nach mehreren Versuchen blieben Fehler übrig. Bitte den Auftrag genauer beschreiben, in kleinere Schritte teilen oder ein anderes Modell wählen.', ['settings']],
};
// Einzelheiten, die nur der Fehlersuche dienen und nicht angezeigt werden
const AI_QUIET = ['no_key', 'key_read', 'cancelled', 'no_result', 'design_failed', 'too_large', 'bad_number'];
// Einzelheiten sind Text für den Nutzer statt einer technischen Meldung
const AI_OWN = ['duplicate', 'slot', 'rejected', 'not_found', 'no_alternative', 'declined', 'open', 'web_code', 'design_io', 'design_place'];
const AI_TEXT_MAX = 500, AI_WISH_MAX = 2000;

const AI_STEPS = [
  ['access', 'KI-Zugriff'],
  ['duplicate', 'Duplikate in der Bibliothek'],
  ['lcsc', 'Daten von LCSC'],
  ['mouser', 'Daten von Mouser'],
  ['datasheet', 'Datenblatt'],
  ['ai', 'Vorlage, Footprint und fehlende Felder'],
  ['check', 'Ergebnis geprüft'],
];

const AI_KINDS = { new: 'Neuanlage', source2: '2. Quelle', source3: '3. Quelle', identify: 'Bauteil erkennen', alternatives: 'Alternativen suchen', change: 'Änderung', sch: 'Schaltplan', sch_change: 'Schaltplan ändern', pcb: 'Layout', pcb_change: 'Layout ändern', check: 'Bauteil prüfen', test: 'Verbindung prüfen' };
// Schritte beim Prüfen eines vorhandenen Bauteils
const AI_CHECK_STEPS = [
  ['lcsc', 'Daten von LCSC und Mouser'],
  ['datasheet', 'Datenblatt'],
  ['ai', 'Merkmale mit allen Quellen vergleichen'],
];
// Diese Merkmale übernimmt „Bauteil prüfen“ nicht: Sie verweisen auf Dateien oder andere Bauteile oder haben eine eigene Abfrage
const AI_CHECK_FIXED = /^(Pinbelegung|Reference|Footprint|(Datasheet|LCSC|Mouser|Lifecycle)( .*)?)$/;

const AiPart = {
  win: null,       // offenes Fenster
  job: 0,          // Nummer des laufenden Auftrags
  view: '',        // form | pick | run | ask | error | preview | saving | done | drafts | report
  form: null,      // letzte Eingaben
  edit: null,      // vorhandenes Bauteil, dessen Symbol und Footprint geändert werden
  checking: null,  // vorhandenes Bauteil, das geprüft wird
  reports: new Map(), // Prüfergebnisse seit dem Programmstart
  testing: null,   // laufende Verbindungsprüfung: Beginn, Modell, letzte Meldung
  drafts: [],      // gespeicherte Entwürfe (nur in den Daten des Programms, nicht in KiCad)

  about(v) { return this.usd(Math.ceil(Number(v || 0) * 100) / 100); },   // grobe Angabe vorab, auf ganze Cent
  usd(v) { const n = Number(v || 0); return '$' + (n > 0 && n < 0.01 ? Math.max(n, 0.0001).toFixed(4) : n.toFixed(2)); },   // Haiku kostet oft unter einem Cent
  error(e) { return e && e.code ? e : { code: 'api', detail: String((e && e.message) || e || '') }; },
  task(id) { return ((this.status || {}).tasks || []).find(t => t.id === id) || { model: '', pause: 0.5, usual: 0 }; },
  modelName(s) { return (s.models.find(x => x.id === s.model) || {}).name || s.model; },
  // Anbieter zum Fehler oder Modell, sonst der eingestellte
  provider(name) { return Object.values(AI_PROVIDERS).find(p => p.name === name) || AI_PROVIDERS[(this.status || {}).provider] || AI_PROVIDERS.claude; },
  // Arbeitsspeicher und Grafikkarten, einmal je Programmstart gelesen
  hw: null,
  async hardware() {
    if (!this.hw) this.hw = await invoke('hardware_info').catch(() => null);
    return this.hw;
  },
  // Reicht die Hardware für ein lokales Modell? null = ja, nicht lokal oder nicht feststellbar, sonst { level: bad | slow, short, text, found }
  fit(id) {
    const m = AI_MODELS[id], w = this.hw;
    if (!m || !m.vram || !w || !(w.ram > 0)) return null;
    const vram = w.gpus.reduce((n, g) => n + g.vram, 0);
    if (vram + 0.6 >= m.vram) return null;                 // eine Karte mit 12 GB meldet etwas weniger
    const gb = v => nf0.format(Math.round(v));
    const found = (w.gpus.length ? `Dieser PC: ${w.gpus.map(g => g.name).join(' + ')} mit ${gb(vram)} GB Grafikspeicher, ${gb(w.ram)} GB Arbeitsspeicher.`
      : `Dieser PC: keine geeignete Grafikkarte, ${gb(w.ram)} GB Arbeitsspeicher.`);
    const need = `Empfohlen: Grafikkarte mit mindestens ${m.vram} GB Speicher.`;
    // Modell und Kontext müssen in Grafik- und Arbeitsspeicher zusammen passen, 4 GB bleiben für Windows und andere Programme
    if (vram + w.ram - 4 < (m.mem || m.size) + 3) return { level: 'bad', short: 'Hardware reicht nicht', found, need, text: 'Der Speicher dieses PCs reicht für das Modell wahrscheinlich nicht. Ollama kann abbrechen, oder der ganze PC wird sehr langsam.' };
    return { level: 'slow', short: 'auf diesem PC langsam', found, need, text: vram ? 'Der Grafikspeicher ist kleiner als empfohlen. Ein Teil des Modells kann im Arbeitsspeicher landen, dann dauert ein Bauteil deutlich länger.'
      : 'Ohne geeignete Grafikkarte rechnet der Prozessor. Ein Bauteil kann sehr lange dauern oder wegen Zeitüberschreitung abbrechen.' };
  },
  fitHtml(id) {
    const f = this.fit(id);
    return f ? `<div class="ai-fit ${f.level}">${icon('alert')}<div><b>${esc(f.text)}</b><div>${esc(f.found)}</div><div>${esc(f.need)}</div></div></div>` : '';
  },
  // Angaben zum eingestellten Modell
  chosen(s) { return { ...AI_PROVIDERS[s.provider], ...AI_MODELS[s.model] }; },
  // Ab der 2. Quelle: belegt, wenn eines der Felder gefüllt ist
  used(p, n) { return altSources(p).some(a => a.n === n); },

  // ------------------------------------------------------------ Fenster
  // p: vorgewähltes vorhandenes Bauteil (weitere Quelle), into: Bibliothek für die Neuanlage
  async open(p, into, text) {
    if (!await this.ready()) return;
    await this.loadDrafts();
    this.form = { text: text || '', slot: 1, part: p || null, into: into || '', files: [] };
    this.frame('Bauteil mit KI anlegen');
    this.showForm();
  },
  // nächste freie weitere Quelle (2 oder 3), 0 = beide belegt
  freeSlot(p) { return ALT_N.find(n => !this.used(p, n)) || 0; },
  // Alternative für ein vorhandenes Bauteil: sucht sofort und zeigt danach die Auswahl der gefundenen Bauteile
  async openAlternative(p) {
    if (Tools.running) { msg.info('Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'); return; }
    const key = partKey(p);
    if (!await this.ready()) return;
    const q = LibDesk.find(key) || p, slot = this.freeSlot(q);      // beim Speichern offener Änderungen neu eingelesen
    if (!slot) return;
    await this.loadDrafts();
    this.form = { text: '', slot, part: q, into: '', files: [] };
    this.frame('Alternative mit KI hinzufügen');
    this.identify();
  },
  // Symbol und Footprint eines vorhandenen Bauteils ändern: dieselbe Vorschau wie bei der Neuanlage
  async openChange(p) {
    if (!await this.ready()) return;
    this.edit = p;
    this.wish = ''; this.wishError = null;
    this.frame('Symbol und Footprint mit KI ändern');
    const w = this.win;
    this.show('load', this.runSub(), h('<div class="ai-load"><span class="spin"></span><span>Bauteil wird geladen …</span></div>'), [{ label: 'Abbrechen', fn: () => this.close() }]);
    let r, bad;
    try { r = await invoke('ai_open', { lib: App.lib, library: p.library, symbol: p.symbol, lang: this.lang() }); }
    catch (e) { bad = this.error(e); }
    if (this.win !== w) { if (!this.win) invoke('ai_discard'); return; }
    if (bad) { this.close(); msg.warn('Das Bauteil lässt sich hier nicht ändern:\n' + bad.detail); return; }
    this.result = r;
    this.showPreview(true);
  },
  // Voraussetzungen für alle Fenster; noKey: geht auch ohne API-Schlüssel
  async ready(noKey) {
    if (this.win) return false;
    if (Design.busy) { msg.info('Im PCB-Design läuft gerade ein Auftrag. Bitte warten, bis er fertig ist.'); return false; }
    if (!App.lib) { msg.warn('Es ist noch kein Bibliotheksordner eingestellt.'); return false; }
    if (!await LibDesk.confirmLeave()) return false;
    if (LibDesk.cur) LibDesk.select(LibDesk.cur, true);
    let st;
    try { st = await invoke('ai_status', { now: fmtDate(Date.now()) }); }
    catch (e) { msg.error(String(e)); return false; }
    if (!st.has_key && !noKey) { this.status = st; this.shortError('no_key', ''); return false; }
    this.status = st;
    await this.hardware();
    return !this.win;
  },
  frame(title) {
    const w = h(`<div class="backdrop"><div class="dialog ai-dlg" role="dialog"><div class="ai-head"><span class="ai-ic">${icon('ai')}</span><div><div class="d-title">${esc(title)}</div><div class="ai-sub muted small"></div></div></div><div class="ai-body"></div><div class="d-buttons"></div></div></div>`);
    this.win = w;
    this.onKey = e => {
      if (e.key !== 'Escape' || $('#modalLayer').lastElementChild !== w) return;
      e.preventDefault(); e.stopPropagation();
      if (['form', 'pick', 'load', 'error', 'done', 'drafts', 'report'].includes(this.view)) this.close();
      else if (this.view === 'preview') this.discard();
    };
    document.addEventListener('keydown', this.onKey, true);
    $('#modalLayer').appendChild(w);
  },
  close() {
    clearInterval(this.timer);
    document.removeEventListener('keydown', this.onKey, true);
    if (this.win) this.win.remove();
    this.win = null; this.view = ''; this.job = 0; this.result = null; this.edit = null; this.checking = null; this.after = null;
  },
  // Inhalt wechseln; buttons: [{label, fn, primary, danger, left, disabled}]
  show(view, sub, body, buttons, wide) {
    this.view = view;
    $('.dialog', this.win).classList.toggle('ai-wide', !!wide);
    $('.ai-sub', this.win).textContent = sub || '';
    const b = $('.ai-body', this.win);
    b.innerHTML = '';
    b.append(...[].concat(body));
    b.scrollTop = 0;
    const bar = $('.d-buttons', this.win);
    bar.innerHTML = '';
    let first = null;
    buttons.forEach(x => {
      const n = h(`<button class="btn${x.primary ? ' primary' : ''}${x.danger ? ' danger' : ''}"${x.left ? ' style="margin-right:auto"' : ''}>${esc(x.label)}</button>`);
      n.disabled = !!x.disabled;
      n.onclick = x.fn;
      bar.appendChild(n);
      if (x.primary) first = n;
    });
    // In der Vorschau ist „Speichern“ nicht vorgewählt, damit die Eingabetaste nicht aus Versehen speichert
    if (view === 'preview') { b.tabIndex = -1; b.focus(); } else if (first && !first.disabled) first.focus();
    return b;
  },
  toSettings() { this.close(); App.go('settings'); setTimeout(() => { const c = $('#aiCard'); if (c) c.scrollIntoView({ block: 'start' }); }, 150); },

  // ------------------------------------------------------------ Eingabe
  showForm() {
    const f = this.form;
    const el = h(`<div class="ai-form">
      <label class="ai-l"><span id="aiNoL">Bauteil:</span><input class="field" id="aiNo" value="${esc(f.text)}" maxlength="${AI_TEXT_MAX}" placeholder="LCSC-Nummer, MPN, Link oder Beschreibung" spellcheck="false" autocomplete="off"></label>
      <div class="ai-l ai-eg muted small"><span></span><div>Zum Beispiel C25744, TPS54302DDCR oder „100 nF 16 V X7R 0402“</div></div>
      <div class="ai-l"><span>Art:</span><div class="seg" id="aiSlot"><button data-n="1">Neuanlage</button><button data-n="2">2. Quelle</button><button data-n="3">3. Quelle</button></div></div>
      <label class="ai-l" id="aiIntoRow"><span>Bibliothek:</span><select class="field" id="aiInto"><option value="">Passend zur Kategorie</option>${LibDesk.symLibs().map(l => `<option data-no-i18n${l === f.into ? ' selected' : ''}>${esc(l)}</option>`).join('')}</select></label>
      <div class="ai-pick" id="aiPick"><label class="ai-l"><span>Vorhandenes Bauteil:</span><input class="field" id="aiFind" placeholder="Name, Wert, MPN oder LCSC-Nummer suchen" spellcheck="false" autocomplete="off"></label><div class="ai-list" id="aiList" role="listbox"></div></div>
      <div class="ai-l ai-own"><span>Eigene Dateien:</span><div><div class="ai-files" id="aiFiles"></div><button class="btn" id="aiAdd">${icon('plus')}<span>Dateien hinzufügen …</span></button><div class="muted small" id="aiOwnHint">${esc(this.ownHint())}</div></div></div>
      ${this.fitHtml(this.status.model)}<div class="info-box" id="aiInfo"></div>
      <div class="warn-text small ai-err" id="aiErr"></div></div>`);
    const no = $('#aiNo', el), find = $('#aiFind', el), list = $('#aiList', el), err = $('#aiErr', el);
    const problem = part => f.slot === 1 ? '' : this.used(part, f.slot) ? `${f.slot}. Quelle belegt` : f.slot === 3 && !this.used(part, 2) ? 'noch keine 2. Quelle' : '';
    const rows = () => {
      const q = find.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      const hay = p => [p.symbol, p.library, prop(p, 'Value'), prop(p, 'MPN'), prop(p, 'LCSC'), prop(p, 'Manufacturer'), prop(p, 'Description')].join(' ').toLowerCase();
      let ps = Parts.all.filter(p => { const t = hay(p); return q.every(x => t.includes(x)); });
      const n = ps.length;
      ps = ps.slice(0, 60);
      if (f.part && !q.length && !ps.includes(f.part)) ps.unshift(f.part);
      list.innerHTML = '';
      ps.forEach(p => {
        const bad = problem(p);
        const r = h(`<div class="ai-it${f.part === p ? ' on' : ''}${bad ? ' off' : ''}" role="option"><span class="ai-n"><b data-no-i18n>${esc(p.symbol)}</b><span class="muted small" data-no-i18n>${esc([p.library, prop(p, 'Manufacturer'), prop(p, 'MPN')].filter(Boolean).join(' · '))}</span></span>${bad ? `<span class="muted small">${esc(bad)}</span>` : ''}</div>`);
        if (!bad) { r.onclick = () => { f.part = p; label(); $$('.ai-it', list).forEach(x => x.classList.toggle('on', x === r)); err.textContent = ''; }; r.ondblclick = start; }
        list.appendChild(r);
      });
      if (!n) list.appendChild(h('<div class="muted small ai-none">Keine Bauteile gefunden</div>'));
      else if (n > 60) list.appendChild(h(`<div class="muted small ai-none">${esc(`${n - 60} weitere, bitte die Suche eingrenzen`)}</div>`));
    };
    // Für eine weitere Quelle genügt das vorhandene Bauteil, die KI schlägt dann Alternativen vor
    const label = () => {
      const alt = f.slot !== 1 && !no.value.trim();
      $('#aiNoL', el).textContent = f.slot === 1 ? 'Bauteil:' : 'Bauteil (optional):';
      no.placeholder = f.slot === 1 ? 'LCSC-Nummer, MPN, Link oder Beschreibung' : 'leer lassen: Die KI schlägt Alternativen vor';
      const b = $('.d-buttons .btn.primary', this.win);
      if (b) b.textContent = alt ? 'Alternativen suchen' : 'Bauteil suchen';
    };
    const setSlot = n => {
      f.slot = n;
      label();
      if (f.part && problem(f.part)) f.part = null;
      $$('#aiSlot button', el).forEach(b => b.classList.toggle('on', Number(b.dataset.n) === n));
      $('#aiPick', el).hidden = n === 1;
      $('#aiIntoRow', el).hidden = n !== 1;
      $('#aiInfo', el).innerHTML = paras(n === 1 ? (this.status.web ? 'Das Programm sucht das Bauteil zuerst bei LCSC. Findet es dort nichts, sucht die KI Hersteller, MPN, Gehäuse und Datenblatt im Web. Du bestätigst den Fund, bevor etwas angelegt wird.'
        : 'Das Programm sucht das Bauteil zuerst bei LCSC. Findet es dort nichts, ergänzt du MPN, Hersteller und Datenblatt selbst, weil dieses Modell nicht im Web suchen kann.')
        : 'Das vorhandene Bauteil anklicken und die Suche mit „Alternativen suchen“ oder einem Doppelklick starten. Ist das Feld „Bauteil“ leer, sucht die KI gleichwertige Alternativen und du wählst eine aus. Mit LCSC-Nummer, MPN oder Beschreibung sucht sie genau dieses Teil.', n === 1
        ? 'Preis und Lager kommen ohne LCSC von Mouser, falls Mouser das Teil führt. Sonst bleiben sie leer.'
        : '', n === 1
        ? 'Das Programm prüft auf Duplikate, holt die Daten von LCSC und Mouser und lädt das Datenblatt. Gibt es ein ähnliches Bauteil, übernimmt es dessen Symbol und füllt die Felder selbst. Die KI ergänzt nur, was fehlt. Muss sie zeichnen oder erreicht der Auftrag den eingestellten Betrag, fragt das Programm vorher.'
        : 'Die KI vergleicht Gehäuse und Pinbelegung beider Datenblätter. Passen sie, kommen nur die Felder der weiteren Quelle zum vorhandenen Symbol dazu.',
      'Gespeichert wird erst, wenn du die Vorschau bestätigst.', `Modell: ${this.modelName(this.status)} · Pause bei ${this.usd(this.task('part').pause)}`);
      err.textContent = '';
      if (n !== 1) { rows(); const on = $('.ai-it.on', list); if (on) on.scrollIntoView({ block: 'nearest' }); }
    };
    const start = () => {
      f.text = no.value.trim();
      if (!f.text && f.slot === 1) { err.textContent = 'Bitte eingeben, welches Bauteil angelegt werden soll.'; no.focus(); return; }
      if (f.slot !== 1 && !f.part) { err.textContent = 'Bitte das vorhandene Bauteil auswählen.'; find.focus(); return; }
      if (Tools.running) { err.textContent = 'Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'; return; }
      this.identify();
    };
    $('#aiAdd', el).onclick = async () => this.addFiles(await invoke('pick_files', { title: 'Dateien für die KI wählen', filter: 'PDF, Bilder und Text', exts: AI_FILES }));
    $$('#aiSlot button', el).forEach(b => b.onclick = () => setSlot(Number(b.dataset.n)));
    find.addEventListener('input', rows);
    no.addEventListener('input', () => { err.textContent = ''; label(); });
    $('#aiInto', el).onchange = e => { f.into = e.target.value; };
    [no, find].forEach(i => i.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); start(); } }));
    this.show('form', 'Symbol, Footprint und Felder nach den Angaben des Herstellers', el, [...(this.drafts.length ? [{ label: `Entwürfe (${this.drafts.length}) …`, left: true, fn: () => this.showDrafts() }] : []), { label: 'Bauteil suchen', primary: true, fn: start }, { label: 'Abbrechen', fn: () => this.close() }]);
    setSlot(f.slot);
    this.drawFiles();
    no.focus(); no.select();
  },
  // Eigene Dateien für die KI, per Auswahl oder Ziehen und Ablegen
  ownHint() {
    const p = this.provider();
    return p.local ? 'PDF, Bilder oder Text, zum Beispiel Datenblatt oder Maßzeichnung, auch per Ziehen und Ablegen. Mit Ollama bleiben die Dateien auf diesem PC. In die Bibliothek kommen sie nicht.'
      : `PDF, Bilder oder Text, zum Beispiel Datenblatt oder Maßzeichnung, auch per Ziehen und Ablegen. Die KI bekommt sie über ${p.name}. In die Bibliothek kommen sie nicht.`;
  },
  async addFiles(paths) {
    const f = this.form, full = `Es sind höchstens ${AI_FILES_MAX} eigene Dateien möglich.`;
    const add = (paths || []).filter(p => !f.files.some(x => x.path.toLowerCase() === p.toLowerCase()));
    if (!add.length) return;
    $('#aiAdd', this.win).disabled = true;
    let got = [], bad = [];
    try { got = await invoke('ai_files', { paths: add }); } catch (e) { bad.push(String(e)); }
    if (this.form !== f || this.view !== 'form') return;
    $('#aiAdd', this.win).disabled = false;
    got.forEach(x => {
      if (x.error) bad.push(`${x.name}: ${I18N.tr(x.error)}`);
      else if (f.files.length < AI_FILES_MAX) f.files.push(x);
      else if (!bad.includes(I18N.tr(full))) bad.push(I18N.tr(full));
    });
    $('#aiErr', this.win).textContent = bad.join(' ');
    this.drawFiles();
  },
  drawFiles() {
    const f = this.form, box = $('#aiFiles', this.win);
    box.innerHTML = '';
    f.files.forEach(x => {
      const n = h(`<div class="ai-file">${icon('file')}<span class="ai-fn" data-no-i18n title="${esc(x.path)}">${esc(x.name)}</span><span class="muted small">${esc([x.pages ? (x.pages === 1 ? '1 Seite' : `${x.pages} Seiten`) : '', sizeText(x.size)].filter(Boolean).join(' · '))}</span><button class="icon-btn" title="Datei entfernen">${icon('x')}</button></div>`);
      $('button', n).onclick = () => { f.files = f.files.filter(y => y !== x); this.drawFiles(); };
      box.appendChild(n);
    });
    $('#aiAdd', this.win).disabled = f.files.length >= AI_FILES_MAX;
  },

  // ------------------------------------------------------------ Ablauf
  // Einen Auftrag im Fenster ausführen. Ergebnis: { r }, { bad } oder null, wenn das Fenster inzwischen zu ist
  async work(steps, sub, before, call) {
    this.stepList = steps; this.sub = sub;
    this.steps = {}; this.logs = []; this.spent = before; this.cancelling = false;
    this.t0 = Date.now();
    this.job = 0;
    this.showRun();
    const w = this.win;
    let r, bad;
    try { r = await call(); }
    catch (e) { bad = this.error(e); }
    clearInterval(this.timer);
    return this.win === w ? { r, bad } : null;
  },
  lang() { return I18N.lang === 'en' ? 'en' : 'de'; },

  // Gemeintes Bauteil zur Eingabe finden; angelegt wird erst nach der Bestätigung
  async identify() {
    const f = this.form;
    const alt = f.slot !== 1 && !f.text;
    this.found = null; this.pick = null; this.web = null;
    const x = await this.work([['ai', alt ? 'Alternativen suchen' : 'Bauteil erkennen']], alt ? this.runSub() : f.text, 0, () => invoke('ai_identify', { req: { lib: App.lib, text: f.text, slot: f.slot, library: f.slot === 1 ? '' : f.part.library, symbol: f.slot === 1 ? '' : f.part.symbol, qty: Tools.priceQty(), now: fmtDate(Date.now()), lang: this.lang() } }));
    if (!x) return;
    if (x.bad) {
      if (alt && x.bad.code === 'not_found') x.bad.code = 'no_alternative';
      if (x.bad.code === 'cancelled') this.showForm(); else this.showError(x.bad);
      return;
    }
    this.found = x.r;
    if (x.r.web) { this.web = x.r.web; this.showWeb(); } else this.showPick();
  },

  // ------------------------------------------------------------ Bauteil bestätigen
  showPick() {
    const r = this.found, f = this.form, list = r.candidates;
    const one = list.length === 1;
    const free = list.filter(c => !c.existing);
    let sel = one && free.length ? list[0] : null;
    const el = h(`<div class="ai-cands">${r.note ? `<div class="ai-reason" data-no-i18n>${esc(r.note)}</div>` : ''}<div class="ai-cl" role="radiogroup"></div></div>`);
    const box = $('.ai-cl', el);
    const mark = () => {
      $$('.ai-cand', box).forEach((n, i) => { const on = list[i] === sel; n.classList.toggle('on', on); n.setAttribute('aria-checked', String(on)); });
      const b = $('.d-buttons .btn.primary', this.win);
      if (b) b.disabled = !sel;
    };
    const go = () => { if (sel) { this.pick = sel; this.run(); } };
    list.forEach(c => {
      const e = c.existing;
      const facts = [c.maker, c.package].filter(Boolean).join(' · ');
      const n = h(`<div class="ai-cand${e ? ' off' : ''}" role="radio" tabindex="${e ? -1 : 0}"><span class="ai-dot"></span><div class="ai-cb">
        <div class="ai-ct"><b class="selectable" data-no-i18n>${esc(c.mpn || c.lcsc)}</b><span class="muted" data-no-i18n>${esc(facts)}</span></div>
        <div class="ai-cd" data-no-i18n>${esc(c.description || c.category)}</div>
        ${c.reason ? `<div class="ai-cw muted small" data-no-i18n>${esc(c.reason)}</div>` : ''}
        <div class="ai-cm small"><a href="#" data-href="https://www.lcsc.com/product-detail/${esc(c.lcsc)}.html" title="Produktseite bei LCSC öffnen" data-no-i18n>${esc(c.lcsc)}</a>${c.stock == null ? '' : `<span class="muted">${esc(c.stock > 0 ? `${nf0.format(c.stock)} Stück bei LCSC` : 'bei LCSC nicht auf Lager')}</span>`}${c.price ? `<span class="muted" data-no-i18n>${esc(c.price)}</span>` : ''}</div>
        ${e ? `<div class="ai-ce small"><span>Schon in der Bibliothek:</span> <b data-no-i18n>${esc(e.library + ':' + e.symbol)}</b><button class="btn small">Bauteil zeigen</button></div>` : ''}
        ${c.similar ? `<div class="ai-ce small muted">${esc(`Gleiche MPN von ${c.similar.maker} schon vorhanden: ${c.similar.library}:${c.similar.symbol}`)}</div>` : ''}</div></div>`);
      if (e) $('.ai-ce button', n).onclick = () => { this.close(); this.showPart(e.library + ':' + e.symbol); };
      else {
        n.onclick = ev => { if (ev.target.closest('a')) return; sel = c; mark(); };
        n.ondblclick = ev => { if (!ev.target.closest('a')) go(); };
        n.onkeydown = ev => { if (ev.target !== n) return; if (ev.key === ' ') { ev.preventDefault(); sel = c; mark(); } else if (ev.key === 'Enter') { ev.preventDefault(); sel = c; mark(); go(); } };
      }
      box.appendChild(n);
    });
    const alt = f.slot !== 1 && !f.text;
    const ask = alt && free.length ? (one ? `Soll diese Alternative als ${f.slot}. Quelle eingetragen werden?` : `Welche Alternative soll als ${f.slot}. Quelle eingetragen werden?`)
      : !free.length ? (one ? 'Dieses Bauteil gibt es schon' : 'Diese Bauteile gibt es schon') : one ? (r.sure ? 'Ist dieses Bauteil gemeint?' : 'Die KI ist sich nicht sicher. Ist dieses Bauteil gemeint?') : 'Welches Bauteil ist gemeint?';
    this.show('pick', ask, el, [
      { label: 'Zurück zur Eingabe', left: true, fn: () => this.showForm() },
      { label: f.slot === 1 ? 'Bestätigen und anlegen' : 'Bestätigen und prüfen', primary: true, disabled: !sel, fn: go },
      { label: 'Abbrechen', fn: () => this.close() },
    ]);
    if (r.usd) $('.ai-cands', this.win).appendChild(h(`<div class="muted small ai-c">${esc(`Kosten bisher: etwa ${this.usd(r.usd)}`)}</div>`));
    mark();
  },

  // ------------------------------------------------------------ Bauteil ohne LCSC: Angaben aus dem Web
  webSource(k) {
    const u = this.web.sources[k];
    return u ? `<a href="#" data-href="${esc(u)}" title="${esc(u)}" data-no-i18n>${esc(u.replace(/^https:\/\/(www\.)?/, '').split('/')[0])}</a>` : '<span class="muted">keine Quelle</span>';
  },
  // Angaben zum Bestätigen; fehlt etwas Nötiges, zuerst zum Ergänzen
  showWeb() {
    const w = this.web, f = this.form, note = this.found.note;
    if (!w.mpn || !w.maker || !(w.sheet || w.file)) { this.showWebEdit(true); return; }
    const row = (t, k, v, src) => v ? `<tr><td>${t}</td><td class="selectable" data-no-i18n>${esc(v)}</td><td>${src || this.webSource(k)}</td></tr>` : '';
    const pages = w.pages ? (w.pages === 1 ? 'PDF, 1 Seite' : `PDF, ${w.pages} Seiten`) : 'PDF';
    const sheet = w.file ? `<td class="selectable" data-no-i18n>${esc(P.name(w.file))}</td><td><span class="muted">eigene Datei</span></td>` : `<td>${esc(pages)}</td><td><a href="#" data-href="${esc(w.sheet)}" title="${esc(w.sheet)}">PDF öffnen</a></td>`;
    const el = h(`<div class="ai-form"><div class="ai-reason">${w.searched ? 'LCSC führt dieses Bauteil nicht. Die KI hat diese Angaben im Web gefunden. Bitte vergleiche sie kurz mit den Quellen.' : 'LCSC führt dieses Bauteil nicht. Es wird mit deinen Angaben angelegt.'}</div>${note ? `<div class="ai-reason" data-no-i18n>${esc(note)}</div>` : ''}
      <table class="ai-tab ai-web"><thead><tr><th>Angabe</th><th>Gefunden</th><th>Quelle</th></tr></thead><tbody>
      ${row('Hersteller', 'maker', w.maker)}${row('MPN', 'mpn', w.mpn)}${row('Gehäuse', 'package', w.package)}${row('Beschreibung', 'description', w.description)}<tr><td>Datenblatt</td>${sheet}</tr></tbody></table>
      <label class="ai-l ai-webno"><span>C-Nummer für die Bestückung (optional):</span><input class="field" id="aiWebNo" value="${esc(w.code)}" maxlength="12" placeholder="C356849" spellcheck="false" autocomplete="off"></label>
      <div class="warn-text small ai-err" id="aiErr"></div></div>`);
    const no = $('#aiWebNo', el);
    const go = () => {
      w.code = no.value.trim().toUpperCase();
      if (w.code && !/^C\d+$/.test(w.code)) { $('#aiErr', el).textContent = 'Die C-Nummer hat die Form C12345.'; no.focus(); return; }
      this.pick = { lcsc: '', mpn: w.mpn, web: w };
      this.run();
    };
    no.addEventListener('input', () => { w.code = no.value.trim().toUpperCase(); $('#aiErr', el).textContent = ''; });
    no.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
    this.show('pick', 'Ist dieses Bauteil gemeint?', el, [
      { label: 'Zurück zur Eingabe', left: true, fn: () => this.showForm() },
      { label: 'Angaben ändern', fn: () => this.showWebEdit(false) },
      { label: f.slot === 1 ? 'Bestätigen und anlegen' : 'Bestätigen und prüfen', primary: true, fn: go },
    ]);
    if (this.found.usd) el.appendChild(h(`<div class="muted small ai-c">${esc(`Kosten bisher: etwa ${this.usd(this.found.usd)}`)}</div>`));
  },
  // missing: Es fehlt etwas; sonst Angaben ändern
  showWebEdit(missing) {
    const w = this.web, name = this.form.text, note = this.found.note;
    let file = w.file;
    const field = (id, t, v, hint) => `<label class="ai-l"><span>${t}</span><div><input class="field" id="${id}" value="${esc(v)}" maxlength="300" spellcheck="false" autocomplete="off">${hint ? `<div class="warn-text small">${hint}</div>` : ''}</div></label>`;
    const el = h(`<div class="ai-form">${missing ? `<div class="ai-reason">${esc(w.searched ? `Zu „${name}“ hat die KI im Web nicht alles gefunden. Bitte ergänze, was fehlt.` : `LCSC führt „${name}“ nicht und das gewählte Modell kann nicht im Web suchen. Bitte ergänze die Angaben.`)}</div>` : ''}${note ? `<div class="ai-reason" data-no-i18n>${esc(note)}</div>` : ''}
      ${field('aiWebMpn', 'MPN:', w.mpn, missing && !w.mpn && w.searched ? 'Nicht gefunden.' : '')}
      ${field('aiWebMaker', 'Hersteller:', w.maker, missing && !w.maker && w.searched ? 'Nicht gefunden.' : '')}
      ${missing ? '' : field('aiWebPkg', 'Gehäuse:', w.package) + field('aiWebDesc', 'Beschreibung:', w.description)}
      <div class="ai-l ai-own"><span>Datenblatt:</span><div class="ai-websheet"><div class="row"><input class="field" id="aiWebSheet" value="${esc(file ? P.name(file) : w.sheet)}" placeholder="Link zum PDF oder Datei wählen" spellcheck="false" autocomplete="off"><button class="btn" id="aiWebFile">${icon('folderOpen')}<span>PDF wählen …</span></button></div>
        <div class="warn-text small" id="aiWebHint"></div></div></div></div>`);
    const mpn = $('#aiWebMpn', el), maker = $('#aiWebMaker', el), pkg = $('#aiWebPkg', el), desc = $('#aiWebDesc', el), sheet = $('#aiWebSheet', el), hint = $('#aiWebHint', el);
    let busy = false;
    const next = () => $('.d-buttons .btn.primary', this.win);
    const sync = () => {
      const b = next();
      if (b) { b.disabled = busy || !mpn.value.trim() || !maker.value.trim() || !(file || sheet.value.trim()); b.textContent = busy ? 'Datenblatt wird geprüft …' : 'Weiter'; }
      if (busy || file || sheet.value.trim()) return;
      hint.textContent = `${w.searched && missing ? 'Nicht gefunden. ' : ''}Ohne Datenblatt kann die KI Pins und Footprint nicht zeichnen.`;
    };
    const go = async () => {
      const b = next();
      if (!b || b.disabled) return;
      const url = file ? '' : sheet.value.trim(), win = this.win;
      let pages = w.pages;
      if (file ? file !== w.file : url !== w.sheet || w.file) {
        busy = true; hint.textContent = ''; sync();
        try { pages = await invoke('ai_web_sheet', { url, file: file || '' }); }
        catch (e) { if (this.win !== win || !el.isConnected) return; busy = false; sync(); hint.textContent = I18N.tr(String(e)); return; }
        if (this.win !== win || !el.isConnected) return;
      }
      const put = (k, v) => { v = v.trim(); if (v !== w[k]) { w[k] = v; delete w.sources[k]; } };
      put('mpn', mpn.value); put('maker', maker.value);
      if (pkg) { put('package', pkg.value); put('description', desc.value); }
      put('sheet', url);
      w.file = file || ''; w.pages = pages;
      this.showWeb();
    };
    $('#aiWebFile', el).onclick = async () => {
      const x = await pickDialog('pick_file', { title: 'Datenblatt wählen', filter: 'PDF', exts: ['pdf'] });
      if (!x || !el.isConnected) return;
      file = x; sheet.value = P.name(x); hint.textContent = ''; sync();
    };
    sheet.addEventListener('input', () => { file = ''; hint.textContent = ''; sync(); });
    [mpn, maker].forEach(i => i.addEventListener('input', sync));
    $$('input', el).forEach(i => i.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); go(); } }));
    this.show('pick', missing ? 'Es fehlen noch Angaben' : 'Angaben ändern', el, [
      missing ? { label: 'Zurück zur Eingabe', left: true, fn: () => this.showForm() } : { label: 'Zurück', left: true, fn: () => this.showWeb() },
      { label: 'Weiter', primary: true, fn: go },
      { label: 'Abbrechen', fn: () => this.close() },
    ]);
    if (missing && this.found.usd) el.appendChild(h(`<div class="muted small ai-c">${esc(`Kosten bisher: etwa ${this.usd(this.found.usd)}`)}</div>`));
    sync();
    (!mpn.value ? mpn : !maker.value ? maker : sheet).focus();
  },

  async run() {
    const f = this.form, before = this.found.usd || 0;
    this.wish = ''; this.wishError = null;
    const x = await this.work(AI_STEPS, this.runSub(), before, () => invoke('ai_start', { req: {
      lib: App.lib, lcsc: this.pick.lcsc, web: this.pick.web || null, slot: f.slot, library: f.slot === 1 ? '' : f.part.library, symbol: f.slot === 1 ? '' : f.part.symbol, into: f.slot === 1 ? f.into || '' : '',
      qty: Tools.priceQty(), before, now: fmtDate(Date.now()), lang: this.lang(), files: f.files.map(x => x.path),
    } }));
    if (!x) return;
    if (x.bad) { if (x.bad.code === 'cancelled') { this.showForm(); status('Neuanlage mit KI abgebrochen, nichts gespeichert'); } else this.showError(x.bad); return; }
    this.result = x.r;
    this.showPreview();
  },
  // Entwurf nach dem Wunsch des Nutzers ändern; scheitert es, bleibt der bisherige stehen
  async change(wish) {
    this.wish = wish; this.wishError = null;
    const r = this.result;
    const x = await this.work([['ai', 'Entwurf ändern']], this.runSub(), r.usd, () => invoke('ai_change', { id: r.id, wish, now: fmtDate(Date.now()) }));
    if (!x) return;
    if (x.bad) {
      r.usd = Math.max(r.usd, this.spent);
      if (x.bad.code !== 'cancelled') this.wishError = x.bad;
    } else { this.result = x.r; this.wish = ''; }
    this.showPreview(!!this.wishError);
    if (!x.bad) status('Entwurf geändert, noch nicht gespeichert');
  },
  // Stand n anzeigen; gespeichert wird immer der angezeigte
  async select(n) {
    if (this.view !== 'preview' || n === this.result.current) return;
    const w = this.win, top = $('.ai-body', w).scrollTop;
    try { this.result = await invoke('ai_select', { id: this.result.id, version: n }); this.wishError = null; }
    catch (e) { this.wishError = this.error(e); }
    if (this.win !== w || this.view !== 'preview') return;
    this.showPreview();
    $('.ai-body', w).scrollTop = top;
    const on = $('.ai-ver.on', w);
    if (on) on.focus({ preventScroll: true });
  },
  runSub() {
    const own = this.edit || this.checking;
    if (own) return `${own.library} · ${own.symbol}`;
    const f = this.form;
    if (!this.pick && !f.text && f.slot !== 1) return `Alternativen zu ${f.part.symbol} · ${f.slot}. Quelle`;
    const n = this.pick ? this.pick.lcsc || this.pick.mpn : f.text;
    return f.slot === 1 ? `${n} · Neuanlage` : `${n} · ${f.slot}. Quelle für ${f.part.symbol}`;
  },
  showRun() {
    const el = h(`<div class="ai-run"><div class="ai-steps">${this.stepList.map(([k, t]) => `<div class="ai-step" data-s="${k}"><span class="ai-st"></span><span class="ai-t">${esc(t)}</span><span class="ai-x muted small"></span></div>`).join('')}</div>
      <div class="ai-log" id="aiLog" hidden></div>${this.stepList.some(x => x[0] === 'ai') ? this.fitHtml(this.status.model) : ''}<div class="ai-meter muted small"><span id="aiTime"></span><span id="aiCost"></span></div></div>`);
    this.show('run', this.sub, el, [{ label: 'Abbrechen', fn: e => {
      this.cancelling = true;
      e.target.disabled = true; e.target.textContent = 'Wird abgebrochen …';
      invoke('ai_cancel');
    } }]);
    if (this.cancelling) $('.d-buttons .btn', this.win).disabled = true;
    this.stepList.forEach(([k]) => this.drawStep(k));
    this.drawLog();
    const tick = () => {
      const s = Math.floor((Date.now() - this.t0) / 1000), t = $('#aiTime', el);
      t.textContent = `Dauer: ${Math.floor(s / 60)}:${pad2(s % 60)}`;
      $('#aiCost', el).textContent = this.spent ? `Kosten bisher: etwa ${this.usd(this.spent)}` : '';
    };
    clearInterval(this.timer);
    this.timer = setInterval(tick, 500);
    tick();
  },
  drawStep(k) {
    const r = this.win && $(`.ai-step[data-s="${k}"]`, this.win);
    if (!r) return;
    const s = this.steps[k] || {};
    r.className = 'ai-step' + (s.state ? ' ' + s.state : '');
    $('.ai-st', r).innerHTML = s.state === 'ok' ? icon('check') : s.state === 'warn' ? icon('alert') : s.state === 'run' ? '<span class="spin"></span>' : '';
    $('.ai-x', r).textContent = s.text || '';
  },
  drawLog() {
    const l = this.win && $('#aiLog', this.win);
    if (!l) return;
    l.hidden = !this.logs.length;
    l.innerHTML = this.logs.map(t => `<div>${esc(t)}</div>`).join('');
    l.scrollTop = l.scrollHeight;
  },
  onProgress(p) {
    if (!this.win || !p) return;
    if (p.step === 'start') { this.job = p.id; return; }
    if (p.id !== this.job) return;
    if (p.usd) this.spent = p.usd;
    if (p.state === 'log') { if (this.logs[this.logs.length - 1] !== p.text) this.logs.push(p.text); this.drawLog(); return; }
    if (p.state === 'busy') return;
    this.steps[p.step] = { state: p.state, text: p.text };
    this.drawStep(p.step);
  },

  // ------------------------------------------------------------ Rückfrage: Bibliothek
  onAsk(a) {
    if (!this.win || !a || a.id !== this.job || this.cancelling) return;
    clearInterval(this.timer);
    const sug = (a.suggestions || []).filter(x => a.libraries.includes(x));
    const others = a.libraries.filter(x => !sug.includes(x));
    const opt = (v, t, on) => `<label class="ai-opt"><input type="radio" name="aiLib" value="${esc(v)}"${on ? ' checked' : ''}><span>${t}</span></label>`;
    const el = h(`<div class="ai-ask"><div class="ai-reason" data-no-i18n>${esc(a.reason)}</div>
      ${sug.map((x, i) => opt('=' + x, `<span data-no-i18n>${esc(x)}</span>`, !i)).join('')}
      ${opt('other', 'Andere Bibliothek:', !sug.length && !a.new_library)}<select class="field ai-ind" id="aiOther">${others.map(x => `<option data-no-i18n>${esc(x)}</option>`).join('')}</select>
      ${opt('new', 'Neue Bibliothek anlegen:', !sug.length && !!a.new_library)}<input class="field ai-ind" id="aiNew" value="${esc(a.new_library || '')}" spellcheck="false" autocomplete="off">
      <div class="warn-text small ai-err" id="aiErr"></div></div>`);
    const mark = v => { $$('input[name="aiLib"]', el).forEach(i => { if (i.value === v) i.checked = true; }); };
    $('#aiOther', el).onchange = () => mark('other');
    $('#aiNew', el).oninput = () => mark('new');
    this.show('ask', 'Keine vorhandene Bibliothek passt. In welche soll das Bauteil?', el, [
      { label: 'Weiter', primary: true, fn: () => {
        const v = ($('input[name="aiLib"]:checked', el) || {}).value || '';
        const n = v === 'new' ? $('#aiNew', el).value.trim() : v === 'other' ? $('#aiOther', el).value : v.slice(1);
        if (!n) { $('#aiErr', el).textContent = 'Bitte einen Namen eingeben.'; return; }
        if (v === 'new' && /[\s":/\\]/.test(n)) { $('#aiErr', el).textContent = 'Bitte keine Leerzeichen und keine " : / \\ verwenden.'; return; }
        invoke('ai_answer', { id: a.id, text: n });
        this.showRun();
      } },
      { label: 'Abbrechen', fn: () => { this.cancelling = true; invoke('ai_cancel'); this.showRun(); } },
    ]);
  },

  // ------------------------------------------------------------ Rückfrage: Zeichnen, Kosten, Footprint von EasyEDA/LCSC
  onConfirm(a) {
    if (!this.win || !a || a.id !== this.job || this.cancelling) return;
    clearInterval(this.timer);
    const cost = a.usd ? `Geschätzte Kosten für dieses Bauteil: etwa ${this.usd(a.usd)}` : '';
    const spent = a.spent > 0 ? `Kosten bisher: etwa ${this.usd(a.spent)}` : '';
    const answer = v => { invoke('ai_answer', { id: a.id, text: v }); this.showRun(); };
    const stop = { label: 'Abbrechen', fn: () => { this.cancelling = true; invoke('ai_cancel'); this.showRun(); } };
    const page = (title, texts, buttons, extra) => {
      const el = h(`<div class="ai-error"><div class="d-icon warning">${icon('alert')}</div><div class="ai-et"><div class="d-title">${esc(title)}</div>${paras(...texts.filter(Boolean))}${extra || ''}${[cost, spent].filter(Boolean).map(t => `<div class="muted small ai-c">${esc(t)}</div>`).join('')}</div></div>`);
      this.show('ask', this.sub, el, buttons);
    };
    if (a.kind === 'easyeda') {
      page('Footprint von EasyEDA/LCSC übernehmen?', [
        'Weder die Bibliothek noch KiCad haben einen passenden Footprint. Das Programm kann nachsehen, ob es bei EasyEDA/LCSC einen zu dieser LCSC-Nummer gibt.',
        'Quelle und Links stehen danach im Footprint. EasyEDA erlaubt die Nutzung ausdrücklich nur in EasyEDA selbst, zur Nutzung in KiCad gibt es keine Aussage. Ohne EasyEDA zeichnet die KI den Footprint, davor kommt noch ein Hinweis mit den Kosten.',
      ], [{ label: 'Bei EasyEDA/LCSC suchen', primary: true, fn: () => answer('yes') }, { label: 'Ohne EasyEDA weiter', fn: () => answer('no') }, stop],
      '<div class="d-p"><a href="#" data-href="https://easyeda.com">easyeda.com</a> · <a href="#" data-href="https://lceda.cn/">lceda.cn</a></div>');
    } else if (a.kind === 'draw') {
      const what = a.symbol && a.footprint ? 'Symbol und Footprint gibt es noch nicht' : a.symbol ? 'Das Symbol gibt es noch nicht' : 'Den Footprint gibt es noch nicht';
      page(what, [
        a.symbol ? 'In der Bibliothek ist kein passendes Symbol. Die KI liest die Pins aus dem Datenblatt, das Programm zeichnet daraus das Symbol.' : '',
        a.footprint ? 'Weder in der Bibliothek noch in KiCad oder online wurde ein passender Footprint übernommen. Die KI zeichnet ihn nach dem Datenblatt.' : '',
        'Vor dem Speichern siehst du wie immer die Vorschau.',
      ], [{ label: 'Von der KI erstellen lassen', primary: true, fn: () => answer('yes:' + $('#aiDraw', this.win).value) }, stop],
      `<label class="ai-l ai-dm"><span>KI-Modell:</span><select class="field" id="aiDraw">${a.models.map(m => `<option value="${esc(m.id)}"${m.id === a.model ? ' selected' : ''}>${esc(m.name)}</option>`).join('')}</select></label>
      <div class="muted small ai-c">Die Auswahl gilt nur für dieses Bauteil, die Einstellung bleibt unverändert.</div><div class="muted small ai-c" id="aiDrawUsd"></div><div class="muted small ai-c" id="aiDrawTo"></div><div id="aiDrawFit"></div>`);
      const sel = $('#aiDraw', this.win);
      const upd = () => { $('#aiDrawUsd', this.win).textContent = `Geschätzte Kosten für dieses Bauteil: etwa ${this.usd(a.models.find(m => m.id === sel.value).usd)}`;
        // Mit Ollama blieb bisher alles auf diesem PC
        const to = AI_PROVIDERS[(this.status.models.find(m => m.id === sel.value) || {}).provider];
        $('#aiDrawTo', this.win).textContent = this.provider().local && to && !to.local ? `Mit diesem Modell gehen Datenblatt, Eingabe und eigene Dateien an ${to.name}.` : '';
        $('#aiDrawFit', this.win).innerHTML = this.fitHtml(sel.value);
      };
      sel.onchange = upd;
      upd();
    } else {
      const q = this.costQuestion(a);
      page(q.title, [q.text], [{ label: 'Weitermachen', primary: true, fn: () => answer('yes') }, { ...stop, label: 'Hier aufhören' }]);
    }
  },

  // Auftrag erreicht den Betrag „Pause bei“: a.usd ist die Schätzung vorab, sonst sind die Kosten schon entstanden
  costQuestion(a) {
    const what = { part: 'Das Bauteil', sch: 'Der Schaltplan', pcb: 'Das Layout', change: 'Die Änderung' }[a.task] || 'Der Auftrag';
    return a.usd ? { title: `${what} kostet voraussichtlich mehr als ${this.usd(a.pause)}`, text: 'Soll das Programm trotzdem weitermachen? Ohne deine Zustimmung entstehen keine weiteren Kosten.' }
      : { title: `${what} hat ${this.usd(a.pause)} erreicht`, text: `Das Programm hat angehalten. Machst du weiter, fragt es nach weiteren ${this.usd(a.pause)} wieder.` };
  },
  askCost(a) {
    const q = this.costQuestion(a);
    return dialog({ kind: 'question', title: q.title, html: paras(q.text, a.usd ? `Geschätzte Kosten: etwa ${this.usd(a.usd)}` : '', a.spent > 0 ? `Kosten bisher: etwa ${this.usd(a.spent)}` : ''), noEsc: true, buttons: [{ label: 'Weitermachen', value: true, primary: true }, { label: 'Hier aufhören', value: false }] });
  },

  // ------------------------------------------------------------ Fehler
  errorBody(e) {
    const [title, text] = (AI_ERRORS[e.code] || AI_ERRORS.api).slice(0, 2).map(t => t.replace(/\{P\}/g, this.provider(e.provider).name));
    return { title, html: (text ? paras(text) : '') + (e.detail && !AI_QUIET.includes(e.code) ? `<div class="${AI_OWN.includes(e.code) ? 'ai-why' : 'ai-raw mono small'} selectable"${e.code === 'slot' || /^design/.test(e.code) ? '' : ' data-no-i18n'}>${esc(e.detail)}</div>` : '') };
  },
  acts(code, detail, provider) {
    const bill = this.provider(provider).bill;
    const k = String(detail || '').replace(/ \([^()]*\)$/, '');
    return ((AI_ERRORS[code] || [])[2] || []).filter(a => a !== 'billing' || bill).map(a => a === 'settings' ? { label: 'KI-Zugriff öffnen', fn: () => this.toSettings() }
      : a === 'billing' ? { label: bill[0], fn: () => openPath(bill[1]) }
        : { label: 'Bauteil zeigen', fn: () => { this.close(); this.showPart(k); } });
  },
  // Fehler vor dem Start, als kleiner Dialog
  async shortError(code, detail, provider) {
    const b = this.errorBody({ code, detail, provider });
    const go = await dialog({ kind: 'warning', title: b.title, html: b.html, buttons: [{ label: 'KI-Zugriff öffnen', value: true, primary: true }, { label: 'Abbrechen', value: false }] });
    if (go) this.toSettings();
  },
  showError(e) {
    const b = this.errorBody(e);
    const el = h(`<div class="ai-error"><div class="d-icon ${AI_OWN.includes(e.code) ? 'warning' : 'error'}">${icon('alert')}</div><div class="ai-et"><div class="d-title">${esc(b.title)}</div>${b.html}<div class="d-p muted">In der Bibliothek wurde nichts geändert.</div>${this.spent ? `<div class="muted small ai-c">${esc(`Kosten bisher: etwa ${this.usd(this.spent)}`)}</div>` : ''}</div></div>`);
    const acts = this.acts(e.code, e.detail, e.provider).map(a => Object.assign(a, { left: true }));
    this.show('error', this.sub, el, [...acts.slice(0, 1), this.checking ? { label: 'Erneut prüfen', primary: true, fn: () => this.check() } : e.code === 'web_code' && this.web ? { label: 'Zurück zu den Angaben', primary: true, fn: () => this.showWeb() } : { label: 'Zurück zur Eingabe', primary: true, fn: () => this.showForm() }, { label: 'Schließen', fn: () => this.close() }]);
  },

  // ------------------------------------------------------------ Vorschau
  // toWish: zum Änderungswunsch rollen (nach einer Meldung dazu)
  showPreview(toWish) {
    const r = this.result, d = r.draft;
    const neu = d.slot === 1;            // Symbol und Footprint lassen sich ändern
    const pins = d.pins || [];
    const line = (ic, cls, t, raw) => `<div class="ai-chk ${cls}">${icon(ic)}<span${raw ? ' data-no-i18n' : ''}>${esc(t)}</span></div>`;
    const el = h(`<div class="ai-prev">
      <div class="ai-name"><b data-no-i18n>${esc(d.symbol)}</b><span class="muted" data-no-i18n>${esc(d.library)}</span>${d.new_library ? '<span class="pill info">neue Bibliothek</span>' : ''}${neu ? '' : `<span class="pill info">${d.slot}. Quelle</span>`}${this.linksHtml(r)}</div>
      ${(d.uncertain || []).length ? `<div class="ai-unsure"><div class="ai-h">Unsichere Werte, bitte prüfen</div>${d.uncertain.map(t => line('alert', 'warn', t, true)).join('')}</div>` : ''}
      <div class="ed-pv ai-pv"><div class="ed-pv-c"><div class="ed-pv-l">Symbol</div><div class="pd-img" id="aiSym"><span class="muted small">Symbol wird gezeichnet …</span></div></div>
        <div class="ed-pv-c"><div class="ed-pv-l">Footprint<span class="muted" data-no-i18n>${esc(d.footprint)}</span></div><div class="pd-img" id="aiFp"><span class="muted small">Footprint wird gezeichnet …</span></div></div></div>
      ${neu ? this.wishHtml(r) : ''}
      <div class="ai-cols"><div><div class="ai-h">${neu ? 'Felder' : 'Neue Felder am vorhandenen Bauteil'}</div>
        <table class="ai-tab"><tbody>${d.fields.map(x => `<tr><td data-no-i18n>${esc(x.name)}</td><td class="selectable" data-no-i18n>${valueHtml(x.value)}</td></tr>`).join('')}</tbody></table></div>
        <div><div class="ai-h">Prüfergebnis</div>${d.checks.map(c => line(c.state === 'ok' ? 'check' : 'alert', c.state, c.text)).join('')}
          ${(d.origin || []).length ? `<div class="ai-h">Herkunft</div><table class="ai-tab"><tbody>${d.origin.map(x => `<tr><td>${esc(x.name)}</td><td>${valueHtml(x.value)}</td></tr>`).join('')}</tbody></table>` : ''}
          ${pins.length ? `<details class="ai-pins"><summary>${esc(`Pinbelegung (${pins.length} Pins)`)}</summary><table class="ai-tab"><thead><tr><th>Pin</th><th>Symbol</th><th>Datenblatt</th></tr></thead><tbody>${pins.map(p => `<tr><td data-no-i18n>${esc(p.number)}</td><td data-no-i18n>${esc(p.symbol)}</td><td data-no-i18n>${esc(p.datasheet)}</td></tr>`).join('')}</tbody></table></details>` : ''}
          ${d.report ? `<div class="ai-h">Bericht der KI</div><div class="ai-rep selectable" data-no-i18n>${esc(d.report)}</div>` : ''}</div></div></div>`);
    // vorhandenes Bauteil ohne Änderung: nichts zu speichern und nichts zu verwerfen
    const same = d.existing && !d.changes.length, idle = d.existing && r.versions.length < 2;
    this.show('preview', idle && !r.usd ? this.runSub() : `${this.runSub()} · ${this.costText(r)}`, el, [...(d.existing ? [] : [{ label: 'Als Entwurf speichern', left: true, fn: () => this.storeDraft() }]), { label: 'Speichern', primary: true, disabled: same, fn: () => this.save() }, { label: idle || r.saved ? 'Schließen' : 'Verwerfen', fn: () => this.discard() }], true);
    const ds = $('#aiSheet', el);
    ds.onclick = () => openPath(r.sheet);
    if (neu) this.bindWish(el, toWish);
    const put = (id, svg, none) => {
      const b = $('#' + id, el);
      if (!svg) { b.innerHTML = `<span class="muted small">${esc(none || 'Keine Vorschau')}</span>`; return; }
      b.innerHTML = `<img src="${svg}" alt="" draggable="false">`;
      makeZoomable(b, $('img', b));
    };
    if (neu) {
      put('aiSym', svgUrl(d.symbol_svg)); put('aiFp', svgUrl(d.footprint_svg));
    } else {
      Parts.svg('sym', d.library + ':' + d.symbol, () => invoke('render_symbol', { lib: App.lib, library: d.library, symbol: d.symbol })).then(u => put('aiSym', u)).catch(e => put('aiSym', '', 'Keine Vorschau: ' + e));
      Parts.svg('fp', d.footprint, () => invoke('render_footprint', { lib: App.lib, fp: d.footprint })).then(u => put('aiFp', u)).catch(e => put('aiFp', '', 'Keine Vorschau: ' + e));
    }
  },
  // Produktseiten und Datenblatt zum Vergleichen
  linksHtml(r) {
    const d = r.draft, field = k => ((d.fields || []).find(x => x.name === k + (d.slot > 1 ? ' ' + d.slot : '')) || {}).value || '';
    const mouser = field('Mouser').trim();
    const link = (url, t, title) => `<a href="#" data-href="${esc(url)}" title="${esc(title)}"><span data-no-i18n>${esc(t)}</span>${icon('external')}</a>`;
    return `<span class="ai-links small">${r.lcsc ? link(`https://www.lcsc.com/product-detail/${r.lcsc}.html`, 'LCSC ' + r.lcsc, 'Produktseite bei LCSC öffnen') : ''}${mouser && mouser !== 'N/A' ? link('https://www.mouser.de/ProductDetail/' + encodeURIComponent(mouser), 'Mouser ' + mouser, 'Produktseite bei Mouser öffnen') : ''}<button class="btn small" id="aiSheet"${r.sheet ? '' : ' disabled title="Kein Datenblatt vorhanden"'}>${icon('datasheet')}<span>Datenblatt öffnen</span></button></span>`;
  },
  wishHtml(r) {
    const e = this.wishError, b = e && this.errorBody(e);
    // Alle Stände zur Auswahl; der markierte ist oben zu sehen und wird gespeichert
    const row = (v, i) => {
      const on = i === r.current, base = i && v.from !== i - 1 ? (v.from ? `aufbauend auf Änderung ${v.from}` : 'aufbauend auf dem Ausgangsstand') : '';
      return `<div class="ai-ver${on ? ' on' : ''}" role="radio" aria-checked="${on}" tabindex="${on ? 0 : -1}" data-n="${i}"><span class="ai-dot"></span><div class="ai-vb">${i ? `<div class="ai-vh"><span>${esc(`Änderung ${i}`)}</span>${base ? `<span class="muted small">${esc(base)}</span>` : ''}</div><b data-no-i18n>${esc(v.wish)}</b>${v.summary ? `<span class="muted" data-no-i18n>${esc(v.summary)}</span>` : ''}` : '<b>Ausgangsstand</b>'}</div></div>`;
    };
    return `<div class="ai-wish"><label class="ai-h" for="aiWish">Symbol oder Footprint ändern</label>
      <div class="ai-wrow"><textarea class="field" id="aiWish" rows="2" maxlength="${AI_WISH_MAX}" placeholder="Was soll die KI ändern? Zum Beispiel: Symbol 2,54 mm höher">${esc(this.wish || '')}</textarea>
        <div class="ai-wb"><button class="btn" id="aiWishGo">${icon('ai')}<span>Änderung bestätigen</span></button></div></div>
      ${b ? `<div class="ai-werr"><b>${esc(b.title)}</b>${b.html}<div class="muted small">Der Entwurf ist unverändert.</div></div>` : ''}
      ${r.versions.length > 1 ? `<div class="ai-vers"><div class="muted small">Der markierte Stand ist oben zu sehen und wird gespeichert.</div><div class="ai-vl" role="radiogroup">${r.versions.map(row).join('')}</div></div>` : ''}</div>`;
  },
  bindWish(el, toWish) {
    const t = $('#aiWish', el), go = $('#aiWishGo', el), rows = $$('.ai-ver', el);
    // hervorgehoben nur, wenn der Knopf etwas bewirkt
    const sync = () => { this.wish = t.value; go.disabled = !t.value.trim(); go.classList.toggle('primary', !go.disabled); };
    const start = () => { if (t.value.trim() && this.view === 'preview') this.change(t.value.trim()); };
    t.addEventListener('input', sync);
    t.addEventListener('keydown', e => { if (e.key === 'Enter' && e.ctrlKey) { e.preventDefault(); start(); } });
    go.onclick = start;
    rows.forEach((n, i) => {
      n.onclick = () => { if (!String(getSelection())) this.select(i); };
      n.onkeydown = e => {
        const to = e.key === ' ' || e.key === 'Enter' ? i : e.key === 'ArrowDown' ? i + 1 : e.key === 'ArrowUp' ? i - 1 : -1;
        if (!rows[to]) return;
        e.preventDefault();
        this.select(to);
      };
    });
    sync();
    if (toWish) { $('.ai-wish', el).scrollIntoView({ block: 'nearest' }); t.focus({ preventScroll: true }); }
  },
  costText(r) { return `Dauer: ${Math.floor(r.seconds / 60)}:${pad2(r.seconds % 60)} · Kosten: etwa ${this.usd(r.usd)}`; },
  async discard() {
    if (this.result.draft.existing && this.result.versions.length < 2 && !(this.wish || '').trim()) { invoke('ai_discard'); this.close(); return; }
    const r = this.result;
    // aus den Entwürfen geöffnet und nichts geändert: er bleibt dort, wie er ist
    if (r.saved && r.versions.length === this.savedVersions && !(this.wish || '').trim()) { invoke('ai_discard'); this.close(); return; }
    if (r.draft.existing) {
      if (!await msg.ask('Den Entwurf verwerfen? Die Kosten der KI sind trotzdem entstanden. In der Bibliothek ändert sich nichts.', { title: 'Entwurf verwerfen', yes: 'Verwerfen', no: 'Zurück zur Vorschau', defaultNo: true, danger: true })) return;
    } else {
      const v = await dialog({
        kind: 'question', title: r.saved ? 'Änderungen verwerfen?' : 'Entwurf verwerfen?', defaultValue: null,
        text: r.saved ? 'Der gespeicherte Entwurf bleibt erhalten, die Änderungen seitdem gehen verloren.' : 'Die Kosten der KI sind schon entstanden. Als Entwurf gespeichert, lässt sich das Bauteil später weiterbearbeiten und anlegen. In KiCad erscheint ein Entwurf nicht.',
        buttons: [{ label: 'Als Entwurf speichern', value: 'store', primary: true }, { label: 'Verwerfen', value: 'drop', danger: true }, { label: 'Zurück zur Vorschau', value: null }],
      });
      if (v === 'store') { await this.storeDraft(); return; }
      if (v !== 'drop') return;
    }
    invoke('ai_discard');
    this.close();
    status('Entwurf verworfen, nichts gespeichert');
  },
  // ------------------------------------------------------------ Entwürfe
  async loadDrafts() {
    this.drafts = await invoke('ai_drafts').catch(() => []);
    const n = this.drafts.length;
    $$('[data-ai-drafts]').forEach(b => { b.hidden = !n; $('span:last-child', b).textContent = `Entwürfe (${n})`; });
  },
  async storeDraft() {
    const r = this.result, d = r.draft;
    if (this.view !== 'preview') return;
    try { await invoke('ai_store_draft', { id: r.id, now: fmtDate(Date.now()) }); }
    catch (e) { msg.error('Der Entwurf konnte nicht gespeichert werden:\n' + e); return; }
    this.close();
    await this.loadDrafts();
    const t = `Entwurf ${d.symbol} gespeichert`;
    status(t); toast(t);
  },
  async openDrafts() {
    if (!await this.ready(true)) return;
    await this.loadDrafts();
    this.form = { text: '', slot: 1, part: null, into: '', files: [] };
    this.frame('Bauteil mit KI anlegen');
    this.showDrafts();
  },
  showDrafts() {
    const el = h(`<div class="ai-cands"><div class="ai-cl">${this.drafts.map((x, i) => `<div class="ai-cand ai-draft" data-i="${i}"><div class="ai-cb">
        <div class="ai-ct"><b class="selectable" data-no-i18n>${esc(x.symbol)}</b><span class="muted" data-no-i18n>${esc(x.library)}</span>${x.slot > 1 ? `<span class="pill info">${x.slot}. Quelle</span>` : ''}</div>
        <div class="ai-cd" data-no-i18n>${esc([x.maker, x.mpn, x.lcsc].filter(Boolean).join(' · '))}</div>
        <div class="ai-cm small"><span class="muted">${esc(`Gespeichert am ${x.at}`)}</span><span class="muted">${esc(`Kosten bisher: etwa ${this.usd(x.usd)}`)}</span></div></div>
        <button class="btn small" data-a="open">Öffnen</button><button class="icon-btn danger" data-a="del" title="Entwurf löschen">${icon('trash')}</button></div>`).join('') || '<div class="muted">Keine Entwürfe gespeichert.</div>'}</div>
      <div class="info-box">Entwürfe liegen nur in den Daten dieses Programms. In der Bibliothek und in KiCad erscheint ein Bauteil erst nach „Speichern“ in der Vorschau.</div></div>`);
    $$('[data-a]', el).forEach(b => b.onclick = () => { const x = this.drafts[+b.closest('.ai-draft').dataset.i]; if (b.dataset.a === 'open') this.openDraft(x); else this.deleteDraft(x); });
    $$('.ai-draft', el).forEach(n => { n.ondblclick = e => { if (!e.target.closest('button')) this.openDraft(this.drafts[+n.dataset.i]); }; });
    this.show('drafts', 'Gespeicherte Entwürfe', el, [
      ...(this.status.has_key ? [{ label: 'Neues Bauteil', left: true, fn: () => this.showForm() }] : []),
      { label: 'Schließen', primary: true, fn: () => this.close() },
    ]);
  },
  async openDraft(x) {
    const w = this.win;
    if (this.view !== 'drafts') return;
    this.view = 'opening';
    let r, bad;
    try { r = await invoke('ai_open_draft', { id: x.id, lib: App.lib }); }
    catch (e) { bad = this.error(e); }
    if (this.win !== w) return;
    if (bad) { this.view = 'drafts'; msg.warn('Der Entwurf lässt sich nicht öffnen:\n' + bad.detail); return; }
    const d = r.draft;
    const num = r.lcsc || x.mpn;
    this.form = { text: num, slot: d.slot, part: d.slot === 1 ? null : { library: d.library, symbol: d.symbol }, into: '', files: [] };
    this.pick = { lcsc: r.lcsc, mpn: num };
    this.wish = ''; this.wishError = null;
    this.result = r;
    this.savedVersions = r.versions.length;
    this.showPreview();
  },
  async deleteDraft(x) {
    if (!await msg.ask(`Den Entwurf „${x.symbol}“ endgültig löschen?`, { title: 'Entwurf löschen', yes: 'Löschen', defaultNo: true, danger: true })) return;
    try { await invoke('ai_delete_draft', { id: x.id }); }
    catch (e) { msg.warn('Der Entwurf konnte nicht gelöscht werden:\n' + e); }
    await this.loadDrafts();
    if (this.view === 'drafts') this.showDrafts();
  },

  // ------------------------------------------------------------ vorhandenes Bauteil prüfen
  async openCheck(p) {
    if (!await this.ready()) return;
    this.checking = p;
    this.frame('Bauteil mit KI prüfen');
    const old = this.reports.get(partKey(p));
    if (old) this.showReport(old); else this.check();
  },
  async check() {
    const p = this.checking;
    const x = await this.work(AI_CHECK_STEPS, this.runSub(), 0, () => invoke('ai_check', { req: { lib: App.lib, library: p.library, symbol: p.symbol, now: fmtDate(Date.now()), lang: this.lang() } }));
    if (!x) return;
    if (x.bad) {
      if (x.bad.code === 'cancelled') { this.close(); status('Prüfung abgebrochen'); } else this.showError(x.bad);
      return;
    }
    x.r.at = fmtDate(Date.now());
    this.reports.set(partKey(p), x.r);
    this.showReport(x.r);
  },
  showReport(r) {
    const of = v => r.rows.filter(x => x.verdict === v);
    const diff = of('diff'), open = of('unknown'), ok = of('ok');
    const name = n => n === 'Pinbelegung' ? esc(n) : `<span data-no-i18n>${esc(n)}</span>`;
    const src = s => /^https:\/\/\S+$/.test(s) ? `<a href="#" data-href="${esc(s)}">${esc(s.replace(/^https:\/\/(www\.)?/, '').split('/')[0])}</a>` : esc(s);
    const free = x => !x.taken && !AI_CHECK_FIXED.test(x.name);
    const why = x => `${src(x.source)}${x.note ? `<div class="muted small">${esc(x.note)}</div>` : ''}`;
    const el = h(`<div class="ai-report">
      <div class="ai-rsum"><span class="pill ${diff.length ? 'warn' : 'ok'}">${esc(diff.length === 1 ? '1 Abweichung' : `${diff.length} Abweichungen`)}</span><span class="pill info">${esc(`${open.length} nicht prüfbar`)}</span><span class="pill ok">${esc(`${ok.length} stimmen überein`)}</span>
        ${r.sheet ? `<button class="btn small" id="aiSheet">${icon('datasheet')}<span>Datenblatt öffnen</span></button>` : ''}</div>
      ${r.summary ? `<div class="ai-rep selectable" data-no-i18n>${esc(r.summary)}</div>` : ''}
      ${r.blind ? `<div class="ai-chk warn">${icon('alert')}<span>Die KI kannte nur den Text des Datenblatts, die Zeichnungen fehlten. Bitte Gehäuse und Maße mit dem Datenblatt vergleichen.</span></div>` : ''}
      ${diff.length ? `<div class="ai-h">Abweichungen</div><table class="ai-tab ai-rtab"><thead><tr><th></th><th>Merkmal</th><th>Gespeichert</th><th>Gefunden</th><th>Quelle</th></tr></thead><tbody>${diff.map((x, i) => `<tr><td>${free(x) ? `<input type="checkbox" data-i="${i}" title="Gefundenen Wert übernehmen">` : x.taken ? icon('check') : ''}</td><td>${name(x.name)}</td><td class="selectable" data-no-i18n>${valueHtml(x.stored)}</td><td class="selectable" data-no-i18n><b>${valueHtml(x.found)}</b></td><td class="selectable" data-no-i18n>${why(x)}</td></tr>`).join('')}</tbody></table>` : ''}
      ${open.length ? `<div class="ai-h">Nicht prüfbar</div><table class="ai-tab"><tbody>${open.map(x => `<tr><td>${name(x.name)}</td><td class="selectable" data-no-i18n>${valueHtml(x.stored)}</td><td data-no-i18n>${why(x)}</td></tr>`).join('')}</tbody></table>` : ''}
      ${ok.length ? `<details class="ai-pins"><summary>${esc(`Übereinstimmungen (${ok.length})`)}</summary><table class="ai-tab"><tbody>${ok.map(x => `<tr><td>${name(x.name)}</td><td class="selectable" data-no-i18n>${valueHtml(x.stored)}</td><td data-no-i18n>${why(x)}</td></tr>`).join('')}</tbody></table></details>` : ''}
      <div class="muted small">Preis und Lagerbestand prüft „Preise & Lager prüfen“. Die KI kann sich irren, bitte Abweichungen vor dem Übernehmen mit dem Datenblatt vergleichen.</div></div>`);
    const picked = () => $$('input[data-i]:checked', el).map(i => diff[+i.dataset.i]);
    const can = diff.some(free);
    this.show('report', `${this.runSub()} · ${r.at} · ${this.costText(r)}`, el, [
      { label: 'Erneut prüfen', left: true, fn: () => this.check() },
      ...(can ? [{ label: 'Ausgewählte Werte übernehmen', disabled: true, fn: () => this.takeFound(r, picked()) }] : []),
      { label: 'Bauteil zeigen', fn: () => { const k = partKey(this.checking); this.close(); this.showPart(k); } },
      { label: 'Schließen', primary: true, fn: () => this.close() },
    ], true);
    const ds = $('#aiSheet', el);
    if (ds) ds.onclick = () => openPath(r.sheet);
    const take = $$('.d-buttons .btn', this.win)[1];
    if (can) el.addEventListener('change', () => { take.disabled = !picked().length; });
  },
  async takeFound(r, rows) {
    if (this.view !== 'report' || !rows.length) return;
    if (Tools.running) { msg.warn('Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'); return; }
    try { await invoke('set_symbol_props', { lib: App.lib, items: [[r.library, r.symbol]], props: rows.map(x => [x.name, x.found]) }); }
    catch (e) { msg.error('Die Werte konnten nicht gespeichert werden:\n' + e); return; }
    rows.forEach(x => { x.taken = true; });
    await LibDesk.afterChange(`${r.symbol} gespeichert`, r.library + ':' + r.symbol);
    if (this.view === 'report') this.showReport(r);
  },

  async save() {
    const r = this.result, d = r.draft;
    if (d.slot === 1 && (this.wish || '').trim() && !await msg.ask('Der eingegebene Änderungswunsch ist noch nicht umgesetzt. Den Entwurf trotzdem so speichern, wie er jetzt ist?', { title: 'Änderung noch offen', yes: 'So speichern', no: 'Zurück zur Vorschau', defaultNo: true })) return;
    if (Tools.running) { msg.warn('Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'); return; }
    this.view = 'saving';
    const btns = $$('.d-buttons .btn', this.win);
    btns.push(...$$('.ai-wb .btn, .ai-wish textarea', this.win));
    const off = btns.map(b => b.disabled);
    btns.forEach(b => { b.disabled = true; });
    let s;
    try { s = await invoke('ai_commit', { id: r.id }); }
    catch (e) {
      this.view = 'preview';
      btns.forEach((b, i) => { b.disabled = off[i]; });
      msg.error('Das Bauteil konnte nicht gespeichert werden:\n' + e);
      return;
    }
    if (d.new_library && !LibDesk.symLibs().includes(s.library)) LibDesk.extraLibs = [...(LibDesk.extraLibs || []), s.library];
    this.remember(s, d);
    if (r.saved) this.loadDrafts();
    if (d.existing) Parts.svgCache = {};
    else Object.keys(Parts.svgCache || {}).filter(k => k.includes(s.library + ':' + s.symbol)).forEach(k => delete Parts.svgCache[k]);
    await LibDesk.afterChange(d.existing ? `${s.symbol} geändert` : d.slot === 1 ? `${s.symbol} angelegt` : `${d.slot}. Quelle für ${s.symbol} eingetragen`, s.library + ':' + s.symbol);
    this.showDone(s);
    KiCadLibs.check(true).catch(() => {});
  },
  // Eintrag für „Zurück“ und „Vor“ (Footprint, 3D-Modell und Datenblatt bleiben beim Zurücknehmen liegen)
  remember(s, d) {
    if (s.change) {
      const c = s.change, turn = x => x && { ...x, from: x.to, to: x.from };
      const back = { ...turn(c), footprint: turn(c.footprint) };
      ActionHistory.push({
        label: `${s.symbol} geändert`, data: true,
        undo: () => invoke('swap_part', { lib: App.lib, swap: back }),
        redo: () => invoke('swap_part', { lib: App.lib, swap: c }),
      });
      return;
    }
    if (d.slot === 1) {
      ActionHistory.push({
        label: `${s.symbol} angelegt`, data: true,
        undo: async () => {
          await invoke('delete_symbols', { lib: App.lib, items: [[s.library, s.symbol]] });
          await LibTrash.load();
          LibTrash.items.unshift({ t: nowIso(), library: s.library, symbol: s.symbol, block: s.block });
          await LibTrash.save();
        },
        redo: async () => {
          await invoke('restore_symbol', { lib: App.lib, library: s.library, block: s.block });
          await LibTrash.load();
          LibTrash.items = LibTrash.items.filter(t => !(t.library === s.library && t.symbol === s.symbol && t.block === s.block));
          await LibTrash.save();
        },
      });
      return;
    }
    const call = { items: [[s.library, s.symbol]] };
    ActionHistory.push({
      label: `${d.slot}. Quelle für ${s.symbol} eingetragen`, data: true,
      undo: () => invoke('set_symbol_props', { lib: App.lib, ...call, props: [], remove: d.fields.map(x => x.name) }),
      redo: () => invoke('set_symbol_props', { lib: App.lib, ...call, props: d.fields.map(x => [x.name, x.value]), remove: [] }),
    });
  },
  showDone(s) {
    const r = this.result, d = r.draft;
    const back = this.after;
    if (back) { this.after = null; back(s); }
    const row = (l, v, raw) => v ? `<tr><td>${esc(l)}</td><td class="selectable"${raw ? ' data-no-i18n' : ''}>${v}</td></tr>` : '';
    const hints = [
      d.new_library ? 'Die Bibliothek ist neu. Sie wird von selbst in KiCad eingebunden. Ist KiCad geöffnet, geschieht das, sobald es geschlossen ist.' : '',
      s.kicad_running ? (d.existing ? 'KiCad ist geöffnet. Die Änderung erscheint dort nach dem Neuladen der Bibliotheken oder einem Neustart von KiCad.' : 'KiCad ist geöffnet. Das Bauteil erscheint dort nach dem Neuladen der Bibliotheken oder einem Neustart von KiCad.') : '',
      d.existing ? 'Projekte, die das Bauteil schon verwenden, behalten ihren Stand. In KiCad lassen sie sich mit „Symbole aus Bibliothek aktualisieren“ und „Footprints aus Bibliothek aktualisieren“ angleichen.' : '',
    ].filter(Boolean);
    const el = h(`<div class="ai-error"><div class="d-icon success">${icon('check')}</div><div class="ai-et"><div class="d-title">${esc(d.existing ? `${s.symbol} geändert` : d.slot === 1 ? `${s.symbol} angelegt` : `${d.slot}. Quelle für ${s.symbol} eingetragen`)}</div>
      <table class="ai-tab"><tbody>${row('Bibliothek', esc(s.library), true)}${row('Footprint', esc(d.footprint), true)}${row('Neue Dateien', s.files.map(esc).join('<br>'), true)}${row('Sicherung', esc(s.backup), true)}${row('Aufwand', esc(this.costText(r)))}</tbody></table>
      ${(d.uncertain || []).length ? `<div class="ai-h">Unsichere Werte, bitte prüfen</div>${d.uncertain.map(t => `<div class="ai-chk warn">${icon('alert')}<span data-no-i18n>${esc(t)}</span></div>`).join('')}` : ''}
      ${hints.map(t => `<div class="info-box">${esc(t)}</div>`).join('')}</div></div>`);
    this.show('done', this.runSub(), el, [
      ...(d.existing ? [] : [{ label: 'Weiteres Bauteil', left: true, fn: () => { this.form = { text: '', slot: 1, part: null, into: this.form.into, files: [] }; this.showForm(); } }]),
      ...(back ? [{ label: 'Zurück zum Vorschlag', primary: true, fn: () => this.close() }] : [{ label: 'Bauteil zeigen', primary: true, fn: () => { this.close(); this.showPart(s.library + ':' + s.symbol); } },
      { label: 'Schließen', fn: () => this.close() }]),
    ]);
  },
  showPart(key) {
    const p = Parts.all.find(x => partKey(x) === key);
    if (!p) return;
    LibDesk.libFilter = '';
    LibDesk.select(p, true);
    App.go('libparts');
    setTimeout(() => LibDesk.select(p, true), 100);
  },

  // ------------------------------------------------------------ Einstellungen: KI-Zugriff
  async settings({ sec, srow, wide, say, group, btn }) {
    const card = sec('KI-Zugriff', 'Modell und Grenze für jede Aufgabe', []);
    card.id = 'aiCard';
    const box = $('.set-body', card);
    const draw = async () => {
      let s;
      try { s = await invoke('ai_status', { now: fmtDate(Date.now()) }); }
      catch (e) { box.innerHTML = `<div class="warn-text">${esc(String(e))}</div>`; return; }
      this.status = s;
      await this.hardware();
      const p = this.chosen(s), claude = s.provider === 'claude';
      const err = s.usage.last_error && s.usage.last_error.code ? s.usage.last_error : null;
      const [cls, text] = !s.has_key ? ['warn', 'Kein API-Schlüssel hinterlegt']
        : err ? ['warn', this.errorBody(err).title] : s.usage.last_ok ? ['ok', 'Verbunden'] : ['info', 'Noch nicht geprüft'];
      const when = err ? s.usage.last_error_at : s.usage.last_ok;
      const run = this.testing;
      const test = run ? btn('x', 'Abbrechen', () => { test.disabled = true; invoke('ai_test_cancel'); })
        : btn('refresh', 'Verbindung prüfen', () => this.test(this.modelName(s), p.name, p.local ? AI_TEST_LOCAL : AI_TEST_MAX));
      test.disabled = !run && !s.has_key;
      const m = s.models.find(x => x.id === s.model);
      const gratis = ['nvidia', 'ollama'].includes(s.provider) || s.provider === 'google' && s.google_free;
      const free = h(`<label class="check"><input type="checkbox"${s.google_free ? ' checked' : ''}><span>kostenloser Zugang, im Google-Projekt ist keine Abrechnung aktiv</span></label>`);
      $('input', free).onchange = async e => { await Settings.set('AiGoogleFree', e.target.checked ? '1' : '0'); draw(); };
      const table = h('<table class="ai-tasks"><thead><tr><th>Wofür</th><th>Modell</th><th>Kostet meist</th><th>Pause bei</th></tr></thead><tbody></tbody></table>');
      [['part', 'chip', 'Bauteil anlegen', 'Symbol, Footprint und Felder', 'AiModel', 'AiPausePart'], ['sch', 'schematic', 'Schaltplan zeichnen', 'PCB-Design, Zeichnen und Prüfen', 'AiModelSch', 'AiPauseSch'],
        ['pcb', 'board', 'Layout zeichnen', 'PCB-Design, Platzierung', 'AiModelPcb', 'AiPausePcb'], ['change', 'pencil', 'Änderung per Text', 'bei Bauteil, Schaltplan und Layout', 'AiModelChange', 'AiPauseChange']].forEach(([id, ic, name, sub, key, pkey]) => {
        const t = s.tasks.find(x => x.id === id), tm = s.models.find(x => x.id === t.model), tp = { ...AI_PROVIDERS[tm.provider], ...AI_MODELS[tm.id] };
        const zero = ['nvidia', 'ollama'].includes(tm.provider) || tm.provider === 'google' && s.google_free;
        const row = document.createElement('tr');
        row.innerHTML = `<td><div class="ai-tk">${icon(ic)}<div><b>${esc(name)}</b><div class="muted small">${esc(sub)}</div></div></div></td>
          <td><select class="field" data-no-i18n aria-label="${esc(name)}">${s.models.map(x => `<option value="${esc(x.id)}"${x.id === tm.id ? ' selected' : ''}>${esc(x.name)}</option>`).join('')}</select>${t.has_key || tm.provider === s.models.find(x => x.id === s.tasks[0].model).provider && id !== 'part' ? '' : '<div class="warn-text small">Kein API-Schlüssel hinterlegt</div>'}</td>
          <td title="${esc(zero || tp.price ? '' : `$${tm.input} / $${tm.output} je Million Token Eingabe / Ausgabe`)}">${esc(tp.local ? 'kostenlos' : tp.price || zero ? 'nicht gezählt' : `etwa ${this.about(t.usual)}`)}</td>
          <td><span class="ai-pause"><input class="field" value="${esc(t.pause.toFixed(2))}" inputmode="decimal" spellcheck="false" autocomplete="off" aria-label="Pause bei"${zero || tp.price ? ' disabled' : ''}><span>$</span></span></td>`;
        const sel = $('select', row), lim = $('input', row);
        sel.disabled = !!run;
        sel.onchange = async () => { await Settings.set(key, sel.value); status(`${I18N.tr(name)}: ${sel.selectedOptions[0].textContent}`); draw(); };
        lim.addEventListener('keydown', e => { if (e.key === 'Enter') lim.blur(); });
        lim.addEventListener('change', async () => {
          const v = Number(lim.value.trim().replace(',', '.').replace(/^\$\s*/, ''));
          if (!lim.value.trim() || !(v >= 0.05 && v <= 100)) { lim.value = t.pause.toFixed(2); msg.warn('Bitte einen Betrag zwischen 0.05 und 100 US-Dollar eintragen.'); return; }
          await Settings.set(pkey, String(v));
          status(`${I18N.tr(name)}: ${I18N.tr('Pause bei')} ${this.usd(v)}`);
          draw();
        });
        $('tbody', table).appendChild(row);
      });
      const cnt = (n, one, many) => n === 1 ? `1 ${one}` : `${nf0.format(n)} ${many}`;
      const cost = u => [cnt(u.parts, 'Auftrag', 'Aufträge'), `${nf0.format(u.input + u.output)} Token`, u.searches ? cnt(u.searches, 'Websuche', 'Websuchen') : ''].filter(Boolean).join(' · ');
      const amount = v => h(`<b>${esc('etwa ' + this.usd(v))}</b>`);
      box.innerHTML = '';
      box.append(
        group(
          srow('Status:', run ? [h('<span class="pill info">wird geprüft …</span>'), h('<span class="muted small" id="aiTestInfo"></span>')]
            : [h(`<span class="pill ${cls}">${esc(text)}</span>`), ...(when && s.has_key ? [say(`Stand: ${when}`)] : []), ...(when && s.has_key && !err && s.usage.last_secs ? [say(s.usage.last_secs === 1 ? 'Antwort nach 1 Sekunde' : `Antwort nach ${s.usage.last_secs} Sekunden`)] : [])], test),
          p.local ? srow('API-Schlüssel:', say('nicht nötig'), btn('key', 'API-Schlüssel …', () => this.showKeys(draw))) : srow('API-Schlüssel:', say(s.has_key ? 'hinterlegt, verschlüsselt auf diesem PC' : 'nicht hinterlegt'), btn('key', 'API-Schlüssel …', () => this.showKeys(draw))),
        ),
        table,
        group(
          ...(this.fit(s.model) ? [wide(srow('Hardware:', h(this.fitHtml(s.model))))] : []),
          ...(s.provider === 'google' ? [wide(srow('Abrechnung:', free))] : []),
          wide(srow('Kostenlos:', h(`<a href="#" id="aiFree">${esc('Kostenlose Modelle vergleichen …')}</a>`))),
          ...(p.guide ? [wide(srow('So geht’s:', this.guide(p)))] : []),
        ),
        group(
          srow('Dieser Monat:', [amount(s.usage.this_month.usd), say(cost(s.usage.this_month))], p.bill && btn('external', p.bill[0], () => openPath(p.bill[1]))),
          srow(s.usage.since ? 'Insgesamt:' : 'Verbrauch:', [amount(s.usage.total.usd), say(s.usage.since ? `${cost(s.usage.total)} · seit ${s.usage.since}` : 'noch keine Anfragen')], btn('history', 'Kostenhistorie …', () => this.showHistory(s.usage.history || []))),
        ),
      );
      $('#aiFree', box).onclick = e => { e.preventDefault(); this.showFree(s.model); };
      if (run) this.testInfo();
      if (err && !run) {
        const b = this.errorBody(err);
        box.appendChild(group(wide(srow('Letzter Fehler:', h(`<div class="ai-last">${b.html}</div>`)))));
      }
      box.appendChild(h(`<div class="hint-text"><div class="d-p"><b>Was bedeutet „Pause bei“?</b> <span>Erreicht ein Auftrag diesen Betrag, hält das Programm an und fragt, ob es weitermachen soll. Ohne deine Zustimmung entstehen keine weiteren Kosten. Bis dahin fragt es nicht nach.</span></div>${paras('Voreingestellt ist überall Claude Haiku 5.5. Größere Modelle sind bei umfangreichen Schaltplänen zuverlässiger, kosten aber mehr.', gratis ? '' : `Die Beträge sind aus den Token dieses Programms geschätzt. Das Guthaben selbst zeigt nur die Abrechnung bei ${p.name}, ein API-Schlüssel kann es nicht abfragen.`,
        `Braucht das Programm die KI, gehen deine Eingabe, Seiten des Datenblatts, eigene Dateien, die Daten von LCSC und Mouser und ähnliche Bauteile der Bibliothek an ${p.name}, beim Ändern das Bauteil selbst. PCB-Design sendet deinen Auftrag, Bauteile und Netze des Schaltplans und gelesene Stellen aus Datenblättern an den Anbieter des dort gewählten Modells.`,
        p.local ? 'Ollama läuft auf diesem PC, diese Daten verlassen ihn nicht.' : '',
        p.local ? 'Antwortet Ollama nicht, startet das Programm es unsichtbar im Hintergrund. Danach läuft es weiter, damit auch andere Programme es nutzen können.' : '',
        p.local ? 'Das Modell belegt nur während eines Auftrags oder einer Prüfung Speicher. Danach, bei Abbruch und während einer Rückfrage an dich wird es entladen.' : '',
        !claude ? `${m.name} übernimmt damit alle Aufgaben, auch ICs und das Zeichnen. Bitte Pinbelegung und Footprint in der Vorschau besonders genau mit dem Datenblatt vergleichen.`
          : /opus-5-6/.test(s.model) ? 'Für dieses Modell bewahrt Anthropic Anfragen 30 Tage auf.' : /haiku/.test(s.model) ? 'Claude Haiku übernimmt damit auch ICs und das Zeichnen. Bitte dort Pinbelegung und Footprint in der Vorschau besonders genau mit dem Datenblatt vergleichen.' : '',
        claude ? '' : s.provider !== 'google' ? 'Eine Websuche gibt es mit diesem Modell nicht.' : s.google_free ? 'Eine Websuche gibt es im kostenlosen Zugang nicht.'
          : 'Die Websuche braucht eine aktive Abrechnung im Google-Projekt. 5.000 Suchen im Monat sind frei, danach kosten 1.000 Suchen $14. Diese Kosten zählt das Programm nicht mit.')}</div>`));
    };
    this.redraw = draw;
    await draw();
  },
  // Verbindung prüfen; läuft weiter, wenn die Seite gewechselt wird
  async test(model, name, max) {
    if (this.testing) return;
    const run = this.testing = { start: Date.now(), model, max, text: '' };
    const timer = setInterval(() => this.testInfo(), 500);
    this.redraw();
    let error = null, secs = 0;
    try { secs = await invoke('ai_test', { now: fmtDate(run.start) }); }
    catch (e) { error = this.error(e); }
    clearInterval(timer);
    this.testing = null;
    this.redraw();
    if (!error) toast(secs === 1 ? `Die Verbindung zu ${name} funktioniert, Antwort nach 1 Sekunde` : `Die Verbindung zu ${name} funktioniert, Antwort nach ${secs} Sekunden`);
    else if (error.code === 'cancelled') status('Prüfung der Verbindung abgebrochen');
    else { const b = this.errorBody(error); dialog({ kind: 'error', title: b.title, html: b.html }); }
  },
  testInfo() {
    const el = $('#aiTestInfo'), run = this.testing;
    if (!el || !run) return;
    const t = n => `${Math.floor(n / 60)}:${String(n % 60).padStart(2, '0')}`;
    const secs = Math.min(run.max, Math.floor((Date.now() - run.start) / 1000));
    const text = run.text || `Warte auf Antwort von ${run.model}`, time = `${t(secs)} von höchstens ${t(run.max)} Minuten`;
    if (!el.firstChild) el.innerHTML = '<span></span><br><span></span>';
    const [a, , b] = el.children;
    if (a.dataset.t !== text) { a.dataset.t = text; a.textContent = text; }
    b.textContent = time;
  },
  // Übersicht der kostenlosen Wege
  async showFree(model) {
    await this.hardware();
    const warn = id => { const f = this.fit(id); return f ? `<br><span class="pill ${f.level === 'bad' ? 'warn' : 'slow'}" title="${esc(f.found + ' ' + f.need)}">${esc(f.short)}</span>` : ''; };
    const el = h(`<div class="ai-hist"><table class="ai-tab ai-free"><thead><tr><th>Weg</th><th>Grenze</th><th>Hinweis</th><th></th></tr></thead>
      <tbody>${AI_FREE.map(([id, name, limit, fit]) => `<tr><td><b>${esc(name)}</b>${warn(id)}</td><td>${esc(limit)}</td><td>${esc(fit)}</td><td>${id === model ? '<span class="pill info">ausgewählt</span>' : `<button class="btn" data-id="${esc(id)}"><span>Auswählen</span></button>`}</td></tr>`).join('')}</tbody></table>
      <div class="hint-text">${paras('Jeder Nutzer trägt seinen eigenen Schlüssel ein. Nach dem Auswählen zeigt der Bereich „KI-Zugriff“ die Schritte dazu.', 'Kostenlose Modelle lesen Datenblätter weniger zuverlässig als die großen bezahlten. Bitte Pinbelegung und Footprint vor dem Speichern immer mit dem Datenblatt vergleichen.')}</div></div>`);
    $$('button[data-id]', el).forEach(b => {
      b.onclick = async () => {
        await Settings.set('AiModel', b.dataset.id);
        if (b.dataset.id.startsWith('gemini')) await Settings.set('AiGoogleFree', '1');
        const w = b.closest('.backdrop'), x = w && $('.d-buttons .btn', w);
        if (x) x.click();
        this.redraw();
      };
    });
    dialog({ title: 'Kostenlos nutzen', text: 'Diese Modelle legen Bauteile ohne Kosten an.', extra: el, wide: true, cls: 'ai-histdlg', buttons: [{ label: 'Schließen', value: true, primary: true }] });
  },
  // Kurzanleitung zum gewählten Modell
  guide(p) {
    return h(`<div class="ai-guide"><ol>${p.guide.map(([t, l, u]) => `<li><span>${esc(t)}</span>${l ? ` <a href="#" data-href="${esc(u)}">${esc(l)}</a>` : ''}${p.cmd && /:$/.test(t) ? `<br><code class="mono selectable" data-no-i18n>${esc(p.cmd)}</code>` : ''}</li>`).join('')}</ol>${p.note ? `<div class="muted small">${esc(p.note)}</div>` : ''}</div>`);
  },
  // Übersicht aller Schlüssel; sie zeigt nur die letzten vier Zeichen
  async showKeys(done) {
    const el = h('<div class="ai-hist"></div>');
    const draw = async () => {
      let list;
      try { list = await invoke('ai_keys'); }
      catch (e) { el.innerHTML = `<div class="hint-text">${esc('Die Schlüssel lassen sich nicht lesen:')} ${esc(e)}</div>`; return; }
      const models = id => id === 'mouser' ? 'Preise und Lagerbestand' : (this.status.models || []).filter(m => m.provider === id).map(m => m.name.replace('(Ollama, ', '(')).join(', ');
      const state = { ok: ['ok', 'hinterlegt'], none: ['', 'nicht hinterlegt'], unreadable: ['warn', 'nicht lesbar'], local: ['', 'nicht nötig'] };
      el.innerHTML = `<table class="ai-tab ai-free ai-keys"><thead><tr><th>Anbieter</th><th>Verwendet für</th><th>Status</th><th>Schlüssel</th><th></th></tr></thead>
        <tbody>${list.map(k => `<tr><td><b>${esc(k.id === 'mouser' ? 'Mouser' : AI_PROVIDERS[k.id].name)}</b>${k.id === this.status.provider ? ' <span class="pill info">ausgewählt</span>' : ''}</td><td>${esc(models(k.id))}</td>
          <td><span class="pill ${state[k.state][0]}">${esc(state[k.state][1])}</span></td><td class="nw mono">${k.state === 'ok' ? '••••' + esc(k.end) : ''}</td>
          <td>${k.state === 'local' ? '' : `<button class="btn" data-id="${esc(k.id)}" data-has="${k.state === 'none' ? '' : 1}"><span>${k.state === 'none' ? 'Eintragen' : 'Ändern'}</span></button>`}</td></tr>`).join('')}</tbody></table>
        <div class="hint-text">${paras('Zur Sicherheit zeigt die Liste nur die letzten vier Zeichen. „Ändern“ ersetzt oder entfernt einen Schlüssel. Alle Schlüssel sind verschlüsselt auf diesem PC gespeichert.')}</div>`;
      $$('button[data-id]', el).forEach(b => {
        b.onclick = async () => {
          if (b.dataset.id === 'mouser') await Tools.editMouserKey();
          else await this.editKey(b.dataset.id, !!b.dataset.has, done);
          await draw();
        };
      });
    };
    el.innerHTML = `<div class="hint-text">${esc('Schlüssel werden gelesen …')}</div>`;
    draw();
    await dialog({ title: 'API-Schlüssel', text: 'Die Liste zeigt, für welche Anbieter ein Schlüssel hinterlegt ist.', extra: el, wide: true, cls: 'ai-histdlg', buttons: [{ label: 'Schließen', value: true, primary: true }] });
  },

  async editKey(id, has, done) {
    const p = { ...AI_PROVIDERS[id], ...(this.status.provider === id ? AI_MODELS[this.status.model] : {}) };
    const v = await formDialog({
      title: `API-Schlüssel von ${p.name}`, text: `Mit dem Schlüssel legt die KI Bauteile an und ändert sie. ${p.pay}`, kind: 'info', ok: 'Speichern',
      fields: [
        { id: 'key', label: has ? 'Neuer API-Schlüssel:' : 'API-Schlüssel:', type: 'password', value: '', placeholder: p.hint },
        { id: 'show', type: 'check', label: 'Schlüssel anzeigen', value: false, onInit: form => { const c = $('[data-id="show"]', form), k = $('[data-id="key"]', form); c.onchange = () => { k.type = c.checked ? 'text' : 'password'; }; } },
        { id: 'note', type: 'note', html: `${paras('Der Schlüssel wird nur auf diesem PC gespeichert, verschlüsselt für dein Windows-Benutzerkonto. Er kommt nie in die Bibliothek oder das Git-Repository.')}<a href="#" data-href="${p.key}">${esc(`API-Schlüssel bei ${p.name} erstellen`)}</a>` },
      ],
      extraButtons: has ? [{ label: 'Schlüssel entfernen', value: 'remove', danger: true }] : [],
      validate: x => !x.key.trim() ? 'Bitte den Schlüssel eintragen.' : /\s/.test(x.key.trim()) ? 'Der Schlüssel darf keine Leerzeichen enthalten.' : null,
    });
    if (!v) return;
    const rm = v.__button === 'remove';
    try { await invoke('ai_set_key', { provider: id, key: rm ? '' : v.key.trim() }); }
    catch (e) { msg.error('Der Schlüssel konnte nicht gespeichert werden:\n' + e); return; }
    status(rm ? 'API-Schlüssel entfernt' : 'API-Schlüssel gespeichert');
    done();
  },
  // Kosten der letzten Anfragen, neueste zuerst
  showHistory(list) {
    const names = Object.fromEntries((this.status.models || []).map(m => [m.name, AI_PROVIDERS[m.provider].name]));
    const state = x => x.state === 'ok' ? 'fertig' : this.errorBody({ code: x.state, provider: names[(x.models || [])[0]] }).title;
    const sum = list.reduce((a, x) => a + (x.sum.usd || 0), 0);
    const el = list.length ? h(`<div class="ai-hist"><table class="ai-tab"><thead><tr><th>Zeit</th><th>Vorgang</th><th>Bauteil</th><th>Modell</th><th class="num">Token</th><th class="num">Kosten</th><th>Ergebnis</th></tr></thead>
      <tbody>${list.map(x => `<tr><td class="nw">${esc(x.at)}</td><td class="nw">${esc(AI_KINDS[x.kind] || x.kind)}</td><td class="selectable" data-no-i18n>${esc(x.part || '–')}</td><td class="nw" data-no-i18n>${esc((x.models || []).map(m => m.replace(/^Claude /, '')).join(', ') || '–')}</td><td class="num">${nf0.format(x.sum.input + x.sum.output)}</td><td class="num">${esc(this.usd(x.sum.usd))}</td><td${x.state === 'ok' ? '' : ' class="warn-text"'}>${esc(state(x))}</td></tr>`).join('')}</tbody>
      <tfoot><tr><td colspan="5">Summe der Abfragen:</td><td class="num">${esc(this.usd(sum))}</td><td></td></tr></tfoot></table></div>`)
      : h('<div class="empty">Noch keine Abfragen aufgezeichnet.</div>');
    dialog({ title: 'Kostenhistorie', text: 'Die letzten Abfragen an die KI, höchstens 500, neueste zuerst. Die Beträge sind aus den Token geschätzt.', extra: el, wide: true, cls: 'ai-histdlg', buttons: [{ label: 'Schließen', value: true, primary: true }] });
  },
};
function svgUrl(svg) { return svg ? 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg) : ''; }

listen('ai-test', e => { const run = AiPart.testing; if (run) { run.model = e.payload.model; run.text = e.payload.text; AiPart.testInfo(); } });
listen('ai-progress', e => (Design.busy ? Design : AiPart).onProgress(e.payload));
listen('ai-ask', e => AiPart.onAsk(e.payload));
listen('ai-confirm', e => (Design.busy ? Design : AiPart).onConfirm(e.payload));
