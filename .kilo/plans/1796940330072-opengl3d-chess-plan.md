# Plan: OpenGL 3D-Schachprogramm in Rust (lokal, vs. Computer, Netzwerk)

## Ziel

Ein lokal lauffähiges 3D-Schachspiel in Rust mit OpenGL-Darstellung und Maussteuerung,
vollständigen Standard-Schachregeln und vier Spielmodi:

1. **Lokal** (Hotseat, zwei Spieler am selben Rechner)
2. **Gegen Computer** (eingebaute Minimax-KI, Seitenwahl + Schwierigkeit)
3. **Netzwerk: Spiel eröffnen** (Host;UDP-Autodiscovery-Ankündigung;Host bestimmt seine Farbe)
4. **Netzwerk: beitreten** (Client;findet Hosts automatisch, verbindet sich per TCP)

Automatisierte Tests verifizieren Logik, Grafik und Netzwerk-Kommunikation.

Workspace (neu, leer): `D:\Documents\Programmierung\rust\test1`

## Festgelegte Entscheidungen

| Thema | Entscheidung |
|---|---|
| Grafik-Stack | `winit` (Fenster) + `glutin` (Kontext) + `glow`/`gl` (OpenGL 3.3 Core), `glm` für Mathematik |
| Figuren | GLTF-Modelle (`.glb`), geladen mit Crate `gltf`; CC0/CC-BY-Set (Poly Pizza), Fallback siehe unten |
| Schachregeln | Crate `chess` (komplette Regeln: Rochade, en passant, Umwandlung, Schach/Matt/Patt) |
| Computergegner | Eingebaute Minimax-KI mit Alpha-Beta (kein externes Binary), Tiefe einstellbar |
| Netzwerk | UDP-Broadcast-Autodiscovery (LAN) + TCP für Spielverarbeitung; Host ist authoritative (validiert Züge, broadcastet State) |
| Farbwahl Netzwerk | Host wählt beim Eröffnen seine Farbe (Weiß/Schwarz); Gast erhält automatisch die andere |
| Interaktion | Durchgängig Maus: Menü-/Lobby-Klicks, Figurenklicks, Orbit-Kamera (Drag) + Zoom (Rad); Tastatur nur optional (ESC = Menü) |
| Modus-Auswahl | In-Fenster-Hauptmenü (mausgesteuert); CLI-Flags als Override für Automation/Tests |
| Automatischer Bild-Nachweis | `--screenshot <pfad.png> [--scenario <name>]` rendert definierte Szenen als PNG |
| Test-Framework | `cargo test` (Unit-, KI-, Netzwerk-, Render-Integrationstests) + visuelle PNG-Prüfung durch den Agenten |

## Asset-Beschaffung (GLTF)

- **Primär:** kostenloses CC0-/CC-BY-Schachset von **Poly Pizza** (`poly.pizza`, direkte
  `.glb`-Downloads). Kandidaten: Figurensatz „Jarlan Perez“ (Brett + alle Figuren,
  konsistente Reihe) oder „Poly by Google“-Figuren. Lizenz/Quelle/Attribution in
  `assets/models/README.md` dokumentieren (bei CC-BY Pflicht; CC0 vorzugswürdig).
- **Fallback A:** anderes CC0-Set (Kenney, Quaternius, Sketchfab mit Direct Download).
- **Fallback B (nur wenn kein Netz / keine nutzbaren Modelle):** prozedurale Geometrie per
  Script zu `.glb` „backen“ und zur Lauf wie gewohnt mit `gltf` laden — volle GLTF-Pipeline
  bleibt erhalten, Optik einfach. Im Abschluss vermerken.
- Modelle vor Nutzung prüfen: Mesh vorhanden, Y-up, Normierung im Loader auf Feldgröße 1.0,
  Pivot = Sockelunterseite.

## Architektur

