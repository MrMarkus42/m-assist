# Änderungen

Abweichungen von RustDesk und Entscheidungen mit Begründung. Neueste Version oben.

## 1.5.5-2 (Dezember 2026)

Grundlage: weiterhin RustDesk 1.5.5 (Commit c8fcee54).

- macOS: "M-Assist ist beschädigt" beim ersten Start behoben. Beim Bau kam das Hilfsprogramm `service` erst nach dem Signieren in die App, dadurch war die Signatur ungültig. Betroffen waren alle bisherigen Mac-Pakete aus diesem Bauablauf. Die App wird jetzt ganz am Ende signiert.
- macOS: Fremde Programme können sich nicht mehr über das Entwicklerrecht `get-task-allow` in die laufende App einklinken.
- Der Bauablauf prüft am fertigen Mac-Paket die Signatur und ob die App startet. Ein Testbau nur für macOS ist ohne Release möglich und benutzt Platzhalter statt echter Serveradressen. Fehlt bei GitHub ein ARM-Rechner mit macOS 15, kann der Testbau für ARM auf macOS 26 laufen. Veröffentlichte Pakete entstehen weiter auf macOS 15.
- Bibliothek serde_json 1.0.157 (vorher 1.0.118), behebt RUSTSEC-2026-0650 und 0659. Sie bringt die kleine Bibliothek zmij 1.0.23 mit (Umwandlung von Kommazahlen in Text).

### Entscheidungen

- Ohne Zertifikat von Apple bleibt die Signatur eine einfache (ad hoc). macOS fragt deshalb beim ersten Start weiter nach. Damit die App ihre eigenen Bibliotheken laden darf, ist `disable-library-validation` gesetzt, der übrige Schutz (Hardened Runtime) bleibt an.
- Die Nummer bleibt wieder bei der von RustDesk. Der Mac-Fehler betrifft nur Macs, deshalb holen sich Windows und Linux diese Version nicht von selbst.

## 1.5.5-1 (Dezember 2026)

Grundlage: weiterhin RustDesk 1.5.5 (Commit c8fcee54). Der Programmcode ist gleich wie in M-Assist 1.5.5.

- Neue Adressen für ID-Server und Relay-Server. Die Werte kommen wie bisher beim Bau aus geschützten Variablen.
- Der Bauablauf nimmt auch Versionen mit Zusatz wie 1.5.5-1 an.

### Entscheidungen

- Die Nummer bleibt bei der von RustDesk, der Zusatz -1 steht für eine eigene Änderung. Folge: Installierte Versionen nehmen beim automatischen Update nur Nummern der Form x.y.z an und holen sich 1.5.5-1 nicht selbst. Diese Version wird überall von Hand installiert. Ab der nächsten Version ohne Zusatz geht es wieder automatisch.
- In den Dateieigenschaften von Windows und unter macOS steht weiterhin 1.5.5, weil dort nur reine Zahlen erlaubt sind. Im Programm steht 1.5.5-1.

## 1.5.5 (Dezember 2026)

Grundlage: RustDesk 1.5.5 (Commit c8fcee54), vorher 1.5.3.

### Neu

- Linux: Das installierte deb-Paket aktualisiert sich selbst. Der Systemdienst prüft einmal am Tag, ob es eine neue, gültig signierte Version gibt. Installiert wird nur, wenn gerade keine Verbindung besteht. Schalter: "Auto update".
- Alle Verbesserungen und Korrekturen aus RustDesk 1.5.4 und 1.5.5. Für die Sicherheit wichtig: strengere Prüfung, welche Programme mit dem Dienst sprechen dürfen (Linux, macOS, Windows), Zwischenablage erst nach angenommener Verbindung, neuere TLS-Bibliothek.

### Bibliotheken

- openssl 0.10.78, openssl-sys 0.9.114, OpenSSL 3.5.5, zstd-safe 7.4.2, zstd-sys 2.2.0. Übernommen aus dem Entwicklungsstand von RustDesk, weil 1.5.5 noch ältere Fassungen mit bekannten Schwachstellen enthält.
- crossbeam-channel 0.5.17 (RUSTSEC-2025-0024).

### Bau

- Jeder direkte Download im Bauablauf wird gegen eine fest eingetragene Prüfsumme geprüft. Es werden keine Zwischenspeicher mehr verwendet, die andere Abläufe beschreiben könnten. Flutter-Pakete nur nach Lockfile.
- Jedes Release enthält eine Liste aller Bestandteile (SBOM, CycloneDX).
- Neuer Ablauf `m-assist-checks.yml`: Suche nach Geheimnissen und statische Codeanalyse.

### Entscheidungen

- Die DRM/KMS-Bildschirmaufnahme, die RustDesk jetzt in jedes Linux-Paket einbaut, bleibt draußen (`--no-drm`). Sie kann den Bildschirm ohne Rückfrage am Gerät aufnehmen und wird hier nicht gebraucht. Damit bleibt das Verhalten wie in 1.5.3.
- 1.5.5 wurde auf Wunsch des Betreibers vor Ablauf der üblichen Wartezeit von 14 Tagen übernommen (veröffentlicht am 08.12.2026). Zusätzliche Bibliotheken halten die Frist ein.
- RustDesk wird per Merge übernommen, damit die veröffentlichte Historie unverändert bleibt.

## 1.5.3 (02.12.2026)

Erste Veröffentlichung. Grundlage: RustDesk 1.5.3.

## Dauerhafte Abweichungen von RustDesk

| Was | Wo | Warum |
|---|---|---|
| Eingebaute Serverdaten | `src/m_assist.rs`, `build.rs`, `src/common.rs` | Die Werte kommen beim Bau aus geschützten Variablen und stehen nicht im Code. Server und Schlüssel sind gesperrt, damit niemand das Programm auf einen anderen Server umleiten kann. Eine `custom.txt` und der Dateiname des Programms ändern daran nichts. |
| Fernkonfiguration immer erlaubt | `src/m_assist.rs` | Wunsch des Betreibers: Einstellungen sollen von der steuernden Seite aus änderbar sein. |
| WebSocket an, UDP aus | `src/m_assist.rs` | Voreinstellung passend zum eigenen Server. In den Einstellungen änderbar. |
| Updates nur aus diesem Repository | `src/common.rs`, `src/updater/`, `src/update_metadata.rs` | Keine Anfrage an fremde Update-Server. Die Update-Beschreibung muss mit minisign signiert sein, Größe und SHA-256 müssen passen. |
| "Auto update" vorausgewählt | `src/m_assist.rs` | Bewusste Abweichung von der Regel "erst fragen": Auch Geräte ohne Betreuung vor Ort sollen Sicherheitsupdates bekommen. Der Schalter ist jederzeit abwählbar. |
| Selbstaktualisierung unter Linux | `src/updater/linux.rs`, `src/ipc.rs`, `src/platform/linux.rs` | RustDesk kann das für deb-Pakete nicht. |
| Name, Symbole, Paketname | `res/`, `flutter/`, `res/m-assist/` | Eigenes Programm, das neben RustDesk installiert sein kann. |
| Programmdatei nach der Installation umbenannt | `src/platform/windows.rs` | Dienst und Verknüpfungen zeigen sonst auf eine Datei, die es nicht gibt. |
| Eigene Bauabläufe | `.github/workflows/m-assist-*.yml` | Nicht benötigte Abläufe von RustDesk sind entfernt. |

## Vorschläge, noch nicht umgesetzt

- Windows- und macOS-Programme mit einem Herstellerzertifikat signieren.
- Weitere Pakete: MSI, rpm, ARM.
