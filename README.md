# 3D Schach (chess3d)

Ein 3D-Schachspiel in Rust mit OpenGL-Darstellung: lokale Partie gegen
eine KI, Netzwerkpartie gegen Menschen (Host bestimmt seine Farbe),
Maussteuerung der Kamera.

## Build und Start

```
cargo run
```

Benötigt wird ein Grafikkarten-Treiber mit OpenGL 3.3 (Windows: WGL).
Die Figur-Modelle (`assets/models/*.glb`) werden zur Laufzeit geladen.

### Steuerungen

| Eingabe | Wirkung |
| --- | --- |
| Linksklick | Figur wählen / Zug spielen |
| Rechtsklick ziehen | Kamera orbitieren |
| Mausrad | Zoom |
| ESC | Zurück ins Menü |
| R | Aufgeben (während der Partie) |
| D | KI-Stärke wechseln (Hauptmenü) |

### Modi

- **Gegen Computer**: Minimax-KI mit drei Stärken (Suchtiefe 1/2/3).
- **Spiel erstellen**: Host wählt Weiss oder Schwarz; der Gast tritt bei
  über LAN/Loopback bei.
- **Spiel beitreten**: Liste per UDP-Broadcast (Port 42424, Magie
  `CHESS3D`) gefundener Hosts; Verbindung läuft über TCP (JSON-Zeilen).

Direkt beitreten ohne Menü:

```
cargo run -- --join 127.0.0.1:PORT
```

### Screenshot-Modus (für Tests/Dokus)

Rendert ein Frame in ein unsichtbares Fenster und speichert ein PNG:

```
$env:CHESS3D_FLAT = "1"   # optionale Flat-Lighting-Modus für deterministische Farben
cargo run -- --screenshot out.png --scenario start
```

Szenarien: `menu`, `start`, `midgame`, `mate`.

## Tests

```
cargo test
```

- `tests/logic.rs` – Spielregeln, Szenarien, DTO-Roundtrip
- `tests/ai.rs` – Legalität und Stärke der KI (inkl. Mate-in-1)
- `tests/net.rs` – Client/Host-Nachrichtenfluß und UDP-Discovery
- `tests/render.rs` – Matrix-Mathe, Board-Zuordnung, Meshes, UI-Hit-Test

## Lizenzen

- Figuren-Modelle (GLB): CC BY 4.0, Jarlan Perez / Poly Pizza –
  siehe `assets/models/README.md`.
- Code: Projekt des Autors; keine externe Lizenz beiliegend.