```
src/
  main.rs        // CLI-Flags, App-Start
  app.rs         // Zustandsmaschine: Menu | Local | Ai | HostLobby | JoinList | Game | GameOver
  game.rs        // Adapter: chess::Game -> Spielzustand, Zugausfuehrung, Undo (lokal)
  ai.rs          // Minimax + Alpha-Beta, Bewertung (Material + Piece-Square-Tables),
                 // Schwierigkeit = Suchtiefe; laeuft auf Background-Thread
  board.rs       // Brett-Mesh (8x8), Highlight-Meshes
  pieces.rs      // Figurtyp -> Modell-Mapping, Feld -> Weltkoordinaten
  renderer.rs    // glow-Renderer: Shader, VAO/VBO/EBO, Phong-Lighting
  camera.rs      // Orbit-Kamera + Zoom
  mesh.rs        // Vertex/Normal/UV, Mesh-Aufbereitung
  assets.rs      // GLTF-Laden + Mesh-Cache
  ui.rs          // 2D-Overlay: Buttons, Listeneintraege, Statuszeile (einfache Quadrate+Fonts)
  net/
    mod.rs       // Session-Typen (Host/Client), Event-Queue zur App
    discovery.rs // UDP: Host-Announce/Probe, Client-Suche, Lobby-Liste
    protocol.rs  // TCP-Nachrichten (serde_json): hello/start/move/move_applied/
                 //   move_rejected/resign/state_request/state/sync/ping
    host.rs      // lauscht TCP, validiert Zuege gegen chess::Game, broadcastet
    client.rs    // connectet, sendet Zugversuche, rendert broadcasteten State
assets/models/   // .glb-Dateien + README (Lizenz/Quelle)
shaders/         // vertex.glsl + fragment.glsl (Phong)
tests/
  logic.rs       // Regel- und Adapter-Tests
  ai.rs          // KI-Tests
  net.rs         // Host+Client-Integrationstests ueber Loopback
  render.rs      // Screenshot-/Pixel-Tests
```

Datenfluss: `chess::Game`/Netzwerk-Session liefern Spielzustand → `game.rs`/`net` liefern
aktive Figuren + Legalzüge → `pieces.rs`/`board.rs` erzeugen Transformlisten →
`renderer.rs` + `ui.rs` zeichnen. Spiellogik und UI kennen kein Networking; `net` kennt
keine Grafik.

## Netzwerk-Design (UDP-Autodiscovery + TCP)

- **Discovery (UDP, Broadcast, Default-Port 42424, konfigurierbar):**
  - Host sendet periodisch `ANNOUNCE {name, tcp_port, version}` (und beantwortet
    `DISCOVER`-Probes).
  - Client sendet `DISCOVER`, sammelt Antworten → Lobby-Liste in der UI (klickbar).
  - Zusätzlich: manuelle IP-Eingabe als Fallback im Beitreten-Screen (deckt Nicht-LAN ab,
    solange Port erreichbar).
- **Spielverarbeitung (TCP, JSON-Nachrichten, zeilenweise/laengenpraefix, `serde_json`):**
  - `hello {name, version}` → `welcome {host_color}`; Gast erhält die entgegengesetzte Farbe.
  - Host ist authoritative: client sendet `move {from,to,promotion?}`; Host validiert gegen
    sein `chess::Game` und broadcastet `move_applied {fen/last_move}` oder
    `move_rejected {reason}`.
  - `state_request {session_id}` → `state {fen, ...}` für Re-Sync (z. B. nach Verbindungsabbruch).
  - `resign`, `ping/pong` (Keepalive). Bei Abbruch: Fehlermeldung in UI, Re-join via
    manuellem Beitreten + Re-Sync.
- **Farbwahl:** Host-Wert wird beim Eröffnen gesetzt (Menü: „Ich spiele … Weiß/Schwarz“);
  Gast bekommt deterministisch die andere Farbe — Anforderung erfüllt.

## KI-Design (Minimax)

- `ai.rs`: Minimax mit Alpha-Beta über `chess::Game`-Zuggenerierung; Tiefe nach
  Schwierigkeit (Leicht=1, Mittel=2/3, Schwer=3/4, Zeitbudget ca. 1–2 s).
- Bewertung: Material (B=S=3, T=5, D=9, Turm, Dame) + Piece-Square-Tables + leichte
 Mobilitäts-boni; bei Gleichstand Zufall unter den besten Zügen für Variation.
- Lauf auf eigenem Thread (Channel zurück an App), damit die UI nicht blockiert.
- Kein Quiescence/Endgame-Tablen — bei dieser Tiefe vertretbar; explizit out of scope.

## Aufgaben (in dieser Reihenfolge)

1. **Projekt anlegen:** `cargo init`; `Cargo.toml` mit `winit`, `glutin`, `glow`, `gl`,
   `glm`, `chess`, `gltf`, `image`, `clap`, `serde`, `serde_json`, `rand`. Vorher
   `cargo --version`/`rustc --version` prüfen; falls Toolchain fehlt, Installation
   veranlassen.
2. **Fenster + Kontext:** `winit`-Fenster, OpenGL-3.3-Core-Kontext via `glutin`, Frame mit
   klarer Farbe — erster Run-Nachweis (`cargo run`).
3. **Brett + Renderer-Basis:** 8×8-Kacheln als Mesh, Phong-Shader (ambient + diffuse, ein
   Richtungslicht), Orbit-Kamera (Drag) + Zoom (Rad).
4. **Assets beschaffen** (siehe Asset-Abschnitt), in `assets/models/` ablegen, Lizenz
   dokumentieren.
5. **GLTF-Loader + Figuren:** `gltf`-Laden, Normierung/Pivot, Cache pro Typ/Farbe;
   32 Figuren in Startstellung rendern. Test: Meshcount > 0.
6. **UI-Overlay + Hauptmenü:** `ui.rs` mit mausklickbaren Buttons/Listeneinträgen
   (Modi-Auswahl, Farbwahl, Lobby-Liste, Statuszeile: Am-Zug/Schach/Matt/Patt,
   Umwandlung automatic=Queen). Raycast Maus→Brettfeld (y=0-Ebene) für Figurenklicks.
7. **Lokaler Modus:** Hotseat; Klick = Figur wählen, Legalzüge highlighten, Zug ziehen;
   Statusanzeige; Partiebeendigung bei Matt/Patt mit „Neustart“-Button.
8. **KI-Modus:** `ai.rs` implementieren; Seitenwahl + Schwierigkeit im Menü; KIzug auf
   Background-Thread; Tests (siehe Testplan).
9. **Netzwerk-Discovery:** `net/discovery.rs` (UDP Announce/Probe/DISCOVER), Host- und
   Client-Seite, Lobby-Liste in der UI.
10. **Netzwerk-Spiel:** `net/protocol.rs`, `host.rs`, `client.rs`; Handshake + Farbwahl
    (Host bestimmt seine Farbe); Zug-Austausch mit Host-Validierung; Resign; Re-Sync;
    Netzwerkfehler sauber in UI melden.
11. **Screenshot-Modus:** `--screenshot <out.png> [--scenario start|midgame|mate|menu]`
    mit festen Szenen (Startstellung; Zugfolge; Schachmatt-Scholar's Mate; Menü) via
    `glReadPixels` + `image`, Exit-Code 0.
12. **Tests schreiben und grün machen** (Testplan unten).
13. **Abschluss-Verifikation (Definition of Done):**
    - `cargo build --release` ohne Fehler (Warnungen begründen), `cargo test` grün,
    - Screenshot-Szenen erzeugen PNGs (Exit-Code 0),
    - Agent öffnet PNGs mit Read-Tool und bestätigt visuell: 8×8-Brett, 32 Figuren,
      unterscheidbare Figurenformen, keine Leerstellen/Z-Artefakte, plausibles Licht;
      `mate` ≠ `start`; Menü-Screenshot zeigt Buttons,
    - Netzwerk-Nachweis: `tests/net.rs` läuft Host+Client über Loopback (Discovery,
      Farbwahl, Zug-Austausch, Resign) — dokumentiertes Ergebnis,
    - interaktiver Smoke-Test (`cargo run`): Menü → KI-Partie played Züge; falls in dieser
      Umgebung kein Fenster/GL-Kontext möglich, Screenshot-Modus + Tests als Nachweis und
      Limitation explizit vermerken.

## Testplan

**Logik (`tests/logic.rs`):**
- Startstellung: 20 legale Züge; e4/e5; Rochade (beide Seiten); en passant; Umwandlung;
  Scholar's Mate → Checkmate; illegale Züge abgelehnt.
- Adapter: Figurtyp→Modell-Mapping (6 Typen × 2 Farben); Feld→Weltkoordinaten (a1/e4 ↔
  erwartete Werte); Highlight-Liste == Legalzüge.

**KI (`tests/ai.rs`):**
- Matt-in-1 wird bei Tiefe ≥1 gefunden (bekannte Stellung).
- Tiefe ≥2 opfert keine Dame ohne Gegenwert (einfache Taktik-Stellung).
- KI liefert immer legalen Zug; Laufzeit pro Zug unter Budget.

**Netzwerk (`tests/net.rs`, Integration über Loopback, zufällige Ports):**
- Discovery: Client findet angekündigten Host (Announce + Probe).
- Handshake: Gast erhält entgegengesetzte Farbe; Host-Farbwahl wird respektiert.
- Spiel: beide Seiten tauschen 4+ Züge konsistent aus (identischer FEN auf Host und
  Client); ungültiger Zug → `move_rejected`; Resign wird übertragen.
- Re-Sync: `state_request` liefert aktuellen FEN.

**Grafik (`tests/render.rs`):**
- Szenario-Tests: Exit-Code 0, PNG existiert, nicht einfarbig, helle + dunkle Kachel-
  farben present, Figurenfarben mit messbarem Anteil, `mate` differs von `start`.
- Visuelle PNG-Prüfung durch den Agenten (Definition of Done).

## Risiken

- **GL-Kontext in der Umgebung:** Falls kein Kontext creationsfähig (Headless/VM), Fallback:
  Mesa3D `opengl32.dll` (llvmpipe). Falls auch das scheitert: Screenshot-Nachweis
  entfällt → explizit melden; Logik-/KI-/Netzwerk-Tests laufen unabhängig davon.
- **Discovery nur im LAN-Segment:** Broadcast passiert keine Router/NAT. Gegenmittel:
  manueller IP-Fallback im Beitreten-Screen (funktioniert auch über Internet, wenn Port
  erreichbar). Internet-Matchmaking ist out of scope.
- **UDP in Sandboxes/Firewalls:** Test nutzt Loopback; auf echten Netzen kann Windows-
  Firewall nachfragen — in README dokumentieren.
- **Asset-Verfügbarkeit/Lizenz:** nur CC0/CC-BY mit Attribution; Fallback B erhält die
  GLTF-Pipeline in jedem Fall.
- **`gltf`-Crate ist archived:** funktional; Alternative bei Problemen: `usegltf` oder
  minimaler eigener `.glb`-Parser.
- **KI-Performance:** Alpha-Beta in Pure Rust kann bei Tiefe 4 langsam sein; Zeitbudget
  + Iterative Deepening mit Abbruch einbauen.

## Out of Scope

- Internet-Matchmaking/Relay-Server, Chat, Spectate, Bedenkzeiten/Uhr, Rematch/Remis-Regeln,
  PGN-Export, Stockfish-Anbindung, Touch-Input, Packaging/Installer,
  Quiescence Search/Endgame-Tablen der KI.